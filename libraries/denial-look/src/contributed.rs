//! The themes this build has beside Denial's own: none. `appearance.theme`
//! names one by its id ([`crate::theme::by_id`]). A theme a user installs
//! needs no build: it is a file ([`crate::theme_file`]), and a file with the id
//! of one here replaces it.
//!
//! A build that compiles a theme in replaces this file with one that defines
//! `THEMES` the same way, as a module of this crate, before it builds: a
//! theme is values only, so it needs no crate or lock of its own.

use crate::theme::Theme;

/// The build's themes.
pub const THEMES: &[&Theme] = &[];
