//! The apps Share offers: every app whose `.desktop` file declares
//! `image/png` or `image/*`, from the XDG application folders, the last one
//! used first and then by name. A tap launches it with the saved file.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct App {
    /// The desktop file ID, such as `org.gnome.Loupe.desktop`.
    pub id: String,
    pub name: String,
    pub exec: String,
    /// Where its `.desktop` file is, for `%k`.
    pub file: PathBuf,
}

/// The XDG application folders, the most important first.
pub fn dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| home.map(|home| home.join(".local/share")));
    let data_dirs = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    data_home
        .into_iter()
        .chain(data_dirs.split(':').filter(|dir| dir.starts_with('/')).map(PathBuf::from))
        .map(|dir| dir.join("applications"))
        .collect()
}

/// The `[Desktop Entry]` keys of a `.desktop` file, unlocalized.
pub fn entry(text: &str) -> HashMap<String, String> {
    let mut keys = HashMap::new();
    let mut in_entry = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim();
            if !key.contains('[') {
                keys.entry(key.to_owned()).or_insert_with(|| value.trim().to_owned());
            }
        }
    }
    keys
}

/// The app a `.desktop` file describes, if it opens PNG images.
pub fn image_app(id: &str, file: &Path, text: &str) -> Option<App> {
    app_for(id, file, text, &["image/png", "image/*"])
}

/// The app a `.desktop` file describes, if it opens one of `mimes`.
pub fn app_for(id: &str, file: &Path, text: &str, mimes: &[&str]) -> Option<App> {
    let keys = entry(text);
    let yes = |key: &str| keys.get(key).is_some_and(|value| value == "true");
    if keys.get("Type").map(String::as_str) != Some("Application") || yes("Hidden") || yes("NoDisplay") {
        return None;
    }
    let opens = keys.get("MimeType")?.split(';').any(|mime| mimes.contains(&mime));
    let exec = keys.get("Exec")?.clone();
    let name = keys.get("Name")?.clone();
    opens.then(|| App { id: id.to_owned(), name, exec, file: file.to_path_buf() })
}

/// Every app in `dirs` that opens images, but Markup: an ID found in an
/// earlier folder hides the same ID in a later one.
pub fn scan(dirs: &[PathBuf]) -> Vec<App> {
    scan_for(dirs, &["image/png", "image/*"], "org.denialwm.Markup.desktop")
}

/// Every app in `dirs` that opens one of `mimes`, but `own`.
pub fn scan_for(dirs: &[PathBuf], mimes: &[&str], own: &str) -> Vec<App> {
    let mut seen = HashMap::new();
    for dir in dirs {
        let mut files = Vec::new();
        collect(dir, dir, &mut files);
        for (id, file) in files {
            if seen.contains_key(&id) {
                continue;
            }
            let app = std::fs::read_to_string(&file).ok().and_then(|text| app_for(&id, &file, &text, mimes));
            seen.insert(id, app);
        }
    }
    seen.into_values().flatten().filter(|app| app.id != own).collect()
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(root, &path, out);
        } else if path.extension().is_some_and(|ext| ext == "desktop")
            && let Ok(relative) = path.strip_prefix(root)
        {
            out.push((relative.to_string_lossy().replace('/', "-"), path));
        }
    }
}

/// The last app used first, then the rest by name.
pub fn order(mut apps: Vec<App>, last: Option<&str>) -> Vec<App> {
    apps.sort_by(|a, b| {
        let first = |app: &App| Some(app.id.as_str()) != last;
        first(a).cmp(&first(b)).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    apps
}

/// `Exec` split into arguments, with `file` for its field code; appended
/// when it has none.
pub fn command(app: &App, file: &Path) -> Vec<String> {
    let file = file.to_string_lossy().into_owned();
    let mut args = Vec::new();
    let mut used = false;
    for word in split(&app.exec) {
        match word.as_str() {
            "%f" | "%F" | "%u" | "%U" => {
                args.push(file.clone());
                used = true;
            }
            "%c" => args.push(app.name.clone()),
            "%k" => args.push(app.file.to_string_lossy().into_owned()),
            "%i" | "%d" | "%D" | "%n" | "%N" | "%v" | "%m" => {}
            _ => args.push(word.replace("%%", "%")),
        }
    }
    if !used {
        args.push(file);
    }
    args
}

/// Splits an `Exec` value as the desktop entry spec quotes it.
fn split(exec: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let (mut quoted, mut started) = (false, false);
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            '\\' if quoted => {
                if let Some(next) = chars.next() {
                    word.push(next);
                }
            }
            ' ' | '\t' if !quoted => {
                if started || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            _ => word.push(c),
        }
    }
    if started || !word.is_empty() {
        words.push(word);
    }
    words
}

/// Starts `app` on `file`, apart from Markup: it lives on after Markup
/// closes.
pub fn launch(app: &App, file: &Path) -> std::io::Result<()> {
    let args = command(app, file);
    let (program, rest) = args.split_first().ok_or_else(|| std::io::Error::other("Exec is empty"))?;
    let mut child = std::process::Command::new(program)
        .args(rest)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .spawn()?;
    // Reaped on a thread of its own, so it never lingers as a zombie.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// The last app shared to, kept in `state/share-last`.
pub fn last_used(state: &Path) -> Option<String> {
    std::fs::read_to_string(state.join("share-last")).ok().map(|id| id.trim().to_owned()).filter(|id| !id.is_empty())
}

pub fn remember(state: &Path, id: &str) {
    let _ = std::fs::create_dir_all(state);
    let _ = std::fs::write(state.join("share-last"), id);
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOUPE: &str = "[Desktop Entry]\nName=Image Viewer\nName[de]=Bildbetrachter\nExec=loupe %U\nType=Application\nMimeType=image/jpeg;image/png;\n\n[Desktop Action new]\nName=New\nExec=loupe --new\n";

    fn app(id: &str, name: &str) -> App {
        App { id: id.into(), name: name.into(), exec: "x %f".into(), file: PathBuf::from("/a.desktop") }
    }

    #[test]
    fn an_app_that_opens_png_is_offered() {
        let loupe = image_app("org.gnome.Loupe.desktop", Path::new("/a"), LOUPE).unwrap();
        assert_eq!(loupe.name, "Image Viewer");
        assert_eq!(loupe.exec, "loupe %U");
        let any = "[Desktop Entry]\nType=Application\nName=Gimp\nExec=gimp %F\nMimeType=image/*;\n";
        assert!(image_app("gimp.desktop", Path::new("/a"), any).is_some());
    }

    #[test]
    fn apps_that_do_not_open_images_or_hide_are_not() {
        let text = "[Desktop Entry]\nType=Application\nName=Edit\nExec=edit %f\nMimeType=text/plain;\n";
        assert!(image_app("edit.desktop", Path::new("/a"), text).is_none());
        let hidden = LOUPE.replace("Type=Application", "Type=Application\nNoDisplay=true");
        assert!(image_app("l.desktop", Path::new("/a"), &hidden).is_none());
        let none = "[Desktop Entry]\nType=Application\nName=Term\nExec=term\n";
        assert!(image_app("t.desktop", Path::new("/a"), none).is_none());
    }

    #[test]
    fn the_last_used_comes_first_then_by_name() {
        let apps = vec![app("t.desktop", "Telegram"), app("f.desktop", "firefox"), app("l.desktop", "Loupe")];
        let names = |apps: Vec<App>| apps.into_iter().map(|a| a.name).collect::<Vec<_>>();
        assert_eq!(names(order(apps.clone(), None)), ["firefox", "Loupe", "Telegram"]);
        assert_eq!(names(order(apps, Some("t.desktop"))), ["Telegram", "firefox", "Loupe"]);
    }

    #[test]
    fn exec_takes_the_file_for_its_field_code() {
        let file = Path::new("/p/a b.png");
        let mut a = app("a.desktop", "A");
        a.exec = r#""/opt/My App/bin" --open %U --name=%c 100%%"#.into();
        assert_eq!(command(&a, file), ["/opt/My App/bin", "--open", "/p/a b.png", "--name=%c", "100%"]);
        a.exec = "viewer -f".into();
        assert_eq!(command(&a, file), ["viewer", "-f", "/p/a b.png"]);
        a.exec = "viewer %i %c".into();
        assert_eq!(command(&a, file), ["viewer", "A", "/p/a b.png"]);
    }

    #[test]
    fn a_folder_scan_finds_ids_and_lets_earlier_folders_win() {
        let root = std::env::temp_dir().join(format!("markup-apps-{}", std::process::id()));
        let (first, second) = (root.join("one"), root.join("two"));
        std::fs::create_dir_all(first.join("kde")).unwrap();
        std::fs::create_dir_all(&second).unwrap();
        std::fs::write(first.join("kde/viewer.desktop"), LOUPE.replace("Image Viewer", "Mine")).unwrap();
        std::fs::write(second.join("kde-viewer.desktop"), LOUPE).unwrap();
        std::fs::write(second.join("org.denialwm.Markup.desktop"), LOUPE).unwrap();
        let apps = scan(&[first, second]);
        assert_eq!(apps.len(), 1);
        assert_eq!((apps[0].id.as_str(), apps[0].name.as_str()), ("kde-viewer.desktop", "Mine"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
