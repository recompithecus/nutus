//! The parts every app draws its screens from: a section's name, the rows of
//! a group, the marks and buttons, the tab bar, a menu's panel. Each is drawn
//! as the theme says ([`denial_look::theme::Parts`]). Where Denial's own look
//! leaves a measure to the app, the app passes the one it has, and a theme
//! with roles puts its own in its place.

use denial_look::theme::{Case, Fill, LabelPlace, Metric};
use denial_look::{Look, floating, island_gap, lerp_rgb, mobile, on, touch_size};
use gpui::{
    AnyElement, Div, FontWeight, Hsla, Pixels, SharedString, Stateful, div, prelude::*, px,
    relative,
};

use crate::{
    Segment, bar_fill, color, fill, glass_group, island_edge, island_fill, lifted, shadow, solid,
};

fn at(metric: Metric) -> f32 {
    metric.at(denial_look::session_input())
}

/// The size of text that Denial's own look draws at `own`.
pub fn text(look: &Look, own: f32) -> Pixels {
    px(look.text_size(own))
}

/// The weight of text that Denial's own look draws at `own`.
pub fn weight(look: &Look, own: FontWeight) -> FontWeight {
    FontWeight(look.text_weight(own.0))
}

/// A row's second line, and other words that explain: the secondary colour,
/// or a step quieter in a theme with roles.
pub fn detail_ink(look: &Look) -> Hsla {
    solid(match look.theme.parts.roles {
        true => look.palette.tertiary,
        false => look.palette.secondary,
    })
}

/// A section's name, as the theme writes it, without the room around it.
pub fn label(look: &Look, name: impl Into<SharedString>) -> Div {
    let name = name.into();
    let part = &look.theme.parts.label;
    let weight = match look.theme.parts.roles {
        true => FontWeight(look.theme.weights.regular),
        false => FontWeight::SEMIBOLD,
    };
    div()
        .text_size(text(look, 12.))
        .font_weight(weight)
        .text_color(solid(look.ink(part.ink)))
        .child(match part.case {
            Case::Upper => SharedString::from(name.to_uppercase()),
            Case::Sentence => name,
        })
}

/// A line between two rows, from `indent` in; none where the theme tells
/// rows apart by their space.
pub fn divider(look: &Look, indent: f32) -> Option<Div> {
    let line = color(look.palette.separator, look.palette.separator_alpha);
    let dividers = look.theme.elevation.row_dividers;
    dividers.then(|| div().h(px(1.)).ml(px(indent)).bg(line))
}

/// What an app's own rows measure in Denial's look.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    /// From a row's content to its group's sides.
    pub inset: f32,
    /// From a row's content to its top and bottom.
    pub inset_y: f32,
    /// Between a row's picture and its words.
    pub gap: f32,
    /// Where the line between two rows starts.
    pub divider: f32,
}

impl Row {
    fn inset(&self, look: &Look) -> f32 {
        match look.theme.parts.roles {
            true => at(look.theme.space.inset),
            false => self.inset,
        }
    }

    /// A row that grows from its content: the theme's inset around it, and
    /// never lower than its floor.
    pub fn content(&self, look: &Look) -> Div {
        let row = div().flex().items_center().px(px(self.inset(look)));
        let space = &look.theme.space;
        match look.theme.parts.roles {
            true => row
                .gap(px(at(space.gap_glyph)))
                .py(px(at(space.inset_y)))
                .min_h(px(at(space.row_floor))),
            false => row.gap(px(self.gap)).py(px(self.inset_y)),
        }
    }
}

/// A button at a row's end. In a theme with roles its touch area reaches into
/// the row's insets, so it neither makes the row higher nor moves its glyph in
/// from the group's edge.
pub fn in_row<E: Styled>(look: &Look, button: E) -> E {
    if !look.theme.parts.roles {
        return button;
    }
    let reach = ((touch_size() - at(look.theme.sizes.glyph)) / 2.0).max(0.0);
    let inset_y = at(look.theme.space.inset_y);
    let inset = at(look.theme.space.inset);
    button.my(-px(reach.min(inset_y))).mr(-px(reach.min(inset)))
}

/// One row's share of a group, where a list draws a long group a row at a
/// time: the group's fill, edge and corners around `row`, the gap above the
/// first, and the group's name.
pub struct GroupRow {
    pub segment: Segment,
    /// The group's name, on its first row.
    pub label: Option<SharedString>,
    /// Whether it is the list's first: nothing is above its name.
    pub top: bool,
    /// An opaque fill in place of the group's.
    pub fill: Option<Hsla>,
    /// How far it is lifted off its group by a long press.
    pub lift: Option<f32>,
}

impl GroupRow {
    pub fn draw(self, look: &Look, own: &Row, row: impl IntoElement) -> Div {
        let Self {
            segment,
            label: name,
            top,
            fill,
            lift,
        } = self;
        let radius = px(look.group_radius());
        let edge = island_edge(look).filter(|_| fill.is_none());
        let mut island = div().bg(fill.unwrap_or_else(|| island_fill(look)));
        if segment.first {
            island = island.rounded_t(radius);
        }
        if segment.last {
            island = island.rounded_b(radius);
        }
        if let Some(color) = edge {
            let edge = px(floating::EDGE_WIDTH);
            island = island
                .border_color(color)
                .border_l(edge)
                .border_r(edge)
                .when(segment.first, |island| island.border_t(edge))
                .when(segment.last, |island| island.border_b(edge));
        }
        if let Some(t) = lift {
            island = island.shadow(lifted(t));
        }
        let (above, inside) = match look.theme.parts.label.place {
            LabelPlace::Above => (name, None),
            LabelPlace::Inside => (None, name),
        };
        let space = &look.theme.space;
        let gap = match (&above, top) {
            (Some(_), false) => at(space.label_above),
            _ => island_gap(),
        };
        let above = above.map(|name| {
            label(look, name)
                .px(px(own.inset(look)))
                .pb(px(at(space.label_below)))
        });
        div()
            .when(segment.first, |item| item.pt(px(gap)))
            .children(above)
            .child(
                island
                    .children(inside.map(|name| inner_label(look, own, name)))
                    .children(
                        (!segment.first)
                            .then(|| divider(look, own.divider))
                            .flatten(),
                    )
                    .child(row),
            )
    }
}

/// A group's name inside it, over its first row.
fn inner_label(look: &Look, own: &Row, name: SharedString) -> Div {
    label(look, name)
        .px(px(own.inset(look)))
        .pt(px(11.))
        .pb(px(3.))
}

/// A group that is not drawn a row at a time: `content` in `island`, with the
/// group's name where the theme puts it.
pub fn named_group(
    look: &Look,
    own: &Row,
    name: impl Into<SharedString>,
    island: Div,
    content: impl IntoElement,
) -> Div {
    match look.theme.parts.label.place {
        LabelPlace::Above => {
            let name = label(look, name).px(px(own.inset(look)));
            let below = at(look.theme.space.label_below);
            div().child(name.pb(px(below))).child(island.child(content))
        }
        LabelPlace::Inside => island
            .child(inner_label(look, own, name.into()))
            .child(content),
    }
}

/// The colour of `fill` where it is opaque: a theme's button and its shown
/// place are.
fn opaque(look: &Look, fill: Fill) -> u32 {
    let (rgb, alpha) = fill.resolve(&look.palette, look.accent);
    lerp_rgb(look.palette.raised, rgb, alpha)
}

/// The button that starts what a screen is for, New message or Start.
pub fn action(look: &Look) -> u32 {
    opaque(look, look.theme.parts.action)
}

/// Text and glyphs on `fill`: the accent's own, the foreground on a tier of
/// the palette, else what reads on it.
pub fn ink_on(look: &Look, fill: u32) -> u32 {
    let palette = &look.palette;
    if fill == look.accent {
        look.on_accent
    } else if look.theme.parts.roles && [palette.raised, palette.control].contains(&fill) {
        palette.foreground
    } else {
        on(fill)
    }
}

/// The mark on the shown place in navigation.
pub fn place(look: &Look) -> u32 {
    opaque(look, look.theme.parts.place)
}

/// Where the mark of the shown place is drawn on its way from one to
/// another: at once on the new one in a theme whose selection does not
/// travel.
pub fn place_at(look: &Look, sliding: f32, shown: usize) -> f32 {
    match look.theme.parts.place_slides {
        true => sliding,
        false => shown as f32,
    }
}

/// The dot on something not read yet.
pub fn unread(look: &Look) -> Hsla {
    fill(look, look.theme.parts.unread)
}

/// The panel of a menu, or of what a long press offers: it floats over
/// content. Denial's own is a glass group; a theme with opaque surfaces has a
/// panel with a hairline and the one floating shadow.
pub fn menu(look: &Look) -> Div {
    if !crate::flat(look) {
        return glass_group(look);
    }
    let palette = &look.palette;
    div()
        .occlude()
        .bg(solid(palette.panel))
        .rounded(px(look.group_radius()))
        .border(px(look.theme.elevation.hairline))
        .border_color(color(palette.separator, palette.separator_alpha))
        .shadow(shadow(look))
}

const PILL_WIDTH: f32 = 56.0;
const PILL_HEIGHT: f32 = 28.0;
const PILL_TOP: f32 = 6.0;

/// One tab of a [`tab_bar`].
pub struct Tab {
    pub name: SharedString,
    /// Its icon in a colour.
    pub glyph: Box<dyn Fn(Hsla) -> AnyElement>,
    /// Something small over the icon's corner.
    pub badge: Option<AnyElement>,
}

/// A tab bar at the window's bottom edge: opaque, the window's full width,
/// down to its edge with the gesture zone under the tabs. Each tab is its
/// icon over its name; the shown one's icon sits on the mark of the shown
/// place, at `sliding` on its way there. `blend` takes the colours along with
/// it, else they change half way. `tab` gives each its id and its click.
pub fn tab_bar(
    look: &Look,
    shown: usize,
    sliding: f32,
    blend: bool,
    tabs: Vec<Tab>,
    tab: impl Fn(Div, usize) -> Stateful<Div>,
) -> Div {
    let palette = &look.palette;
    let mark = place(look);
    let on_mark = ink_on(look, mark);
    let sliding = place_at(look, sliding, shown);
    let count = tabs.len().max(1) as f32;
    let pill = div()
        .absolute()
        .top(px(PILL_TOP))
        .left(relative((sliding + 0.5) / count))
        .ml(-px(PILL_WIDTH / 2.))
        .w(px(PILL_WIDTH))
        .h(px(PILL_HEIGHT))
        .rounded_full()
        .bg(solid(mark));
    let row = div().relative().h(px(mobile::TAB_BAR)).flex().child(pill);
    let row = row.children(tabs.into_iter().enumerate().map(|(ix, it)| {
        let away = (sliding - ix as f32).abs();
        let selected = away < 0.5;
        let under = match blend {
            true => (1.0 - away).clamp(0.0, 1.0),
            false => f32::from(u8::from(selected)),
        };
        let own = match selected {
            true => FontWeight::BOLD,
            false => FontWeight::MEDIUM,
        };
        let weight = match (look.theme.parts.roles, selected) {
            (true, false) => FontWeight(look.theme.weights.regular),
            _ => weight(look, own),
        };
        let glyph = solid(lerp_rgb(palette.secondary, on_mark, under));
        let face = div()
            .relative()
            .w(px(PILL_WIDTH))
            .h(px(PILL_HEIGHT))
            .flex()
            .items_center()
            .justify_center()
            .child((it.glyph)(glyph))
            .children(it.badge);
        let cell = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .items_center()
            .pt(px(PILL_TOP))
            .gap(px(2.))
            .text_size(text(look, 11.))
            .font_weight(weight)
            .text_color(solid(lerp_rgb(
                palette.secondary,
                palette.foreground,
                under,
            )));
        tab(cell, ix)
            .child(face)
            .child(div().max_w_full().truncate().child(it.name))
    }));
    div()
        .occlude()
        .backdrop_blur(px(floating::BACKDROP_BLUR))
        .bg(bar_fill(look))
        .border_t(px(floating::EDGE_WIDTH))
        .border_color(color(palette.foreground, palette.edge_alpha))
        .pb(px(mobile::GESTURE_INSET))
        .child(row)
}
