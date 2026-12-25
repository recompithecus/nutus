use std::{
    collections::HashMap,
    env, fs,
    path::{Path, PathBuf},
};
#[derive(Default)]
pub(crate) struct Catalog(HashMap<String, Entry>);
#[derive(Clone)]
pub(crate) struct Entry {
    pub id: String,
    pub name: String,
    pub icon: Option<PathBuf>,
}
impl Catalog {
    pub fn read() -> Self {
        let mut dirs = Vec::new();
        if let Some(home) = env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".local/share")))
        {
            dirs.push(home)
        }
        dirs.extend(env::split_paths(
            &env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into()),
        ));
        let mut catalog = Self::default();
        for dir in &dirs {
            for file in fs::read_dir(dir.join("applications"))
                .into_iter()
                .flatten()
                .flatten()
            {
                let path = file.path();
                if path.extension().is_some_and(|e| e == "desktop")
                    && let Some(id) = path.file_stem().and_then(|s| s.to_str())
                    && let Ok(data) = fs::read_to_string(&path)
                {
                    catalog.insert(id, &data, &dirs)
                }
            }
        }
        catalog
    }
    pub fn get(&self, key: &str) -> Option<&Entry> {
        self.0.get(&key.to_lowercase())
    }
    pub fn insert(&mut self, id: &str, data: &str, dirs: &[PathBuf]) {
        let fields: HashMap<_, _> = data
            .lines()
            .skip_while(|l| *l != "[Desktop Entry]")
            .skip(1)
            .take_while(|l| !l.starts_with('['))
            .filter_map(|l| l.split_once('='))
            .collect();
        let Some(name) = fields.get("Name") else {
            return;
        };
        let icon = fields.get("Icon").and_then(|k| find_icon(dirs, k));
        let entry = Entry {
            id: id.into(),
            name: name.to_string(),
            icon,
        };
        self.0.insert(id.to_lowercase(), entry.clone());
        let exec = fields.get("Exec").and_then(|e| exec_program(e));
        for key in [
            exec,
            fields.get("StartupWMClass").copied(),
            id.strip_prefix("droidloom-"),
            fields.get("X-Droidloom-Package").copied(),
        ]
        .into_iter()
        .flatten()
        {
            if !matches!(
                key,
                "env" | "sh" | "bash" | "flatpak" | "droidloom" | "droidloomctl" | "python3"
            ) {
                self.0
                    .entry(key.to_lowercase())
                    .or_insert_with(|| entry.clone());
            }
        }
    }
}
/// The program an `Exec` line runs, past `env` and its settings:
/// `env A=1 /nix/store/…/bin/pocket-reader` runs `pocket-reader`.
fn exec_program(exec: &str) -> Option<&str> {
    let mut words = exec.split_whitespace().peekable();
    if words.peek() == Some(&"env") {
        words.next();
        while words
            .next_if(|w| w.contains('=') || w.starts_with('-'))
            .is_some()
        {}
    }
    let name = Path::new(words.next()?).file_name()?.to_str()?;
    Some(crate::names::unwrap(name))
}
fn find_icon(dirs: &[PathBuf], key: &str) -> Option<PathBuf> {
    let path = Path::new(key);
    if path.is_absolute() {
        return path.is_file().then(|| path.into());
    }
    if key.contains('/') {
        return None;
    }
    for d in dirs {
        for size in [
            "512x512", "256x256", "128x128", "64x64", "48x48", "scalable",
        ] {
            let ext = if size == "scalable" { "svg" } else { "png" };
            let p = d.join(format!("icons/hicolor/{size}/apps/{key}.{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
        let p = d.join(format!("pixmaps/{key}.png"));
        if p.is_file() {
            return Some(p);
        }
    }
    None
}
