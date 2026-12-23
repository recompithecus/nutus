//! The interface's font: the user's, else the theme's, whose package may
//! bring its own, given to GPUI here the first time they are asked for.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use denial_look::{Look, ThemeFont};
use gpui::App;

/// A font GPUI has from a theme, and the families it brought.
struct Added {
    font: ThemeFont,
    families: Vec<String>,
}

/// The app is drawn with `look` from here on: the shared lengths
/// (`denial_look::gutter` and its neighbours) are its theme's, and this is
/// its interface's font. Call it where the app takes a look, not in a render,
/// and have every list measure its rows again (`ListState::remeasure`).
///
/// GPUI has no way to give a font back, so one stays until the app ends. A
/// family only another theme's package brought is not offered; and a font
/// file changed in place is drawn in its new shape once the app starts again.
pub fn ui_font(look: &Look, cx: &App) -> gpui::Font {
    static ADDED: Mutex<Vec<Added>> = Mutex::new(Vec::new());
    denial_look::set_theme(look.theme);
    let mut added = ADDED.lock().unwrap_or_else(PoisonError::into_inner);
    let text = cx.text_system();
    let mut names = text.all_font_names();
    for font in &look.theme_fonts {
        if added.iter().any(|it| it.font == *font) {
            continue;
        }
        if let Err(error) = text.add_fonts(vec![Cow::Owned(font.data().to_vec())]) {
            eprintln!("a font of the theme was not taken: {error}");
        }
        let with = text.all_font_names();
        added.push(Added {
            font: font.clone(),
            families: new_names(&names, &with),
        });
        names = with;
    }
    let brought: Vec<_> = added
        .iter()
        .filter_map(|it| Some((it.font.folder()?.to_owned(), it.families.clone())))
        .collect();
    let in_use = look.theme_fonts.first().and_then(ThemeFont::folder);
    gpui::font(look.font_family(&offered(names, &brought, in_use)))
}

fn new_names(before: &[String], after: &[String]) -> Vec<String> {
    let is_new = |name: &&String| !before.contains(name);
    after.iter().filter(is_new).cloned().collect()
}

/// `names` without the families that only packages not `in_use` brought.
fn offered(
    mut names: Vec<String>,
    brought: &[(PathBuf, Vec<String>)],
    in_use: Option<&Path>,
) -> Vec<String> {
    let from = |name: &String, wanted: bool| {
        brought.iter().any(|(folder, families)| {
            (Some(folder.as_path()) == in_use) == wanted && families.contains(name)
        })
    };
    names.retain(|name| !from(name, false) || from(name, true));
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.to_owned()).collect()
    }

    #[test]
    fn a_family_is_offered_while_its_theme_is_in_use() {
        let installed = names(&["Dusk Sans", "Mist Sans", "Noto Sans"]);
        let brought = [
            (PathBuf::from("/dusk/fonts"), names(&["Dusk Sans"])),
            (PathBuf::from("/mist/fonts"), names(&["Mist Sans"])),
            // A second weight brings no new family.
            (PathBuf::from("/dusk/fonts"), names(&[])),
        ];
        let with =
            |folder: Option<&str>| offered(installed.clone(), &brought, folder.map(Path::new));
        assert_eq!(with(None), names(&["Noto Sans"]));
        assert_eq!(
            with(Some("/dusk/fonts")),
            names(&["Dusk Sans", "Noto Sans"])
        );
    }

    #[test]
    fn a_font_s_families_are_the_ones_that_came_with_it() {
        let before = names(&["Noto Sans"]);
        let after = names(&["Dusk Sans", "Noto Sans"]);
        assert_eq!(new_names(&before, &after), names(&["Dusk Sans"]));
    }
}
