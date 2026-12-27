//! The theme an app is drawn with now, for the lengths every app shares: the
//! gutter, the content's edge, the gap between islands, a bar's height, the
//! smallest thing to touch. They are roles of a [`Theme`], and code far from
//! a [`crate::Look`] needs them, so they come from here: functions where
//! constants were, for the input the session is used with.
//!
//! `denial_look_gpui::ui_font` sets the theme, where an app takes a look on
//! the thread that draws, so no frame mixes two themes. Reading one is a load
//! of a pointer.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicPtr, Ordering};

use crate::theme::{DENIAL, Input, Metric, Theme};

static THEME: AtomicPtr<Theme> = AtomicPtr::new(std::ptr::null_mut());

/// The app is drawn with `theme` from its next frame on. What it measured
/// with the one before, as a list's rows, it must measure again.
pub fn set_theme(theme: &'static Theme) {
    THEME.store(std::ptr::from_ref(theme).cast_mut(), Ordering::Release);
}

/// [`set_theme`] for the first look an app loads, so what it works out before
/// its first frame is the theme's too.
pub(crate) fn set_first_theme(theme: &'static Theme) {
    let theme = std::ptr::from_ref(theme).cast_mut();
    let none = std::ptr::null_mut();
    let _ = THEME.compare_exchange(none, theme, Ordering::AcqRel, Ordering::Relaxed);
}

/// The theme the app is drawn with: Denial's own until one is set.
pub fn theme() -> &'static Theme {
    // SAFETY: only `set_theme` stores a pointer here, from a reference that
    // lives as long as the process and is never written through.
    unsafe { THEME.load(Ordering::Acquire).as_ref() }.unwrap_or(&DENIAL)
}

/// What the session is used with: a finger where Denial's shell is the
/// phone's, else a pointer.
pub fn session_input() -> Input {
    static INPUT: OnceLock<Input> = OnceLock::new();
    *INPUT.get_or_init(|| match std::env::var("DENIAL_SHELL_PROFILE") {
        Ok(profile) if profile == "mobile" => Input::Touch,
        _ => Input::Pointer,
    })
}

fn role(role: impl FnOnce(&Theme) -> Metric) -> f32 {
    role(theme()).at(session_input())
}

/// Between floating groups and islands, and from them to the window's edge.
pub fn gutter() -> f32 {
    role(|theme| theme.space.gutter)
}

/// From a screen's content to the window's left and right edges.
pub fn content_edge() -> f32 {
    role(|theme| theme.space.edge)
}

/// Between two islands or cards on a screen, and under its top group.
pub fn island_gap() -> f32 {
    role(|theme| theme.space.group_gap)
}

/// The height of a screen's top or bottom glass group.
pub fn group_height() -> f32 {
    role(|theme| theme.sizes.bar)
}

/// The smallest control to touch, or to hit with a pointer.
pub fn touch_size() -> f32 {
    role(|theme| theme.sizes.target)
}

/// The composer field: as high as its Send where the theme sizes its parts.
pub fn composer_height() -> f32 {
    match theme().parts.roles {
        true => touch_size(),
        false => crate::mobile::COMPOSER_HEIGHT,
    }
}

/// The corner of a shape set `inset` into a container with the corner
/// `container` ([`crate::Look::nested`]).
pub fn nested_radius(container: f32, inset: f32) -> f32 {
    theme().radii.nested(container, inset)
}
