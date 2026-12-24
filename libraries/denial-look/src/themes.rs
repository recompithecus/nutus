//! The themes there are, for a page that lists them: each one's name, where
//! it comes from, and a swatch of it. [`list`] reads the theme folders:
//! call it off the thread that draws, never from a render.

use std::path::PathBuf;

use crate::theme::{self, DENIAL, Surfaces, Theme};
use crate::{Appearance, installed};

pub use crate::stamp::Stamp;

/// Where a theme comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// Denial's own.
    BuiltIn,
    /// Compiled into this build ([`crate::contributed`]).
    Compiled,
    /// A theme file on its own, at this path.
    File(PathBuf),
    /// A package: its folder.
    Package(PathBuf),
}

/// One theme of the list.
#[derive(Clone, Debug)]
pub struct Listed {
    /// What `appearance.theme` names it by.
    pub id: String,
    pub name: String,
    pub source: Source,
    /// What it makes the shell's and the apps' surfaces of; none leaves it to
    /// the user's transparency setting.
    pub surfaces: Option<Surfaces>,
    /// The accent it suggests, 0xRRGGBB: what `appearance.accentSource` as
    /// `theme` takes while it is in use.
    pub accent: Option<u32>,
    /// What the apps look like with it: Denial's own look for a theme that is
    /// the shell's only, or refused.
    pub theme: &'static Theme,
    /// Its file has nothing for the apps: they keep Denial's look, and only
    /// the shell takes it.
    pub shell_only: bool,
    /// Why it does not work, in one short plain line, as "no light colours".
    /// With one it is shown, not offered: it cannot be picked.
    pub problem: Option<String>,
}

/// The facts of a look a theme is shown by: three bands in a square with the
/// theme's own corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swatch {
    /// The window's ground.
    pub ground: u32,
    /// Groups on the ground.
    pub tier1: u32,
    /// Controls in a group.
    pub tier2: u32,
    /// The theme's radius at roundness 1, in the shell's logical pixels, so
    /// two themes compare whatever their app text ratio.
    pub radius: f32,
}

impl Listed {
    pub fn swatch(&self, appearance: Appearance) -> Swatch {
        let palette = match appearance {
            Appearance::Dark => &self.theme.dark,
            Appearance::Light => &self.theme.light,
        };
        Swatch {
            ground: palette.canvas,
            tier1: palette.raised,
            tier2: palette.control,
            radius: theme::as_shell_length(self.theme.radii.base, self.theme.app_text_ratio),
        }
    }
}

/// Every theme: Denial's own, the installed ones by their names, then the
/// build's that no file replaces. One whose file is refused is there too,
/// with its problem.
pub fn list() -> Vec<Listed> {
    let compiled = |id: &str| theme::contributed().find(|theme| theme.id == id);
    let mut themes: Vec<_> = installed::all()
        .into_iter()
        .map(|(id, found)| {
            let theme = found.theme.or_else(|| compiled(&id));
            Listed {
                id,
                name: found.name,
                surfaces: found.surfaces,
                accent: found.accent,
                source: match found.place.package {
                    Some(folder) => Source::Package(folder),
                    None => Source::File(found.place.file),
                },
                theme: theme.unwrap_or(&DENIAL),
                shell_only: theme.is_none() && found.problem.is_none(),
                problem: found.problem,
            }
        })
        .collect();
    themes.sort_by_cached_key(|theme| theme.name.to_lowercase());
    let own = |theme: &'static Theme, name: &str, source| Listed {
        id: theme.id.to_owned(),
        name: name.to_owned(),
        source,
        surfaces: None,
        accent: None,
        theme,
        shell_only: false,
        problem: None,
    };
    let rest: Vec<_> = theme::contributed()
        .filter(|theme| themes.iter().all(|file| file.id != theme.id))
        .map(|theme| own(theme, theme.id, Source::Compiled))
        .collect();
    themes.insert(0, own(&DENIAL, "Denial", Source::BuiltIn));
    themes.extend(rest);
    themes
}

/// [`list`], when it may not be what it was at `last`, and the stamp to ask
/// with next time. While the files are the same none is opened, so this is
/// what a page that follows the folders calls.
pub fn list_after(last: Option<&Stamp>) -> Option<(Stamp, Vec<Listed>)> {
    // Taken before the files are read: a change meanwhile shows next time.
    let now = Stamp::now();
    let same = last.is_some_and(|last| last.holds(&now));
    (!same).then(|| (now, list()))
}

/// Where the user puts a theme of their own: the first folder themes are
/// looked for in, made or not.
pub fn folder() -> Option<PathBuf> {
    crate::files::theme_dirs().into_iter().next()
}
