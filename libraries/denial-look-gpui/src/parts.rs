//! The parts every app draws its screens from: a section's name, the rows of
//! a group, the marks and buttons, the tab bar, a menu's panel. Each is drawn
//! as the theme says ([`denial_look::theme::Parts`]). Where Denial's own look
//! leaves a measure to the app, the app passes the one it has, and a theme
//! with roles puts its own in its place.

use denial_look::theme::{Case, Fill, Glyphs, Ink, LabelPlace, Metric};
use denial_look::{HEAVIER, Look, floating, gutter, island_gap, lerp, lerp_rgb, mobile, on, reads_on, touch_size};
use gpui::{
    AnyElement, BoxShadow, Div, ElementId, FontWeight, Hsla, Pixels, SharedString, Stateful, div, prelude::*, px,
    relative,
};

use crate::{
    Segment, bar_fill, chip, Ground, color, control, fill, glass_group, island_edge, island_fill, lifted, shadow, solid,
};

fn at(metric: Metric) -> f32 {
    metric.at(denial_look::session_input())
}

/// From a card's or a bar's edge to what is in it, so that it lines up with
/// the rows and the names of groups.
pub fn inset(look: &Look, own: f32) -> Pixels {
    px(match look.theme.parts.roles {
        true => at(look.theme.space.inset),
        false => own,
    })
}

/// As [`inset`], for a container whose children have `within` around their
/// content themselves.
pub fn inset_around(look: &Look, own: f32, within: f32) -> Pixels {
    px(match look.theme.parts.roles {
        true => (at(look.theme.space.inset) - within).max(0.0),
        false => own,
    })
}

/// From the window's edge to what floats or scrolls by itself.
pub fn edge(look: &Look, own: f32) -> Pixels {
    px(match look.theme.parts.roles {
        true => gutter(),
        false => own,
    })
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

/// The colour of a line between two rows; none where the theme tells rows
/// apart by their space.
pub fn divider_ink(look: &Look) -> Option<Hsla> {
    let line = color(look.palette.separator, look.palette.separator_alpha);
    look.theme.elevation.row_dividers.then_some(line)
}

/// A line between two rows, from `indent` in.
pub fn divider(look: &Look, indent: f32) -> Option<Div> {
    divider_ink(look).map(|line| div().h(px(1.)).ml(px(indent)).bg(line))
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

/// Between a name and the line under it, in one block of text.
pub fn line_gap(look: &Look, own: f32) -> Pixels {
    px(match look.theme.parts.roles {
        true => at(look.theme.space.gap_line),
        false => own,
    })
}

/// What a row's highlight follows the press of.
const ROW: &str = "denial-row";

/// A row to press. Its highlight is a pill set in from the row in a theme with
/// roles, so two of them never touch; in Denial's own look it fills the row,
/// the corners of the group's last row with it.
pub fn row(look: &Look, own: &Row, id: impl Into<ElementId>, segment: Segment) -> Stateful<Div> {
    let content = own.content(look).id(id).cursor_pointer();
    if look.theme.parts.roles {
        return highlight(look, content, false);
    }
    let pressed = crate::pressed_fill(look);
    content
        .when(segment.last, |row| {
            row.rounded_b(px(look.group_radius()))
        })
        .active(move |row| row.bg(pressed))
}

/// The highlight of a theme with roles on `row`, which has no children yet:
/// they are drawn over it. A pointer lights it too with `hover`.
pub fn highlight(look: &Look, row: Stateful<Div>, hover: bool) -> Stateful<Div> {
    let inset = at(look.theme.space.highlight);
    let (pressed, hovered) = (crate::pressed_fill(look), crate::hover_fill(look));
    let pill = div()
        .id("press")
        .absolute()
        .inset(px(inset))
        .rounded(px(look.nested(look.group_radius(), inset)))
        .when(hover, |pill| pill.group_hover(ROW, move |pill| pill.bg(hovered)))
        .group_active(ROW, move |pill| pill.bg(pressed));
    row.relative().group(ROW).child(pill)
}

/// How far the touch area of an icon button reaches past its glyph.
fn reach(look: &Look) -> f32 {
    ((touch_size() - at(look.theme.sizes.glyph)) / 2.0).max(0.0)
}

/// A control at a row's end: a switch, a button with a name or a fill. In a
/// theme with roles its touch area reaches into the row's insets over and
/// under it, so it does not make the row higher.
pub fn in_row<E: Styled>(look: &Look, control: E) -> E {
    match look.theme.parts.roles {
        true => control.my(-px(reach(look).min(at(look.theme.space.inset_y)))),
        false => control,
    }
}

/// An icon button without a fill at a row's end: as [`in_row`], with its
/// glyph on the row's inset and not in from it.
pub fn glyph_in_row<E: Styled>(look: &Look, button: E) -> E {
    match look.theme.parts.roles {
        true => in_row(look, button).mr(-px(reach(look).min(at(look.theme.space.inset)))),
        false => button,
    }
}

/// A switch at a row's end, `track` wide in the middle of a touch area: the
/// track ends on the row's inset.
pub fn switch_in_row<E: Styled>(look: &Look, track: f32, switch: E) -> E {
    match look.theme.parts.roles {
        true => in_row(look, switch).mr(-px(((touch_size() - track) / 2.0).max(0.0))),
        false => switch,
    }
}

/// What a leading glyph stands on in Denial's look.
#[derive(Clone, Copy)]
pub struct Plate {
    pub size: f32,
    /// Its corner; none for a disc.
    pub radius: Option<Pixels>,
    pub glyph: f32,
    /// The glyph's colour, and whether it says something, as a missed call's
    /// does: else a bare glyph is quieter.
    pub ink: Hsla,
    pub telling: bool,
}

/// A glyph that leads a row or a card, on its plate or bare as the theme has
/// it. `glyph` draws it in a size and a colour.
pub fn plate<E: IntoElement>(look: &Look, own: Plate, glyph: impl Fn(Pixels, Hsla) -> E) -> Div {
    if look.theme.components.glyphs == Glyphs::Bare {
        let ink = match own.telling {
            true => own.ink,
            false => solid(look.palette.secondary),
        };
        let size = px(at(look.theme.sizes.glyph));
        return div().flex_none().child(glyph(size, ink));
    }
    let plate = div()
        .flex_none()
        .size(px(own.size))
        .flex()
        .items_center()
        .justify_center()
        .bg(control(look).bare())
        .child(glyph(px(own.glyph), control(look).mark(own.ink)));
    match own.radius {
        Some(radius) => plate.rounded(radius),
        None => plate.rounded_full(),
    }
}

/// The track and the knob of a switch that is on: the accent's one place in
/// an app, but for Undo. Its track is never the one of a switch that is off, a
/// control's fill, whatever the accent is.
pub fn switch_on(look: &Look) -> (u32, u32) {
    let on = Ground::accent(look);
    // Apps draw the knob of one that is off in inks of their own, so only the
    // track counts.
    let off = control(look).inked(on.ink_rgb());
    let under = Ground::of(look, Fill::Clear).drawn();
    let on = on.told_from(look, &off, under);
    (on.opaque(), on.ink_rgb())
}

/// A group's name, on its first row.
pub struct Name {
    text: SharedString,
    /// Whether it opens its list: nothing is above it.
    top: bool,
}

impl Name {
    /// The name `text` on item `ix` of a list.
    pub fn at(ix: usize, text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            top: ix == 0,
        }
    }
}

/// One row's share of a group, where a list draws a long group a row at a
/// time: the group's fill, edge and corners around `row`, the gap above the
/// first, and the group's name.
pub struct GroupRow {
    pub segment: Segment,
    /// The group's name, on its first row.
    pub name: Option<Name>,
    /// An opaque fill in place of the group's.
    pub fill: Option<Hsla>,
    /// How far it is lifted off its group by a long press.
    pub lift: Option<f32>,
}

impl GroupRow {
    pub fn draw(self, look: &Look, own: &Row, row: impl IntoElement) -> Div {
        let Self {
            segment,
            name,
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
        let gap = match &above {
            Some(name) if !name.top => at(space.label_above),
            _ => island_gap(),
        };
        let above = above.map(|name| {
            label(look, name.text)
                .px(px(own.inset(look)))
                .pb(px(at(space.label_below)))
        });
        div()
            .when(segment.first, |item| item.pt(px(gap)))
            .children(above)
            .child(
                island
                    .children(inside.map(|name| inner_label(look, own, name.text)))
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

/// A section of a page that scrolls as a whole, `island` under its name: a
/// chip over it in Denial's look, else the section's name as in a list. The
/// page keeps `island_gap` between its sections; `top` opens it.
pub fn captioned(look: &Look, own: &Row, name: &str, top: bool, island: Div) -> Div {
    if !look.theme.parts.roles {
        return div()
            .flex()
            .flex_col()
            .gap(px(gutter()))
            .child(div().flex().child(chip(look).child(name.to_owned())))
            .child(island);
    }
    let space = &look.theme.space;
    let above = match top {
        true => 0.0,
        false => (at(space.label_above) - island_gap()).max(0.0),
    };
    let name = label(look, name.to_owned()).px(px(own.inset(look)));
    div()
        .pt(px(above))
        .child(name.pb(px(at(space.label_below))))
        .child(island)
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

/// What the button beside the action stands on, for its press.
pub fn secondary_ground(look: &Look) -> Ground {
    Ground::of(look, look.theme.parts.secondary)
}

/// The fill and the text of a button beside the action, Cancel.
pub fn secondary(look: &Look) -> (Hsla, u32) {
    let palette = &look.palette;
    let own = look.theme.parts.secondary;
    let ink = match own {
        Fill::Clear => palette.secondary,
        _ => palette.foreground,
    };
    let ground = Ground::of(look, own);
    (ground.bare(), ground.reads(ink))
}

/// Text and glyphs on `fill`: the accent's own, the foreground on a tier of
/// the palette, else what reads on it.
pub fn ink_on(look: &Look, fill: u32) -> u32 {
    let palette = &look.palette;
    if fill == look.accent {
        reads_on(look.on_accent, &[fill])
    } else if look.theme.parts.roles && [palette.raised, palette.control].contains(&fill) {
        palette.foreground
    } else {
        on(fill)
    }
}

/// Your side of a conversation.
pub fn own(look: &Look) -> u32 {
    opaque(look, look.theme.parts.own)
}

/// Words and glyphs that stand out from the text around them.
pub fn mark_ink(look: &Look) -> Hsla {
    solid(look.ink(look.theme.parts.mark))
}

/// What is drawn to stand out, as a timer's ring or a clock's hand is: the
/// accent itself where the theme marks with it, which text may not take.
pub fn mark_fill(look: &Look) -> Hsla {
    match look.theme.parts.mark {
        Ink::Accent => solid(look.accent),
        ink => solid(look.ink(ink)),
    }
}

/// [`mark_fill`] on `ground`, as a field's cursor is.
pub(crate) fn mark_on(look: &Look, ground: &Ground) -> Hsla {
    ground.mark(mark_fill(look))
}

/// A shadow under something in the flow, as a large avatar is; none in a
/// theme that keeps its shadow for what floats.
pub fn flow_shadow(look: &Look) -> Vec<BoxShadow> {
    match look.theme.elevation.island_shadow {
        true => shadow(look),
        false => Vec::new(),
    }
}

/// The colours of an option, and of the picked one, for what is drawn on the
/// way between them.
#[derive(Clone, Copy)]
pub struct Choice {
    rest: Hsla,
    pub picked: Hsla,
    ink: u32,
    picked_ink: u32,
    /// Each with what it stands on, for its press.
    grounds: [Ground; 2],
    /// Whether the picked one's name is also written stronger, which tells it
    /// apart whatever the fills do.
    weighs: bool,
}


impl Choice {
    pub fn of(look: &Look) -> Self {
        let states = &look.theme.states;
        let written = |weight: FontWeight| look.text_weight(weight.0);
        let heavier = written(FontWeight::SEMIBOLD) - written(FontWeight::NORMAL);
        Self {
            weighs: look.theme.parts.roles && heavier.abs() >= HEAVIER,
            ..Self::new(look, states.segment_track, states.picked)
        }
    }

    /// As [`Choice::of`], where the picked one is in the accent beside others on
    /// a control's fill.
    pub fn accented(look: &Look) -> Self {
        Self::new(look, look.theme.states.control, Fill::Accent)
    }

    /// As [`Choice::of`], where the options share one track and the picked
    /// one's fill is drawn over it.
    pub fn in_track(look: &Look) -> Self {
        Self::over_track(look, Ground::of(look, look.theme.states.segment_track))
    }

    /// As [`Choice::in_track`], where the others are written in `ink`.
    pub fn in_track_inked(look: &Look, ink: u32) -> Self {
        let track = Ground::of(look, look.theme.states.segment_track);
        Self::over_track(look, track.inked(track.reads(ink)))
    }

    fn over_track(look: &Look, track: Ground) -> Self {
        let states = &look.theme.states;
        let picked = track.with(look, states.picked);
        let ink = match states.picked {
            Fill::Accent => look.on_accent,
            Fill::Secondary | Fill::Ink(_) => {
                picked.reads(ink_on(look, opaque(look, states.picked)))
            }
            _ => picked.reads(look.palette.foreground),
        };
        Self::drawn(track, picked.inked(ink).told_from(look, &track, track.drawn()))
    }

    fn new(look: &Look, off: Fill, on: Fill) -> Self {
        let picked = Ground::of(look, on);
        let ink = match on {
            Fill::Accent => look.on_accent,
            _ => picked.reads(ink_on(look, opaque(look, on))),
        };
        Self::beside(look, off, picked.inked(ink))
    }

    /// `on` beside an option that is `off`, each on the group they are in.
    fn beside(look: &Look, off: Fill, on: Ground) -> Self {
        let rest = Ground::of(look, off);
        let under = Ground::of(look, Fill::Clear).drawn();
        Self::drawn(rest, on.told_from(look, &rest, under))
    }

    fn drawn(rest: Ground, picked: Ground) -> Self {
        Self {
            rest: rest.bare(),
            picked: picked.bare(),
            ink: rest.ink_rgb(),
            picked_ink: picked.ink_rgb(),
            grounds: [rest, picked],
            weighs: false,
        }
    }

    /// This one, and the other of the two.
    fn sides(&self, on: bool) -> (&Ground, &Ground) {
        let [off, picked] = &self.grounds;
        if on { (picked, off) } else { (off, picked) }
    }

    /// The fill of an option while it is pressed or under a pointer: `own`,
    /// what the theme has for that, while the ink of one that is `on`, or not,
    /// reads on it and it is not taken for the other of the two at rest.
    pub fn lit(&self, on: bool, own: Hsla) -> Hsla {
        let (ground, other) = self.sides(on);
        match self.weighs {
            true => ground.lit(own),
            false => ground.lit_beside(own, other, ground.under(), ground.bare()),
        }
    }

    /// As [`Choice::lit`], for an option without a fill in a shared track.
    pub fn lit_in_track(&self, own: Hsla) -> Hsla {
        let (ground, other) = self.sides(false);
        ground.lit_beside(own, other, ground.drawn(), own.opacity(0.0))
    }

    /// What is pressed behind a tile that keeps its fill, with its name under
    /// it: `own`, or nothing where the tile would be taken for the other.
    pub fn behind(&self, on: bool, own: Hsla) -> Hsla {
        let (ground, other) = self.sides(on);
        ground.backed_beside(own, other)
    }

    /// The fill and the ink of one that is `on`, or not.
    pub fn face(&self, on: bool) -> (Hsla, Hsla) {
        let (ground, _) = self.sides(on);
        (ground.bare(), ground.ink())
    }

    /// As [`Choice::of`], where several options can be on, or none.
    pub fn toggles(look: &Look) -> Self {
        Self::between(look, look.theme.parts.toggled)
    }

    /// As [`Choice::toggles`], for options that are circles; [`Choice::circle`]
    /// draws one.
    pub fn round(look: &Look) -> Self {
        Self::between(look, look.theme.parts.round_toggled)
    }

    /// The round tiles of a call: as [`Choice::round`] in a theme with roles,
    /// else filled with the foreground where they are on.
    pub fn tiles(look: &Look) -> Self {
        if look.theme.parts.roles {
            return Self::round(look);
        }
        let palette = &look.palette;
        let on = Ground::tinted(look, palette.foreground, 1.0).inked(palette.canvas);
        Self::beside(look, look.theme.states.control, on)
    }

    /// The places of a side list: the shown one on [`place`]'s mark, the others
    /// on the list, with their glyphs quieter.
    pub fn places(look: &Look) -> Self {
        let mark = place(look);
        let rest = Ground::of(look, Fill::Clear).inked(look.palette.secondary);
        Self::drawn(rest, Ground::tinted(look, mark, 1.0).inked(ink_on(look, mark)))
    }

    fn between(look: &Look, on: Fill) -> Self {
        let off = look.theme.states.control;
        match on == off {
            true => {
                let ground = Ground::of(look, on);
                Self::beside(look, off, ground.inked(ground.reads(look.accent_text)))
            }
            false => Self::new(look, off, on),
        }
    }

    /// The fill, `t` of the way to picked.
    pub fn fill(&self, t: f32) -> Hsla {
        let (a, b) = (self.rest.to_rgb(), self.picked.to_rgb());
        gpui::Rgba {
            r: lerp(a.r, b.r, t),
            g: lerp(a.g, b.g, t),
            b: lerp(a.b, b.b, t),
            a: lerp(a.a, b.a, t),
        }
        .into()
    }

    /// A round option `size` wide, `t` of the way to on: its letter or glyph
    /// goes in it, and takes its ink.
    pub fn circle(&self, size: f32, t: f32) -> Div {
        div()
            .flex_none()
            .size(px(size))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(self.fill(t))
            .text_color(self.ink(t))
    }

    /// Its text, `t` of the way to picked.
    pub fn ink(&self, t: f32) -> Hsla {
        solid(lerp_rgb(self.ink, self.picked_ink, t))
    }
}

/// A small mark on something chosen or put off, its fill and its text: a
/// faint accent at `alpha`, else the fill of what is picked.
pub fn tint(look: &Look, alpha: f32) -> (Hsla, Hsla) {
    match look.theme.states.picked {
        Fill::Accent => (solid(look.accent).opacity(alpha), solid(look.accent_text)),
        picked => {
            let ground = Ground::of(look, picked);
            (ground.bare(), ground.ink())
        }
    }
}

/// The fill and the text of a small option that is `on` where several can be,
/// or none: in Denial's look on a faint accent at `alpha`, and quieter while
/// it is off.
pub fn toggle_tint(look: &Look, alpha: f32, on: bool) -> (Hsla, Hsla) {
    if !look.theme.parts.roles {
        let off = control(look);
        if !on {
            return (off.bare(), off.secondary());
        }
        if look.theme.id == denial_look::theme::DENIAL.id {
            return tint(look, alpha);
        }
        let own = match look.theme.states.picked {
            Fill::Accent => {
                Ground::tinted(look, look.accent, alpha).inked(look.accent_text)
            }
            picked => Ground::of(look, picked),
        };
        let under = Ground::of(look, Fill::Clear).drawn();
        // One that is off is written in the quieter ink.
        let off = off.inked(off.reads(look.palette.secondary));
        let on = own.told_from(look, &off, under);
        return (on.bare(), on.ink());
    }
    let choice = Choice::toggles(look);
    let t = f32::from(u8::from(on));
    (choice.fill(t), choice.ink(t))
}

/// The mark on the shown place in navigation. It always shows on the bar or
/// the list it is in; [`ink_on`] says what is drawn on it.
pub fn place(look: &Look) -> u32 {
    let own = opaque(look, look.theme.parts.place);
    let bar = Ground::of(look, Fill::Clear);
    let mark = Ground::tinted(look, own, 1.0).inked(ink_on(look, own));
    // The glyph takes its ink from the mark, so only the fill tells it apart.
    let rest = bar.inked(mark.ink_rgb());
    mark.told_from(look, &rest, bar.drawn()).opaque()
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

/// The width of the mark on the shown tab.
pub const PILL_WIDTH: f32 = 56.0;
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

/// Where a [`tab_bar`] is.
pub struct Shown {
    /// Where the mark of the shown tab is, in tabs, on its way there.
    pub sliding: f32,
    /// Whether the colours go along with it; else they change half way.
    pub blend: bool,
    /// The mark's width in Denial's look, [`PILL_WIDTH`] but for apps that
    /// drew their own.
    pub pill: f32,
    /// The window's width, for an app that placed its mark in pixels: those
    /// round apart from a share of the width.
    pub window: Option<f32>,
}

/// A tab bar at the window's bottom edge: opaque, the window's full width,
/// down to its edge with the gesture zone under the tabs. Each tab is its
/// icon over its name; the shown one's icon sits on the mark of the shown
/// place. `tab` gives each its id and its click.
pub fn tab_bar(
    look: &Look,
    shown: Shown,
    tabs: Vec<Tab>,
    tab: impl Fn(Div, usize) -> Stateful<Div>,
) -> Div {
    let blend = shown.blend;
    let width = match look.theme.parts.roles {
        true => PILL_WIDTH,
        false => shown.pill,
    };
    let palette = &look.palette;
    let mark = place(look);
    let on_mark = ink_on(look, mark);
    let sliding = shown.sliding;
    let count = tabs.len().max(1) as f32;
    let pill = div().absolute().top(px(PILL_TOP));
    let pill = match shown.window {
        Some(window) => {
            let cell = (window / count).max(1.0);
            pill.left(px(sliding * cell + (cell - width) / 2.0))
        }
        None => pill
            .left(relative((sliding + 0.5) / count))
            .ml(-px(width / 2.)),
    };
    let pill = pill
        .w(px(width))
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
            .w(px(width))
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
