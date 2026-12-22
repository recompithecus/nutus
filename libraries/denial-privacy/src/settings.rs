//! What the user chose in Settings › Privacy › "Private details in images":
//! the three switches and What to look for. Settings keeps them in Denial's
//! settings document (`$XDG_CONFIG_HOME/denial/settings.json`, keys under
//! `privacy.details`); this side only reads it.
//!
//! `load` is the one loader. When the shared AI providers crate exists, it
//! moves there and nothing else changes.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A kind of private detail, one switch of What to look for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Detail {
    Email,
    Phone,
    Card,
    Iban,
    Ip,
    Key,
    Code,
}

impl Detail {
    /// In What to look for's order.
    pub const ALL: [Detail; 7] = [Self::Email, Self::Phone, Self::Card, Self::Iban, Self::Ip, Self::Key, Self::Code];

    /// The key in the document and the word in the JSON: `email`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::Phone => "phone",
            Self::Card => "card",
            Self::Iban => "iban",
            Self::Ip => "ip",
            Self::Key => "key",
            Self::Code => "code",
        }
    }

    /// One of it, as a person reads it: "Phone number".
    pub fn label(self) -> &'static str {
        match self {
            Self::Email => "Email",
            Self::Phone => "Phone number",
            Self::Card => "Card number",
            Self::Iban => "IBAN",
            Self::Ip => "IP address",
            Self::Key => "Key",
            Self::Code => "One-time code",
        }
    }

    /// The switch's title in What to look for: "Phone numbers".
    pub fn plural(self) -> &'static str {
        match self {
            Self::Email => "Emails",
            Self::Phone => "Phone numbers",
            Self::Card => "Card numbers",
            Self::Iban => "IBANs",
            Self::Ip => "IP addresses",
            Self::Key => "Keys and tokens",
            Self::Code => "One-time codes",
        }
    }

    /// Whether it is looked for when the user never chose: all but IP
    /// addresses (a terminal's screenshots are full of them).
    pub fn default_on(self) -> bool {
        self != Self::Ip
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.name() == name)
    }
}

/// Where a check comes from: which switch applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Context {
    /// After a screenshot (the shell's card).
    Screenshot,
    /// Before you share (Markup's Share sheet).
    Share,
    /// When Markup opens an image.
    Markup,
}

impl Context {
    pub fn name(self) -> &'static str {
        match self {
            Self::Screenshot => "screenshot",
            Self::Share => "share",
            Self::Markup => "markup",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Screenshot, Self::Share, Self::Markup].into_iter().find(|c| c.name() == name)
    }
}

/// The document's keys, joined by dots.
pub const KEY: &str = "privacy.details";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub screenshot: bool,
    pub share: bool,
    pub markup: bool,
    /// What to look for, in `Detail::ALL`'s order.
    pub kinds: [bool; 7],
}

impl Default for Settings {
    fn default() -> Self {
        Self { screenshot: true, share: true, markup: true, kinds: Detail::ALL.map(Detail::default_on) }
    }
}

impl Settings {
    /// The settings in Denial's document; every missing or wrong key takes
    /// its default.
    pub fn from_document(document: &Value) -> Self {
        let details = &document["privacy"]["details"];
        let flag = |v: &Value, default: bool| v.as_bool().unwrap_or(default);
        let d = Self::default();
        Self {
            screenshot: flag(&details["screenshot"], d.screenshot),
            share: flag(&details["share"], d.share),
            markup: flag(&details["markup"], d.markup),
            kinds: Detail::ALL.map(|k| flag(&details["kinds"][k.name()], k.default_on())),
        }
    }

    /// The switch for `context`.
    pub fn on(&self, context: Context) -> bool {
        match context {
            Context::Screenshot => self.screenshot,
            Context::Share => self.share,
            Context::Markup => self.markup,
        }
    }

    /// Whether `kind` is looked for.
    pub fn looks_for(&self, kind: Detail) -> bool {
        Detail::ALL.iter().position(|k| *k == kind).is_some_and(|i| self.kinds[i])
    }

    /// How many kinds are looked for, of seven.
    pub fn kinds_on(&self) -> usize {
        self.kinds.iter().filter(|on| **on).count()
    }
}

/// Denial's settings document: `$XDG_CONFIG_HOME/denial/settings.json`.
pub fn document_path() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(config.join("denial").join("settings.json"))
}

/// Reads the settings from the document at `path`; a missing or broken
/// file gives the defaults.
pub fn load_from(path: &Path) -> Settings {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .map_or_else(Settings::default, |doc| Settings::from_document(&doc))
}

/// The user's settings now. The one loader: the AI providers crate takes
/// it over later.
pub fn load() -> Settings {
    document_path().map_or_else(Settings::default, |p| load_from(&p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_are_all_on_but_ip() {
        let s = Settings::default();
        assert!(s.screenshot && s.share && s.markup);
        assert_eq!(s.kinds_on(), 6);
        assert!(!s.looks_for(Detail::Ip));
        assert!(s.looks_for(Detail::Key));
        assert_eq!(Settings::from_document(&json!({})), s);
        assert_eq!(Settings::from_document(&json!({"privacy": 3})), s);
    }

    #[test]
    fn the_document_overrides_key_by_key() {
        let doc = json!({"privacy": {"details": {"share": false, "kinds": {"ip": true, "code": false, "email": "yes"}}}});
        let s = Settings::from_document(&doc);
        assert!(s.screenshot && !s.share && s.markup);
        assert!(!s.on(Context::Share) && s.on(Context::Markup));
        assert!(s.looks_for(Detail::Ip));
        assert!(!s.looks_for(Detail::Code));
        assert!(s.looks_for(Detail::Email), "a wrong type keeps the default");
    }

    #[test]
    fn a_missing_or_broken_file_is_the_defaults() {
        let dir = std::env::temp_dir().join(format!("denial-privacy-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(load_from(&dir.join("none.json")), Settings::default());
        std::fs::write(dir.join("bad.json"), b"{not json").unwrap();
        assert_eq!(load_from(&dir.join("bad.json")), Settings::default());
        std::fs::write(dir.join("ok.json"), br#"{"privacy":{"details":{"markup":false}}}"#).unwrap();
        assert!(!load_from(&dir.join("ok.json")).markup);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn names_round_trip() {
        for d in Detail::ALL {
            assert_eq!(Detail::from_name(d.name()), Some(d));
        }
        assert_eq!(Context::from_name("share"), Some(Context::Share));
        assert_eq!(Context::from_name("camera"), None);
    }
}
