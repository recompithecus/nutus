//! Denial's mobile materials as GPUI elements: islands, glass groups and
//! chips with the fills, edges and shadows of docs/MOBILE_APP_MATERIALS.md,
//! and the text field, icons and virtual island list the apps share. The
//! values come from `denial-look`; this crate only builds elements from
//! them.

mod fonts;
mod ground;
mod icons;
pub mod input;
mod list;
pub mod motion;
pub mod parts;
#[doc(hidden)]
pub mod reach;
mod scroll_bar;
pub mod sheet;

use denial_look::theme::{Fill, Surfaces};
use denial_look::{Look, floating, mobile};
use gpui::{BoxShadow, Div, Hsla, Pixels, Styled, div, point, prelude::*, px, relative, rgba};

pub use fonts::{Faces, package_faces, trusted, trusted_font, ui_font};
pub use ground::{Ground, Grounded, control, quieter, tint};
pub use icons::{Assets, Icon, built_in_icons, icon};
pub use list::{
    Column, Item, OVERDRAW, Segment, grid_row, grid_rows, grow_count, island_column, island_list,
    keep_count, keep_count_of, list_state, remeasure,
};
pub use scroll_bar::{ScrollBar, Scrolled, scroll_bar};

/// Lays the app's windows out at Denial's app size
/// ([`denial_look::app_zoom`]) for what they are. Call it before the app
/// opens its first window, and never `gpui::set_app_zoom` directly.
pub fn zoom_app(surface: denial_look::Surface) {
    gpui::set_app_zoom(denial_look::app_zoom(surface));
}

/// On a phone, lays `window` out under Denial's status bar: the window
/// reaches the screen's top, its top group sits below the bar, and what
/// scrolls passes under both. Call it while building the window's root
/// view, before its first frame. Returns the bar's height now, 0 where the
/// window stays below it, and a subscription that keeps `top(view)` at
/// the bar's height and notifies when it changes.
pub fn under_status_bar<V: 'static>(
    window: &mut gpui::Window,
    cx: &mut gpui::Context<V>,
    top: fn(&mut V) -> &mut f32,
) -> (f32, Option<gpui::Subscription>) {
    if !window.handle_system_insets() {
        return (0.0, None);
    }
    let subscription = cx.observe_system_insets(window, move |view, window, cx| {
        let height = f32::from(window.system_insets().top);
        let top = top(view);
        if *top != height {
            *top = height;
            cx.notify();
        }
    });
    (f32::from(window.system_insets().top), Some(subscription))
}

/// What a wide layout leaves free at the bottom of `window` beside its own
/// margins: the gesture zone where Denial's home pill lies over the window, on
/// a tablet or a phone turned on its side, and nothing on a desktop. Narrow
/// layouts leave `mobile::GESTURE_INSET` free everywhere. Read it while
/// rendering: the window draws again when the bars change.
pub fn gesture_zone(window: &gpui::Window) -> f32 {
    if window.system_insets().bottom > px(0.) {
        mobile::GESTURE_INSET
    } else {
        0.0
    }
}

/// `text` in the app's language, when the app translates it
/// (`denial_look::words`); other text, as a network's name, as it is.
pub fn say(text: impl Into<gpui::SharedString>) -> gpui::SharedString {
    let text = text.into();
    match denial_look::words::translate(&text) {
        Some(translated) => translated.into(),
        None => text,
    }
}

pub fn color(rgb: u32, alpha: f32) -> Hsla {
    rgba((rgb << 8) | (alpha.clamp(0.0, 1.0) * 255.0).round() as u32).into()
}

pub fn solid(rgb: u32) -> Hsla {
    color(rgb, 1.0)
}

/// The window backing everything else floats on.
pub fn backing(look: &Look) -> Hsla {
    let (rgb, alpha) = look.backing();
    color(rgb, alpha)
}

/// Whether the theme tells things in flow apart by their tone alone, on
/// opaque surfaces: no glass, no edge, no shadow but under what floats.
pub(crate) fn flat(look: &Look) -> bool {
    look.surfaces == Some(Surfaces::Opaque) && !look.theme.elevation.island_shadow
}

/// The floating shadow of groups and lone islands.
pub fn shadow(look: &Look) -> Vec<BoxShadow> {
    let shadow = &look.theme.elevation.floating;
    let input = denial_look::session_input();
    vec![BoxShadow {
        color: color(0x000000, look.palette.shadow_alpha),
        offset: point(px(0.), px(shadow.offset.at(input))),
        blur_radius: px(shadow.blur.at(input)),
        spread_radius: px(0.),
        inset: false,
    }]
}

/// The shadow of an island lifted by a long press, `t` of the way up from no
/// shadow, as in a run.
pub fn lifted(t: f32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: color(0x000000, floating::LIFT_SHADOW_ALPHA * t),
        offset: point(px(0.), px(floating::LIFT_SHADOW_OFFSET_Y * t)),
        blur_radius: px(floating::LIFT_SHADOW_BLUR * t),
        spread_radius: px(0.),
        inset: false,
    }]
}

/// An island's fill: the smoke glass of `Look::island_fill`, or opaque
/// raised in an opaque window.
pub fn island_fill(look: &Look) -> Hsla {
    let (rgb, alpha) = look.island_fill();
    color(rgb, alpha)
}

/// An island's edge: the floating edge on smoke glass, as groups have it;
/// on an opaque island only in the light appearance.
pub fn island_edge(look: &Look) -> Option<Hsla> {
    let alpha = if look.island_fill().1 < 1.0 {
        look.palette.edge_alpha
    } else {
        look.palette.island_edge_alpha
    };
    (alpha > 0.0).then(|| color(look.palette.foreground, alpha))
}

/// An island in a run of three or more, such as a bubble or a conversation:
/// smoke, the group radius and the island edge. Runs drop the shadow;
/// twenty of them would read as dirt on the frost.
pub fn island_run(look: &Look) -> Div {
    let island = div().bg(island_fill(look)).rounded(px(look.group_radius()));
    match island_edge(look) {
        Some(edge) => island.border(px(floating::EDGE_WIDTH)).border_color(edge),
        None => island,
    }
}

/// An island on its own: a run's island with the floating shadow, where
/// the theme lifts islands; without it, told apart by its fill alone.
pub fn island(look: &Look) -> Div {
    if look.theme.elevation.island_shadow {
        island_run(look).shadow(shadow(look))
    } else {
        island_run(look)
    }
}

/// A dialog or a sheet: an island on its own over the backdrop blur, as
/// glass groups are, since the screen reads through smoke islands. It takes
/// every touch over it, so a drag on its list never scrolls the screen
/// under it. Put it on a [`modal_layer`].
pub fn modal_island(look: &Look) -> Div {
    if flat(look) {
        return parts::menu(look);
    }
    island(look)
        .backdrop_blur(px(floating::BACKDROP_BLUR))
        .occlude()
}

/// A sheet that slides in from the window's bottom edge: a modal island
/// anchored to that edge, the whole width, its top corners rounded and its
/// edge only along the top. It runs under the gesture zone, so what it
/// shows keeps `mobile::GESTURE_INSET` clear at its bottom. Put it on a
/// [`modal_layer`] with its content at the bottom; [`sheet`] slides it in
/// and out and lets a finger drag it away by its grab handle.
pub fn modal_sheet(look: &Look) -> Div {
    if flat(look) {
        let palette = &look.palette;
        return div()
            .bg(solid(palette.panel))
            .rounded_t(px(look.group_radius()))
            .border_t(px(look.theme.elevation.hairline))
            .border_color(color(palette.separator, palette.separator_alpha))
            .shadow(shadow(look))
            .occlude();
    }
    let sheet = div()
        .bg(island_fill(look))
        .rounded_t(px(look.group_radius()))
        .shadow(shadow(look))
        .backdrop_blur(px(floating::BACKDROP_BLUR))
        .occlude();
    match island_edge(look) {
        Some(edge) => sheet.border_t(px(floating::EDGE_WIDTH)).border_color(edge),
        None => sheet,
    }
}

/// What a dialog or a sheet rides on: the whole window, dimmed by `dim`
/// (`motion::DIM_ALPHA` when shown), taking every touch, so nothing under
/// it scrolls or answers while it is up.
pub fn modal_layer(dim: f32) -> Div {
    div()
        .absolute()
        .inset_0()
        .occlude()
        .bg(color(0x000000, dim))
}

/// The fill of what stays in place while content scrolls under it, over
/// the backdrop blur: a tab bar, a text field, its Send. The glass groups'
/// tint, smoke whatever islands are, so a lit pane under it never turns
/// it milky; opaque raised in an opaque window.
pub fn bar_fill(look: &Look) -> Hsla {
    if look.window_alpha >= 1.0 {
        island_fill(look)
    } else {
        color(look.palette.glass, look.group_alpha())
    }
}

/// A run's island over the backdrop blur, for what stays in place while
/// content scrolls under it: a text field, its Send, a bar.
pub fn glass_island(look: &Look) -> Div {
    island_run(look)
        .bg(bar_fill(look))
        .backdrop_blur(px(floating::BACKDROP_BLUR))
}

/// A glass group for navigation and commands that stay in place: the glass
/// tint, never below the group floor, over the backdrop blur, with the
/// floating edge and shadow. It takes the touches over content scrolling
/// under it.
pub fn glass_group(look: &Look) -> Div {
    if flat(look) {
        return island_run(look).occlude();
    }
    div()
        .occlude()
        .backdrop_blur(px(floating::BACKDROP_BLUR))
        .bg(color(look.palette.glass, look.group_alpha()))
        .rounded(px(look.group_radius()))
        .border(px(floating::EDGE_WIDTH))
        .border_color(color(look.palette.foreground, look.palette.edge_alpha))
        .shadow(shadow(look))
}

/// What a chip is filled with, and the inks that read on it.
pub fn chip_ground(look: &Look) -> Ground {
    match flat(look) {
        true => Ground::tinted(look, look.palette.raised, 1.0),
        false => Ground::tinted(look, look.palette.glass, look.chip_alpha()),
    }
}

/// A chip: one short line about what is around it, on a fully round pill of
/// glass tint never below the chip floor. Its text is the foreground; what else
/// is on it, as a warning in the error's colour, takes its ink of
/// [`chip_ground`].
pub fn chip(look: &Look) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(11.))
        .py(px(3.))
        .rounded_full()
        .grounded(chip_ground(look))
        .border(px(floating::EDGE_WIDTH))
        .border_color(color(look.palette.foreground, look.palette.edge_alpha))
        .text_size(parts::text(look, mobile::CHIP_TEXT))
        .line_height(relative(1.3))
        .whitespace_nowrap()
}

/// The fill of a control inside an island or group, as the theme draws
/// it: in Denial's own look the foreground, faint, so it takes the tint of
/// what it sits on. Apps take it with the inks that read on it, [`control`].
pub fn control_fill(look: &Look) -> Hsla {
    fill(look, look.theme.states.control)
}

/// A control's fill for what holds rows or parts with inks of their own, as
/// an opened card's panel does: thinned until they read.
pub fn panel_fill(look: &Look) -> Hsla {
    ground::under_words(look, look.theme.states.control)
}

/// `veil` over something filled with `rgb`, `share` of it, with the
/// foreground written on it.
pub fn veiled(look: &Look, rgb: u32, share: f32) -> Hsla {
    let foreground = look.palette.foreground;
    let (veil, alpha) = look.theme.states.veil.resolve(&look.palette, look.accent);
    let over = |alpha| denial_look::lerp_rgb(rgb, veil, alpha);
    let reads = |alpha| denial_look::contrast(foreground, over(alpha)) >= denial_look::READS;
    solid(over(ground::thinned(alpha * share, 0.0, reads)))
}

/// The fill of something under the finger, over whatever it is on: never so
/// strong that a row's words are lost on it.
pub fn pressed_fill(look: &Look) -> Hsla {
    ground::under_words(look, look.theme.states.pressed)
}

/// The fill of something under the pointer.
pub fn hover_fill(look: &Look) -> Hsla {
    ground::under_words(look, look.theme.states.hover)
}

/// The fill of the shown page's row in a list, which always shows.
pub fn selected_fill(look: &Look) -> Hsla {
    ground::selected(look)
}

/// The fill of that row while it is under the finger, which leaves it marked.
pub fn selected_pressed_fill(look: &Look) -> Hsla {
    ground::selected_pressed(look, pressed_fill(look))
}

/// The fill of a pressed option in a floating panel.
pub fn veil_fill(look: &Look) -> Hsla {
    ground::under_words(look, look.theme.states.veil)
}

/// A thing filled with `rgb`, such as an accent button, under the finger.
pub fn pressed_on(look: &Look, rgb: u32) -> Hsla {
    solid(on_fill(look, look.theme.states.pressed, rgb))
}

/// The same under the pointer.
pub fn hover_on(look: &Look, rgb: u32) -> Hsla {
    solid(on_fill(look, look.theme.states.hover, rgb))
}

/// `rgb` in the state `fill` draws: ink goes over it; a tier or none would
/// take the colour away, so the panel's veil goes over it instead.
fn on_fill(look: &Look, fill: Fill, rgb: u32) -> u32 {
    let ink = |fill: Fill| match fill {
        Fill::Ink(alpha) => Some(alpha),
        _ => None,
    };
    let alpha = ink(fill).or_else(|| ink(look.theme.states.veil));
    let foreground = look.palette.foreground;
    let words = parts::ink_on(look, rgb);
    let over = |alpha| denial_look::lerp_rgb(rgb, foreground, alpha);
    let reads = |alpha| denial_look::contrast(words, over(alpha)) >= denial_look::READS;
    // Denial's own is as it is.
    let least = match look.theme.id == denial_look::theme::DENIAL.id {
        true => denial_look::FAINT_PRESS,
        false => 0.0,
    };
    over(ground::thinned(alpha.unwrap_or(0.0), least, reads))
}

/// A state's fill from the theme, in the look's palette.
pub fn fill(look: &Look, fill: Fill) -> Hsla {
    let (rgb, alpha) = fill.resolve(&look.palette, look.accent);
    color(rgb, alpha)
}

/// Radius of a control inset by the gutter inside an island or group.
pub fn control_radius(look: &Look) -> Pixels {
    px(look.nested(look.group_radius(), denial_look::gutter()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use denial_look::{CONTROL_FILL, HOVER_FILL, PRESSED_FILL, lerp_rgb, theme::Tier};

    #[test]
    fn denial_s_state_fills_are_the_ink_they_were() {
        let look = Look::from_settings(&Default::default());
        let ink = look.palette.foreground;
        assert_eq!(pressed_fill(&look), color(ink, PRESSED_FILL));
        assert_eq!(hover_fill(&look), color(ink, HOVER_FILL));
        assert_eq!(control_fill(&look), color(ink, CONTROL_FILL));
        let pressed = lerp_rgb(look.accent, ink, PRESSED_FILL);
        assert_eq!(pressed_on(&look, look.accent), solid(pressed));
        let hover = lerp_rgb(look.accent, ink, HOVER_FILL);
        assert_eq!(hover_on(&look, look.accent), solid(hover));
    }

    #[test]
    fn a_theme_that_presses_with_a_tier_keeps_a_button_s_colour() {
        let look = Look::from_settings(&Default::default());
        let ink = look.palette.foreground;
        let tier = on_fill(&look, Fill::Tier(Tier::Control), 0xAA0000);
        assert_eq!(tier, lerp_rgb(0xAA0000, ink, PRESSED_FILL));
    }
}
