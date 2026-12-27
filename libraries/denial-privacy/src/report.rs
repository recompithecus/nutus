//! The JSON `denial-redact` prints, version 1 (the contract in
//! `apps/redact/README.md`). Markup reads the same types in-process.

use serde::{Deserialize, Serialize};

use crate::settings::{Context, Detail};

pub const VERSION: u32 = 1;

/// A box in image pixels, origin top left.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoxPx {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl BoxPx {
    pub fn tuple(&self) -> (f32, f32, f32, f32) {
        (self.x, self.y, self.w.max(0.0), self.h.max(0.0))
    }
}

/// One thing found: its kind and the boxes of the words it covers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Find {
    pub kind: Detail,
    #[serde(default)]
    pub label: String,
    pub boxes: Vec<BoxPx>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Found,
    Nothing,
    Skipped,
    Off,
    Failed,
    Hidden,
    Restored,
    NoOriginal,
}

/// Why nothing was read, in a code and in the words a person reads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skip {
    pub code: String,
    pub reason: String,
}

impl Skip {
    pub fn new(code: &str, reason: impl Into<String>) -> Self {
        Self { code: code.into(), reason: reason.into() }
    }

    /// The reason's first clause as a sentence, for Share's line: "This
    /// phone (NPU) was busy."
    pub fn short(&self) -> String {
        let first = self.reason.split(':').next().unwrap_or(&self.reason).trim();
        format!("{first}.")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timing {
    pub total_ms: u32,
    pub read_ms: Option<u32>,
}

/// What `check` found, or why it did not read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CheckReport {
    pub v: u32,
    pub command: String,
    pub status: Status,
    pub context: Context,
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub count: usize,
    pub title: Option<String>,
    pub kinds_text: Option<String>,
    pub finds: Vec<Find>,
    pub route: Option<String>,
    pub read_by: Option<String>,
    pub timing: Timing,
    pub preview: Option<String>,
    pub skip: Option<Skip>,
}

impl CheckReport {
    /// Every box of every find, as Hide takes them.
    pub fn boxes(&self) -> Vec<(f32, f32, f32, f32)> {
        all_boxes(&self.finds)
    }
}

pub fn all_boxes(finds: &[Find]) -> Vec<(f32, f32, f32, f32)> {
    finds.iter().flat_map(|f| f.boxes.iter().map(BoxPx::tuple)).collect()
}

/// The kept original, as `hide` reports it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeptRef {
    pub path: String,
    pub expires_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HideReport {
    pub v: u32,
    pub command: String,
    pub status: Status,
    pub path: String,
    pub count: usize,
    pub sha256: Option<String>,
    pub original: Option<KeptRef>,
    pub timing: Timing,
    pub skip: Option<Skip>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RestoreReport {
    pub v: u32,
    pub command: String,
    pub status: Status,
    pub path: String,
    pub count: usize,
    pub sha256: Option<String>,
}

/// What `hide --boxes` takes: a whole check report or its `finds`.
pub fn parse_finds(json: &str) -> Result<Vec<Find>, String> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("--boxes: not JSON: {e}"))?;
    let finds = match value {
        serde_json::Value::Object(ref o) if o.contains_key("finds") => o["finds"].clone(),
        other => other,
    };
    serde_json::from_value(finds).map_err(|e| format!("--boxes: not a list of finds: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_and_kinds_are_the_contracts_words() {
        assert_eq!(serde_json::to_string(&Status::NoOriginal).unwrap(), "\"no-original\"");
        assert_eq!(serde_json::to_string(&Status::Found).unwrap(), "\"found\"");
        assert_eq!(serde_json::to_string(&Detail::Ip).unwrap(), "\"ip\"");
        assert_eq!(serde_json::to_string(&Context::Share).unwrap(), "\"share\"");
    }

    #[test]
    fn boxes_come_from_a_report_or_a_list() {
        let list = r#"[{"kind":"email","boxes":[{"x":1,"y":2,"w":3,"h":4}]}]"#;
        let report = format!(r#"{{"v":1,"status":"found","finds":{list}}}"#);
        assert_eq!(parse_finds(list).unwrap(), parse_finds(&report).unwrap());
        assert_eq!(all_boxes(&parse_finds(list).unwrap()), [(1.0, 2.0, 3.0, 4.0)]);
        assert!(parse_finds("{").is_err());
        assert!(parse_finds(r#"[{"kind":"name","boxes":[]}]"#).is_err());
    }

    #[test]
    fn the_short_reason_is_its_first_clause() {
        let s = Skip::new("npu-busy", "This phone (NPU) was busy: a game was using it");
        assert_eq!(s.short(), "This phone (NPU) was busy.");
    }
}
