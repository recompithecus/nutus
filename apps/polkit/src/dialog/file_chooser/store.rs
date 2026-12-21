//! The order and the view each folder was last shown in, kept across
//! calls as GNOME keeps them: `$XDG_STATE_HOME/denial/file-chooser.json`,
//! the most recent folders first, at most [`KEPT`] of them.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::fs::Order;

/// How many folders the file keeps.
pub const KEPT: usize = 500;

/// How a folder shows its files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    List,
    Grid,
}

impl View {
    pub fn key(self) -> &'static str {
        match self {
            View::List => "list",
            View::Grid => "grid",
        }
    }

    pub fn from_key(key: &str) -> Option<View> {
        [View::List, View::Grid]
            .into_iter()
            .find(|view| view.key() == key)
    }
}

/// What the user chose for one folder; a part they never chose is none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chosen {
    pub folder: PathBuf,
    pub order: Option<Order>,
    pub view: Option<View>,
}

/// Every folder's choice, the most recent first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Store {
    folders: Vec<Chosen>,
}

impl Store {
    pub fn parse(text: &str) -> Self {
        let value: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        let folders = value["folders"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|folder| {
                let path = PathBuf::from(folder["path"].as_str()?);
                path.is_absolute().then(|| Chosen {
                    folder: path,
                    order: folder["order"].as_str().and_then(Order::from_key),
                    view: folder["view"].as_str().and_then(View::from_key),
                })
            })
            .take(KEPT)
            .collect();
        Self { folders }
    }

    pub fn text(&self) -> String {
        let folders: Vec<Value> = self
            .folders
            .iter()
            .map(|chosen| {
                let mut folder = json!({"path": chosen.folder.to_string_lossy()});
                if let Some(order) = chosen.order {
                    folder["order"] = order.key().into();
                }
                if let Some(view) = chosen.view {
                    folder["view"] = view.key().into();
                }
                folder
            })
            .collect();
        json!({"version": 1, "folders": folders}).to_string()
    }

    pub fn get(&self, folder: &Path) -> Option<&Chosen> {
        self.folders.iter().find(|chosen| chosen.folder == folder)
    }

    /// Keeps `order` or `view` for `folder`, which becomes the most recent;
    /// the oldest folder past [`KEPT`] is forgotten.
    pub fn choose(&mut self, folder: &Path, order: Option<Order>, view: Option<View>) {
        let mut chosen = match self
            .folders
            .iter()
            .position(|chosen| chosen.folder == folder)
        {
            Some(at) => self.folders.remove(at),
            None => Chosen {
                folder: folder.to_path_buf(),
                order: None,
                view: None,
            },
        };
        chosen.order = order.or(chosen.order);
        chosen.view = view.or(chosen.view);
        self.folders.insert(0, chosen);
        self.folders.truncate(KEPT);
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.folders.len()
    }
}

/// `$XDG_STATE_HOME/denial/file-chooser.json`, else under `~/.local/state`.
pub fn path() -> Option<PathBuf> {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".local/state")))
        .map(|dir| dir.join("denial/file-chooser.json"))
}

pub fn load(path: &Path) -> Store {
    std::fs::read_to_string(path)
        .map(|text| Store::parse(&text))
        .unwrap_or_default()
}

/// Writes `store` to `path` whole, through a file beside it.
pub fn save(path: &Path, store: &Store) -> std::io::Result<()> {
    let folder = path
        .parent()
        .ok_or_else(|| std::io::Error::other("no folder"))?;
    std::fs::create_dir_all(folder)?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    std::io::Write::write_all(&mut file, store.text().as_bytes())?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_survives_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("denial/file-chooser.json");
        let mut store = load(&path);
        assert_eq!(store.len(), 0);
        store.choose(
            Path::new("/home/simon/Pictures/Screenshots"),
            Some(Order::Name),
            None,
        );
        store.choose(
            Path::new("/home/simon/Pictures/Screenshots"),
            None,
            Some(View::List),
        );
        store.choose(
            Path::new("/home/simon/Downloads"),
            Some(Order::Largest),
            None,
        );
        save(&path, &store).unwrap();
        let again = load(&path);
        assert_eq!(again, store);
        let shots = again
            .get(Path::new("/home/simon/Pictures/Screenshots"))
            .unwrap();
        assert_eq!(
            (shots.order, shots.view),
            (Some(Order::Name), Some(View::List))
        );
        // The most recent first.
        assert_eq!(again.folders[0].folder, Path::new("/home/simon/Downloads"));
    }

    #[test]
    fn the_store_stays_capped_and_forgets_the_oldest() {
        let mut store = Store::default();
        for n in 0..KEPT + 20 {
            store.choose(Path::new(&format!("/f/{n}")), Some(Order::Oldest), None);
        }
        assert_eq!(store.len(), KEPT);
        assert!(store.get(Path::new("/f/0")).is_none());
        assert!(store.get(Path::new(&format!("/f/{}", KEPT + 19))).is_some());
        let parsed = Store::parse(&store.text());
        assert_eq!(parsed.len(), KEPT);
    }

    #[test]
    fn a_broken_or_strange_file_is_an_empty_store() {
        assert_eq!(Store::parse("{not json").len(), 0);
        let odd = r#"{"folders": [{"path": "relative"}, {"path": "/a", "order": "size", "view": "grid"}]}"#;
        let store = Store::parse(odd);
        assert_eq!(store.len(), 1);
        let a = store.get(Path::new("/a")).unwrap();
        assert_eq!((a.order, a.view), (None, Some(View::Grid)));
    }
}
