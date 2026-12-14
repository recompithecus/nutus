//! The system's settings defaults beneath the user's document, as deniald
//! reads them: the first `denial/settings.json` in `$XDG_CONFIG_DIRS`
//! (normally `/etc/xdg`), with the user's document layered over it. Objects
//! merge key by key; any other user value replaces the default. deniald then
//! writes only the values that differ from the defaults, so an app reading
//! the user's document alone would miss the rest.

use std::path::PathBuf;

use serde_json::Value;

/// The defaults file in use: the first in `$XDG_CONFIG_DIRS` that exists,
/// never the user's own document.
pub(crate) fn path() -> Option<PathBuf> {
    let directories = std::env::var_os("XDG_CONFIG_DIRS")
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "/etc/xdg".into());
    let user = crate::settings_path();
    std::env::split_paths(&directories)
        .filter(|directory| directory.is_absolute())
        .map(|directory| directory.join("denial/settings.json"))
        .filter(|candidate| Some(candidate) != user.as_ref())
        .find(|candidate| candidate.exists())
}

/// `user` over `base`: objects merge key by key; any other user value,
/// `null` included, replaces the one beneath it.
pub(crate) fn layer(base: Value, user: Value) -> Value {
    match (base, user) {
        (Value::Object(mut merged), Value::Object(user)) => {
            for (key, value) in user {
                let value = match merged.remove(&key) {
                    Some(below) => layer(below, value),
                    None => value,
                };
                merged.insert(key, value);
            }
            Value::Object(merged)
        }
        (_, user) => user,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn user_values_layer_over_the_defaults() {
        let base = json!({
            "appearance": {"transparencyMode": "off", "glass": {"opacity": 0.2, "windowOpacity": 0.5}},
            "apps": {"scale": 1.25},
            "osk": {"predictionLanguages": ["en", "de"]},
        });
        let user = json!({
            "appearance": {"glass": {"opacity": 0.4}},
            "osk": {"predictionLanguages": ["fr"]},
            "revision": 3,
        });
        let merged = layer(base.clone(), user);
        assert_eq!(merged["appearance"]["transparencyMode"], "off");
        assert_eq!(merged["appearance"]["glass"]["opacity"], 0.4);
        assert_eq!(merged["appearance"]["glass"]["windowOpacity"], 0.5);
        assert_eq!(merged["apps"]["scale"], 1.25);
        assert_eq!(merged["osk"]["predictionLanguages"], json!(["fr"]));
        assert_eq!(merged["revision"], 3);
        let cleared = layer(base, json!({"apps": {"scale": null}}));
        assert_eq!(cleared["apps"]["scale"], Value::Null);
    }
}
