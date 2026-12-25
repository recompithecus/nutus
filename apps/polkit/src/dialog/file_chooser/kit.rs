//! The look's theme, resolved for the input the picker is laid out for:
//! every size, space, colour and weight the picker's parts take.

use denial_look::Look;
use denial_look::theme::{Input, Metric, Theme};
use denial_look_gpui::{Ground, pressed_fill, hover_fill, selected_fill, selected_pressed_fill, veil_fill, control, solid};
use gpui::{Div, ElementId, FontWeight, Hsla, Stateful, div, prelude::*, px};

/// The group name rows take, so their highlight follows their press and
/// hover: `group_active` and `group_hover` find the nearest row around
/// them.
pub const ROW: &str = "row";

pub struct Kit {
    pub look: Look,
    pub input: Input,
}

impl Kit {
    pub fn new(look: Look, phone: bool) -> Self {
        Self {
            look,
            input: if phone { Input::Touch } else { Input::Pointer },
        }
    }

    pub fn theme(&self) -> &'static Theme {
        self.look.theme
    }

    /// `metric` for this input.
    pub fn m(&self, metric: Metric) -> f32 {
        metric.at(self.input)
    }

    pub fn touch(&self) -> bool {
        self.input == Input::Touch
    }

    /// Text: the foreground, the secondary and the quietest.
    pub fn ink(&self) -> Hsla {
        solid(self.look.palette.foreground)
    }

    pub fn ink2(&self) -> Hsla {
        solid(self.look.palette.secondary)
    }

    pub fn ink3(&self) -> Hsla {
        solid(self.look.palette.tertiary)
    }

    /// The surface the picker stands on.
    pub fn panel(&self) -> Hsla {
        solid(self.look.palette.panel)
    }

    /// The first tier: groups of rows.
    pub fn tier1(&self) -> Hsla {
        solid(self.look.palette.raised)
    }

    /// The second tier: what you type into, the one button, a pressed row.
    /// With what reads on it.
    pub fn tier2(&self) -> Ground {
        control(&self.look)
    }

    /// What a mark over a picture stands on, as the theme draws it: the
    /// disc's width, its colour, and the mark's on it.
    pub fn picture_mark(&self) -> (f32, Hsla, Hsla) {
        let colours = self.look.picture_mark();
        let (disc, alpha) = colours.disc;
        (
            self.m(self.theme().picture_mark.disc),
            denial_look_gpui::color(disc, alpha),
            solid(colours.ink),
        )
    }

    /// What nests in a group's corner: a picture's corner in its tile.
    pub fn nested_radius(&self) -> f32 {
        self.radius() * self.theme().radii.nested_share
    }


    pub fn pressed(&self) -> Hsla {
        pressed_fill(&self.look)
    }

    pub fn hover(&self) -> Hsla {
        hover_fill(&self.look)
    }

    pub fn veil(&self) -> Hsla {
        veil_fill(&self.look)
    }

    pub fn selected(&self) -> Hsla {
        selected_fill(&self.look)
    }

    /// What cannot be used is drawn at this opacity.
    pub fn faint(&self) -> f32 {
        self.theme().states.disabled
    }

    pub fn medium(&self) -> FontWeight {
        FontWeight(self.theme().weights.medium)
    }

    pub fn regular(&self) -> FontWeight {
        FontWeight(self.theme().weights.regular)
    }

    pub fn heading(&self) -> f32 {
        self.m(self.theme().type_scale.heading)
    }

    pub fn title(&self) -> f32 {
        self.m(self.theme().type_scale.title)
    }

    pub fn body(&self) -> f32 {
        self.m(self.theme().type_scale.body)
    }

    pub fn glyph(&self) -> f32 {
        self.m(self.theme().sizes.glyph)
    }

    pub fn chevron(&self) -> f32 {
        self.m(self.theme().sizes.chevron)
    }

    /// The smallest thing to hit: the strip's height, a crumb's.
    pub fn target(&self) -> f32 {
        self.m(self.theme().sizes.target)
    }

    pub fn inset(&self) -> f32 {
        self.m(self.theme().space.inset)
    }

    pub fn inset_y(&self) -> f32 {
        self.m(self.theme().space.inset_y)
    }

    pub fn gap_glyph(&self) -> f32 {
        self.m(self.theme().space.gap_glyph)
    }

    pub fn gap_line(&self) -> f32 {
        self.m(self.theme().space.gap_line)
    }

    pub fn page_top(&self) -> f32 {
        self.m(self.theme().space.page_top)
    }

    /// How far a highlight is drawn in from its row.
    pub fn highlight_inset(&self) -> f32 {
        self.m(self.theme().space.highlight)
    }

    /// Half the unit: between a crumb's name and its edge, and similar.
    pub fn half(&self) -> f32 {
        self.m(self.theme().space.gap_control)
    }

    pub fn row(&self) -> f32 {
        self.m(self.theme().space.row_floor)
    }

    /// The leading square of a row: the tallest one-line content.
    pub fn lead(&self) -> f32 {
        (self.row() - 2.0 * self.inset_y()).max(self.glyph())
    }

    /// A group's corner, R.
    pub fn radius(&self) -> f32 {
        self.look.group_radius_for(self.input)
    }

    /// A highlight's corner inside a group.
    pub fn highlight_radius(&self) -> f32 {
        self.look.nested(self.radius(), self.highlight_inset())
    }

    /// The veil a pressed option shows in a floating panel or over a
    /// picture, where there is no tier above.
    pub fn veil_pill(&self, id: impl Into<ElementId>) -> Stateful<Div> {
        self.pill(id, self.veil())
    }

    /// A hairline: a panel's edge, a divider between kinds of options.
    pub fn hairline(&self) -> Hsla {
        denial_look_gpui::color(
            self.look.palette.separator,
            self.look.palette.separator_alpha,
        )
    }

    /// The pill a row shows pressed, hovered or `selected`, set the
    /// highlight's distance in from the row: its first child, under the
    /// rest. The row takes the group [`ROW`].
    pub fn highlight(&self, id: impl Into<ElementId>, selected: bool) -> Stateful<Div> {
        let pressed = match selected {
            true => selected_pressed_fill(&self.look),
            false => self.pressed(),
        };
        self.pill(id, pressed)
            .when(selected, |pill| pill.bg(self.selected()))
    }

    fn pill(&self, id: impl Into<ElementId>, pressed: Hsla) -> Stateful<Div> {
        let inset = px(self.highlight_inset());
        let hover = self.hover();
        let pointer = !self.touch();
        div()
            .id(id)
            .absolute()
            .top(inset)
            .bottom(inset)
            .left(inset)
            .right(inset)
            .rounded(px(self.highlight_radius()))
            .when(pointer, |pill| {
                pill.group_hover(ROW, move |style| style.bg(hover))
            })
            .group_active(ROW, move |style| style.bg(pressed))
    }
}
