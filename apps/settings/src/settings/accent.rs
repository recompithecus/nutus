//! The accent colour: one row on Wallpaper and style whose value is a dot
//! of the colour and its name, a menu of every colour with a dot each, and
//! the Custom page: a preview of the three places the accent shows, the
//! contrast it reaches, Hue and Strength sliders whose rails show the
//! colour, and its hex value. Everything takes the colour at once; Denial
//! keeps it when the finger lets go. It writes `appearance.accentSource`
//! and `appearance.customAccentColor`, as the rows it replaces did.
//!
//! While the theme in use suggests an accent, the menu offers it second, as
//! "<Name>'s accent" (`accentSource` `theme`). Under a theme that suggests none
//! that source gives the custom colour, and the row and the menu name that
//! colour; the source is kept, for the next theme that suggests one.

use std::rc::Rc;

use denial_look::words::fill;
use denial_look::{contrast, from_hsl, to_hsl};
use denial_look_gpui::{Icon, icon, solid};
use gpui::{
    Context, Div, ElementId, Focusable, Radians, SharedString, Stateful, Transformation, Window,
    div, linear_color_stop, linear_gradient, prelude::*, px, relative,
};
use serde_json::json;

use super::page::OnSlide;
use super::{Dialog, Layer, Screen, Settings};
use crate::catalog::Item;
use crate::denial;

/// The colour Denial keeps for a custom accent before one is chosen.
const FALLBACK: u32 = 0x6B3F73;
/// The lightness the Hue and Strength rails are drawn at: light enough to
/// read on the dark tiers.
const RAIL_LIGHTNESS: f32 = 0.78;
/// The hue rail's stops: a sixth of the wheel each.
const HUE_STOPS: usize = 6;

/// The accent colours the theme offers ([`denial_look::Theme::accents`]):
/// each its name and ARGB.
pub(super) type Presets = &'static [(&'static str, u32)];

/// What the menu has besides From wallpaper and Custom: whether the theme in
/// use suggests an accent, and its presets.
#[derive(Clone, Copy)]
pub(super) struct Offer {
    pub(super) suggested: bool,
    pub(super) presets: Presets,
}

impl Offer {
    /// How many entries come before the presets.
    fn before(self) -> usize {
        1 + usize::from(self.suggested)
    }
}

/// Where the accent comes from, as its menu lists it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AccentChoice {
    Wallpaper,
    /// What the theme in use suggests.
    Theme,
    Preset(usize),
    Custom,
}

impl AccentChoice {
    /// Its place in the menu: From wallpaper, the theme's where it
    /// suggests one, the presets, Custom.
    pub(super) fn index(self, offer: Offer) -> usize {
        match self {
            AccentChoice::Wallpaper => 0,
            AccentChoice::Theme => 1,
            AccentChoice::Preset(ix) => offer.before() + ix,
            AccentChoice::Custom => offer.before() + offer.presets.len(),
        }
    }

    pub(super) fn at(index: usize, offer: Offer) -> Self {
        let before = offer.before();
        match index {
            0 => AccentChoice::Wallpaper,
            ix if ix < before => AccentChoice::Theme,
            ix if ix < before + offer.presets.len() => AccentChoice::Preset(ix - before),
            _ => AccentChoice::Custom,
        }
    }

    /// What Denial keeps, `custom` as its custom colour (ARGB).
    pub(super) fn from_kept(source: Option<&str>, custom: Option<u64>, offer: Offer) -> Self {
        match source {
            Some("theme") if offer.suggested => return AccentChoice::Theme,
            // With no suggestion Denial takes the custom colour, or the
            // wallpaper's where there is none.
            Some("theme") if custom.is_none() => return AccentChoice::Wallpaper,
            Some("custom" | "theme") => {}
            _ => return AccentChoice::Wallpaper,
        }
        custom
            .and_then(|argb| {
                offer
                    .presets
                    .iter()
                    .position(|&(_, kept)| u64::from(kept) == argb)
            })
            .map_or(AccentChoice::Custom, AccentChoice::Preset)
    }
}

impl Settings {
    /// The accent colours the look's theme offers.
    pub(super) fn accents(&self) -> Presets {
        self.look.theme.accents
    }

    pub(super) fn accent_offer(&self) -> Offer {
        Offer {
            suggested: self.look.suggested_accent.is_some(),
            presets: self.accents(),
        }
    }

    /// What the theme's own accent is called.
    fn theme_accent_name(&self) -> SharedString {
        fill("{name}'s accent", &[("name", &self.theme_name())]).into()
    }

    pub(super) fn accent_choice(&self) -> AccentChoice {
        AccentChoice::from_kept(
            self.kept("appearance.accentSource")
                .and_then(serde_json::Value::as_str),
            self.kept("appearance.customAccentColor")
                .and_then(serde_json::Value::as_u64),
            self.accent_offer(),
        )
    }

    /// The custom colour Denial keeps, RGB.
    fn custom_accent(&self) -> u32 {
        self.kept("appearance.customAccentColor")
            .and_then(serde_json::Value::as_u64)
            .map_or(FALLBACK, |argb| (argb & 0xFF_FFFF) as u32)
    }

    /// The accent's menu: a dot of each colour beside its name.
    pub(super) fn choose_accent(&mut self, item: &'static Item, cx: &mut Context<Self>) {
        let wallpaper = match self.accent_choice() {
            AccentChoice::Wallpaper => self.look.chosen_accent,
            _ => self.look.palette.tertiary,
        };
        let offer = self.accent_offer();
        let mut options = vec![(SharedString::from("From wallpaper"), wallpaper)];
        if let Some(suggested) = self.look.suggested_accent {
            options.push((self.theme_accent_name(), suggested));
        }
        options.extend(
            offer
                .presets
                .iter()
                .map(|&(name, argb)| (SharedString::from(name), argb & 0xFF_FFFF)),
        );
        options.push(("Custom".into(), self.custom_accent()));
        self.show(
            Dialog::PickColour {
                title: item.title.into(),
                options,
                picked: self.accent_choice().index(offer),
                // What was listed, whatever the theme is by the time of the tap.
                pick: Rc::new(move |this, option, window, cx| {
                    this.pick_accent(AccentChoice::at(option, offer), offer.presets, window, cx)
                }),
            },
            cx,
        );
    }

    /// Keeps the colour picked in the menu; Custom opens its page.
    fn pick_accent(
        &mut self,
        choice: AccentChoice,
        presets: Presets,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match choice {
            AccentChoice::Wallpaper => self.change(
                "Accent colour",
                |document| denial::put(document, "appearance.accentSource", json!("wallpaper")),
                cx,
            ),
            AccentChoice::Theme => self.change(
                "Accent colour",
                |document| denial::put(document, "appearance.accentSource", json!("theme")),
                cx,
            ),
            AccentChoice::Preset(ix) => self.keep_accent(presets[ix].1 & 0xFF_FFFF, cx),
            AccentChoice::Custom => {
                self.keep_accent(self.custom_accent(), cx);
                self.open(Screen::AccentCustom, window, cx);
            }
        }
    }

    /// Denial keeps `rgb` as the custom accent.
    fn keep_accent(&mut self, rgb: u32, cx: &mut Context<Self>) {
        self.change(
            "Accent colour",
            move |document| {
                denial::put(document, "appearance.accentSource", json!("custom"));
                denial::put(
                    document,
                    "appearance.customAccentColor",
                    json!(0xFF00_0000 | rgb),
                );
            },
            cx,
        );
    }

    /// The accent row's value: the colour's name.
    pub(super) fn accent_name(&self) -> SharedString {
        let choice = self.accent_choice();
        match choice {
            AccentChoice::Wallpaper => "From wallpaper".into(),
            AccentChoice::Theme => self.theme_accent_name(),
            AccentChoice::Preset(ix) => self.accents()[ix].0.into(),
            AccentChoice::Custom => format!("#{:06X}", self.custom_accent()).into(),
        }
    }

    /// The Custom page's parts.
    pub(super) fn accent_custom_screen(&self, layer: Layer, cx: &mut Context<Self>) -> Vec<Div> {
        let (hue, strength, _) = to_hsl(self.look.chosen_accent);
        let live = layer.live();
        let hue_row = self.colour_row(
            "accent.hue",
            "Hue",
            format!("{}°", hue.round()).into(),
            (hue / 360.0, ColourRail::Hue),
            live,
            cx,
            Rc::new(|this, level, done, cx| {
                let (_, strength, lightness) = to_hsl(this.look.chosen_accent);
                this.slide_accent(
                    from_hsl(level.clamp(0.0, 1.0) * 360.0, strength, lightness),
                    done,
                    cx,
                )
            }),
        );
        let strength_row = self.colour_row(
            "accent.strength",
            "Strength",
            format!("{}%", (strength * 100.0).round()).into(),
            (strength, ColourRail::Strength(hue)),
            live,
            cx,
            Rc::new(|this, level, done, cx| {
                let (hue, _, lightness) = to_hsl(this.look.chosen_accent);
                this.slide_accent(from_hsl(hue, level.clamp(0.0, 1.0), lightness), done, cx)
            }),
        );
        let hex = self
            .frame_lit("accent.hex", false)
            .flex()
            .items_center()
            .gap(px(self.row_gap()))
            .child(self.text_column("Hex value", Some("Six digits, like #C7B7FA".into())))
            .child(self.value(format!("#{:06X}", self.look.chosen_accent)));
        let hex = self.live(hex, live, cx, |this, window, cx| {
            this.ask_accent_hex(window, cx)
        });
        let colour = self.group().child(hue_row).child(strength_row).child(hex);
        vec![
            self.group().child(self.accent_preview()),
            self.named(Some("Colour".into()), false, colour),
        ]
    }

    /// Takes `rgb` at once; Denial keeps it once the finger lets go.
    fn slide_accent(&mut self, rgb: u32, done: bool, cx: &mut Context<Self>) {
        if rgb != self.look.chosen_accent {
            self.look.set_accent(rgb);
            cx.notify();
        }
        if done {
            self.keep_accent(rgb, cx);
        }
    }

    /// Asks for the accent as six hex digits.
    fn ask_accent_hex(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let initial = format!("#{:06X}", self.look.chosen_accent);
        self.output_field
            .update(cx, |field, cx| field.set_text(initial, cx));
        self.show(
            Dialog::TextEdit {
                title: "Custom accent colour".into(),
                detail: "Enter a six-digit hex colour such as #C7B7FA.",
                valid: Rc::new(|text| parse_rgb(text).is_some()),
                save: Rc::new(|this, text, cx| {
                    if let Some(rgb) = parse_rgb(&text) {
                        this.look.set_accent(rgb);
                        this.keep_accent(rgb, cx);
                    }
                }),
            },
            cx,
        );
        window.focus(&self.output_field.focus_handle(cx), cx);
    }

    /// The three places the accent shows, drawn with the real tokens, and
    /// the contrast it reaches.
    fn accent_preview(&self) -> Div {
        let sizes = &self.theme().sizes;
        let key = self.m(sizes.segment);
        let role = |visual: Div, label: &'static str| {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(self.m(self.theme().space.gap_control)))
                .child(div().h(px(key)).flex().items_center().child(visual))
                .child(self.body_text(label, self.ink3()))
        };
        let shift = div()
            .size(px(key))
            .rounded(px(self.nested_corner()))
            .bg(self.state(self.theme().states.control))
            .flex()
            .items_center()
            .justify_center()
            .child(
                icon(Icon::Back, px(self.icon_size()), solid(self.look.accent))
                    .with_transformation(Transformation::rotate(Radians(
                        std::f32::consts::FRAC_PI_2,
                    ))),
            );
        let undo = self.title_text("Undo").text_color(solid(self.look.accent));
        let palette = &self.look.palette;
        let on_controls = contrast(self.look.accent, palette.control);
        let knob = contrast(self.look.on_accent, self.look.accent);
        let mut said = format!("{on_controls:.1}:1 on controls · knob {knob:.1}:1");
        if self.look.accent != self.look.chosen_accent {
            said = format!(
                "Lifted to #{:06X} to reach 4.5:1 · {said}",
                self.look.accent
            );
        }
        div()
            .p(px(self.row_pad()))
            .flex()
            .flex_col()
            .gap(px(self.m(self.theme().space.gap_control)))
            .child(
                div()
                    .flex()
                    .gap(px(self.m(self.theme().space.gap_control)))
                    .child(role(self.toggle(true), "A switch that is on"))
                    .child(role(shift, "Shift, on"))
                    .child(role(undo, "The one recovery")),
            )
            .child(self.body_text(said, self.ink3()))
    }

    /// A slider row whose rail shows the colour it picks.
    #[expect(clippy::too_many_arguments)]
    fn colour_row(
        &self,
        key: &'static str,
        title: &'static str,
        shown: SharedString,
        (level, rail): (f32, ColourRail),
        live: bool,
        cx: &mut Context<Self>,
        slide: OnSlide,
    ) -> Stateful<Div> {
        let sizes = &self.theme().sizes;
        let (hit, line, thumb) = (
            self.m(sizes.slider_hit),
            self.m(sizes.rail),
            self.m(sizes.thumb),
        );
        let ring = self.m(self.theme().space.gap_line);
        let level = level.clamp(0.0, 1.0);
        let drawn = div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(thumb / 2.0))
            .right(px(thumb / 2.0))
            .child(
                self.colour_rail(rail)
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px((hit - line) / 2.0))
                    .h(px(line)),
            )
            .child(
                div()
                    .absolute()
                    .left(relative(level))
                    .ml(px(-thumb / 2.0))
                    .top(px((hit - thumb) / 2.0))
                    .size(px(thumb))
                    .rounded_full()
                    .border(px(ring))
                    .border_color(self.ink())
                    .bg(solid(self.look.accent)),
            );
        let mut slider = div().relative().h(px(hit)).child(drawn);
        if live && !self.dialog.is_open() {
            slider = slider.child(self.slider_input(ElementId::from(key), thumb / 2.0, cx, slide));
        }
        self.frame_lit(key, false)
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(self.row_gap()))
                    .child(self.title_text(title).flex_1().min_w_0())
                    .child(self.value(shown)),
            )
            .child(slider.mt(px(
                self.slider_reach(self.m(self.theme().space.gap_control)),
            )))
            .mb(px(self.slider_reach(0.0)))
    }

    /// A rail in the colours a slider picks: the wheel, or the hue from
    /// grey to full.
    fn colour_rail(&self, rail: ColourRail) -> Div {
        let stop = |hue: f32, saturation: f32| solid(from_hsl(hue, saturation, RAIL_LIGHTNESS));
        match rail {
            ColourRail::Hue => {
                div()
                    .rounded_full()
                    .overflow_hidden()
                    .flex()
                    .children((0..HUE_STOPS).map(|ix| {
                        let (from, to) = (
                            ix as f32 * 360.0 / HUE_STOPS as f32,
                            (ix + 1) as f32 * 360.0 / HUE_STOPS as f32,
                        );
                        div().flex_1().h_full().bg(linear_gradient(
                            90.,
                            linear_color_stop(stop(from, 0.7), 0.),
                            linear_color_stop(stop(to, 0.7), 1.),
                        ))
                    }))
            }
            ColourRail::Strength(hue) => div().rounded_full().bg(linear_gradient(
                90.,
                linear_color_stop(stop(hue, 0.0), 0.),
                linear_color_stop(stop(hue, 1.0), 1.),
            )),
        }
    }
}

/// What a colour slider's rail shows.
#[derive(Clone, Copy)]
enum ColourRail {
    Hue,
    /// From grey to the full colour of this hue.
    Strength(f32),
}

/// Six hex digits, with or without `#`.
pub(super) fn parse_rgb(text: &str) -> Option<u32> {
    let digits = text.trim().trim_start_matches('#');
    (digits.len() == 6)
        .then(|| u32::from_str_radix(digits, 16).ok())
        .flatten()
}

#[cfg(test)]
#[path = "accent_tests.rs"]
mod tests;
