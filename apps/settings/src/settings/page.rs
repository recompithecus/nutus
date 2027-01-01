//! A page: its sections as groups of setting rows, each titled one under
//! its name, and the controls the rows hold: switches, sliders and
//! segmented choices. A setting the phone cannot change yet shows faint and
//! still. A choice shows its value and opens a menu at the row; only a row
//! that opens another screen has a chevron.

use std::rc::Rc;

use denial_look_gpui::{Icon, color, say, solid};
use gpui::{Context, Div, ElementId, SharedString, Stateful, Transformation, div, prelude::*, px};

use super::{Layer, OnPick, Settings};
use crate::catalog::{Item, Kind, Section};

/// A setting that cannot be changed is drawn at the theme's disabled
/// opacity; this is Denial's own.
pub(super) const FAINT: f32 = denial_look::theme::DENIAL.states.disabled;

/// A colour swatch with its ring: a fingertip's.
const SWATCH: f32 = 40.0;

/// What a slider does with each new level, and whether the finger has let
/// go.
pub(super) type OnSlide = Rc<dyn Fn(&mut Settings, f32, bool, &mut Context<Settings>)>;

impl Settings {
    /// The page's islands, top to bottom: each section's chip, then its
    /// island. Sections under a disclosure are one card: its row, and once
    /// opened, each section as a panel inside the card under it.
    pub(super) fn page(
        &self,
        sections: &'static [Section],
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let mut parts = Vec::new();
        for group in sections.chunk_by(|a, b| a.disclosure == b.disclosure) {
            let first = parts.is_empty();
            let visible = group.iter().filter(|section| {
                section.screen.is_none()
                    && (section.pending.is_some()
                        || section.items.iter().any(|item| self.applies(item)))
            });
            let disclosure = group[0].disclosure;
            if let Some(title) = disclosure {
                if visible.clone().next().is_none() {
                    continue;
                }
                let expanded = self.expanded_sections.contains(title);
                let unused = self.unused_card(group);
                let glyph = self.chevron();
                let chevron =
                    self.eased((title, 1usize), expanded, move |t| {
                        div().flex().items_center().justify_center().child(
                            glyph.with_transformation(Transformation::rotate(gpui::Radians(
                                std::f32::consts::FRAC_PI_2 * t,
                            ))),
                        )
                    });
                let header = self
                    .row(
                        title,
                        None,
                        title,
                        // Opened, the card says it over its settings.
                        unused.clone().filter(|_| !expanded),
                        (true, !expanded),
                    )
                    .role(gpui::Role::Button)
                    .aria_label(say(title))
                    .when_some(unused.clone(), |row, why| row.aria_description(why))
                    .aria_expanded(expanded)
                    .child(chevron);
                let header = self.live(header, layer.live(), cx, move |this, _, cx| {
                    if !this.expanded_sections.remove(title) {
                        this.expanded_sections.insert(title);
                    }
                    this.follow_cursors(cx);
                    cx.notify();
                });
                let card = self.group().child(header);
                if !expanded {
                    parts.push(card);
                    continue;
                }
                let mut opened = div()
                    .flex()
                    .flex_col()
                    .gap(px(self.card_inset()))
                    .px(px(self.card_inset()))
                    .pb(px(self.card_inset()));
                if let Some(why) = unused {
                    let note = self.caption(why).px(px(self.card_inset()));
                    opened = opened.child(note.debug_selector(|| "card-note".into()));
                }
                self.nested.set(true);
                for section in visible {
                    if let Some(named) = section.title
                        && named != title
                    {
                        opened = opened.child(
                            self.caption(named)
                                .px(px(self.card_inset()))
                                .pt(px(self.card_inset())),
                        );
                    }
                    if section.title == Some("Lock screen") && title == "Lock screen" {
                        opened = opened.child(self.lock_screen_preview());
                    }
                    opened = opened.child(self.section_in(self.panel(), section, layer, cx));
                }
                self.nested.set(false);
                parts.push(card.child(self.appearing((title, 0usize), opened)));
                continue;
            }
            for section in visible {
                let rows = self.section_in(self.group(), section, layer, cx);
                let first = first && parts.is_empty();
                parts.push(self.named(section.title.map(SharedString::from), first, rows));
            }
        }
        parts
    }

    /// `section`'s rows in `holder`: an island, or a panel inside a card.
    fn section_in(
        &self,
        holder: Div,
        section: &'static Section,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Div {
        if let Some(said) = section.pending {
            return holder.child(
                self.frame(
                    section.items.first().map_or("pending", |item| item.key),
                    (true, true),
                )
                .flex()
                .items_center()
                .gap(px(self.row_gap()))
                .child(self.tile(Icon::Info, self.tile_size()))
                .child(self.body_text(said, self.ink2())),
            );
        }
        let items: Vec<&'static Item> = section
            .items
            .iter()
            .filter(|item| self.applies(item))
            .collect();
        let count = items.len();
        items
            .into_iter()
            .enumerate()
            .fold(holder, |holder, (ix, item)| {
                holder
                    .when(ix > 0, |holder| holder.child(self.separator(0.)))
                    .child(self.setting(item, ix == 0, ix + 1 == count, layer, cx))
            })
    }

    /// A setting row's frame: its highlight, its content inset on every
    /// side.
    fn frame(&self, key: impl Into<ElementId>, _ends: (bool, bool)) -> Stateful<Div> {
        self.frame_lit(key, false)
    }

    /// A setting row's line: its icon tile, title and detail.
    fn line(&self, glyph: Option<Icon>, title: SharedString, detail: Option<SharedString>) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(self.row_gap()))
            .children(glyph.map(|glyph| self.tile(glyph, self.tile_size())))
            .child(self.text_column(title, detail))
    }

    /// A row with a level from 0 to 1: its percent beside the title, a
    /// slider under it. `slide` takes each new level, and whether the
    /// finger has let go.
    #[expect(clippy::too_many_arguments)]
    pub(super) fn level_row(
        &self,
        key: &'static str,
        glyph: Option<Icon>,
        title: &'static str,
        detail: Option<SharedString>,
        level: f32,
        live: bool,
        ends: (bool, bool),
        cx: &mut Context<Self>,
        slide: OnSlide,
    ) -> Stateful<Div> {
        let shown = format!("{}%", (level * 100.0).round());
        self.slider_row(
            key,
            glyph,
            title,
            detail,
            shown.into(),
            level,
            live,
            ends,
            cx,
            slide,
        )
    }

    /// A row with a slider from 0 to 1 under its title, `shown` beside the
    /// title saying what the level means.
    #[expect(clippy::too_many_arguments)]
    pub(super) fn slider_row(
        &self,
        key: impl Into<ElementId>,
        glyph: Option<Icon>,
        title: impl Into<SharedString>,
        detail: Option<SharedString>,
        shown: SharedString,
        level: f32,
        live: bool,
        ends: (bool, bool),
        cx: &mut Context<Self>,
        slide: OnSlide,
    ) -> Stateful<Div> {
        self.marked_slider_row(
            key,
            glyph,
            title,
            detail,
            shown,
            (level, None),
            live,
            ends,
            cx,
            slide,
        )
    }

    /// As [`Self::slider_row`], with a mark across the bar at `level.1`
    /// (0 to 1): where one range of the level ends and the next begins.
    #[expect(clippy::too_many_arguments)]
    pub(super) fn marked_slider_row(
        &self,
        key: impl Into<ElementId>,
        glyph: Option<Icon>,
        title: impl Into<SharedString>,
        detail: Option<SharedString>,
        shown: SharedString,
        (level, mark): (f32, Option<f32>),
        live: bool,
        ends: (bool, bool),
        cx: &mut Context<Self>,
        slide: OnSlide,
    ) -> Stateful<Div> {
        let key = key.into();
        self.frame(key.clone(), ends)
            .flex()
            .flex_col()
            .child(
                self.line(glyph, title.into(), detail)
                    .child(self.value(shown)),
            )
            .child(
                self.slider(
                    key,
                    (level, mark),
                    live && !self.dialog.is_open(),
                    cx,
                    slide,
                )
                .mt(px(self.slider_reach(self.m(self.theme().space.gap_control)))),
            )
            // The thumb, not its hit band, keeps the inset to the group's
            // edge.
            .mb(px(self.slider_reach(0.0)))
    }

    /// A row with a few short options side by side under its title. `pick`
    /// takes the option tapped. Without a title or detail the options are
    /// all of it: for an island whose chip already names them.
    #[expect(clippy::too_many_arguments)]
    pub(super) fn options_row(
        &self,
        key: &'static str,
        title: &'static str,
        detail: Option<SharedString>,
        options: &'static [&'static str],
        picked: usize,
        live: bool,
        ends: (bool, bool),
        cx: &mut Context<Self>,
        pick: OnPick,
    ) -> Stateful<Div> {
        self.frame(key, ends)
            .flex()
            .flex_col()
            .gap(px(self.m(self.theme().space.gap_control)))
            .children(
                (!title.is_empty() || detail.is_some())
                    .then(|| self.line(None, title.into(), detail)),
            )
            .child(self.segmented(options, picked, live, cx, pick))
    }

    /// The colours the wallpaper offers as the accent, side by side under the
    /// row's title, the accent ringed.
    fn accent_swatches(
        &self,
        item: &'static Item,
        ends: (bool, bool),
        live: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let accent = self.wallpaper_accent();
        let ring = self.look.palette.foreground;
        let swatches = self
            .wallpaper_accents
            .iter()
            .enumerate()
            .map(|(ix, &argb)| {
                // The press and the pointer light what is around the colour.
                let swatch = div()
                    .id((item.key, ix))
                    .flex_none()
                    .size(px(SWATCH))
                    .p(px(3.))
                    .rounded_full()
                    .border_2()
                    .border_color(color(ring, if argb == accent { 1.0 } else { 0.0 }))
                    .child(div().size_full().rounded_full().bg(solid(argb & 0xFF_FFFF)));
                self.live(swatch, live, cx, move |this, _, cx| {
                    this.pick_wallpaper_accent(argb, cx)
                })
            });
        self.frame(item.key, ends)
            .flex()
            .flex_col()
            .gap(px(self.m(self.theme().space.gap_control)))
            .child(self.line(item.icon, item.title.into(), self.detail(item)))
            .child(div().flex().flex_wrap().gap(px(12.)).children(swatches))
    }

    /// One setting's row; one the theme took over is read out as such.
    pub(super) fn setting(
        &self,
        item: &'static Item,
        first: bool,
        last: bool,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let Some(why) = self.taken_over(item) else {
            return self.setting_row(item, first, last, layer, cx);
        };
        // Said once for a card that is all taken over, else on the row.
        let row = if self.said_by_card(item) {
            self.setting_row(item, first, last, layer, cx)
        } else {
            self.taken_row(item, why.clone(), cx)
        };
        self.read_out(row, item, why)
    }

    fn setting_row(
        &self,
        item: &'static Item,
        first: bool,
        last: bool,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if item.key.starts_with("language.dictation") || item.key == "language.speechModels" {
            self.dictation_read(false, cx);
        }
        let changes = item.source.changes()
            && !self.held_opaque(item)
            && !self.dictation_held(item)
            && self.taken_over(item).is_none();
        let live = layer.live() && changes;
        if item.key == "style.cursorTheme" {
            return self.cursor_cards(item.key, (first, last), live, cx);
        }
        if item.key == "style.wallpaperAccent" {
            return self.accent_swatches(item, (first, last), live, cx);
        }
        let detail = self.detail(item);
        let row = self
            .frame(item.key, (first, last))
            .when(!changes, |row| row.opacity(FAINT));
        let line =
            |title: SharedString, detail: Option<SharedString>| self.line(item.icon, title, detail);
        match item.kind {
            Kind::Toggle(_) => {
                let row =
                    row.child(line(item.title.into(), detail).child(self.toggle(self.on(item))));
                self.live(row, live, cx, move |this, _, cx| this.flip(item, cx))
            }
            Kind::Slider(_) => {
                let level = self.level(item);
                self.slider_row(
                    item.key,
                    item.icon,
                    item.title,
                    detail,
                    self.level_label(item, level),
                    level,
                    live,
                    (first, last),
                    cx,
                    Rc::new(move |this, level, done, cx| this.slide(item, level, done, cx)),
                )
                .when(!changes, |row| row.opacity(FAINT))
            }
            Kind::Segmented(options, _) => self
                .options_row(
                    item.key,
                    item.title,
                    detail,
                    options,
                    self.picked_now(item).unwrap_or(options.len()),
                    live,
                    (first, last),
                    cx,
                    Rc::new(move |this, option, window, cx| {
                        this.pick_option(item, option, window, cx)
                    }),
                )
                .when(!changes, |row| row.opacity(FAINT)),
            Kind::Choice(..) | Kind::Opens => {
                let screen = matches!(item.kind, Kind::Opens) && self.opens_screen(item.key);
                let row = if item.key == super::themes::DOOR {
                    self.door(row, layer)
                } else {
                    row
                };
                let row = row.child(
                    line(item.title.into(), detail)
                        .child(self.choice_value(item))
                        .children(screen.then(|| self.chevron())),
                );
                self.live(row, live, cx, move |this, window, cx| {
                    if matches!(item.kind, Kind::Opens) {
                        this.act(item, window, cx)
                    } else {
                        this.choose(item, cx)
                    }
                })
            }
            Kind::Info(value) => {
                let text = self.own_shown(item).unwrap_or_else(|| say(value));
                row.child(line(item.title.into(), detail).child(self.value(text)))
            }
            Kind::Action(_) => {
                // An action is ink at medium weight, never the accent.
                let row = row.child(line(item.title.into(), detail));
                self.live(row, live, cx, move |this, window, cx| {
                    this.act(item, window, cx)
                })
            }
        }
    }

    /// What a choice row shows at its end: its value, and for the accent a
    /// dot of the colour beside its name.
    fn choice_value(&self, item: &Item) -> Div {
        if item.key != "style.accent" {
            return self.value(self.shown(item));
        }
        let value = self
            .body_text(self.shown(item), self.ink2())
            .min_w_0()
            .truncate();
        div()
            .flex_none()
            .max_w(gpui::relative(self.plan.value_share))
            .flex()
            .items_center()
            .gap(px(self.m(self.theme().space.gap_control)))
            .child(super::parts::dot(
                self.look.accent,
                self.m(self.theme().sizes.dot),
            ))
            .child(value)
    }

    /// Whether the row `key` opens another screen, and so takes a chevron;
    /// a row that asks in place (a menu, a dialog) shows only its value.
    pub(super) fn opens_screen(&self, key: &str) -> bool {
        matches!(
            key,
            super::themes::DOOR
                | "style.wallpaper"
                | "style.lockLayout"
                | "monitor.wallpaper"
                | "security.fingerprint"
                | "time.zone"
                | "time.country"
                | "time.weatherCountry"
                | "notifications.pushApps"
                | "language.layout"
                | "language.suggestions"
                | "display.schedule"
                | "security.keyring"
                | "language.speechModels"
        ) || key.starts_with("plugin:")
    }
}
