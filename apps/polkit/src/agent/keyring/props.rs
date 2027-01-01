//! A keyring prompt's properties, as gcr's `GcrPrompt` names them, and
//! what the card makes of them.

use std::collections::HashMap;

use zbus::zvariant::{OwnedValue, Value};

/// What the keyring daemon set on the prompt. Every `PerformPrompt`
/// carries the properties that changed since the last.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Props {
    pub title: String,
    pub message: String,
    pub description: String,
    pub warning: String,
    /// A password for a new keyring: the card asks for the account
    /// password, or a new one typed twice.
    pub password_new: bool,
    pub choice_label: String,
    pub choice_chosen: bool,
    /// The window the asking app named. GNOME Keyring 50 passes it on
    /// empty; when it is not, it is a hint, never proof of who asks.
    pub caller_window: String,
    pub continue_label: String,
    pub cancel_label: String,
    /// What the prompter says of a new password: 0 for none. gnome-keyring
    /// asks "Store passwords unencrypted?" while it is 0.
    pub password_strength: i32,
}

impl Props {
    /// Takes the properties in `changed` over these.
    pub fn update(&mut self, changed: &HashMap<String, OwnedValue>) {
        for (name, value) in changed {
            let value = unwrap(value);
            let text = || {
                <&str>::try_from(value)
                    .map(str::to_owned)
                    .unwrap_or_default()
            };
            let flag = || bool::try_from(value).unwrap_or(false);
            match name.as_str() {
                "title" => self.title = text(),
                "message" => self.message = text(),
                "description" => self.description = text(),
                "warning" => self.warning = text(),
                "password-new" => self.password_new = flag(),
                "choice-label" => self.choice_label = text(),
                "choice-chosen" => self.choice_chosen = flag(),
                "caller-window" => self.caller_window = text(),
                "continue-label" => self.continue_label = text(),
                "cancel-label" => self.cancel_label = text(),
                _ => {}
            }
        }
    }

    /// The asking app's name and what it wants the key for, from a
    /// `denial:app=<app id>;for=<provider>` window id. Only words for the
    /// card: any app of the user can write any of them.
    pub fn hint(&self) -> (Option<String>, Option<String>) {
        let Some(rest) = self.caller_window.strip_prefix("denial:") else {
            return (None, None);
        };
        let mut app = None;
        let mut target = None;
        for part in rest.split(';') {
            let clean = |v: &str| {
                let v: String = v.chars().filter(|c| !c.is_control()).take(64).collect();
                (!v.trim().is_empty()).then(|| v.trim().to_owned())
            };
            match part.split_once('=') {
                Some(("app", value)) => app = clean(value).and_then(|id| app_name(&id)),
                Some(("for", value)) => target = clean(value),
                _ => {}
            }
        }
        (app, target)
    }

    /// What `PromptReady` returns: the properties the prompter changes.
    pub fn changed(&self) -> HashMap<String, OwnedValue> {
        let mut changed = HashMap::new();
        if self.password_new {
            changed.insert(
                "password-strength".to_owned(),
                boxed(Value::from(self.password_strength)),
            );
        }
        if !self.choice_label.is_empty() {
            changed.insert(
                "choice-chosen".to_owned(),
                boxed(Value::from(self.choice_chosen)),
            );
        }
        changed
    }
}

/// The name a Denial app id is known by on the card; none for an id this
/// does not know, so the card never shows a made-up name.
fn app_name(id: &str) -> Option<String> {
    let name = match id {
        "dev.denial.Speech" => "Dictation",
        "dev.denial.Markup" => "Markup",
        "dev.denial.Photos" => "Photos",
        "dev.denial.Scanner" => "Scanner",
        "dev.denial.Assistant" => "Assistant",
        "dev.denial.Translate" => "Translate",
        "dev.denial.Captions" => "Captions",
        "dev.denial.VoiceNotes" => "Voice notes",
        "dev.denial.Settings" | "org.denialwm.Settings" => "Settings",
        _ => return None,
    };
    Some(name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(v: impl Into<Value<'static>>) -> OwnedValue {
        OwnedValue::try_from(v.into()).unwrap()
    }

    #[test]
    fn properties_follow_what_changed() {
        let mut props = Props::default();
        let mut changed = HashMap::new();
        changed.insert(
            "warning".to_owned(),
            value("The unlock password was incorrect"),
        );
        changed.insert("password-new".to_owned(), value(true));
        changed.insert("unknown".to_owned(), value(7));
        props.update(&changed);
        assert_eq!(props.warning, "The unlock password was incorrect");
        assert!(props.password_new);
        changed.clear();
        changed.insert("warning".to_owned(), value(""));
        props.update(&changed);
        assert!(props.warning.is_empty() && props.password_new);
    }

    #[test]
    fn the_hint_names_only_known_apps() {
        let props = |w: &str| Props {
            caller_window: w.to_owned(),
            ..Props::default()
        };
        assert_eq!(
            props("denial:app=dev.denial.Speech;for=aka").hint(),
            (Some("Dictation".into()), Some("aka".into()))
        );
        assert_eq!(
            props("denial:app=evil.App;for=x").hint(),
            (None, Some("x".into()))
        );
        assert_eq!(props("").hint(), (None, None));
        assert_eq!(props("x11:1234").hint(), (None, None));
    }
}

/// gcr's measure of a new password, coarsely: 0 empty, 1 short, 2 at
/// least eight characters of two kinds or more.
pub fn strength(password: &str) -> i32 {
    if password.is_empty() {
        return 0;
    }
    let kinds = [
        password.chars().any(|c| c.is_lowercase()),
        password.chars().any(|c| c.is_uppercase()),
        password.chars().any(|c| c.is_numeric()),
        password.chars().any(|c| !c.is_alphanumeric()),
    ]
    .iter()
    .filter(|k| **k)
    .count();
    if password.chars().count() >= 8 && kinds >= 2 {
        2
    } else {
        1
    }
}

/// gcr wraps each property's value in a variant of its own inside the
/// `a{sv}` (`g_variant_new_variant` in `GcrSystemPrompter`), and unwraps
/// one level on reading: a value sent bare reads as nothing.
fn boxed(value: Value<'static>) -> OwnedValue {
    OwnedValue::try_from(Value::Value(Box::new(value))).expect("a plain value")
}

/// A property's value under any number of variant wrappers.
fn unwrap<'a>(mut value: &'a Value<'a>) -> &'a Value<'a> {
    while let Value::Value(inner) = value {
        value = inner;
    }
    value
}

#[cfg(test)]
mod wire_tests {
    use super::*;

    #[test]
    fn values_go_out_wrapped_as_gcr_reads_them() {
        let props = Props {
            password_new: true,
            password_strength: 2,
            ..Props::default()
        };
        let changed = props.changed();
        let Value::Value(inner) = &*changed["password-strength"] else {
            panic!("not wrapped")
        };
        assert_eq!(**inner, Value::I32(2));
    }

    #[test]
    fn wrapped_values_come_in() {
        let mut props = Props::default();
        let changed = HashMap::from([("password-new".to_owned(), boxed(Value::from(true)))]);
        props.update(&changed);
        assert!(props.password_new);
    }
}
