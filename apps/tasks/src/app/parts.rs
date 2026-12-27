//! Pieces every screen draws with, each from its upstream source: Calls' and
//! Packages' buttons, Packages' tile, Settings' panel, the mock-up's meter.
use super::*;
use gpui::{AnimationExt, Svg, Transformation, radians};

/// An icon in a button: Calls' and Packages' `ICON`.
pub(super) const ICON: f32 = 22.;
/// A panel inside a sheet sits this far from its edges and from the next
/// one: Settings' `CARD_INSET`.
pub(super) const CARD_INSET: f32 = 8.;
/// Settings' `PANEL_FILL`: a panel inside a card, over the card's fill.
const PANEL_FILL: f32 = 0.05;
/// A text's distance from its line box's middle to its baseline, per unit of
/// size, in the phone's fonts (ascent less descent, halved).
const BASELINE: f32 = 0.346;

/// The line box a text of `size` takes, on the scale the mock-up uses.
pub(super) fn line(size: f32) -> f32 {
    match size as u32 {
        ..=11 => 14.,
        12 => 16.,
        13 => 18.,
        14..=16 => 20.,
        17 => 22.,
        18..=20 => 24.,
        _ => (size * 1.23).round(),
    }
}
/// The line box that puts a text of `size` on the baseline of a text of
/// `beside` in a line box of `beside_line`, both starting at the same top.
pub(super) fn on_baseline(size: f32, beside: f32, beside_line: f32) -> f32 {
    beside_line + 2. * BASELINE * (beside - size)
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Fill {
    Control,
    Pressed,
    Accent,
    Destructive,
}

impl Tasks {
    pub(super) fn pressed(&self) -> gpui::Hsla {
        color(self.look.palette.foreground, denial_look::PRESSED_FILL)
    }
    pub(super) fn hover(&self) -> gpui::Hsla {
        color(self.look.palette.foreground, denial_look::HOVER_FILL)
    }
    pub(super) fn separator(&self) -> gpui::Hsla {
        color(
            self.look.palette.separator,
            self.look.palette.separator_alpha,
        )
    }
    /// Text of `size` in its line box, in the foreground colour.
    pub(super) fn text(&self, text: impl Into<gpui::SharedString>, size: f32) -> Div {
        div()
            .text_size(px(size))
            .line_height(px(line(size)))
            .child(text.into())
    }
    /// An icon in a box one line high, so it centres on the first line of the
    /// text beside it however that text wraps.
    pub(super) fn line_icon(&self, glyph: Icon, size: f32, line: f32, ink: gpui::Hsla) -> Div {
        div()
            .flex_none()
            .h(px(line))
            .flex()
            .items_center()
            .child(icon(glyph, px(size), ink))
    }
    /// The chevron turned to point down, or up.
    pub(super) fn chevron(&self, down: bool, size: f32, ink: gpui::Hsla) -> Svg {
        let quarter = std::f32::consts::FRAC_PI_2;
        icon(Icon::Chevron, px(size), ink).with_transformation(Transformation::rotate(radians(
            if down { quarter } else { -quarter },
        )))
    }
    /// An icon button a touch across (Calls' and Packages' `button`).
    pub(super) fn icon_button(
        &self,
        id: impl Into<gpui::ElementId>,
        glyph: Icon,
        cx: &mut Cx,
        action: impl Fn(&mut Self, &mut Window, &mut Cx) + 'static,
    ) -> Button {
        self.button(id, cx, action)
            .size(px(TOUCH))
            .child(icon(glyph, px(ICON), self.ink()))
    }
    /// A button with words: a touch high (36 under a pointer), the control
    /// radius, bold, on `fill`.
    pub(super) fn filled(
        &self,
        id: impl Into<gpui::ElementId>,
        fill: Fill,
        cx: &mut Cx,
        action: impl Fn(&mut Self, &mut Window, &mut Cx) + 'static,
    ) -> Button {
        let (ground, ink) = match fill {
            Fill::Control => (control_fill(&self.look), self.look.palette.foreground),
            Fill::Pressed => (self.pressed(), self.look.palette.foreground),
            Fill::Accent => (solid(self.look.accent), self.look.on_accent),
            Fill::Destructive => (
                solid(palette::DESTRUCTIVE),
                denial_look::on(palette::DESTRUCTIVE),
            ),
        };
        let pressed = match fill {
            Fill::Accent => solid(denial_look::lerp_rgb(
                self.look.accent,
                self.look.palette.foreground,
                denial_look::PRESSED_FILL,
            )),
            Fill::Destructive => solid(denial_look::lerp_rgb(
                palette::DESTRUCTIVE,
                self.look.palette.foreground,
                denial_look::PRESSED_FILL,
            )),
            _ => self.pressed(),
        };
        let pointer = self.p.mouse;
        self.pressable(id, cx, action)
            .h(px(if pointer { 36. } else { TOUCH }))
            .px(px(if pointer { 16. } else { 18. }))
            .gap(px(8.))
            .bg(ground)
            .active(move |s| s.bg(pressed))
            .text_color(solid(ink))
            .text_size(px(if pointer { 14. } else { 16. }))
            .font_weight(FontWeight::BOLD)
            .whitespace_nowrap()
    }
    /// A text action: accent text, bold, with a touch-high hit area around
    /// its words (Settings' `Kind::Action`, the mock-up's `.chip-link`).
    pub(super) fn link(
        &self,
        id: impl Into<gpui::ElementId>,
        label: &'static str,
        cx: &mut Cx,
        action: impl Fn(&mut Self, &mut Window, &mut Cx) + 'static,
    ) -> Div {
        div()
            .relative()
            .flex_none()
            .text_size(px(13.))
            .line_height(px(on_baseline(13., 15., 20.)))
            .font_weight(FontWeight::BOLD)
            .text_color(self.accent())
            .child(label)
            .child(self.hit(id, 15., 8., cx, action))
    }
    /// The hit area of a control drawn smaller than a touch: `over` more
    /// above and below it, `beside` more at each side.
    pub(super) fn hit(
        &self,
        id: impl Into<gpui::ElementId>,
        over: f32,
        beside: f32,
        cx: &mut Cx,
        action: impl Fn(&mut Self, &mut Window, &mut Cx) + 'static,
    ) -> Button {
        div()
            .id(id)
            .absolute()
            .top(px(-over))
            .bottom(px(-over))
            .left(px(-beside))
            .right(px(-beside))
            .cursor_pointer()
            .on_click(cx.listener(move |v, _, w, cx| {
                cx.stop_propagation();
                let before = v.visible();
                action(v, w, cx);
                if before != v.visible() {
                    cx.notify();
                }
            }))
    }
    /// What `draw` makes of `target`, moving there when `target` changes,
    /// on the spring Settings' controls move on (`sprung`): it settles in
    /// about 200 ms without passing its end, on Denial's duration scale.
    /// Where it first shows it is already there; reduced motion steps.
    pub(super) fn sprung(
        &self,
        id: impl Into<gpui::ElementId>,
        target: f32,
        draw: impl FnOnce(f32) -> Div + 'static,
    ) -> AnyElement {
        let scale = self.look.duration_scale;
        if scale <= 0. {
            return draw(target).into_any_element();
        }
        let spring = gpui::SpringConfig::new(900. / (scale * scale), 60. / scale, 1.);
        div()
            .with_spring(
                id,
                gpui::SpringAnimation::new(spring).to(target),
                move |_, at: f32| draw(at),
            )
            .into_any_element()
    }
    pub(super) fn hairline(&self, indent: f32) -> Div {
        div().ml(px(indent)).h(px(1.)).bg(self.separator())
    }
    /// The second surface tier inside a sheet: Settings' `panel`.
    pub(super) fn panel_fill(&self) -> gpui::Hsla {
        color(self.look.palette.foreground, PANEL_FILL)
    }
    pub(super) fn panel_radius(&self) -> gpui::Pixels {
        px(nested_radius(self.look.group_radius(), CARD_INSET))
    }
    /// What stands for a row, as Packages' `tile`: the app's icon; an app
    /// without one, its initial on its own colour; anything that is not an
    /// app, a glyph on the control fill.
    pub(super) fn tile(&self, k: &Key, side: f32) -> Div {
        self.tile_of(self.m.group(k), side)
    }
    /// The tile of `group`, which the model may no longer hold.
    pub(super) fn tile_of(&self, group: Option<&denial_procs::Group>, side: f32) -> Div {
        let radius = px(side * 0.24);
        let tile = div()
            .flex_none()
            .size(px(side))
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius);
        let Some(g) = group else {
            return tile;
        };
        if let Some(path) = &g.icon {
            return tile.child(
                gpui::img(path.clone())
                    .size_full()
                    .rounded(radius)
                    .object_fit(gpui::ObjectFit::Contain),
            );
        }
        if let Some(glyph) = service_glyph(g) {
            return self.glyph_tile(glyph, side);
        }
        let fill = palette::avatar(g.app_id.as_ref().unwrap_or(&g.name));
        let mut tile = tile
            .bg(solid(fill))
            .text_color(solid(denial_look::on(fill)))
            .font_weight(FontWeight::BOLD)
            .text_size(px(side * 0.42))
            .line_height(px(side * 0.42))
            .child(
                g.name
                    .chars()
                    .find(|c| c.is_alphanumeric())
                    .map(|c| c.to_uppercase().collect::<String>())
                    .unwrap_or_default(),
            );
        if side >= 32. && matches!(g.kind, Kind::Game | Kind::Android) {
            tile = tile.relative().child(
                div()
                    .absolute()
                    .bottom(px(-4.))
                    .right(px(-4.))
                    .size(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(color(self.look.palette.glass, self.look.chip_alpha()))
                    .border(px(floating::EDGE_WIDTH))
                    .border_color(color(
                        self.look.palette.foreground,
                        self.look.palette.edge_alpha,
                    ))
                    .child(icon(
                        if g.kind == Kind::Game {
                            Icon::Gamepad
                        } else {
                            Icon::Android
                        },
                        px(11.),
                        self.ink(),
                    )),
            );
        }
        tile
    }
    /// A glyph on a square of the control fill (Settings' `tile`).
    pub(super) fn glyph_tile(&self, glyph: Icon, side: f32) -> Div {
        div()
            .flex_none()
            .size(px(side))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(side * 0.24))
            .bg(control_fill(&self.look))
            .child(icon(glyph, px((side * 0.58).round()), self.ink()))
    }
}

/// The glyph of a row that is not an app: by what the sampler calls the
/// group, else by its kind.
fn service_glyph(g: &denial_procs::Group) -> Option<Icon> {
    if g.id == ANDROID_SYSTEM {
        return Some(Icon::Android);
    }
    if !matches!(g.kind, Kind::System | Kind::Background) {
        return None;
    }
    let unit = g.unit.as_deref().unwrap_or_default();
    Some(match g.name.as_str() {
        "Korri" => Icon::Gamepad,
        "Denial" => Icon::Device,
        "Droidloom" => Icon::Android,
        "Kernel threads" => Icon::Computer,
        "Syncthing" => Icon::Flip,
        _ if unit.starts_with("user@") => Icon::Person,
        _ if unit.contains("pipewire") || unit.contains("wireplumber") => Icon::Speaker,
        _ if unit.contains("Network") || unit.contains("tailscale") || unit.contains("iwd") => {
            Icon::Network
        }
        _ if unit.contains("Modem") => Icon::Phone,
        _ if unit.contains("journal") || unit.contains("nix-daemon") => Icon::Storage,
        _ => Icon::Settings,
    })
}
