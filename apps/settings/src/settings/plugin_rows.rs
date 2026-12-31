//! The rows of a plugin's page that show and act instead of keeping an
//! option: a section's `heading`, an account's `meters`, `actions` to pick
//! from, one `action` that may ask first, and a `notice`. A `meters` row
//! starts a card, and what follows it joins that card until the next
//! `meters` or `heading`. An `action` can show as a switch or a choice: the
//! plugin keeps the value, and a press asks it for another one. What a press
//! does is in `plugin_act`.

use std::ops::Range;
use std::sync::Arc;

use denial_look::words::fill;
use denial_look_gpui::{Icon, icon, say};
use gpui::{
    AnyElement, Context, Div, Hsla, SharedString, Stateful, Svg, Toggled, div, prelude::*, px, svg,
};
use serde::{Deserialize, Deserializer};

use super::Settings;
use super::plugin_meters::{Bar, Columns};
use super::plugin_options::{Kind, Page, Row};

/// One of an `actions` row's buttons, or an `action` row's.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub(super) struct Button {
    pub(super) id: String,
    pub(super) label: String,
    #[serde(default)]
    pub(super) selected: bool,
    #[serde(default = "enabled")]
    pub(super) enabled: bool,
}

fn enabled() -> bool {
    true
}

/// What an `action` asks before it runs.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Confirm {
    pub(super) title: String,
    #[serde(default)]
    pub(super) line: String,
    #[serde(default)]
    pub(super) before: Vec<Bar>,
    #[serde(default)]
    pub(super) after: Vec<Bar>,
    pub(super) confirm_label: String,
    /// Why it cannot run now.
    #[serde(default)]
    pub(super) held: Option<String>,
}

/// A glyph a plugin sends: one path in a 24-unit box, drawn in the ink of
/// the text beside it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Glyph(Arc<[u8]>);

impl Glyph {
    /// The glyph of the path `data`; None for anything that is not one.
    fn of(data: &str) -> Option<Self> {
        let path = !data.is_empty()
            && data.len() <= 16 * 1024
            && data.chars().all(|c| {
                c.is_ascii_digit() || " ,.+-\n".contains(c) || "MmLlHhVvCcSsQqTtAaZzEe".contains(c)
            });
        path.then(|| {
            let picture = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{data}"/></svg>"#
            );
            Glyph(picture.into_bytes().into())
        })
    }

    /// Reads one off the wire. A row shows without a glyph it cannot draw.
    pub(super) fn read<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Self>, D::Error> {
        Ok(Option::<String>::deserialize(from)?.and_then(|data| Self::of(&data)))
    }

    fn draw(&self, size: f32, ink: Hsla) -> Svg {
        svg()
            .data(&self.0)
            .flex_none()
            .size(px(size))
            .text_color(ink)
    }
}

/// A stretch of a page's rows, by their place on it.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Part {
    Heading(usize),
    Notice(usize),
    /// Bars and what is done about them, in one group.
    Card(Range<usize>),
    /// The options the user sets, in one group.
    Options(Range<usize>),
}

/// How a page lays its rows out, worked out when the page is read.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Layout {
    pub(super) parts: Vec<Part>,
    columns: Columns,
}

/// An `action` that shows a value the plugin keeps, as a switch or a choice.
fn keeps_value(row: &Row) -> bool {
    matches!(&row.kind, Kind::Action { on, choices, .. } if on.is_some() || !choices.is_empty())
}

impl Layout {
    pub(super) fn of(rows: &[Row]) -> Self {
        let bars = rows.iter().flat_map(|row| match &row.kind {
            Kind::Meters { bars } => bars.as_slice(),
            _ => &[],
        });
        let columns = Columns::of(bars);
        let mut parts: Vec<Part> = Vec::new();
        for (ix, row) in rows.iter().enumerate() {
            let next = ix..ix + 1;
            match (&row.kind, parts.last_mut()) {
                (Kind::Heading { .. }, _) => parts.push(Part::Heading(ix)),
                (Kind::Meters { .. }, _) => parts.push(Part::Card(next)),
                (
                    Kind::Actions { .. } | Kind::Action { .. } | Kind::Notice { .. },
                    Some(Part::Card(card)),
                ) => card.end = ix + 1,
                // Values the plugin keeps are options to the user, and the
                // buttons right after them belong to their group.
                (Kind::Action { .. }, Some(Part::Options(options)))
                    if keeps_value(row) || rows[options.clone()].iter().any(keeps_value) =>
                {
                    options.end = ix + 1
                }
                (Kind::Action { .. }, _) if keeps_value(row) => parts.push(Part::Options(next)),
                (Kind::Notice { .. }, _) => parts.push(Part::Notice(ix)),
                (Kind::Actions { .. } | Kind::Action { .. }, _) => parts.push(Part::Card(next)),
                // An option of the user's is no part of a card.
                (_, Some(Part::Options(options))) => options.end = ix + 1,
                _ => parts.push(Part::Options(next)),
            }
        }
        Self { parts, columns }
    }
}

impl Settings {
    /// A section's glyph and name, and how it stands at the line's end.
    pub(super) fn plugin_heading(&self, row: &Row, first: bool) -> Div {
        let Kind::Heading { trailing, icon } = &row.kind else {
            return div();
        };
        let space = &self.theme().space;
        // The page's column puts a group's gap on each side of it.
        let above = if first {
            0.0
        } else {
            self.m(space.label_above) - self.gap()
        };
        div()
            .flex()
            .items_center()
            .gap(px(self.m(space.gap_control)))
            .pt(px(above.max(0.0)))
            .mb(px(self.m(space.label_below) - self.gap()))
            .px(px(self.row_pad()))
            .children(
                icon.as_ref()
                    .map(|glyph| glyph.draw(self.title_size(), self.ink3())),
            )
            .child(
                self.caption(row.label.clone())
                    .flex_1()
                    .min_w_0()
                    .truncate(),
            )
            .child(self.caption(trailing.clone()).flex_none())
    }

    /// A line that says how the whole page stands.
    pub(super) fn plugin_notice(&self, row: &Row) -> Div {
        let Kind::Notice { text, tone } = &row.kind else {
            return div();
        };
        self.body_text(text.clone(), self.tone_ink(*tone, self.ink2()))
            .px(px(self.row_pad()))
    }

    /// The card of the rows `card` on `page`.
    pub(super) fn plugin_card(
        &self,
        page: &Page,
        card: &Range<usize>,
        live: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let rows = &page.rows[card.clone()];
        let mut group = self.group();
        let mut rest = rows;
        if let Some((
            meters @ Row {
                kind: Kind::Meters { bars },
                ..
            },
            others,
        )) = rows.split_first()
        {
            rest = others;
            // One button goes beside the name.
            let beside = others.iter().find_map(|row| match &row.kind {
                Kind::Actions { buttons } if buttons.len() == 1 => Some((row, &buttons[0])),
                _ => None,
            });
            let pinned = others.iter().any(|row| match &row.kind {
                Kind::Actions { buttons } => {
                    buttons.len() > 1 && buttons.iter().any(|button| button.selected)
                }
                _ => false,
            });
            let button =
                beside.map(|(row, button)| self.plugin_button(page, row, button, live, cx));
            let ends = !others.iter().any(|row| match &row.kind {
                Kind::Actions { buttons } => buttons.len() > 1,
                _ => true,
            });
            group = group.child(
                div()
                    .px(px(self.row_pad()))
                    .pt(px(self.m(self.theme().space.inset_y)))
                    .when(ends, |top| top.pb(px(self.m(self.theme().space.inset_y))))
                    .flex()
                    .flex_col()
                    .gap(px(self.m(self.theme().space.gap_glyph)))
                    .child(self.plugin_card_name(meters, pinned, button))
                    .child(self.meters(bars, page.layout.columns, self.body_size() * 0.625)),
            );
        }
        group.children(rest.iter().enumerate().filter_map(|(ix, row)| {
            self.plugin_card_row(page, row, live, ix + 1 == rest.len(), cx)
        }))
    }

    /// An account's name, the pin on it, its note and its one button.
    fn plugin_card_name(&self, row: &Row, pinned: bool, button: Option<AnyElement>) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(self.m(self.theme().space.gap_control)))
            .child(self.title_text(row.label.clone()).min_w_0().truncate())
            .children(pinned.then(|| {
                icon(
                    Icon::Pin,
                    px(self.title_size()),
                    denial_look_gpui::solid(self.look.accent),
                )
            }))
            .child(div().flex_1())
            .children((!row.description.is_empty()).then(|| {
                self.body_text(row.description.clone(), self.ink2())
                    .flex_none()
            }))
            .children(button)
    }

    /// A row of a card under its bars, the last where it `ends`; None for one
    /// shown beside the name.
    fn plugin_card_row(
        &self,
        page: &Page,
        row: &Row,
        live: bool,
        ends: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match &row.kind {
            Kind::Actions { buttons } if buttons.len() > 1 => {
                Some(self.plugin_choices(page, row, buttons, live, ends, cx))
            }
            Kind::Action { .. } => self
                .plugin_action_row(page, row, live, cx)
                .map(IntoElement::into_any_element),
            Kind::Notice { text, tone } => Some(
                self.body_text(text.clone(), self.tone_ink(*tone, self.ink2()))
                    .px(px(self.row_pad()))
                    .py(px(self.m(self.theme().space.gap_control)))
                    .into_any_element(),
            ),
            _ => None,
        }
    }

    /// An `action` row: its words, and at its end its note, or the switch or
    /// the choice it shows as. None for any other row.
    pub(super) fn plugin_action_row(
        &self,
        page: &Page,
        row: &Row,
        live: bool,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let Kind::Action {
            button,
            note,
            note_tone,
            icon,
            on,
            choices,
            picked,
            ..
        } = &row.kind
        else {
            return None;
        };
        let ready = button.enabled && !self.plugin_acts(&page.id, &row.id);
        let end = match on {
            Some(on) => self.toggle(*on),
            None if choices.is_empty() => self
                .body_text(note.clone(), self.tone_ink(*note_tone, self.ink2()))
                .flex_none(),
            None => self.value(
                choices
                    .iter()
                    .find(|choice| choice.value == *picked)
                    .map_or(picked, |choice| &choice.label)
                    .clone(),
            ),
        };
        let element = self
            .frame_lit(SharedString::from(format!("plugin-act:{}", row.id)), false)
            .map(|line| match on {
                Some(on) => line
                    .role(gpui::Role::Switch)
                    .aria_label(row.label.clone())
                    .aria_toggled(if *on { Toggled::True } else { Toggled::False }),
                None => line
                    .role(gpui::Role::Button)
                    .aria_label(format!("{}, {}, {note}", button.label, row.label)),
            })
            .flex()
            .items_center()
            .gap(px(self.row_gap()))
            .children(
                icon.as_ref()
                    .map(|glyph| glyph.draw(self.icon_size(), self.ink2())),
            )
            .child(self.text_column(
                row.label.clone(),
                (!row.description.is_empty()).then(|| row.description.clone().into()),
            ))
            .child(end)
            .when(!ready, |row| row.opacity(self.theme().states.disabled));
        let (page, row) = (page.id.clone(), row.id.clone());
        Some(self.live(element, live && ready, cx, move |this, _, cx| {
            this.start_plugin_action(&page, &row, cx)
        }))
    }

    /// The choices of an `actions` row side by side, the picked one filled,
    /// and what ends them at the line's end.
    fn plugin_choices(
        &self,
        page: &Page,
        row: &Row,
        buttons: &[Button],
        live: bool,
        ends: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some((last, choices)) = buttons.split_last() else {
            return div().into_any_element();
        };
        let space = &self.theme().space;
        let choices: Vec<_> = choices
            .iter()
            .map(|button| self.plugin_choice(page, row, button, live, cx))
            .collect();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(self.m(space.highlight)))
            .px(px(self.row_pad()))
            .pt(px(self.m(space.gap_control)))
            // A row under it brings its own room.
            .when(ends, |line| line.pb(px(self.m(space.gap_control))))
            .children(choices)
            .child(div().flex_1())
            .child(self.plugin_button(page, row, last, live, cx))
            .into_any_element()
    }

    fn plugin_choice(
        &self,
        page: &Page,
        row: &Row,
        button: &Button,
        live: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let picked = button.selected;
        let choice = self
            .plugin_press(page, row, button)
            .h(px(self.m(self.theme().sizes.segment)))
            .px(px(self.m(self.theme().space.gap_glyph)))
            .aria_selected(picked)
            .when(picked, |choice| choice.font_weight(self.medium()))
            .when(!picked, |choice| choice.text_color(self.ink2()));
        // Picking it again would only start its time over.
        self.plugin_pressed(choice, page, row, button, live && !picked, cx)
    }

    /// A button that is only its words, its hit area as tall as the theme's
    /// target without making its line taller.
    fn plugin_button(
        &self,
        page: &Page,
        row: &Row,
        button: &Button,
        live: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let target = self.m(self.theme().sizes.segment);
        let pad = self.m(self.theme().space.gap_control);
        let words = self
            .plugin_press(page, row, button)
            .h(px(target))
            .px(px(pad))
            .mx(px(-pad))
            .my(px((self.title_line() - target) / 2.0))
            .rounded(px(self.nested_corner()))
            .font_weight(self.medium());
        self.plugin_pressed(words, page, row, button, live, cx)
            .into_any_element()
    }

    fn plugin_press(&self, page: &Page, row: &Row, button: &Button) -> Stateful<Div> {
        let id = SharedString::from(format!("plugin-act:{}:{}", row.id, button.id));
        let corner = px(self.look.nested(self.group_corner(), self.row_pad()));
        let ready = button.enabled && !self.plugin_acts(&page.id, &row.id);
        div()
            .id(id.clone())
            .debug_selector(move || id.to_string())
            .role(gpui::Role::Button)
            .aria_label(self.plugin_press_name(page, row, button))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .whitespace_nowrap()
            .text_size(px(self.body_size()))
            .when(!ready, |button| {
                button.opacity(self.theme().states.disabled)
            })
            .relative()
            .rounded(corner)
            // Under the words, where the theme has them read on it.
            .children(
                button
                    .selected
                    .then(|| self.panel().absolute().inset_0().rounded(corner)),
            )
            .child(div().relative().child(say(button.label.clone())))
    }

    /// A button's name for a screen reader: every account has a Pin, so it
    /// says whose this is.
    fn plugin_press_name(&self, page: &Page, row: &Row, button: &Button) -> String {
        let at = page.rows.iter().position(|other| other.id == row.id);
        let account = page.rows[..at.unwrap_or(0)]
            .iter()
            .rfind(|row| matches!(row.kind, Kind::Meters { .. }));
        match account {
            Some(account) => fill(
                "{action}, {name}",
                &[("action", &button.label), ("name", &account.label)],
            ),
            None => button.label.clone(),
        }
    }

    fn plugin_pressed(
        &self,
        element: Stateful<Div>,
        page: &Page,
        row: &Row,
        button: &Button,
        live: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if !live || !button.enabled || self.plugin_acts(&page.id, &row.id) {
            return element;
        }
        let (page, row, button) = (page.id.clone(), row.id.clone(), button.id.clone());
        self.tappable(element, cx, move |this, _, cx| {
            this.press_plugin_button(&page, &row, &button, cx)
        })
    }
}

#[cfg(test)]
#[path = "plugin_rows_tests.rs"]
mod tests;
