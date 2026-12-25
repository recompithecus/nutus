//! The theme's tokens as Settings lays them out: for the input the window
//! is used with (a finger on the phone, a pointer on the desk), the text
//! styles, the groups rows sit in, section names, and the highlight every
//! row shows when pressed, hovered or selected.

use denial_look::theme::{Fill, Metric};
use denial_look::{Input, Theme};
use denial_look_gpui::{pressed_fill, hover_fill, selected_fill, selected_pressed_fill, veil_fill, color, island_run, say, shadow, solid};
use gpui::{Div, FontWeight, Hsla, SharedString, Stateful, div, prelude::*, px, relative};

use super::Settings;

/// The group name rows take, so their highlight follows their press and
/// hover: `group_active` and `group_hover` find the nearest row around them.
pub(super) const ROW: &str = "row";

/// An average glyph's width, as a share of the text's size: what a line
/// of words is guessed to need before it is laid out.
pub(super) const GLYPH_SHARE: f32 = 0.56;

/// The input Settings lays itself out for: the phone's shell is touch, every
/// other session a pointer.
pub(super) fn device_input() -> Input {
    match std::env::var("DENIAL_SHELL_PROFILE").as_deref() {
        Ok("mobile") => Input::Touch,
        _ => Input::Pointer,
    }
}

impl Settings {
    pub(super) fn theme(&self) -> &'static Theme {
        self.look.theme
    }

    /// `metric` for the input the window is used with.
    pub(super) fn m(&self, metric: Metric) -> f32 {
        metric.at(self.device_input)
    }

    pub(super) fn touch(&self) -> bool {
        self.device_input == Input::Touch
    }

    /// Where a hairline between rows starts: under the rows' words.
    pub(super) fn row_indent(&self) -> f32 {
        self.row_pad() + self.tile_size() + self.m(self.theme().space.gap_glyph)
    }

    /// Between an opened card's sides and the panels it holds.
    pub(super) fn card_inset(&self) -> f32 {
        self.m(self.theme().space.gap_control)
    }

    /// The corner of a group of rows.
    pub(super) fn group_corner(&self) -> f32 {
        self.look.group_radius_for(self.device_input)
    }

    /// The corner of a shape set into a group: a highlight, a segment.
    pub(super) fn nested_corner(&self) -> f32 {
        let corner = self.group_corner();
        self.look
            .nested(corner, self.m(self.theme().space.highlight))
    }

    /// A group of rows: the raised tier, its corner from the theme, the
    /// floating shadow where the theme lifts islands.
    pub(super) fn group(&self) -> Div {
        let group = island_run(&self.look).rounded(px(self.group_corner()));
        if self.theme().elevation.island_shadow {
            group.shadow(shadow(&self.look))
        } else {
            group
        }
    }

    pub(super) fn state(&self, fill: Fill) -> Hsla {
        denial_look_gpui::fill(&self.look, fill)
    }

    pub(super) fn ink(&self) -> Hsla {
        solid(self.look.palette.foreground)
    }

    pub(super) fn ink2(&self) -> Hsla {
        solid(self.look.palette.secondary)
    }

    pub(super) fn ink3(&self) -> Hsla {
        solid(self.look.palette.tertiary)
    }

    pub(super) fn medium(&self) -> FontWeight {
        FontWeight(self.theme().weights.medium)
    }

    pub(super) fn regular(&self) -> FontWeight {
        FontWeight(self.theme().weights.regular)
    }

    pub(super) fn strong(&self) -> FontWeight {
        FontWeight(self.theme().weights.strong)
    }

    /// Text sizes and their line boxes.
    pub(super) fn title_size(&self) -> f32 {
        self.m(self.theme().type_scale.title)
    }

    pub(super) fn body_size(&self) -> f32 {
        self.m(self.theme().type_scale.body)
    }

    pub(super) fn title_line(&self) -> f32 {
        self.title_size() * 1.25
    }

    /// A row title's text: the title size, medium.
    pub(super) fn title_text(&self, text: impl Into<SharedString>) -> Div {
        div()
            .text_size(px(self.title_size()))
            .line_height(px(self.title_line()))
            .font_weight(self.medium())
            .child(say(text))
    }

    /// Body text in `ink`: a detail, a value, a section's name.
    pub(super) fn body_text(&self, text: impl Into<SharedString>, ink: Hsla) -> Div {
        div()
            .text_size(px(self.body_size()))
            .line_height(relative(1.3))
            .font_weight(self.regular())
            .text_color(ink)
            .child(say(text))
    }

    /// A section's name over its group: quiet, sentence case, nearer its
    /// group than the group above. The first on a page sits `page_top`
    /// under what is above it.
    pub(super) fn section_name(&self, label: impl Into<SharedString>, first: bool) -> Div {
        let space = &self.theme().space;
        let above = if first {
            self.m(space.page_top)
        } else {
            self.m(space.label_above) - self.m(space.group_gap)
        };
        self.body_text(label, self.ink3())
            .pt(px(above.max(0.0)))
            .pb(px(self.m(space.label_below)))
            .px(px(self.m(space.inset)))
    }

    /// A section's name and its group, as one part of a page.
    pub(super) fn named(&self, label: Option<SharedString>, first: bool, group: Div) -> Div {
        match label {
            Some(label) => div()
                .flex()
                .flex_col()
                .child(self.section_name(label, first))
                .child(group),
            None => group,
        }
    }

    /// The highlight a row shows: a pill set in from the row on every side,
    /// so two highlighted neighbours never touch. The selected fill while
    /// `selected`; otherwise the press, and under a pointer the hover,
    /// through the row's group. Put it first in a `relative` row.
    pub(super) fn highlight(
        &self,
        id: impl Into<gpui::ElementId>,
        selected: bool,
    ) -> Stateful<Div> {
        let inset = px(self.m(self.theme().space.highlight));
        let (pressed, hover, chosen) = (
            match selected {
                true => selected_pressed_fill(&self.look),
                false => pressed_fill(&self.look),
            },
            hover_fill(&self.look),
            selected_fill(&self.look),
        );
        let pointer = !self.touch();
        div()
            .id(id)
            .absolute()
            .top(inset)
            .bottom(inset)
            .left(inset)
            .right(inset)
            .rounded(px(self.nested_corner()))
            .when(selected, |pill| pill.bg(chosen))
            .when(!selected && pointer, |pill| {
                pill.group_hover(ROW, move |style| style.bg(hover))
            })
            .group_active(ROW, move |style| style.bg(pressed))
    }

    /// The veil a pressed option shows in a floating panel, where there is no
    /// tier above; as [`Self::highlight`] otherwise.
    pub(super) fn veil(&self, id: impl Into<gpui::ElementId>) -> Stateful<Div> {
        let inset = px(self.m(self.theme().space.highlight));
        let (veil, hover) = (veil_fill(&self.look), hover_fill(&self.look));
        let pointer = !self.touch();
        div()
            .id(id)
            .absolute()
            .top(inset)
            .bottom(inset)
            .left(inset)
            .right(inset)
            .rounded(px(self.nested_corner()))
            .when(pointer, |pill| {
                pill.group_hover(ROW, move |style| style.bg(hover))
            })
            .group_active(ROW, move |style| style.bg(veil))
    }

    /// A hairline in `ink`'s separator colour.
    pub(super) fn hairline(&self) -> Hsla {
        color(
            self.look.palette.separator,
            self.look.palette.separator_alpha,
        )
    }
}
