//! Following Denial's settings, the accent it takes from the wallpaper and
//! the chosen theme's file, with inotify, so a change reaches the app
//! without a restart. Denial replaces its files atomically, writing beside
//! them and renaming over them, which a watch on a file itself would lose;
//! the folders are watched for the names instead.
//!
//! A theme's file may lie behind symlinks, as in a Nix profile. Replacing
//! `themes`, or a link in it, is seen. A link above the data folder that
//! turns elsewhere, or an edit of the file a link in `themes` leads to, is
//! not: the app takes that theme when the settings next change.

use std::collections::BTreeSet;
use std::ffi::{CString, OsStr, OsString};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use async_io::{Async, Timer};

use crate::apart::apart;
use crate::chosen::{Chosen, last_loaded};
use crate::{files, fonts, icons, installed};

/// The file renamed into place, or written in place.
const EVENTS: u32 = libc::IN_MOVED_TO | libc::IN_CLOSE_WRITE;
/// A theme's file or folder also comes as a link, and goes.
const THEME_EVENTS: u32 = EVENTS | libc::IN_CREATE | libc::IN_MOVED_FROM | libc::IN_DELETE;
/// The watched folder itself went, or is no longer where it was.
const GONE: u32 = libc::IN_DELETE_SELF | libc::IN_MOVE_SELF | libc::IN_IGNORED;
/// Icons are many files: wait until they have all come.
const QUIET: Duration = Duration::from_millis(150);
/// The fixed part of a `struct inotify_event`, before its name.
const EVENT_HEADER: usize = 16;

pub struct SettingsWatch {
    inotify: Async<OwnedFd>,
    /// Each watched folder's descriptor, and the name looked for in it.
    names: Vec<(i32, OsString)>,
    themes: Vec<ThemeWatch>,
    /// The folders that could not be watched, which is said once for each.
    refused: BTreeSet<PathBuf>,
    /// The id of the chosen theme, and the theme the app was last told of,
    /// or had loaded before.
    chosen: Option<String>,
    seen: Option<Chosen>,
    /// What came and is not dealt with yet: a change of the settings or the
    /// accent, and one that may make the chosen theme another.
    settings_changed: bool,
    theme_unsure: bool,
    /// Icons came, and more may be on the way.
    icons_came: bool,
}

/// A folder watched for the chosen theme's file, or for the folder on the
/// way to it.
struct ThemeWatch {
    descriptor: i32,
    folder: PathBuf,
    holds: Holds,
}

/// What of the chosen theme a watched folder has or may get.
enum Holds {
    /// The next folder on the way to a themes folder.
    Next(OsString),
    /// Its file or its package's folder.
    Theme,
    /// A package's file, and its folders of fonts and icons.
    Package,
    /// The fonts.
    Fonts,
    /// The icons.
    Icons,
}

impl SettingsWatch {
    /// Watches the session's settings, or the user's file without a
    /// session, the wallpaper's accent when its folder is there, and the
    /// theme folders, made or not; fails when the settings' folder does
    /// not exist.
    pub fn new() -> io::Result<Self> {
        let path = crate::runtime_settings_path()
            .filter(|path| path.parent().is_some_and(Path::is_dir))
            .or_else(crate::settings_path)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no home folder"))?;
        // SAFETY: inotify_init1 takes flags only and returns a new descriptor.
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: fd is a fresh descriptor nothing else owns.
        let fd = unsafe { OwnedFd::from_raw_fd(fd) };
        let mut names = vec![watch_for(&fd, &path)?];
        if let Some(accent) = crate::wallpaper_accent_path() {
            // Denial makes the folder once it has taken an accent; until
            // then there is none to follow.
            names.extend(watch_for(&fd, &accent).ok());
        }
        let mut watch = Self {
            inotify: Async::new(fd)?,
            names,
            themes: Vec::new(),
            refused: BTreeSet::new(),
            chosen: None,
            seen: last_loaded().clone(),
            settings_changed: false,
            // It may have changed since the app loaded it.
            theme_unsure: true,
            icons_came: false,
        };
        watch.follow_theme_folders();
        Ok(watch)
    }

    /// Follows `path` too, when its folder is there.
    pub fn also(mut self, path: &Path) -> Self {
        self.names
            .extend(watch_for(self.inotify.get_ref(), path).ok());
        self
    }

    /// Waits until the settings or the accent were replaced or written, or
    /// the chosen theme is another. Changes queued together count once. To
    /// say nothing when the theme is still the same, a change at its file
    /// reads it, on a thread of its own: this is awaited where an app draws.
    pub async fn changed(&mut self) -> io::Result<()> {
        loop {
            while std::mem::take(&mut self.icons_came) && self.more_within(QUIET).await? {
                self.follow_theme_folders();
            }
            if self.theme_unsure {
                let mut read = apart(Chosen::now).await;
                if let Ok((chosen, _)) = &read
                    && *chosen != self.chosen
                {
                    // What the new one's package gets is followed from here.
                    self.chosen = chosen.clone();
                    self.follow_theme_folders();
                    read = apart(Chosen::now).await;
                }
                self.theme_unsure = false;
                let other = match read {
                    Ok((chosen, now)) => {
                        self.chosen = chosen;
                        let other = self.seen.as_ref().is_some_and(|before| *before != now);
                        self.seen = Some(now);
                        other
                    }
                    // The settings are followed all the same.
                    Err(error) => {
                        log::warn!("the chosen theme was not read: {error}");
                        false
                    }
                };
                if std::mem::take(&mut self.settings_changed) || other {
                    return Ok(());
                }
            }
            self.events().await?;
            if self.theme_unsure {
                self.follow_theme_folders();
            }
        }
    }

    /// Takes the next events if they come before `patience` is over.
    async fn more_within(&mut self, patience: Duration) -> io::Result<bool> {
        let mut events = pin!(self.events());
        let mut late = pin!(Timer::after(patience));
        std::future::poll_fn(|cx| match events.as_mut().poll(cx) {
            Poll::Ready(result) => Poll::Ready(result.map(|()| true)),
            Poll::Pending => late.as_mut().poll(cx).map(|_| Ok(false)),
        })
        .await
    }

    /// Takes the next events: any for the settings or the accent, and any on
    /// the way to the chosen theme's file.
    async fn events(&mut self) -> io::Result<()> {
        let mut buffer = [0u8; 4096];
        let length = self
            .inotify
            .read_with(|fd| {
                // SAFETY: read writes at most buffer.len() bytes into buffer.
                let n =
                    unsafe { libc::read(fd.as_raw_fd(), buffer.as_mut_ptr().cast(), buffer.len()) };
                usize::try_from(n).map_err(|_| io::Error::last_os_error())
            })
            .await?;
        let chosen = self.chosen.as_deref();
        let mut events = &buffer[..length];
        let (mut settings, mut theme, mut icons) = (false, false, false);
        while events.len() >= EVENT_HEADER {
            let size = u32::from_ne_bytes(events[12..16].try_into().unwrap()) as usize;
            let name = events
                .get(EVENT_HEADER..EVENT_HEADER + size)
                .unwrap_or_default();
            let name = name.split(|&b| b == 0).next().unwrap_or_default();
            let folder = i32::from_ne_bytes(events[0..4].try_into().unwrap());
            let mask = u32::from_ne_bytes(events[4..8].try_into().unwrap());
            let (made, gone) = (mask & libc::IN_CREATE != 0, mask & GONE != 0);
            settings |= self
                .names
                .iter()
                .any(|(watched, wanted)| *watched == folder && name == wanted.as_bytes());
            let mut concerned = self.themes.iter().filter(|watch| {
                watch.descriptor == folder && (gone || watch.concerns(name, made, chosen))
            });
            if let Some(watch) = concerned.next() {
                theme = true;
                icons |= matches!(watch.holds, Holds::Icons);
            }
            events = events.get(EVENT_HEADER + size..).unwrap_or_default();
        }
        self.settings_changed |= settings;
        self.theme_unsure |= settings || theme;
        self.icons_came |= icons;
        Ok(())
    }

    /// Watches the theme folders as they are now, and the folders above
    /// them for the ones still to be made or replaced.
    fn follow_theme_folders(&mut self) {
        let fd = self.inotify.get_ref();
        let mut themes = Vec::new();
        for folder in files::theme_dirs() {
            // `themes`, `denial`, the data folder, and what is above that.
            let path: Vec<&Path> = folder.ancestors().collect();
            while let Some(top) = (2..path.len()).find(|&ix| path[ix].is_dir()) {
                let first = themes.len();
                // From the top, so a folder made meanwhile is seen from above.
                for ix in (0..=top).rev() {
                    match watch(fd, path[ix], THEME_EVENTS | GONE) {
                        Ok(descriptor) => themes.push(ThemeWatch {
                            descriptor,
                            folder: path[ix].to_owned(),
                            holds: match ix.checked_sub(1).and_then(|ix| path[ix].file_name()) {
                                Some(next) => Holds::Next(next.to_owned()),
                                None => Holds::Theme,
                            },
                        }),
                        Err(error) if path[ix].is_dir() => {
                            if self.refused.insert(path[ix].to_owned()) {
                                log::warn!("{} is not followed: {error}", path[ix].display());
                            }
                        }
                        // Not there: it is seen from above once it is made.
                        Err(_) => {}
                    }
                }
                // Gone before it was watched, it is looked for from above.
                let watched = themes.get(first).is_some_and(|it| it.folder == path[top]);
                if watched || path[top].is_dir() {
                    break;
                }
            }
            let chosen = self.chosen.iter().filter(|id| installed::is_id(id));
            for package in chosen.map(|id| folder.join(id)) {
                let fonts = package.join(fonts::FOLDER);
                let icons = package.join(icons::FOLDER);
                for (folder, holds) in [
                    (package, Holds::Package),
                    (fonts, Holds::Fonts),
                    (icons, Holds::Icons),
                ] {
                    // Not there: it is seen from the folder it is to be in.
                    if let Ok(descriptor) = watch(fd, &folder, THEME_EVENTS | GONE) {
                        themes.push(ThemeWatch {
                            descriptor,
                            folder,
                            holds,
                        });
                    }
                }
            }
        }
        for old in std::mem::replace(&mut self.themes, themes) {
            let descriptor = old.descriptor;
            let used = self.names.iter().any(|(name, _)| *name == descriptor)
                || self.themes.iter().any(|new| new.descriptor == descriptor);
            if !used {
                // SAFETY: takes two numbers. The folder may be gone, and
                // its watch with it, which is as well.
                unsafe { libc::inotify_rm_watch(fd.as_raw_fd(), descriptor) };
            }
        }
    }
}

impl ThemeWatch {
    /// Whether an event for `name` may change the theme `chosen`; `made`
    /// when the name is new.
    fn concerns(&self, name: &[u8], made: bool, chosen: Option<&str>) -> bool {
        let is = match (&self.holds, chosen) {
            (Holds::Next(next), _) => return name == next.as_bytes(),
            (Holds::Theme, Some(id)) => {
                name == id.as_bytes() || name.strip_suffix(b".json") == Some(id.as_bytes())
            }
            (Holds::Package, _) => {
                let names = [installed::PACKAGE_FILE, fonts::FOLDER, icons::FOLDER];
                names.iter().any(|wanted| name == wanted.as_bytes())
            }
            (Holds::Fonts, _) => fonts::is_font(Path::new(OsStr::from_bytes(name))),
            (Holds::Icons, _) => icons::is_icon(Path::new(OsStr::from_bytes(name))),
            (Holds::Theme, None) => false,
        };
        is && !(made && being_written(&self.folder.join(OsStr::from_bytes(name))))
    }
}

/// Whether a file just made is still to be written, which ends in an event
/// of its own. A link is whole at once, and so is a file written before it
/// had a name.
fn being_written(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|file| file.is_file() && file.len() == 0)
}

/// Watches `path`'s folder for its name.
fn watch_for(fd: &OwnedFd, path: &Path) -> io::Result<(i32, OsString)> {
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    };
    Ok((watch(fd, folder, EVENTS)?, name.to_owned()))
}

/// Watches `folder` for `events`, beside what it is watched for already:
/// the same folder has one descriptor.
fn watch(fd: &OwnedFd, folder: &Path, events: u32) -> io::Result<i32> {
    let folder = CString::new(folder.as_os_str().as_bytes())?;
    let events = events | libc::IN_MASK_ADD | libc::IN_ONLYDIR;
    // SAFETY: folder is a NUL-terminated string that outlives the call.
    let watched = unsafe { libc::inotify_add_watch(fd.as_raw_fd(), folder.as_ptr(), events) };
    if watched < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(watched)
}
