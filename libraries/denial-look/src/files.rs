//! Where Denial keeps what the apps read: its settings and the accent it
//! took from the wallpaper.

use std::ffi::OsString;
use std::path::PathBuf;

use serde_json::Value;

/// `$XDG_CONFIG_HOME/denial/settings.json`, else `~/.config/denial/settings.json`.
pub(crate) fn settings_path() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .map(|dir| dir.join("denial/settings.json"))
}

/// Where the running session publishes its settings in one piece, every
/// default included: `$XDG_RUNTIME_DIR/denial/settings.json`.
pub(crate) fn runtime_settings_path() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join("denial/settings.json"))
}

/// Denial's settings as the running session has them. Without a session,
/// the user's own file, which holds only what they changed; Null when there
/// is none to read. Reads a file: never from a render.
pub fn settings() -> Value {
    [runtime_settings_path(), settings_path()]
        .into_iter()
        .flatten()
        .find_map(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or(Value::Null)
}

/// Denial's apps scale (`apps.scale`, 1 to 3): how much larger than the
/// shell apps are drawn. Read only through [`app_zoom`].
pub(crate) fn apps_scale() -> f32 {
    settings()["apps"]["scale"]
        .as_f64()
        .map(|scale| scale as f32)
        .filter(|scale| (1.0..=3.0).contains(scale))
        .unwrap_or(1.0)
}

/// Where Denial keeps the accent it took from the wallpaper:
/// `$XDG_STATE_HOME/denial/accent-color-v1`, else under `~/.local/state`.
pub(crate) fn wallpaper_accent_path() -> Option<PathBuf> {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .map(|dir| dir.join("denial/accent-color-v1"))
}

/// The wallpaper's accent as Denial keeps it: the magic `DENACNT\0`, the
/// format 1, then red, green and blue.
pub(crate) fn wallpaper_accent(bytes: &[u8]) -> Option<u32> {
    match bytes {
        [b'D', b'E', b'N', b'A', b'C', b'N', b'T', 0, 1, r, g, b] => {
            Some(u32::from_be_bytes([0, *r, *g, *b]))
        }
        _ => None,
    }
}

/// The folders a theme file is looked for in, first match first.
pub(crate) fn theme_dirs() -> Vec<PathBuf> {
    let var = |name| std::env::var_os(name);
    data_dirs(var("XDG_DATA_HOME"), var("HOME"), var("XDG_DATA_DIRS"))
        .into_iter()
        .map(|dir| dir.join("denial/themes"))
        .collect()
}

/// `$XDG_DATA_HOME`, else `~/.local/share`, then `$XDG_DATA_DIRS`, else the
/// system's two. Relative ones are ignored.
fn data_dirs(
    data_home: Option<OsString>,
    home: Option<OsString>,
    data_dirs: Option<OsString>,
) -> Vec<PathBuf> {
    let user = data_home
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| home.map(|home| PathBuf::from(home).join(".local/share")));
    let system = data_dirs
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    user.into_iter()
        .chain(std::env::split_paths(&system))
        .filter(|dir| dir.is_absolute())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_user_s_data_folder_comes_first_and_relative_ones_not_at_all() {
        let dirs = |data_home: Option<&str>, dirs: Option<&str>| {
            data_dirs(
                data_home.map(Into::into),
                Some("/home/a".into()),
                dirs.map(Into::into),
            )
        };
        let paths = |paths: &[&str]| paths.iter().map(PathBuf::from).collect::<Vec<_>>();
        let system = ["/usr/local/share", "/usr/share"];
        let default = paths(&["/home/a/.local/share", system[0], system[1]]);
        assert_eq!(dirs(None, None), default);
        assert_eq!(dirs(Some(""), Some("")), default);
        assert_eq!(dirs(Some("data"), None), default);
        assert_eq!(
            dirs(Some("/data"), Some("/run/share:share::/nix/share")),
            paths(&["/data", "/run/share", "/nix/share"])
        );
    }
}
