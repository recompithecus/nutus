//! The Apps page's defaults that Settings works out itself: the file
//! picker apps use, and "Clear default apps".
//!
//! "File picker" shows the FileChooser portal backend apps get and offers
//! every one installed (`crate::file_picker`); picking one routes
//! FileChooser to it, GTK after it, and restarts xdg-desktop-portal.
//!
//! "Clear default apps" forgets which app opens each kind of link or file,
//! as the app chooser remembered it.
//!
//! The desktop portal keeps each choice in the permission store's
//! `desktop-used-apps` table, by content type; "Always" in Denial's chooser
//! also made the app the default in `mimeapps.list`. Clearing deletes the
//! table's entries and those content types' defaults, so the chooser asks
//! again. Defaults for content types the chooser never answered stay.

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use std::rc::Rc;

use denial_look::words::{fill, tr};
use futures_lite::FutureExt;
use gpui::{AppContext, Context, SharedString};
use zbus::Connection;

use super::{Dialog, Settings};
use crate::file_picker::{self, Places};

const SERVICE: &str = "org.freedesktop.impl.portal.PermissionStore";
const PATH: &str = "/org/freedesktop/impl/portal/PermissionStore";
const TABLE: &str = "desktop-used-apps";
const DEFAULTS_GROUP: &str = "[Default Applications]";
const TIMEOUT: Duration = Duration::from_secs(3);

/// Deletes every remembered choice; returns the content types it held.
async fn forget_choices() -> zbus::Result<Vec<String>> {
    let bus = Connection::session().await?;
    let reply = bus
        .call_method(Some(SERVICE), PATH, Some(SERVICE), "List", &(TABLE,))
        .await?;
    let kinds: Vec<String> = reply.body().deserialize()?;
    for kind in &kinds {
        let deleted = bus
            .call_method(Some(SERVICE), PATH, Some(SERVICE), "Delete", &(TABLE, kind))
            .await;
        match deleted {
            Ok(_) => {}
            Err(zbus::Error::MethodError(name, _, _))
                if name.as_str() == "org.freedesktop.portal.Error.NotFound" => {}
            Err(error) => return Err(error),
        }
    }
    Ok(kinds)
}

/// `$XDG_CONFIG_HOME/mimeapps.list`.
fn mimeapps_path() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .map(|config| config.join("mimeapps.list"))
}

fn drop_defaults(kinds: &[String]) -> io::Result<()> {
    let Some(path) = mimeapps_path() else {
        return Ok(());
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    let kept = without_defaults(&text, kinds);
    if kept == text {
        return Ok(());
    }
    // Whole or not at all: written beside it, then moved over it.
    let fresh = path.with_extension("list.new");
    std::fs::write(&fresh, kept)?;
    std::fs::rename(&fresh, &path)
}

/// `text` without the `[Default Applications]` entries for `kinds`.
fn without_defaults(text: &str, kinds: &[String]) -> String {
    let mut in_defaults = false;
    let mut kept = String::with_capacity(text.len());
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_defaults = trimmed == DEFAULTS_GROUP;
        } else if in_defaults
            && let Some((key, _)) = trimmed.split_once('=')
            && kinds.iter().any(|kind| kind == key.trim())
        {
            continue;
        }
        kept.push_str(line);
        kept.push('\n');
    }
    kept
}

impl Settings {
    /// The file picker row's value: the picker apps get.
    pub(super) fn file_picker_shown(&self) -> SharedString {
        match self.installed.file_pickers.current_name() {
            Some(name) => name.to_owned().into(),
            None if self.installed.file_pickers.installed.is_empty() => tr("Reading…").into(),
            None => tr("Not set").into(),
        }
    }

    /// Offers every installed file picker; the one picked becomes the
    /// apps' at once.
    pub(super) fn choose_file_picker(&mut self, cx: &mut Context<Self>) {
        let pickers = self.installed.file_pickers.clone();
        if pickers.installed.is_empty() {
            return self.note(tr("No file pickers are installed"), cx);
        }
        let picked = pickers
            .current
            .as_deref()
            .and_then(|current| {
                pickers
                    .installed
                    .iter()
                    .position(|picker| picker.id == current)
            })
            .unwrap_or(pickers.installed.len());
        let options = pickers
            .installed
            .iter()
            .map(|picker| SharedString::from(picker.name.clone()))
            .collect();
        self.show(
            Dialog::Pick {
                title: tr("File picker").into(),
                options,
                picked,
                pick: Rc::new(move |this, index, _, cx| {
                    if let Some(picker) = pickers.installed.get(index) {
                        this.set_file_picker(picker.id.clone(), cx);
                    }
                }),
            },
            cx,
        );
    }

    fn set_file_picker(&mut self, id: String, cx: &mut Context<Self>) {
        if self.installed.file_pickers.current.as_deref() == Some(id.as_str()) {
            return;
        }
        self.installed.file_pickers.current = Some(id.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (done, latest) = cx
                .background_spawn(async move {
                    let places = Places::from_env();
                    let done = file_picker::choose(&places, &id);
                    (done, file_picker::read(&places))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.installed.file_pickers = latest;
                if let Err(error) = done {
                    eprintln!("settings: changing the file picker: {error}");
                    let why = error.to_string();
                    view.note(
                        fill(
                            "Could not change the file picker: {why}",
                            &[("why", why.as_str())],
                        ),
                        cx,
                    );
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn clear_default_apps(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let forgotten = forget_choices()
                .or(async {
                    async_io::Timer::after(TIMEOUT).await;
                    Err(zbus::Error::Failure("Permission store timed out".into()))
                })
                .await;
            let result = forgotten
                .map_err(|error| error.to_string())
                .and_then(|kinds| {
                    drop_defaults(&kinds)
                        .map(|()| kinds.len())
                        .map_err(|error| error.to_string())
                });
            let _ = this.update(cx, |view, cx| match result {
                Ok(0) => view.note("No default apps to clear", cx),
                Ok(_) => view.note("Default apps cleared", cx),
                Err(error) => {
                    eprintln!("settings: clearing default apps: {error}");
                    view.note("Could not clear default apps", cx);
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{self, Kind, Source};

    #[test]
    fn the_file_picker_is_a_default_beside_messages_and_phone() {
        let (page, section, item) = catalog::items()
            .find(|(_, _, item)| item.key == "apps.filePicker")
            .expect("the File picker row");
        assert_eq!(page.id, "apps");
        assert_eq!(section.title, Some("Defaults"));
        assert_eq!(item.title, "File picker");
        // A row that opens the pick dialog, its value at its end, which
        // Settings works out itself.
        assert!(matches!(item.kind, Kind::Opens));
        assert!(matches!(item.source, Source::Own));
        let keys: Vec<&str> = section.items.iter().map(|each| each.key).collect();
        assert_eq!(
            keys,
            [
                "apps.sms",
                "apps.phone",
                "apps.filePicker",
                "apps.camera",
                "apps.clearDefaults"
            ]
        );
    }

    #[test]
    fn only_the_cleared_defaults_go() {
        let text = "[Default Applications]\ntext/html=firefox.desktop\nx-scheme-handler/tg=a.desktop\n\n[Added Associations]\nx-scheme-handler/tg=a.desktop;\n";
        assert_eq!(
            without_defaults(text, &["x-scheme-handler/tg".to_owned()]),
            "[Default Applications]\ntext/html=firefox.desktop\n\n[Added Associations]\nx-scheme-handler/tg=a.desktop;\n"
        );
    }
}
