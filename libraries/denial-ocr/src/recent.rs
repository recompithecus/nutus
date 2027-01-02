//! A record of recent reads for Settings' "Last used" and "Recent": which
//! route served, when, how long it took and why others were skipped or
//! failed. By construction it holds no recognised text and no image: a
//! record is built only from chain events and error codes.
//!
//! Kept in the runtime folder (`$XDG_RUNTIME_DIR/denial-ai/recent-ocr.json`),
//! so it is gone after a reboot, as the providers concept asks. The shared
//! providers crate will take this over (`registry.report`).

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::chain::Event;
use crate::error::AllFailed;

/// How many reads the record keeps.
pub const KEEP: usize = 10;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Passed {
    pub route: String,
    /// A skip (`not-allowed`, `no-boxes`) or an engine error code.
    pub code: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Use {
    /// Milliseconds since the Unix epoch.
    pub at_ms: u64,
    /// The service that asked, such as `markup-redact`.
    pub service: String,
    /// The route that served, or none when every allowed route failed.
    pub served_by: Option<String>,
    pub ms: Option<u32>,
    /// Routes skipped or failed before it, in order.
    pub passed: Vec<Passed>,
    /// `AllFailed::code()` when nothing served.
    pub failure: Option<String>,
}

impl Use {
    /// One record from what the chain reported. `failed` is the chain's
    /// error when it did not serve.
    pub fn from_run(service: &str, events: &[Event], failed: Option<&AllFailed>) -> Self {
        let mut passed = Vec::new();
        let mut served_by = None;
        let mut ms = None;
        for e in events {
            match e {
                Event::Skipped { route, why } => passed.push(Passed {
                    route: route.clone(),
                    code: why.code().into(),
                }),
                Event::Failover { from, error, .. } => passed.push(Passed {
                    route: from.clone(),
                    code: error.code().into(),
                }),
                Event::Served { route, ms: t } => {
                    served_by = Some(route.clone());
                    ms = Some(*t);
                }
            }
        }
        // The last failure has no failover event (no next entry): add it.
        if let Some(f) = failed
            && let Some((route, error)) = f.0.last()
        {
            passed.push(Passed {
                route: route.clone(),
                code: error.code().into(),
            });
        }
        let at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        Self {
            at_ms,
            service: service.into(),
            served_by,
            ms,
            passed,
            failure: failed.map(|f| f.code().into()),
        }
    }
}

/// The last `KEEP` reads, newest first.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Recent {
    pub uses: VecDeque<Use>,
}

impl Recent {
    pub fn push(&mut self, u: Use) {
        self.uses.push_front(u);
        self.uses.truncate(KEEP);
    }

    /// `$XDG_RUNTIME_DIR/denial-ai/recent-ocr.json`, or none without a
    /// runtime folder.
    pub fn default_path() -> Option<PathBuf> {
        std::env::var_os("XDG_RUNTIME_DIR")
            .map(|d| PathBuf::from(d).join("denial-ai").join("recent-ocr.json"))
    }

    /// Reads the record; a missing or broken file is an empty record.
    pub fn load(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// Adds one read to the file (read, push, write through a temporary
    /// file and a rename).
    pub fn append(path: &Path, u: Use) -> std::io::Result<()> {
        let mut r = Self::load(path);
        r.push(u);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.partial");
        std::fs::write(
            &tmp,
            serde_json::to_vec_pretty(&r).map_err(std::io::Error::other)?,
        )?;
        std::fs::rename(tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chain::Skip;
    use crate::error::EngineError;

    #[test]
    fn a_fallback_is_recorded_with_codes_only() {
        let events = vec![
            Event::Skipped {
                route: "aka/ocr".into(),
                why: Skip::NotAllowed,
            },
            Event::Failover {
                from: "phone-npu".into(),
                to: "phone-cpu".into(),
                error: EngineError::Timeout("npud busy: secret text".into()),
            },
            Event::Served {
                route: "phone-cpu".into(),
                ms: 1800,
            },
        ];
        let u = Use::from_run("markup-redact", &events, None);
        assert_eq!(u.served_by.as_deref(), Some("phone-cpu"));
        assert_eq!(u.ms, Some(1800));
        assert_eq!(
            u.passed.iter().map(|p| p.code.as_str()).collect::<Vec<_>>(),
            ["not-allowed", "engine-timeout"]
        );
        // Error messages are not kept, only codes.
        assert!(!serde_json::to_string(&u).unwrap().contains("secret"));
    }

    #[test]
    fn a_total_failure_records_the_last_error_and_no_server() {
        let failed = AllFailed(vec![
            ("phone-npu".into(), EngineError::Unreachable("x".into())),
            ("phone-cpu".into(), EngineError::NoModel("y".into())),
        ]);
        let events = vec![Event::Failover {
            from: "phone-npu".into(),
            to: "phone-cpu".into(),
            error: failed.0[0].1.clone(),
        }];
        let u = Use::from_run("markup-redact", &events, Some(&failed));
        assert_eq!(u.served_by, None);
        assert_eq!(u.failure.as_deref(), Some("no-model"));
        assert_eq!(u.passed.len(), 2);
    }

    #[test]
    fn keeps_the_last_ten_newest_first_on_disk() {
        let dir = std::env::temp_dir().join(format!("denial-ocr-recent-{}", std::process::id()));
        let path = dir.join("recent-ocr.json");
        for i in 0..12u32 {
            let u = Use::from_run(
                "t",
                &[Event::Served {
                    route: "r".into(),
                    ms: i,
                }],
                None,
            );
            Recent::append(&path, u).unwrap();
        }
        let r = Recent::load(&path);
        assert_eq!(r.uses.len(), KEEP);
        assert_eq!(r.uses[0].ms, Some(11));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
