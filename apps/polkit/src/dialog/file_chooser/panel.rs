//! Floating panels: a choice list over the picker, opened at the item that
//! opens it (the place crumb, "…", the order, Options, a choice row). Its
//! options are worked out when it opens; render only reads them. A tap
//! outside closes it, and so do Esc and Back.

use gpui::{
    BoxShadow, ClickEvent, Context, Div, Pixels, Point, Window, div, linear_color_stop,
    linear_gradient, point, prelude::*, px,
};

use super::FileChooser;
use super::fs::Order;
use super::glyphs::Mark;
use super::kit::ROW;
use super::measure;
use super::places::Location;
use denial_look_gpui::{Icon, modal_layer, solid};

/// What a panel is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The places, from the first crumb on one pane.
    Places,
    /// The folders "…" stands for, nearest first.
    Folded,
    /// The order, and the hidden files' switch.
    Order,
    /// The filters.
    Filter,
    /// The options of the app's choice at this index.
    Choice(usize),
    /// The filter and the app's choices, folded out of the foot.
    Options,
}

/// What picking an option does.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Go(Location),
    Order(Order),
    View(super::store::View),
    Hidden,
    Filter(usize),
    /// The app's choice at this index takes this option.
    Value(usize, String),
    /// The app's yes-or-no choice at this index turns over.
    Toggle(usize),
    /// Another panel, in this one's place.
    Open(Kind),
}

/// One option of a panel.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub mark: Option<Mark>,
    pub label: String,
    /// A value after the label, in the secondary ink ("544 GB free").
    pub value: String,
    pub on: bool,
    /// A switch at the end, on or off, in place of the check: a setting
    /// that stays.
    pub switch: Option<bool>,
    /// A hairline above it: the first of another kind.
    pub divider: bool,
    pub pick: Pick,
}

pub struct Panel {
    pub kind: Kind,
    /// Where the tap that opened it was.
    pub at: Point<Pixels>,
    pub choices: Vec<Choice>,
    /// The widest option's words, label and value, as shaped.
    pub words: f32,
}

impl FileChooser {
    pub(super) fn open_panel(
        &mut self,
        kind: Kind,
        at: Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        // The item that opened it closes it again.
        if self.panel.as_ref().is_some_and(|panel| panel.kind == kind) {
            self.close_panel(cx);
            return;
        }
        let choices = match kind {
            Kind::Places => self.place_choices(),
            Kind::Folded => self.folded_choices(),
            Kind::Order => self.order_choices(),
            Kind::Filter | Kind::Choice(_) | Kind::Options => self.options_of(kind),
        };
        let kit = &self.kit;
        let space = kit.gap_glyph();
        let words = choices
            .iter()
            .map(|choice| {
                let label =
                    measure::width(window, &self.font, kit.medium(), kit.title(), &choice.label);
                let value = measure::width(
                    window,
                    &self.font,
                    kit.regular(),
                    kit.title(),
                    &choice.value,
                );
                label + if value > 0.0 { space + value } else { 0.0 }
            })
            .fold(0.0, f32::max);
        self.panel = Some(Panel {
            kind,
            at,
            choices,
            words,
        });
        cx.notify();
    }

    pub(super) fn close_panel(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.panel.take().is_some();
        if open {
            cx.notify();
        }
        open
    }

    fn pick(&mut self, ix: usize, window: &Window, cx: &mut Context<Self>) {
        let Some((kind, at, choice)) = self
            .panel
            .as_ref()
            .and_then(|panel| Some((panel.kind, panel.at, panel.choices.get(ix)?.clone())))
        else {
            return;
        };
        // A switch or a check that stays: the panel stays, its options as
        // they now are.
        let stays = match &choice.pick {
            Pick::Hidden => {
                self.toggle_hidden(cx);
                true
            }
            Pick::Toggle(index) => {
                self.toggle(*index, cx);
                true
            }
            _ => false,
        };
        if stays {
            let choices = match kind {
                Kind::Order => self.order_choices(),
                _ => self.options_of(kind),
            };
            if let Some(panel) = self.panel.as_mut() {
                panel.choices = choices;
            }
            return cx.notify();
        }
        self.panel = None;
        match choice.pick {
            Pick::Go(location) => self.go(location, true, cx),
            Pick::Order(order) => self.set_order(order, cx),
            Pick::View(view) => self.set_view(view, cx),
            Pick::Filter(index) => self.set_filter(index, cx),
            Pick::Value(index, value) => self.set_value(index, value, cx),
            Pick::Open(kind) => self.open_panel(kind, at, window, cx),
            Pick::Hidden | Pick::Toggle(_) => {}
        }
        cx.notify();
    }

    /// A switch, the accent only while it is on.
    fn switch(&self, on: bool) -> Div {
        let kit = &self.kit;
        let sizes = &kit.theme().sizes;
        let (width, height, knob) = (
            kit.m(sizes.switch_width),
            kit.m(sizes.switch_height),
            kit.m(sizes.knob),
        );
        let travel = width - height;
        let (track, dot) = if on {
            let (track, knob) = denial_look_gpui::parts::switch_on(&kit.look);
            (solid(track), solid(knob))
        } else {
            (kit.tier2().bare(), kit.tier2().secondary())
        };
        div()
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(height))
            .rounded_full()
            .bg(track)
            .child(
                div()
                    .absolute()
                    .top(px((height - knob) / 2.0))
                    .left(px((height - knob) / 2.0 + if on { travel } else { 0.0 }))
                    .size(px(knob))
                    .rounded_full()
                    .bg(dot),
            )
    }

    /// The panel over the picker, while one is open.
    pub(super) fn panel_layer(&self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let panel = self.panel.as_ref()?;
        let kit = &self.kit;
        let theme = kit.theme();
        let option = kit.m(theme.sizes.option);
        let pad = kit.m(theme.space.panel_pad);
        let inset = kit.inset();
        let glyph = kit.glyph();
        let gap = kit.gap_glyph();
        let marks = panel.choices.iter().any(|choice| choice.mark.is_some());
        let viewport = window.viewport_size();
        let (window_w, window_h) = (f32::from(viewport.width), f32::from(viewport.height));
        let edge = kit.half();
        let wide = 2.0 * inset + panel.words + glyph + gap + if marks { glyph + gap } else { 0.0 };
        let width = wide.min(window_w - 2.0 * edge).max(0.0);
        let dividers = panel.choices.iter().filter(|choice| choice.divider).count() as f32;
        let tall = panel.choices.len() as f32 * option + 2.0 * pad + dividers * kit.half();
        let height = tall.min(window_h - 2.0 * edge).max(0.0);
        // The option that is on under the finger; the panel inside the window.
        let on = panel
            .choices
            .iter()
            .position(|choice| choice.on)
            .unwrap_or(0) as f32;
        let y = f32::from(panel.at.y) - pad - on * option - option / 2.0;
        let y = y.clamp(edge, (window_h - edge - height).max(edge));
        let x = (f32::from(panel.at.x) - inset).clamp(edge, (window_w - edge - width).max(edge));
        let dim = if kit.touch() {
            theme.timing.dim_alpha
        } else {
            0.0
        };
        Some(
            modal_layer(dim)
                .child(
                    div()
                        .id("outside")
                        .absolute()
                        .inset_0()
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.close_panel(cx);
                        })),
                )
                .child(
                    self.panel_card(panel, option, pad, cx)
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .w(px(width))
                        .h(px(height)),
                ),
        )
    }

    fn panel_card(
        &self,
        panel: &Panel,
        option: f32,
        pad: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let kit = &self.kit;
        let palette = &kit.look.palette;
        let floating = &kit.theme().elevation.floating;
        let shadow = BoxShadow {
            color: gpui::black().opacity(floating.alpha),
            offset: point(px(0.), px(kit.m(floating.offset))),
            blur_radius: px(kit.m(floating.blur)),
            spread_radius: px(0.),
            inset: false,
        };
        let rows = panel.choices.iter().enumerate().map(|(ix, choice)| {
            let check = Mark::Icon(Icon::Read)
                .draw(px(kit.glyph()), kit.ink())
                .when(!choice.on, |check| check.opacity(0.));
            let label = div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(choice.label.clone());
            let mut row = div()
                .id(ix)
                .relative()
                .group(ROW)
                .h(px(option))
                .flex()
                .items_center()
                .gap(px(kit.gap_glyph()))
                .px(px(kit.inset()))
                .text_size(px(kit.title()))
                .font_weight(kit.medium())
                .cursor_pointer()
                .child(kit.veil_pill("veil"));
            row = match choice.mark {
                Some(mark) => row
                    .child(mark.draw(px(kit.glyph()), kit.ink2()))
                    .child(label)
                    .when(!choice.value.is_empty(), |row| {
                        row.child(
                            div()
                                .flex_none()
                                .font_weight(kit.regular())
                                .text_color(kit.ink2())
                                .child(choice.value.clone()),
                        )
                    })
                    .child(check),
                None => match choice.switch {
                    Some(on) => row.child(label).child(self.switch(on)),
                    None => row
                        .child(check)
                        .child(label)
                        .when(!choice.value.is_empty(), |row| {
                            row.child(
                                div()
                                    .flex_none()
                                    .font_weight(kit.regular())
                                    .text_color(kit.ink2())
                                    .child(choice.value.clone()),
                            )
                        }),
                },
            };
            let row = row.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.pick(ix, window, cx);
            }));
            div()
                .when(choice.divider, |item| {
                    item.child(
                        div()
                            .my(px(kit.highlight_inset()))
                            .h(px(kit.theme().elevation.hairline))
                            .bg(kit.hairline()),
                    )
                })
                .child(row)
        });
        div()
            .id("panel")
            .occlude()
            .overflow_y_scroll()
            .py(px(pad))
            .rounded(px(kit.radius()))
            .bg(linear_gradient(
                180.,
                linear_color_stop(solid(palette.canvas), 0.),
                linear_color_stop(solid(palette.panel), 1.),
            ))
            .border(px(kit.theme().elevation.hairline))
            .border_color(kit.hairline())
            .shadow(vec![shadow])
            .text_color(kit.ink())
            .on_click(|_, _, cx| cx.stop_propagation())
            .children(rows)
    }
}
