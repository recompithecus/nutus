//! One line in the journal for each setting Settings writes: the keys it
//! changed, each value before and after, and the control that wrote them.
//! When a setting changes and nobody remembers changing it, the journal
//! says whether Settings did, from which control, and when:
//!
//! `wrote appearance.interfaceCornerRadiusScale 1.2 → 1.0, by "Interface roundness" on style`
//!
//! Denial starts Settings with its output thrown away, so the line goes to
//! journald's own socket, and to `DENIAL_SETTINGS_LOG` when that is set.
//! Text a person typed is never written out: a value that is not a number,
//! a switch or a short word shows as `(text)`.

use serde_json::{Map, Value};

/// A key whose value changed: before and after, None where it was not set.
#[derive(Debug, PartialEq)]
pub struct Change {
    pub key: String,
    pub before: Option<Value>,
    pub after: Option<Value>,
}

/// Every key whose value differs between `before` and `after`, by its
/// dotted path, in the order the documents hold them. Objects are walked;
/// anything else is one value.
pub fn changes(before: &Value, after: &Value) -> Vec<Change> {
    let mut found = Vec::new();
    walk("", Some(before), Some(after), &mut found);
    found
}

fn walk(key: &str, before: Option<&Value>, after: Option<&Value>, found: &mut Vec<Change>) {
    // A section that came or went is walked as if it were there empty,
    // so its keys show one by one.
    let none = Map::new();
    let walked = before.is_some_and(Value::is_object) || after.is_some_and(Value::is_object);
    match (object(before, &none), object(after, &none)) {
        (Some(old), Some(new)) if walked => {
            let keys = old
                .keys()
                .chain(new.keys().filter(|key| !old.contains_key(*key)));
            for each in keys {
                let path = if key.is_empty() {
                    each.clone()
                } else {
                    format!("{key}.{each}")
                };
                walk(&path, old.get(each), new.get(each), found);
            }
        }
        _ if before != after => found.push(Change {
            key: key.to_owned(),
            before: before.cloned(),
            after: after.cloned(),
        }),
        _ => {}
    }
}

/// `value` as an object to walk: `none` where it is not there.
fn object<'a>(
    value: Option<&'a Value>,
    none: &'a Map<String, Value>,
) -> Option<&'a Map<String, Value>> {
    match value {
        Some(Value::Object(map)) => Some(map),
        None => Some(none),
        Some(_) => None,
    }
}

/// The journal's line for `changes` written by `by`, or None when nothing
/// changed.
pub fn line(changes: &[Change], by: &str) -> Option<String> {
    if changes.is_empty() {
        return None;
    }
    let each: Vec<String> = changes
        .iter()
        .map(|change| {
            format!(
                "{} {} → {}",
                change.key,
                shown(&change.key, change.before.as_ref()),
                shown(&change.key, change.after.as_ref())
            )
        })
        .collect();
    Some(format!("wrote {}, by {by}", each.join(", ")))
}

/// Denial's methods that keep a setting other than through its settings
/// document, which `Link::edit` notes itself. A level that follows the
/// finger (volume, brightness, dimming) is left out: it would be a line
/// for each step of a drag.
const KEEPING: &[&str] = &[
    "settings.keyboard.apply",
    "settings.mouse.apply",
    "settings.touchpad.apply",
    "color.grade.set",
    "color.icc.set",
    "color.lut.load",
    "color.lut.clear",
    "color.app.lut.load",
    "color.app.lut.clear",
    "outputs.apply",
    "outputs.confirm",
    "outputs.rollback",
];

/// The journal's line for a request to Denial that keeps a setting, with
/// the values it sends; None for any other request. A colour grade is kept
/// only when it says `save`; before that it follows the finger.
pub fn request(method: &str, params: Option<&Value>) -> Option<String> {
    if !KEEPING.contains(&method) {
        return None;
    }
    let empty = Value::Null;
    let params = params.unwrap_or(&empty);
    if method == "color.grade.set" && params["save"] != Value::Bool(true) {
        return None;
    }
    let values: Vec<String> = changes(&Value::Object(Default::default()), params)
        .iter()
        .map(|change| {
            format!(
                "{} → {}",
                change.key,
                shown(&change.key, change.after.as_ref())
            )
        })
        .collect();
    Some(format!("wrote by {method}: {}", values.join(", ")))
}

/// Words in a key whose value is someone's own: never written out.
const PRIVATE: &[&str] = &[
    "password",
    "secret",
    "token",
    "auth",
    "pin",
    "ssid",
    "name",
    "city",
    "address",
    "email",
    "path",
    "url",
    "wallpaper",
    "location",
    "phone",
    "account",
];

/// How `value` under `key` reads in the journal.
fn shown(key: &str, value: Option<&Value>) -> String {
    let last = key.rsplit('.').next().unwrap_or(key).to_lowercase();
    match value {
        None | Some(Value::Null) => "unset".to_owned(),
        Some(Value::Bool(on)) => on.to_string(),
        Some(Value::Number(number)) => match number.as_u64() {
            // An ARGB colour, as Settings shows it.
            Some(argb) if last.ends_with("color") || last.ends_with("colour") => {
                format!("#{:06X}", argb & 0xFF_FFFF)
            }
            _ => number.to_string(),
        },
        Some(Value::String(text))
            if !PRIVATE.iter().any(|word| last.contains(word))
                && (1..=32).contains(&text.len())
                && text
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.+".contains(c)) =>
        {
            text.clone()
        }
        Some(Value::String(_)) => "(text)".to_owned(),
        Some(Value::Array(items)) => format!("[{} items]", items.len()),
        Some(Value::Object(_)) => "{…}".to_owned(),
    }
}

/// Writes `line` to the journal at INFO, and to the diagnostics log.
pub fn note(line: &str) {
    log::info!(target: "settings", "{line}");
    #[cfg(test)]
    heard::push(line);
    #[cfg(not(test))]
    journal(line);
}

/// Sends `line` to journald's native socket as Settings' own entry;
/// stderr where there is no journal.
#[cfg(not(test))]
fn journal(line: &str) {
    use std::os::unix::net::UnixDatagram;
    let message = line.replace('\n', " ");
    let entry = format!("PRIORITY=6\nSYSLOG_IDENTIFIER=denial-settings\nMESSAGE={message}\n");
    let sent = UnixDatagram::unbound()
        .and_then(|socket| socket.send_to(entry.as_bytes(), "/run/systemd/journal/socket"));
    if sent.is_err() {
        eprintln!("settings: {message}");
    }
}

/// What tests can read back of the lines noted.
#[cfg(test)]
pub mod heard {
    use std::sync::Mutex;

    static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

    pub(super) fn push(line: &str) {
        if let Ok(mut lines) = LINES.lock() {
            lines.push(line.to_owned());
        }
    }

    /// Every line noted so far in this test process.
    pub fn lines() -> Vec<String> {
        LINES.lock().map(|lines| lines.clone()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_three_values_read_as_they_changed() {
        let before = json!({"appearance": {"customAccentColor": 0xFFD0BCFF_u32}, "revision": 108});
        let after = json!({
            "appearance": {
                "customAccentColor": 0xFF8AB4F8_u32,
                "interfaceCornerRadiusScale": 1.0,
                "liquidAnimations": false,
            },
            "revision": 108,
        });
        let changes = changes(&before, &after);
        assert_eq!(
            line(&changes, "\"Accent colour\" on style").as_deref(),
            Some(
                "wrote appearance.customAccentColor #D0BCFF → #8AB4F8, \
                 appearance.interfaceCornerRadiusScale unset → 1.0, \
                 appearance.liquidAnimations unset → false, by \"Accent colour\" on style"
            )
        );
    }

    #[test]
    fn nothing_changed_is_no_line() {
        let document = json!({"a": {"b": 1}});
        assert_eq!(line(&changes(&document, &document), "x"), None);
    }

    #[test]
    fn what_a_person_typed_is_not_written_out() {
        let before = json!({"weather": {"city": "Denver"}, "push": {"authToken": "abc"}});
        let after = json!({
            "weather": {"city": "Boulder"},
            "push": {"authToken": "def"},
            "appearance": {"transparencyMode": "glass", "fontFamily": "Inter Display Light"},
            "lockScreen": {"wallpaper": "/home/someone/a.png"},
        });
        let line = line(&changes(&before, &after), "test").unwrap_or_default();
        for private in [
            "Denver",
            "Boulder",
            "abc",
            "def",
            "someone",
            "Inter Display",
        ] {
            assert!(!line.contains(private), "{private} was written out: {line}");
        }
        assert!(
            line.contains("appearance.transparencyMode unset → glass"),
            "{line}"
        );
    }

    #[test]
    fn a_kept_grade_is_noted_and_a_dragged_one_is_not() {
        let dragged = json!({"grade": {"exposure": 0.5}, "save": false});
        assert_eq!(request("color.grade.set", Some(&dragged)), None);
        let kept = json!({"grade": {"exposure": 0.5}, "save": true});
        assert_eq!(
            request("color.grade.set", Some(&kept)).as_deref(),
            Some("wrote by color.grade.set: grade.exposure → 0.5, save → true")
        );
        assert_eq!(request("settings.document.get", None), None);
        assert_eq!(request("audio.set", Some(&json!({"percent": 40}))), None);
    }

    #[test]
    fn a_key_that_went_away_reads_as_unset() {
        let before = json!({"appearance": {"liquidAnimations": false}});
        let after = json!({"appearance": {}});
        assert_eq!(
            line(&changes(&before, &after), "test").as_deref(),
            Some("wrote appearance.liquidAnimations false → unset, by test")
        );
    }
}
