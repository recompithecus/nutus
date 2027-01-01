//! Shared Islands UI primitives used across Clock screens.

use denial_look::mobile::{content_edge, touch_size};
use denial_look::{Look, floating, lerp, lerp_rgb, palette};
use denial_look_gpui::parts::{
    action as action_fill, detail_ink, highlight, ink_on, mark_fill, secondary as secondary_fill, secondary_ground,
    switch_on, text, weight,
};
use denial_look_gpui::{panel_fill, 
    Icon, color, control, control_radius, hover_fill, icon, pressed_fill, solid,
};
use gpui::{
    AnimationExt, AnyElement, ClickEvent, Context, Div, ElementId, FontWeight, Hsla,
    SpringAnimation, SpringConfig, Stateful, Window, div, prelude::*, px,
};

use crate::draw::Ink;

pub fn ink(look: &Look) -> Ink {
    Ink {
        foreground: solid(look.palette.foreground),
        secondary: solid(look.palette.secondary),
        control: panel_fill(look),
        accent: mark_fill(look),
    }
}

/// What explains the words over it.
pub fn secondary(look: &Look) -> Hsla {
    detail_ink(look)
}

/// The fill and the ink of a button in `tone`.
fn tone_colors(look: &Look, tone: ButtonTone) -> (Hsla, Hsla) {
    match tone {
        ButtonTone::Control => (control(look).bare(), control(look).ink()),
        ButtonTone::Action => {
            let fill = action_fill(look);
            (solid(fill), solid(ink_on(look, fill)))
        }
        ButtonTone::Secondary => {
            let (fill, ink) = secondary_fill(look);
            (fill, solid(ink))
        }
        ButtonTone::Destructive => (solid(palette::DESTRUCTIVE), solid(0xFFFFFF)),
        ButtonTone::Clear => (color(0x000000, 0.0), solid(look.palette.foreground)),
    }
}

/// The column beside a wide screen's list, `width` across, with its card. It
/// scrolls, since the card can be taller than what a phone turned on its side
/// leaves, and reaches past the column on both sides, so it clips no shadow.
pub fn side_column(
    id: &'static str,
    width: f32,
    top_pad: f32,
    bottom_pad: f32,
    card: Div,
) -> Stateful<Div> {
    const REACH: f32 = 2.0 * floating::SHADOW_BLUR;
    div()
        .id(id)
        .flex_none()
        .mx(px(-REACH))
        .px(px(REACH))
        .overflow_y_scroll()
        .child(
            div()
                .w(px(width))
                .pt(px(top_pad))
                .pb(px(bottom_pad))
                .pl(px(content_edge()))
                .child(card),
        )
}

pub fn spring_config(look: &Look) -> Option<SpringConfig> {
    denial_look_gpui::motion::spring_control(look)
}

/// Applies pointer hover fill only in wide (desktop) mode; touchscreens avoid
/// sticky hover states. `element` gets its children after this.
pub fn hoverable(element: Stateful<Div>, look: &Look, wide: bool) -> Stateful<Div> {
    if look.theme.parts.roles {
        return highlight(look, element.cursor_pointer(), wide);
    }
    let hover = hover_fill(look);
    let pressed = pressed_fill(look);
    element
        .cursor_pointer()
        .when(wide, |el| el.hover(move |s| s.bg(hover)))
        .active(move |s| s.bg(pressed))
}

/// The width of a [`toggle`]'s track.
pub fn switch_width(wide: bool) -> f32 {
    if wide { 44.0 } else { 50.0 }
}

/// Spring-animated toggle switch matching Denial Settings.
pub fn toggle<V: 'static>(
    id: impl Into<ElementId>,
    look: &Look,
    on: bool,
    wide: bool,
    cx: &mut Context<V>,
    action: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    let id = id.into();
    let track_w = switch_width(wide);
    let (track_h, pad) = (if wide { 26.0f32 } else { 30.0f32 }, 3.0f32);
    let knob = track_h - 2.0 * pad;
    let travel = track_w - track_h;
    let (accent, on_accent) = switch_on(look);
    let fg = control(look).reads(look.palette.foreground);
    let track = control(look).bare();
    let target = if on { 1.0 } else { 0.0 };

    let draw_switch = move |t: f32| {
        let t = t.clamp(0.0, 1.0);
        let track_bg = if t <= 0.01 {
            track
        } else {
            let a = track.to_rgb();
            let b = solid(accent).to_rgb();
            gpui::Rgba {
                r: lerp(a.r, b.r, t),
                g: lerp(a.g, b.g, t),
                b: lerp(a.b, b.b, t),
                a: lerp(a.a, b.a, t),
            }
            .into()
        };
        let knob_rgb = lerp_rgb(fg, on_accent, t);
        div()
            .w(px(track_w))
            .h(px(track_h))
            .rounded_full()
            .bg(track_bg)
            .relative()
            .child(
                div()
                    .absolute()
                    .top(px(pad))
                    .left(px(pad + travel * t))
                    .size(px(knob))
                    .rounded_full()
                    .bg(solid(knob_rgb)),
            )
    };

    let inner: AnyElement = match spring_config(look) {
        None => draw_switch(target).into_any_element(),
        Some(spring) => div()
            .with_spring(
                (id.clone(), "spring"),
                SpringAnimation::new(spring).to(target),
                move |_, t: f32| draw_switch(t),
            )
            .into_any_element(),
    };

    div()
        .id(id)
        .flex_none()
        .min_w(px(touch_size()))
        .min_h(px(touch_size()))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            action(view, window, cx);
        }))
        .child(inner)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonTone {
    Control,
    /// The button that starts what the screen is for.
    Action,
    /// Beside it, the one that leaves things as they are.
    Secondary,
    Destructive,
    Clear,
}

impl ButtonTone {
    /// Its fill while it is lit: `own`, or a shade its ink reads on.
    fn lit(self, look: &Look, own: Hsla) -> Hsla {
        match self {
            Self::Control => control(look).lit(own),
            Self::Secondary => secondary_ground(look).lit(own),
            _ => own,
        }
    }

    /// Whether the press shows as a fill over it, not as a dimmed button.
    fn quiet(self) -> bool {
        matches!(self, Self::Control | Self::Clear | Self::Secondary)
    }
}

/// Tactile button with text label.
#[allow(clippy::too_many_arguments)]
pub fn text_button<V: 'static>(
    id: impl Into<ElementId>,
    look: &Look,
    label: impl Into<gpui::SharedString>,
    tone: ButtonTone,
    enabled: bool,
    wide: bool,
    cx: &mut Context<V>,
    action: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    let (bg, fg) = tone_colors(look, tone);
    let h = if wide { 38.0 } else { touch_size() };
    let mut btn = div()
        .id(id)
        .flex_none()
        .h(px(h))
        .px(px(16.))
        .rounded(control_radius(look))
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .text_size(text(look, 14.))
        .font_weight(weight(look, FontWeight::SEMIBOLD))
        .text_color(fg)
        .when(!enabled, |el| el.opacity(0.4))
        .child(label.into());

    if enabled {
        let pressed = tone.lit(look, pressed_fill(look));
        btn = btn
            .cursor_pointer()
            .when(
                wide && tone.quiet(),
                |el| {
                    let hover = tone.lit(look, hover_fill(look));
                    el.hover(move |s| s.bg(hover))
                },
            )
            .active(move |s| {
                if tone.quiet() {
                    s.bg(pressed)
                } else {
                    s.opacity(0.84)
                }
            })
            .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                action(view, window, cx);
            }));
    }
    btn
}

pub fn render_glyph(glyph: Icon, size: f32, col: Hsla) -> AnyElement {
    icon(glyph, px(size), col).into_any_element()
}

/// Square / round icon button sized for comfortable touch targets.
#[allow(clippy::too_many_arguments)]
pub fn icon_button<V: 'static>(
    id: impl Into<ElementId>,
    look: &Look,
    glyph: Icon,
    tone: ButtonTone,
    round: bool,
    wide: bool,
    cx: &mut Context<V>,
    action: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    let size = if wide { 40.0 } else { touch_size() };
    let (bg, fg) = tone_colors(look, tone);
    let btn = div()
        .id(id)
        .flex_none()
        .size(px(size))
        .when(round, |el| el.rounded_full())
        .when(!round, |el| el.rounded(control_radius(look)))
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .child(render_glyph(glyph, 20.0, fg));

    let pressed = tone.lit(look, pressed_fill(look));
    btn.cursor_pointer()
        .when(
            wide && tone.quiet(),
            |el| {
                let hover = tone.lit(look, hover_fill(look));
                el.hover(move |s| s.bg(hover))
            },
        )
        .active(move |s| {
            if tone.quiet() {
                s.bg(pressed)
            } else {
                s.opacity(0.84)
            }
        })
        .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            action(view, window, cx);
        }))
}
