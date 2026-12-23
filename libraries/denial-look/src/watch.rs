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

use std::ffi::{CString, OsString};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use async_io::Async;

use crate::theme::Theme;
use crate::{files, look};

/// The file renamed into place, or written in place.
const EVENTS: u32 = libc::IN_MOVED_TO | libc::IN_CLOSE_WRITE;
/// A theme's file or folder also comes as a link, and goes.
const THEME_EVENTS: u32 = EVENTS | libc::IN_CREATE | libc::IN_MOVED_FROM | libc::IN_DELETE;
/// The fixed part of a `struct inotify_event`, before its name.
const EVENT_HEADER: usize = 16;

pub struct SettingsWatch {
    inotify: Async<OwnedFd>,
    /// Each watched folder's descriptor, and the name looked for in it.
    names: Vec<(i32, OsString)>,
    themes: Vec<ThemeWatch>,
    /// The id of the chosen theme, and the theme the app was last told of,
    /// or had loaded before.
    chosen: Option<String>,
    seen: &'static Theme,
}

/// A folder watched for the chosen theme's file, or for the folder on the
/// way to it.
struct ThemeWatch {
    descriptor: i32,
    folder: PathBuf,
    /// The next folder on the way; none in a themes folder itself.
    next: Option<OsString>,
}

impl SettingsWatch {
    /// Watches the session's settings, or the user's file without a
    /// session, the wallpaper's accent when its folder is there, and the
    /// theme folders, made or not; fails when the settings' folder does
    /// not exist.
    pub fn new() -> io::Result<Self> {
        let path = files::runtime_settings_path()
            .filter(|path| path.parent().is_some_and(Path::is_dir))
            .or_else(files::settings_path)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no home folder"))?;
        // SAFETY: inotify_init1 takes flags only and returns a new descriptor.
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: fd is a fresh descriptor nothing else owns.
        let fd = unsafe { OwnedFd::from_raw_fd(fd) };
        let mut names = vec![watch_for(&fd, &path)?];
        if let Some(accent) = files::wallpaper_accent_path() {
            // Denial makes the folder once it has taken an accent; until
            // then there is none to follow.
            names.extend(watch_for(&fd, &accent).ok());
        }
        let loaded = *look::last_loaded();
        let (chosen, now) = look::chosen_now();
        let mut watch = Self {
            inotify: Async::new(fd)?,
            names,
            themes: Vec::new(),
            chosen,
            seen: loaded.unwrap_or(now),
        };
        watch.follow_theme_folders();
        Ok(watch)
    }

    /// Waits until the settings or the accent were replaced or written, or
    /// the chosen theme is another. Changes queued together count once. A
    /// change at the chosen theme's file reads that file here, one small
    /// file for each edit, to say nothing when the theme is still the same.
    pub async fn changed(&mut self) -> io::Result<()> {
        loop {
            let (settings, theme) = self.events().await?;
            if !(settings || theme) {
                continue;
            }
            self.follow_theme_folders();
            let (chosen, now) = look::chosen_now();
            self.chosen = chosen;
            let other = std::mem::replace(&mut self.seen, now) != now;
            if settings || other {
                return Ok(());
            }
        }
    }

    /// The next events: whether any was for the settings or the accent, and
    /// whether any was on the way to the chosen theme's file.
    async fn events(&mut self) -> io::Result<(bool, bool)> {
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
        let theme_file = self.chosen.as_ref().map(|id| format!("{id}.json"));
        let mut events = &buffer[..length];
        let (mut settings, mut theme) = (false, false);
        while events.len() >= EVENT_HEADER {
            let size = u32::from_ne_bytes(events[12..16].try_into().unwrap()) as usize;
            let name = events
                .get(EVENT_HEADER..EVENT_HEADER + size)
                .unwrap_or_default();
            let name = name.split(|&b| b == 0).next().unwrap_or_default();
            let folder = i32::from_ne_bytes(events[0..4].try_into().unwrap());
            let made = u32::from_ne_bytes(events[4..8].try_into().unwrap()) & libc::IN_CREATE != 0;
            settings |= self
                .names
                .iter()
                .any(|(watched, wanted)| *watched == folder && name == wanted.as_bytes());
            theme |= self.themes.iter().any(|watch| {
                watch.descriptor == folder
                    && match &watch.next {
                        Some(next) => name == next.as_bytes(),
                        None => theme_file.as_ref().is_some_and(|file| {
                            name == file.as_bytes()
                                && !(made && being_written(&watch.folder.join(file)))
                        }),
                    }
            });
            events = events.get(EVENT_HEADER + size..).unwrap_or_default();
        }
        Ok((settings, theme))
    }

    /// Watches the theme folders as they are now, and the folders above
    /// them for the ones still to be made or replaced.
    fn follow_theme_folders(&mut self) {
        let fd = self.inotify.get_ref();
        let mut themes = Vec::new();
        for folder in files::theme_dirs() {
            // `themes`, `denial`, the data folder, and what is above that.
            let path: Vec<&Path> = folder.ancestors().collect();
            let top = (2..path.len()).find(|&ix| path[ix].is_dir());
            // From the top, so a folder made meanwhile is seen from above.
            for ix in (0..=top.unwrap_or(0)).rev() {
                if let Ok(descriptor) = watch(fd, path[ix], THEME_EVENTS) {
                    themes.push(ThemeWatch {
                        descriptor,
                        folder: path[ix].to_owned(),
                        next: ix
                            .checked_sub(1)
                            .and_then(|next| path[next].file_name())
                            .map(ToOwned::to_owned),
                    });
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

/// Whether a file just made is still to be written, which ends in an event
/// of its own; a link is whole at once.
fn being_written(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    std::fs::symlink_metadata(path).is_ok_and(|file| file.is_file() && file.nlink() == 1)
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
