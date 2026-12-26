//! Where Denial keeps what the apps read: its settings and the accent it
//! took from the wallpaper.

use std::ffi::OsString;
use std::path::PathBuf;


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
