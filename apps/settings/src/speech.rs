//! The speech provider, through Denial's speech contract (speech-v1:
//! `org.denialwm.Speech1` at `/org/denialwm/Speech` on the session bus,
//! denial `docs/protocol/speech-v1.md`): its languages and models, the
//! language and model it starts with, and downloading or removing a model.
//! Nothing here names an engine: the provider's names are shown as they are.
//!
//! Reading a property activates the provider. Settings reads only while
//! the keyboard's mic is on (`osk.dictation`), as the contract asks.
//!
//! Every call blocks: run them off the main thread.

use std::collections::HashMap;

use zbus::blocking::{Connection, Proxy, fdo::DBusProxy};
use zbus::zvariant::OwnedValue;

const NAME: &str = "org.denialwm.Speech";
const PATH: &str = "/org/denialwm/Speech";
const INTERFACE: &str = "org.denialwm.Speech1";

/// One model, as `Models` lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub id: String,
    pub name: String,
    pub languages: Vec<String>,
    /// `ready`, `available`, `downloading` or `failed`.
    pub state: String,
    pub size: Option<u64>,
    pub progress: Option<f64>,
    pub on_device: bool,
}

impl Model {
    pub fn ready(&self) -> bool {
        self.state == "ready"
    }
}

/// What the provider offers now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offer {
    pub languages: Vec<String>,
    pub default_language: String,
    /// In the provider's order.
    pub models: Vec<Model>,
    pub default_model: String,
    pub capabilities: Vec<String>,
}

impl Offer {
    pub fn can(&self, capability: &str) -> bool {
        self.capabilities.iter().any(|c| c == capability)
    }

    /// The model tried first: `DefaultModel`, else the first ready one.
    pub fn first(&self) -> Option<&Model> {
        self.models
            .iter()
            .find(|m| m.id == self.default_model && m.ready())
            .or_else(|| self.models.iter().find(|m| m.ready()))
    }
}

/// How the provider stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Reading {
    /// Nothing owns the name or can be started for it.
    Missing,
    /// It is there but did not answer.
    Failed(String),
    Ready(Offer),
}

pub type Result<T> = std::result::Result<T, String>;

fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn proxy(bus: &Connection) -> Result<Proxy<'static>> {
    Proxy::new(bus, NAME, PATH, INTERFACE).map_err(error)
}

/// Whether a provider owns the name or D-Bus can start one.
fn present(bus: &Connection) -> bool {
    let Ok(dbus) = DBusProxy::new(bus) else {
        return false;
    };
    let owned = zbus::names::BusName::try_from(NAME)
        .is_ok_and(|name| dbus.name_has_owner(name).unwrap_or(false));
    owned
        || dbus
            .list_activatable_names()
            .is_ok_and(|names| names.iter().any(|n| n.as_str() == NAME))
}

/// Reads the provider's offer.
pub fn read() -> Reading {
    let Ok(bus) = Connection::session() else {
        return Reading::Missing;
    };
    if !present(&bus) {
        return Reading::Missing;
    }
    match offer(&bus) {
        Ok(offer) => Reading::Ready(offer),
        Err(why) => Reading::Failed(why),
    }
}

fn offer(bus: &Connection) -> Result<Offer> {
    let p = proxy(bus)?;
    let models: Vec<HashMap<String, OwnedValue>> = p.get_property("Models").map_err(error)?;
    Ok(Offer {
        languages: p.get_property("Languages").unwrap_or_default(),
        default_language: p.get_property("DefaultLanguage").unwrap_or_default(),
        models: models.iter().filter_map(model).collect(),
        default_model: p.get_property("DefaultModel").unwrap_or_default(),
        capabilities: p.get_property("Capabilities").unwrap_or_default(),
    })
}

fn model(fields: &HashMap<String, OwnedValue>) -> Option<Model> {
    let text = |key: &str| {
        fields
            .get(key)
            .and_then(|v| String::try_from(v.try_clone().ok()?).ok())
    };
    Some(Model {
        id: text("id")?,
        name: text("name").unwrap_or_default(),
        languages: fields
            .get("languages")
            .and_then(|v| Vec::<String>::try_from(v.try_clone().ok()?).ok())
            .unwrap_or_default(),
        state: text("state").unwrap_or_else(|| "ready".into()),
        size: fields.get("size").and_then(|v| u64::try_from(v).ok()),
        progress: fields.get("progress").and_then(|v| f64::try_from(v).ok()),
        on_device: fields
            .get("on_device")
            .and_then(|v| bool::try_from(v).ok())
            .unwrap_or(true),
    })
}

/// `Configure`: the language or the model the provider starts with.
pub fn configure(key: &str, value: &str) -> Result<()> {
    let bus = Connection::session().map_err(error)?;
    let mut options: HashMap<&str, zbus::zvariant::Value<'_>> = HashMap::new();
    options.insert(key, value.into());
    proxy(&bus)?
        .call_method("Configure", &(options,))
        .map_err(error)?;
    Ok(())
}

/// `DownloadModel` or `RemoveModel`.
pub fn fetch(id: &str, remove: bool) -> Result<()> {
    let bus = Connection::session().map_err(error)?;
    let method = if remove {
        "RemoveModel"
    } else {
        "DownloadModel"
    };
    proxy(&bus)?.call_method(method, &(id,)).map_err(error)?;
    Ok(())
}

/// The text before a model's name's parenthesis, and what the parenthesis
/// says: "Parakeet TDT 0.6B v3 (25 European languages)" gives the name and
/// "25 European languages". The provider's own words, split for a title
/// and its detail line.
pub fn split_name(name: &str) -> (&str, Option<&str>) {
    match (name.rfind('('), name.ends_with(')')) {
        (Some(open), true) => (
            name[..open].trim_end(),
            Some(&name[open + 1..name.len() - 1]),
        ),
        _ => (name, None),
    }
}

/// A size in megabytes, as the mock-up writes it.
pub fn megabytes(bytes: u64) -> String {
    format!("{} MB", (bytes as f64 / 1e6).round() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_splits_at_its_parenthesis() {
        assert_eq!(
            split_name("Parakeet TDT 0.6B v3 (25 European languages)"),
            ("Parakeet TDT 0.6B v3", Some("25 European languages"))
        );
        assert_eq!(split_name("Vosk Small German"), ("Vosk Small German", None));
        assert_eq!(
            split_name("Whisper Small (multilingual; slower than speech on this phone's CPU)"),
            (
                "Whisper Small",
                Some("multilingual; slower than speech on this phone's CPU")
            )
        );
    }

    #[test]
    fn sizes_read_in_megabytes() {
        assert_eq!(megabytes(488_251_891), "488 MB");
        assert_eq!(megabytes(46_499_967), "46 MB");
    }

    fn m(id: &str, state: &str) -> Model {
        Model {
            id: id.into(),
            name: id.into(),
            languages: vec![],
            state: state.into(),
            size: None,
            progress: None,
            on_device: true,
        }
    }

    #[test]
    fn the_first_model_is_the_default_when_it_is_ready() {
        let offer = Offer {
            models: vec![m("moonshine-medium", "ready"), m("parakeet-v3", "ready")],
            default_model: "parakeet-v3".into(),
            ..Offer::default()
        };
        assert_eq!(offer.first().unwrap().id, "parakeet-v3");
        let offer = Offer {
            models: vec![m("whisper-base", "downloading"), m("vosk-de", "ready")],
            default_model: "whisper-base".into(),
            ..Offer::default()
        };
        assert_eq!(offer.first().unwrap().id, "vosk-de");
        assert!(Offer::default().first().is_none());
    }
}
