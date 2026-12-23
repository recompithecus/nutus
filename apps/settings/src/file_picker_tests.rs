use super::*;
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::{AtomicU32, Ordering};

/// A folder of its own under the temporary folder, gone when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        static SERIAL: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "settings-file-picker-{name}-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("scratch folder");
        Self(path)
    }

    fn put(&self, relative: &str, text: &str) -> PathBuf {
        let path = self.0.join(relative);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("folders");
        std::fs::write(&path, text).expect("write");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const DENIAL: &str = "[portal]\nDBusName=org.freedesktop.impl.portal.desktop.denial\nInterfaces=org.freedesktop.impl.portal.Settings;org.freedesktop.impl.portal.FileChooser;\nUseIn=Denial;\n";
const DENIAL_FILES: &str = "[portal]\nDBusName=org.freedesktop.impl.portal.desktop.denial-files\nInterfaces=org.freedesktop.impl.portal.FileChooser;\n";
const GTK_PORTAL: &str = "[portal]\nDBusName=org.freedesktop.impl.portal.desktop.gtk\nInterfaces=org.freedesktop.impl.portal.FileChooser;org.freedesktop.impl.portal.AppChooser;\nUseIn=gnome;\n";
const WLR: &str = "[portal]\nDBusName=org.freedesktop.impl.portal.desktop.wlr\nInterfaces=org.freedesktop.impl.portal.Screenshot;org.freedesktop.impl.portal.ScreenCast;\n";
/// Denial's own routing, as the package and /etc have it.
const SYSTEM: &str = "[preferred]\ndefault=gtk\norg.freedesktop.impl.portal.Settings=denial;gtk\norg.freedesktop.impl.portal.FileChooser=denial;gtk\norg.freedesktop.impl.portal.ScreenCast=wlr\n";

/// A session like the phone's: the user's config, /etc/xdg, a system
/// profile's data folder, Denial as the desktop.
fn places(root: &Scratch) -> Places {
    let at = |relative: &str| root.0.join(relative);
    Places {
        portals: vec![
            at("home/.local/share/xdg-desktop-portal/portals"),
            at("sw/share/xdg-desktop-portal/portals"),
            at("usr/share/xdg-desktop-portal/portals"),
        ],
        configs: vec![
            at("home/.config/xdg-desktop-portal"),
            at("etc/xdg/xdg-desktop-portal"),
            at("sw/share/xdg-desktop-portal"),
        ],
        desktops: vec!["denial".to_owned()],
    }
}

fn installed_like_the_phone(root: &Scratch) {
    root.put("sw/share/xdg-desktop-portal/portals/denial.portal", DENIAL);
    root.put(
        "sw/share/xdg-desktop-portal/portals/denial-files.portal",
        DENIAL_FILES,
    );
    root.put("sw/share/xdg-desktop-portal/portals/gtk.portal", GTK_PORTAL);
    root.put("sw/share/xdg-desktop-portal/portals/wlr.portal", WLR);
    root.put("etc/xdg/xdg-desktop-portal/denial-portals.conf", SYSTEM);
}

#[test]
fn pickers_are_the_installed_file_chooser_backends_by_name() {
    let root = Scratch::new("found");
    installed_like_the_phone(&root);
    // A second gtk.portal further down the path is the same backend.
    root.put(
        "usr/share/xdg-desktop-portal/portals/gtk.portal",
        GTK_PORTAL,
    );
    // Not a backend: no DBusName.
    root.put(
        "usr/share/xdg-desktop-portal/portals/broken.portal",
        "[portal]\nInterfaces=org.freedesktop.impl.portal.FileChooser;\n",
    );
    root.put(
        "usr/share/xdg-desktop-portal/portals/notes.txt",
        DENIAL_FILES,
    );
    let pickers = read(&places(&root));
    let names: Vec<(&str, &str)> = pickers
        .installed
        .iter()
        .map(|picker| (picker.id.as_str(), picker.name.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("denial", "Denial"),
            ("denial-files", "Denial Files"),
            ("gtk", "GTK")
        ]
    );
}

#[test]
fn the_picker_in_use_follows_the_first_file_that_routes_file_chooser() {
    let root = Scratch::new("current");
    installed_like_the_phone(&root);
    let places = places(&root);
    assert_eq!(read(&places).current.as_deref(), Some("denial"));
    // The user's file routes FileChooser alone; the rest falls through.
    root.put(
        "home/.config/xdg-desktop-portal/denial-portals.conf",
        "[preferred]\norg.freedesktop.impl.portal.FileChooser=denial-files;gtk\n",
    );
    let pickers = read(&places);
    assert_eq!(pickers.current.as_deref(), Some("denial-files"));
    assert_eq!(pickers.current_name(), Some("Denial Files"));
    // A backend that is not installed is passed over.
    root.put(
        "home/.config/xdg-desktop-portal/denial-portals.conf",
        "[preferred]\norg.freedesktop.impl.portal.FileChooser=kde;gtk\n",
    );
    assert_eq!(read(&places).current.as_deref(), Some("gtk"));
    // none turns the portal off.
    root.put(
        "home/.config/xdg-desktop-portal/denial-portals.conf",
        "[preferred]\norg.freedesktop.impl.portal.FileChooser=none\n",
    );
    assert_eq!(read(&places).current, None);
}

#[test]
fn without_routing_use_in_then_gtk_decide() {
    let root = Scratch::new("fallback");
    installed_like_the_phone(&root);
    std::fs::remove_file(
        root.0
            .join("etc/xdg/xdg-desktop-portal/denial-portals.conf"),
    )
    .expect("remove");
    let mut places = places(&root);
    assert_eq!(read(&places).current.as_deref(), Some("denial"));
    places.desktops = vec!["sway".to_owned()];
    assert_eq!(read(&places).current.as_deref(), Some("gtk"));
}

#[test]
fn choosing_writes_the_file_chooser_line_and_keeps_the_others() {
    let root = Scratch::new("write");
    installed_like_the_phone(&root);
    let places = places(&root);
    let user = root.put(
        "home/.config/xdg-desktop-portal/denial-portals.conf",
        "# mine\n[preferred]\norg.freedesktop.impl.portal.Settings=gtk\norg.freedesktop.impl.portal.FileChooser = denial;gtk\n\n[other]\nkey=value\n",
    );
    assert_eq!(write(&places, "denial-files").expect("write"), user);
    assert_eq!(
        std::fs::read_to_string(&user).expect("read"),
        "# mine\n[preferred]\norg.freedesktop.impl.portal.Settings=gtk\norg.freedesktop.impl.portal.FileChooser=denial-files;gtk\n\n[other]\nkey=value\n"
    );
    assert_eq!(read(&places).current.as_deref(), Some("denial-files"));
    write(&places, "gtk").expect("write");
    assert!(
        std::fs::read_to_string(&user)
            .expect("read")
            .contains("\norg.freedesktop.impl.portal.FileChooser=gtk\n")
    );
    assert_eq!(read(&places).current.as_deref(), Some("gtk"));
}

#[test]
fn a_first_choice_makes_the_desktops_own_file() {
    let root = Scratch::new("fresh");
    installed_like_the_phone(&root);
    let session = places(&root);
    let user = write(&session, "denial-files").expect("write");
    assert_eq!(
        user,
        root.0
            .join("home/.config/xdg-desktop-portal/denial-portals.conf")
    );
    assert_eq!(
        std::fs::read_to_string(&user).expect("read"),
        "[preferred]\norg.freedesktop.impl.portal.FileChooser=denial-files;gtk\n"
    );
    // The system's other lines still apply below it; only FileChooser moved.
    assert_eq!(read(&session).current.as_deref(), Some("denial-files"));
    // The user's portals.conf is the file to change when it routes.
    let root = Scratch::new("generic");
    installed_like_the_phone(&root);
    let generic = root.put(
        "home/.config/xdg-desktop-portal/portals.conf",
        "[preferred]\ndefault=gtk\n",
    );
    let fresh = places(&root);
    assert_eq!(write(&fresh, "denial").expect("write"), generic);
    assert_eq!(
        std::fs::read_to_string(&generic).expect("read"),
        "[preferred]\ndefault=gtk\norg.freedesktop.impl.portal.FileChooser=denial;gtk\n"
    );
}

#[test]
fn the_line_goes_into_preferred_wherever_that_group_is() {
    assert_eq!(
        with_choice("[preferred]\ndefault=gtk\n[x]\na=b\n", "denial"),
        "[preferred]\ndefault=gtk\norg.freedesktop.impl.portal.FileChooser=denial;gtk\n[x]\na=b\n"
    );
    assert_eq!(
        with_choice("[x]\na=b\n", "denial"),
        "[x]\na=b\n[preferred]\norg.freedesktop.impl.portal.FileChooser=denial;gtk\n"
    );
    // A FileChooser key outside [preferred] is someone else's.
    assert_eq!(
        with_choice(
            "[x]\norg.freedesktop.impl.portal.FileChooser=q\n[preferred]\norg.freedesktop.impl.portal.FileChooser=gtk\norg.freedesktop.impl.portal.FileChooser=kde\n",
            "denial"
        ),
        "[x]\norg.freedesktop.impl.portal.FileChooser=q\n[preferred]\norg.freedesktop.impl.portal.FileChooser=denial;gtk\n"
    );
}

/// A systemctl that says what it was asked, and ends as `exit`.
fn systemctl(root: &Scratch, exit: u8) -> (PathBuf, PathBuf) {
    let said = root.0.join("said");
    let program = root.put(
        "bin/systemctl",
        &format!(
            "#!/bin/sh\nprintf '%s ' \"$@\" > '{}'\necho 'Unit not found.' >&2\nexit {exit}\n",
            said.display()
        ),
    );
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("runnable");
    (program, said)
}

#[test]
fn restarting_asks_systemd_for_the_users_portal_unit() {
    let root = Scratch::new("restart");
    let (program, said) = systemctl(&root, 0);
    restart(&program).expect("restart");
    assert_eq!(
        std::fs::read_to_string(&said).expect("systemctl ran"),
        "--user restart xdg-desktop-portal.service "
    );
    let (failing, _) = systemctl(&root, 5);
    let error = restart(&failing).expect_err("systemctl failed");
    assert_eq!(error.to_string(), "Unit not found.");
}

#[test]
fn names_read_as_people_write_them() {
    assert_eq!(name("gtk"), "GTK");
    assert_eq!(name("kde"), "KDE");
    assert_eq!(name("denial"), "Denial");
    assert_eq!(name("denial-files"), "Denial Files");
    assert_eq!(name("termfilechooser"), "Termfilechooser");
    assert_eq!(name("my_picker"), "My Picker");
}
