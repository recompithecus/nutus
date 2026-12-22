//! What the places come from, followed while the dialog is up: the two
//! files (user-dirs.dirs, the GTK bookmarks) and UDisks2's drives. A drive
//! is mounted when it is opened; one that leaves while the picker is in it
//! sends the picker Home and says so.

use std::path::Path;

use gpui::{AppContext, Context, Task};

use super::FileChooser;
use super::drives::{self, Drive};
use super::places::{self, Location, Place};
use super::watch;

impl FileChooser {
    /// Reads the places again each time `user-dirs.dirs` or the GTK
    /// bookmarks change.
    pub(super) fn follow_places(
        sources: &places::Sources,
        device: &'static str,
        cx: &mut Context<Self>,
    ) -> Option<Task<()>> {
        let config = sources.config.clone();
        let changes = watch::folders(&[&config, &config.join("gtk-3.0")])?;
        Some(cx.spawn(async move |this, cx| {
            while changes.recv().await.is_ok() {
                let places = cx
                    .background_spawn(
                        async move { places::places(&places::read(device), Path::is_dir) },
                    )
                    .await;
                let updated = this.update(cx, |this, cx| this.set_places(places, cx));
                if updated.is_err() {
                    break;
                }
            }
        }))
    }

    /// Takes UDisks2's drives now and on every change.
    pub(super) fn follow_drives(cx: &mut Context<Self>) -> Option<Task<()>> {
        Some(cx.spawn(async move |this, cx| {
            let Some(changes) = cx.background_spawn(async { drives::follow() }).await else {
                return;
            };
            while let Ok(drives) = changes.recv().await {
                if this
                    .update(cx, |this, cx| this.set_drives(drives, cx))
                    .is_err()
                {
                    break;
                }
            }
        }))
    }

    fn set_places(&mut self, base: Vec<Place>, cx: &mut Context<Self>) {
        if self.base_places != base {
            self.base_places = base;
            self.compose_places(cx);
        }
    }

    fn set_drives(&mut self, drives: Vec<Drive>, cx: &mut Context<Self>) {
        if self.drives == drives {
            return;
        }
        // A drive whose folder the picker is in has left: Home, and a line.
        let gone = self.drives.iter().find(|old| {
            old.mount.as_deref().is_some_and(|mount| {
                self.at.folder().is_some_and(|at| at.starts_with(mount))
                    && !drives.iter().any(|new| new.mount.as_deref() == Some(mount))
            })
        });
        let notice = gone.map(|drive| format!("{} was removed.", drive.name));
        self.drives = drives;
        self.compose_places(cx);
        if let Some(notice) = notice {
            let home = Location::Folder(self.home());
            self.history.clear();
            self.go(home, false, cx);
            self.notice = Some(notice);
        }
    }

    fn compose_places(&mut self, cx: &mut Context<Self>) {
        self.places = places::with_drives(self.base_places.clone(), &self.drives);
        // The crumbs start at the place that holds the folder: work them out again.
        self.crumbs = Default::default();
        cx.notify();
    }

    /// Mounts the drive `object`, then shows it; says so when it cannot.
    pub(super) fn mount(&mut self, object: String, cx: &mut Context<Self>) {
        let name = self
            .places
            .iter()
            .find(|place| place.location == Location::Unmounted(object.clone()))
            .map_or_else(|| "The drive".to_owned(), |place| place.name.clone());
        self.mounting = Some(cx.spawn(async move |this, cx| {
            let mounted = cx
                .background_spawn(async move { drives::mount(&object) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.mounting = None;
                match mounted {
                    Ok(folder) => this.go(Location::Folder(folder), true, cx),
                    Err(error) => {
                        eprintln!("denial-polkit-agent: mounting {name}: {error}");
                        this.notice = Some(format!("{name} could not be opened."));
                        cx.notify();
                    }
                }
            });
        }));
    }
}
