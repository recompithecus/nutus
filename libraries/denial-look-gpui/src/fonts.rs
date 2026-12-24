//! The interface's font: the user's, else the theme's, whose package may
//! bring its own, given to GPUI here the first time they are asked for.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use denial_look::icons::{self, IconFamily};
use denial_look::theme::{DENIAL, Theme};
use denial_look::{Look, ThemeFont, is_engine_name};
use gpui::{App, FontFallbacks, Styled};

/// Which fonts an app draws with, for as long as it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faces {
    /// The ones the system has, of which a theme may name one. For an app
    /// that asks for a secret, or whether to allow, remove or answer
    /// something, anywhere in it: GPUI looks through every font it was given
    /// for a character the first lacks, so with a package's font in the
    /// process no single dialog can be kept clear of it.
    Installed,
    /// A theme's package's files too.
    Packages,
}

/// What this app's text system has.
struct Fonts {
    /// The app took [`Faces::Installed`] once, and keeps to it.
    installed_only: bool,
    /// The families from before any package's font: the system's own.
    installed: Vec<String>,
    added: Vec<Added>,
}

static FONTS: Mutex<Fonts> = Mutex::new(Fonts {
    installed_only: false,
    installed: Vec::new(),
    added: Vec::new(),
});

/// Beside [`DENIAL`]'s families, the ones that draw what those lack in the
/// apps' own words.
const BESIDE: [&str; 5] = [
    "Noto Sans CJK SC",
    "Noto Sans SC",
    "Source Han Sans SC",
    "WenQuanYi Micro Hei",
    "Noto Color Emoji",
];

/// A font GPUI has from a theme, and the names of its family as its file
/// has them: another package may have brought the same family before.
struct Added {
    font: ThemeFont,
    families: Vec<String>,
}

/// The app is drawn with `look` from here on: the shared lengths
/// (`denial_look::gutter` and its neighbours) and the icons are its theme's,
/// and this is its interface's font. Call it where the app takes a look, not
/// in a render, and give its lists to [`crate::remeasure`] with it. `faces` is
/// the app's choice, the same each time; it says nothing of the icons.
///
/// GPUI has no way to give a font back, so one stays until the app ends. A
/// family only another theme's package brought is not offered; and a font
/// file changed in place is drawn in its new shape once the app starts again.
///
/// A package's font with a family the system has is left out, and the
/// system's is drawn: GPUI finds a font by its family's name alone, so it
/// would stand in for the one [`trusted_font`] asks for.
pub fn ui_font(look: &Look, faces: Faces, cx: &App) -> gpui::Font {
    put_in_use(look.theme, look.theme_icons.clone());
    let mut fonts = known(cx);
    fonts.installed_only |= faces == Faces::Installed;
    if fonts.installed_only {
        drop(fonts);
        return trusted_font(look, cx);
    }
    let Fonts {
        installed, added, ..
    } = &mut *fonts;
    let text = cx.text_system();
    for font in &look.theme_fonts {
        if added.iter().any(|it| it.font == *font) {
            continue;
        }
        let mut families = font.families();
        let taken = match stands_in(&families, installed) {
            true => Err("its family has no name, or one the system has".to_owned()),
            false => text
                .add_fonts(vec![Cow::Owned(font.data().to_vec())])
                .map_err(|error| error.to_string()),
        };
        if let Err(error) = taken {
            eprintln!("a font of the theme was not taken: {error}");
            families.clear();
        }
        added.push(Added {
            font: font.clone(),
            families,
        });
    }
    let brought: Vec<_> = added
        .iter()
        .filter_map(|it| Some((it.font.folder()?.to_owned(), it.families.clone())))
        .collect();
    let in_use = look.theme_fonts.first().and_then(ThemeFont::folder);
    gpui::font(look.font_family(&offered(text.all_font_names(), &brought, in_use)))
}

/// How many of a package's fonts this process gave to GPUI: none, ever, in an
/// app that took [`Faces::Installed`].
pub fn package_faces() -> usize {
    let fonts = FONTS.lock().unwrap_or_else(PoisonError::into_inner);
    let taken = fonts.added.iter().filter(|it| !it.families.is_empty());
    taken.count()
}

/// The app's shared lengths and its icons are these from the next frame on.
pub(crate) fn put_in_use(theme: &'static Theme, family: Option<Arc<IconFamily>>) {
    denial_look::set_theme(theme);
    icons::switch(family);
}

/// The font for where a person proves who they are, or allows, refuses or
/// removes something: a prompt, a permission, a call's answer. It is one the
/// system has, the user's or one the theme names, never a package's file,
/// whose "Deny" may be drawn as "Allow". That holds for every character only
/// in an app with [`Faces::Installed`].
pub fn trusted_font(look: &Look, cx: &App) -> gpui::Font {
    denial_look::set_theme(look.theme);
    let fonts = known(cx);
    let installed = &fonts.installed;
    let mut font = gpui::font(trusted_family(look.font_family(installed), installed));
    // GPUI looks through every font it has for a character this one lacks:
    // the system's own first, once there are others.
    if !fonts.added.is_empty() {
        let beside = DENIAL.fonts.iter().chain(&BESIDE);
        let beside = beside.filter(|&&name| installed.iter().any(|it| it == name));
        font.fallbacks = Some(FontFallbacks::from_fonts(
            beside.map(|&name| name.to_owned()).collect(),
        ));
    }
    font
}

/// `element` and all in it in [`trusted_font`]: a dialog says it once.
pub fn trusted<E: Styled>(look: &Look, cx: &App, element: E) -> E {
    in_font(element, &trusted_font(look, cx))
}

/// `element` in the family of `font`, its weight left as it is.
pub(crate) fn in_font<E: Styled>(mut element: E, font: &gpui::Font) -> E {
    let style = element.text_style();
    style.font_family = Some(font.family.clone());
    if font.fallbacks.is_some() {
        style.font_fallbacks.clone_from(&font.fallbacks);
    }
    element
}

/// The app's fonts, its system's families read before the first of a package.
fn known(cx: &App) -> MutexGuard<'static, Fonts> {
    let mut fonts = FONTS.lock().unwrap_or_else(PoisonError::into_inner);
    if fonts.installed.is_empty() && fonts.added.is_empty() {
        fonts.installed = cx.text_system().all_font_names();
        fonts.installed.retain(|name| !is_engine_name(name));
    }
    fonts
}

/// Whether a font whose family has these names would be drawn for one of the
/// system's, or might be: its names cannot be read.
fn stands_in(families: &[String], installed: &[String]) -> bool {
    let has = |family: &String| {
        let family = family.trim();
        installed.iter().any(|name| name.eq_ignore_ascii_case(family))
    };
    families.is_empty() || families.iter().any(has)
}

/// `family` if the system has it, else any it has: a name it lacks may be a
/// package's.
fn trusted_family(family: String, installed: &[String]) -> String {
    match installed.contains(&family) {
        true => family,
        false => installed.first().cloned().unwrap_or(family),
    }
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
            // A second weight, and one GPUI did not take.
            (PathBuf::from("/dusk/fonts"), names(&["Dusk Sans"])),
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
    fn a_package_s_font_never_stands_in_for_the_system_s() {
        let installed = names(&["Noto Sans", "Adwaita Sans"]);
        assert!(!stands_in(&names(&["Dusk Sans"]), &installed));
        // Any of its names is enough, however it is written.
        assert!(stands_in(&names(&["Dusk Sans", "noto sans "]), &installed));
        assert!(stands_in(&[], &installed));
    }

    #[test]
    fn a_trusted_family_is_always_the_system_s() {
        let installed = names(&["Adwaita Sans", "Noto Sans"]);
        let family = |name: &str| trusted_family(name.to_owned(), &installed);
        assert_eq!(family("Noto Sans"), "Noto Sans");
        // Denial's last resort, not installed: a package may have the name.
        assert_eq!(family("DejaVu Sans"), "Adwaita Sans");
    }

    #[test]
    fn two_packages_may_have_the_same_family() {
        let installed = names(&["Dusk Sans", "Noto Sans"]);
        let brought = [
            (PathBuf::from("/dusk/fonts"), names(&["Dusk Sans"])),
            (PathBuf::from("/night/fonts"), names(&["Dusk Sans"])),
        ];
        for folder in ["/dusk/fonts", "/night/fonts"] {
            let with = offered(installed.clone(), &brought, Some(Path::new(folder)));
            assert_eq!(with, installed, "{folder}");
        }
        assert_eq!(offered(installed, &brought, None), names(&["Noto Sans"]));
    }
}
