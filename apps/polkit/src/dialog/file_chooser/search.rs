//! Search in a place: every entry under the folder shown whose name holds
//! the words, folders first. Runs off the main thread, bounded so a search
//! from the device's root ends.

use std::collections::VecDeque;
use std::path::Path;

use super::fs::{Clock, Entry, read_entry};

/// The most entries a search looks at, and the most it finds.
pub const LOOKED_AT: usize = 50_000;
pub const FOUND: usize = 200;

/// The entries under `root`, any depth, whose names hold `query` (case
/// aside), hidden ones only with `hidden`. Links to folders are not
/// followed. Blocks; run it off the main thread.
pub fn search(root: &Path, query: &str, hidden: bool, clock: Clock) -> Vec<Entry> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    let mut looked = 0;
    let mut folders = VecDeque::from([root.to_path_buf()]);
    while let Some(folder) = folders.pop_front() {
        let Ok(reader) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in reader.filter_map(Result::ok) {
            looked += 1;
            if looked > LOOKED_AT || found.len() >= FOUND {
                return found;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if !hidden && name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                folders.push_back(path.clone());
            }
            if name.to_lowercase().contains(&query)
                && let Some(entry) = read_entry(&path, clock)
            {
                found.push(entry);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const CLOCK: Clock = Clock { now: 0, offset: 0 };

    #[test]
    fn search_finds_names_at_any_depth() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path();
        fs::create_dir_all(path.join("Work/old/.cache")).unwrap();
        fs::write(path.join("Work/old/work-notes.txt"), b"x").unwrap();
        fs::write(path.join("Work/old/.cache/work.bin"), b"x").unwrap();
        fs::write(path.join("other.txt"), b"x").unwrap();
        std::os::unix::fs::symlink(path, path.join("Work/loop")).unwrap();
        let mut names: Vec<String> = search(path, "WORK", false, CLOCK)
            .into_iter()
            .map(|entry| entry.name)
            .collect();
        names.sort();
        assert_eq!(names, ["Work", "work-notes.txt"]);
        let with_hidden = search(path, "work", true, CLOCK);
        assert!(with_hidden.iter().any(|entry| entry.name == "work.bin"));
        assert!(search(path, "  ", false, CLOCK).is_empty());
    }
}
