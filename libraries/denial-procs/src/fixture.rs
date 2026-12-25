//! Process and window readings as a phone gives them, for grouping tests. The
//! numbers are real; the site, the titles and the reader app are made up.
use super::{Pid, Proc, desktop::Catalog, linux, windows::Windows};
use std::collections::HashMap;

pub(crate) struct Phone {
    pub procs: Vec<Proc>,
    pub cgroups: HashMap<Pid, String>,
    pub windows: Windows,
}
impl Phone {
    pub fn path<'a>(&'a self) -> impl Fn(Pid) -> &'a str + Copy + 'a {
        |pid| self.cgroups.get(&pid).map_or("", String::as_str)
    }
}
/// The processes in `fixtures/phone-procs.txt` and the windows Denial
/// reported for them.
pub(crate) fn phone() -> Phone {
    let mut procs = vec![];
    let mut cgroups = HashMap::new();
    let text = include_str!("../fixtures/phone-procs.txt");
    for block in text.split("\n\n").filter(|b| b.starts_with("stat:")) {
        let field = |key: &str| {
            block
                .lines()
                .find_map(|l| l.strip_prefix(key)?.strip_prefix(": "))
                .unwrap_or_default()
        };
        let mut p = linux::stat(field("stat"), 4096).unwrap().p;
        p.uid = linux::uid(field("status")).unwrap();
        p.user = if p.uid == 1000 {
            "user".into()
        } else {
            p.uid.to_string()
        };
        p.cmdline = linux::args(field("cmdline").replace('|', "\0").as_bytes());
        p.exe =
            Some(field("exe").into()).filter(|e: &std::path::PathBuf| !e.as_os_str().is_empty());
        p.start_time = p.pid.into();
        cgroups.insert(p.pid, linux::cgroup(field("cgroup")).unwrap().to_owned());
        procs.push(p);
    }
    procs.sort_by_key(|p| p.pid);
    let windows = serde_json::from_str(include_str!("../fixtures/phone-windows.json")).unwrap();
    Phone {
        procs,
        cgroups,
        windows,
    }
}
/// The desktop entries a phone has for these apps, as installed.
pub(crate) fn catalog() -> Catalog {
    let mut catalog = Catalog::default();
    for (id, data) in [
        (
            "pocket-reader",
            "[Desktop Entry]\nName=Pocket Reader\nExec=env SLINT_FULLSCREEN=1 READER_DEVICE_NAME=Phone LD_LIBRARY_PATH=/run/opengl-driver/lib /nix/store/0a1b2c3d4f5g6h7i8j9k0l1m2n3p4q5r-pocket-reader-0.1.0/bin/pocket-reader",
        ),
        (
            "chromium-browser",
            "[Desktop Entry]\nName=Chromium\nExec=chromium %U\nStartupWMClass=chromium-browser\n[Desktop Action new-window]\nName=New Window\nExec=chromium",
        ),
        (
            "chrome-agimnkijcaahngcdmfeangaknmldooml-Default",
            "[Desktop Entry]\nName=YouTube\nExec=chromium --profile-directory=Default --app-id=agimnkijcaahngcdmfeangaknmldooml\nStartupWMClass=crx_agimnkijcaahngcdmfeangaknmldooml",
        ),
        (
            "org.denialwm.Markup",
            "[Desktop Entry]\nName=Markup\nExec=/nix/store/2fva1z0nv94r1pdwjg01xqg1r0kgi1dv-denial-markup-0.1.0-e20ea5c/bin/denial-markup %f",
        ),
        (
            "org.denialwm.Tasks",
            "[Desktop Entry]\nName=Tasks\nExec=/nix/store/m7ga9pwck383v12m2jyjjq70jayvqcin-denial-tasks-0.1.0-e20ea5c/bin/denial-tasks",
        ),
        (
            "droidloom-69765273505edab7b91f7a1e420e9857",
            "[Desktop Entry]\nName=Settings\nExec=/usr/bin/droidloomctl launch com.android.settings --component com.android.settings/com.android.settings.Settings --user 0 %u\nStartupWMClass=com.android.settings\nX-Droidloom-Package=com.android.settings",
        ),
    ] {
        catalog.insert(id, data, &[]);
    }
    catalog
}
