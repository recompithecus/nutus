//! The record of recent checks, hides and restores for Settings › Privacy ›
//! Recent: when, where from, what came of it and why a check was skipped.
//! Never text and never pixels. Kept in the runtime folder
//! (`$XDG_RUNTIME_DIR/denial-privacy/recent.json`), so it is gone after a
//! reboot.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::report::Status;
use crate::settings::Context;

/// How many entries the record keeps.
pub const KEEP: usize = 20;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub at_ms: u64,
    pub context: Context,
    pub status: Status,
    pub count: usize,
    pub read_by: Option<String>,
    pub ms: Option<u32>,
    pub code: Option<String>,
    pub reason: Option<String>,
}

impl Entry {
    /// The row's title and line, without the time (Settings puts it first):
    /// ("Screenshot not checked", "This phone (NPU) was busy: a game was
    /// using it"), ("2 hidden before sharing", "Read by This phone (NPU) in
    /// 0.18 s").
    pub fn words(&self) -> (String, String) {
        let place = match self.context {
            Context::Screenshot => "in a screenshot",
            Context::Share => "before sharing",
            Context::Markup => "in Markup",
        };
        let read = match (&self.read_by, self.ms) {
            (Some(by), Some(ms)) => format!("Read by {by} in {:.2} s", ms as f32 / 1000.0),
            (Some(by), None) => format!("Read by {by}"),
            _ => String::new(),
        };
        let reason = self.reason.clone().unwrap_or_default();
        match self.status {
            Status::Skipped | Status::Off => {
                let title = match self.context {
                    Context::Screenshot => "Screenshot not checked",
                    Context::Share => "Not checked before sharing",
                    Context::Markup => "Not checked in Markup",
                };
                (title.into(), reason)
            }
            Status::Failed => (format!("Couldn't check {place}"), reason),
            Status::Nothing => (format!("Nothing found {place}"), read),
            Status::Found => (format!("{} found {place}", self.count), read),
            Status::Hidden => (format!("{} hidden {place}", self.count), read),
            Status::Restored | Status::NoOriginal => (format!("{} shown again {place}", self.count), "Undo put the original back".into()),
        }
    }
}

/// The last `KEEP` entries, newest first.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Recent {
    pub entries: VecDeque<Entry>,
}

impl Recent {
    /// `$XDG_RUNTIME_DIR/denial-privacy/recent.json`.
    pub fn default_path() -> Option<PathBuf> {
        std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()).map(|d| PathBuf::from(d).join("denial-privacy").join("recent.json"))
    }

    /// A missing or broken file is an empty record.
    pub fn load(path: &Path) -> Self {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Adds one entry to the file, through a temporary file and a rename.
    pub fn append(path: &Path, entry: Entry) -> std::io::Result<()> {
        let mut r = Self::load(path);
        r.entries.push_front(entry);
        r.entries.truncate(KEEP);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        crate::originals::write_private(path, &serde_json::to_vec(&r).map_err(std::io::Error::other)?)
    }

    /// Adds `entry` to the user's record; a failure only says so on stderr.
    pub fn note(entry: Entry) {
        // Tests never write the user's record.
        if cfg!(test) {
            return;
        }
        if let Some(path) = Self::default_path()
            && let Err(error) = Self::append(&path, entry)
        {
            eprintln!("denial-privacy: recording a check: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(context: Context, status: Status) -> Entry {
        Entry { at_ms: 1, context, status, count: 2, read_by: Some("This phone (NPU)".into()), ms: Some(180), code: None, reason: None }
    }

    #[test]
    fn rows_say_what_the_mock_says() {
        let mut skip = entry(Context::Screenshot, Status::Skipped);
        skip.reason = Some("This phone (NPU) was busy: a game was using it".into());
        assert_eq!(skip.words(), ("Screenshot not checked".into(), "This phone (NPU) was busy: a game was using it".into()));
        assert_eq!(entry(Context::Share, Status::Hidden).words(), ("2 hidden before sharing".into(), "Read by This phone (NPU) in 0.18 s".into()));
        assert_eq!(entry(Context::Markup, Status::Found).words().0, "2 found in Markup");
    }

    #[test]
    fn keeps_twenty_newest_first() {
        let dir = std::env::temp_dir().join(format!("denial-privacy-recent-{}", std::process::id()));
        let path = dir.join("recent.json");
        for i in 0..25 {
            let mut e = entry(Context::Share, Status::Found);
            e.count = i;
            Recent::append(&path, e).unwrap();
        }
        let r = Recent::load(&path);
        assert_eq!(r.entries.len(), KEEP);
        assert_eq!(r.entries[0].count, 24);
        assert!(!std::fs::read_to_string(&path).unwrap().contains("\"text\""), "no text key");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
