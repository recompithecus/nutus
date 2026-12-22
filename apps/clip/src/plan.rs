//! Clip's layout: one pure function of the container's width and height,
//! in the app's units, and two state flags, `editing_text` and
//! `timeline_open`. No device, orientation, input, clip or length goes in.
//! Every constant is a guess until measured on the phone.
//!
//! Ported from the approved mock-up's `plan.js`, `plan-one.js` and
//! `plan-timeline.js`, on the parts of Markup's layout in
//! `denial_markup_kit::plan`; `plan_tests.rs` holds the mock-up's boundary
//! tests. Where the mock-up and the built Markup differ (a second tool row
//! is one button high, not a bar less its padding), the built app wins.

use denial_markup_kit::geom::Rect;
use denial_markup_kit::plan::{
    Axis, Group, GroupId, Item, K, Labels, Mode, Options, Packed, Placed, Plan, RailGeometry, TEXT_GROUP, TOOL_DROP, TOOLS, base, column_items,
    pack_tools, pack_top_with, place_text_bar, place_tool_rows, place_top, tool_cell,
};

/// A handle's reach outside the lane; the lane keeps this from the track's
/// ends.
pub const TL_EAR: f32 = 28.0;
/// A handle's reach into the lane: with `TL_EAR`, one 48 u target.
pub const TL_GRAB_IN: f32 = 20.0;
/// The narrowest lane that may sit inline in a shared row.
pub const TRACK_MIN: f32 = 144.0;
/// "0:04 / 0:14" at 12 u, tabular.
pub const TL_READOUT: f32 = 76.0;
/// The timeline group at a band's end while typing.
pub const TL_END_W: f32 = 280.0;
/// The canvas keeps this width beside that group.
pub const TYPING_CANVAS_MIN: f32 = 240.0;

/// The state the layout depends on beside the container's size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub editing_text: bool,
    /// The one bar shows Play and the track in place of its buttons.
    pub timeline_open: bool,
}

/// Where the timeline is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineAt {
    /// A row of its own (bars).
    Row,
    /// A bar under the canvas, between the rails.
    Under,
    /// Inline in the one bar.
    Inline,
    /// Behind the Timeline button of the one bar.
    Button,
    /// The one bar swapped for Timeline, Play and the track.
    Open,
    /// A "Timeline" row in More.
    More,
    /// Typing in a short band: a group at the band's tool-side end.
    End,
    /// Typing where the share cannot pay for it: back when the text ends.
    None,
}

/// The rows of a bars layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rows {
    /// Top bar, timeline, options row, tool bar.
    Four,
    /// Top bar, timeline, tool bar with Style.
    Three,
    /// The timeline and one bar.
    TimelineOne,
    /// One bar.
    One,
    /// Typing: top bar, timeline, text bar.
    TopTimelineText,
    /// Typing: top bar, text bar.
    TopText,
    /// Typing: the text bar alone.
    Text,
}

/// The layout, and what Clip's own parts need of it.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipPlan {
    pub plan: Plan,
    pub rows: Option<Rows>,
    pub timeline: TimelineAt,
    /// The time readout is inline beside the track.
    pub readout: bool,
}

#[cfg(test)]
impl ClipPlan {
    /// The track's lane: the drawn strip, `TL_EAR` inside the track's ends.
    pub fn lane(&self) -> Option<Rect> {
        lane_of(&self.plan)
    }
}

/// The lane of a plan's track, when the track is placed.
pub fn lane_of(plan: &Plan) -> Option<Rect> {
    plan.rect_of(Item::Track).map(|t| Rect::new(t.x + TL_EAR, t.y, (t.w - 2.0 * TL_EAR).max(0.0), t.h))
}

/// The height from which the timeline may have its own bar under the
/// canvas (rails).
pub fn timeline_floor(k: &K) -> f32 {
    (k.bar + k.gut) / k.share
}

/// The layout for a `w` × `h` u container.
pub fn plan(w: f32, h: f32, state: State, k: &K) -> ClipPlan {
    let wide = w / h.max(f32::MIN_POSITIVE) >= k.rail_aspect;
    match (state.editing_text, wide) {
        (true, true) => rails_typing(w, h, k),
        (true, false) => bars_typing(w, h, k),
        (false, true) => rails(w, h, k, state),
        (false, false) => bars(w, h, k, state),
    }
}

// ---- the timeline's parts ---------------------------------------------

struct TrackItems {
    items: Vec<Placed>,
    readout: bool,
    lane: f32,
}

/// Play, the track and, where it fits, the readout in `[x, x + w)`.
fn track_items(x: f32, y: f32, w: f32, k: &K) -> TrackItems {
    let rest = w - k.btn;
    let readout = rest - 2.0 * TL_EAR - TL_READOUT >= TRACK_MIN;
    let tw = rest - if readout { TL_READOUT } else { 0.0 };
    let mut items = vec![
        Placed { item: Item::Play, rect: Rect::new(x, y, k.btn, k.btn) },
        Placed { item: Item::Track, rect: Rect::new(x + k.btn, y, tw, k.btn) },
    ];
    if readout {
        items.push(Placed { item: Item::Time, rect: Rect::new(x + k.btn + tw, y, TL_READOUT, k.btn) });
    }
    TrackItems { items, readout, lane: (tw - 2.0 * TL_EAR).max(0.0) }
}

/// The timeline as its own glass group: a row, or the bar under the canvas.
fn place_timeline(x: f32, y: f32, w: f32, k: &K) -> (Group, bool, f32) {
    let t = track_items(x + k.pad(), y + k.pad(), w - 2.0 * k.pad(), k);
    (Group { id: GroupId::Timeline, rect: Rect::new(x, y, w, k.bar), axis: Axis::Row, cols: 1, slots: 0, items: t.items }, t.readout, t.lane)
}

// ---- bars: narrow-tall. Height decides the rows; the timeline's row
// outlives the options row.

fn row(k: &K) -> f32 {
    k.gut + k.bar
}

fn four_rows(k: &K) -> f32 {
    3.0 * row(k) + k.opt_row + 2.0 * k.gut
}

fn three_rows(k: &K) -> f32 {
    3.0 * row(k) + k.gut
}

fn two_rows(k: &K) -> f32 {
    2.0 * row(k) + k.gut
}

fn top(inner: f32, k: &K) -> Packed {
    pack_top_with(inner, k, [Item::Sound, Item::Share])
}

fn bars(w: f32, h: f32, k: &K, state: State) -> ClipPlan {
    let inner = w - 2.0 * k.gut - 2.0 * k.pad();
    let fits = |chrome: f32| chrome <= k.share * h;
    let rows = if fits(four_rows(k)) {
        Rows::Four
    } else if fits(three_rows(k)) {
        Rows::Three
    } else if fits(two_rows(k)) {
        return one_bar(w, h, k, state, true);
    } else {
        return one_bar(w, h, k, state, false);
    };
    let top = top(inner, k);
    let options_inline = rows == Rows::Four;
    let base_h = if options_inline { four_rows(k) } else { three_rows(k) };
    let extra: &[Item] = if options_inline { &[] } else { &[Item::Style] };
    let tools = pack_tools(inner, h, k, extra, base_h);
    let bottom_h = k.bar + (tools.rows as f32 - 1.0) * k.btn;
    let chrome = base_h + bottom_h - k.bar;
    let gw = w - 2.0 * k.gut;
    let mut plan = base(Mode::Bars, w, h);
    plan.groups.push(place_top(&top, k.gut, k.gut, gw, k, k.pad(), GroupId::Top));
    let tools_y = h - k.gut - bottom_h;
    let mut y = tools_y;
    let mut options = None;
    if options_inline {
        y -= k.gut + k.opt_row;
        let slots = if (inner / k.btn).floor() as usize >= k.opt_full { k.opt_full } else { k.opt_short };
        options = Some(Group { id: GroupId::Options, rect: Rect::new(k.gut, y, gw, k.opt_row), axis: Axis::Row, cols: 1, slots, items: Vec::new() });
        plan.opt_slots = slots;
        plan.options = if slots == k.opt_full { Options::Full } else { Options::Short };
    } else {
        plan.options = Options::Popover;
    }
    y -= k.gut + k.bar;
    let (timeline, readout, lane) = place_timeline(k.gut, y, gw, k);
    plan.groups.push(timeline);
    plan.groups.extend(options);
    plan.groups.push(place_tool_rows(&tools.items, k.gut, tools_y, gw, bottom_h, tools.rows, k));
    plan.sep = top.sep;
    plan.tool_rows = tools.rows;
    plan.more = top.more;
    plan.more_tools = tools.more_tools;
    plan.labels = match k.labels {
        Labels::Always => true,
        Labels::Never => false,
        Labels::Fit => {
            let cell = tool_cell(inner, tools.items.len().div_ceil(tools.rows));
            k.label_fits(k.pill(Rect::new(0.0, 0.0, cell, k.btn)).w, k.label_w)
        }
    };
    plan.chrome = chrome;
    plan.canvas = Rect::new(k.gut, k.gut + k.bar + k.gut, gw, (h - chrome).max(0.0));
    plan.below_floor = top.below_floor || tools.below_floor || lane < k.btn;
    ClipPlan { plan, rows: Some(rows), timeline: TimelineAt::Row, readout }
}

// ---- the one bar: Close | timeline | tool | Style | Undo Redo | More |
// Done in one row. Where the row is wide the track lies inline; where it
// is not, a Timeline button swaps the bar for Play and the track, and as
// the last step that button moves into More.

fn cell(item: Item, x: f32, y: f32, k: &K) -> Placed {
    Placed { item, rect: Rect::new(x, y, k.btn, k.btn) }
}

/// `own_row`: the timeline has its own row above the bar; else it must
/// share the bar.
fn one_bar(w: f32, h: f32, k: &K, state: State, own_row: bool) -> ClipPlan {
    use Item::*;
    let inner = w - 2.0 * k.gut - 2.0 * k.pad();
    // Below the floor: one bar at BTN.
    let short = h < 2.0 * k.btn + k.gut;
    let bar_h = if short { k.btn } else { k.bar };
    let pad = if short { 0.0 } else { k.pad() };
    let y = (h - k.gut - bar_h).max(0.0);
    let (gx, gw) = (k.gut, w - 2.0 * k.gut);
    let mut more = vec![Crop, Sound, Share];
    let mut plan = base(Mode::Bars, w, h);
    plan.options = Options::Popover;
    let bar = |items: Vec<Placed>| Group { id: GroupId::Bottom, rect: Rect::new(gx, y, gw, bar_h), axis: Axis::Row, cols: 1, slots: 0, items };
    let rows = Some(if own_row { Rows::TimelineOne } else { Rows::One });
    // Inline needs Play, both ears and the narrowest lane beside every button.
    let inline_fits = inner - 8.0 * k.btn - 2.0 * TL_EAR >= TRACK_MIN;
    let mut chrome = k.gut + bar_h + k.gut;
    if !own_row && !inline_fits && state.timeline_open {
        // The swapped bar: Timeline (lit, to go back), Play, the track.
        let t = track_items(gx + pad + k.btn, y + pad, inner - k.btn, k);
        let mut items = vec![cell(TimeToggle, gx + pad, y + pad, k)];
        items.extend(t.items);
        plan.more = more;
        plan.groups = vec![bar(items)];
        plan.chrome = chrome;
        plan.canvas = Rect::new(k.gut, 0.0, gw, (h - chrome).max(0.0));
        plan.below_floor = short || t.lane < k.btn;
        return ClipPlan { plan, rows, timeline: TimelineAt::Open, readout: t.readout };
    }
    let mut left = vec![Close, Tool, Style];
    let right = [Undo, Redo, More, Done];
    let mut timeline = if own_row { TimelineAt::Row } else { TimelineAt::Inline };
    if timeline == TimelineAt::Inline && !inline_fits {
        timeline = TimelineAt::Button;
        left = vec![Close, TimeToggle, Tool, Style];
    }
    // Buttons leave to More in this order: Style, the tool, then Timeline.
    for (item, as_row) in [(Style, Style), (Tool, Tools), (TimeToggle, Item::Timeline)] {
        if (left.len() + right.len()) as f32 * k.btn <= inner {
            break;
        }
        if !left.contains(&item) {
            continue;
        }
        left.retain(|kept| *kept != item);
        more.insert(0, as_row);
        if item == TimeToggle {
            timeline = TimelineAt::More;
        }
    }
    let n = (left.len() + right.len()) as f32;
    let mut below_floor = short || n * k.btn > inner;
    let sep = if n * k.btn + 3.0 * k.sep <= inner { k.sep } else { 0.0 };
    let mut items = Vec::new();
    let mut readout = false;
    if timeline == TimelineAt::Inline {
        // Close, Play, the track (it takes the spare width), then the rest.
        let mut x = gx + pad;
        items.push(cell(Close, x, y + pad, k));
        x += k.btn;
        let rest: Vec<Item> = left[1..].iter().chain(right.iter()).copied().collect();
        let tw = inner - k.btn - rest.len() as f32 * k.btn;
        let t = track_items(x, y + pad, tw, k);
        readout = t.readout;
        items.extend(t.items);
        x += tw;
        for item in rest {
            items.push(cell(item, x, y + pad, k));
            x += k.btn;
        }
    } else {
        // The left part from the left; More and Done from the right;
        // history centred between.
        let mut x = gx + pad;
        for &item in &left {
            items.push(cell(item, x, y + pad, k));
            x += k.btn;
        }
        let left_end = x;
        let rx = gx + gw - pad - 2.0 * k.btn;
        let right_start = rx - sep;
        let mx = (gx + gw / 2.0 - k.btn).max(left_end + sep).min(right_start - 2.0 * k.btn);
        items.extend([cell(Undo, mx, y + pad, k), cell(Redo, mx + k.btn, y + pad, k), cell(More, rx, y + pad, k), cell(Done, rx + k.btn, y + pad, k)]);
    }
    if timeline == TimelineAt::Row {
        let (group, inline, lane) = place_timeline(gx, y - k.gut - k.bar, gw, k);
        readout = inline;
        below_floor |= lane < k.btn;
        plan.groups.push(group);
        chrome += k.bar + k.gut;
    }
    plan.groups.push(bar(items));
    plan.sep = sep;
    plan.more = more;
    plan.chrome = chrome;
    plan.canvas = Rect::new(k.gut, 0.0, gw, (h - chrome).max(0.0));
    plan.below_floor = below_floor;
    ClipPlan { plan, rows, timeline, readout }
}

// ---- rails: wide-short. Chrome goes to the plentiful axis; the timeline
// lies under the canvas, between the rails.

struct RailState {
    tools: Vec<Item>,
    more_tools: Vec<Item>,
    more: Vec<Item>,
    output: bool,
    style: bool,
}

impl RailState {
    fn tool_items(&self) -> Vec<Item> {
        let mut items = self.tools.clone();
        if !self.more_tools.is_empty() {
            items.push(Item::MoreTools);
        }
        if self.style {
            items.push(Item::Style);
        }
        items
    }

    fn action_items(&self) -> Vec<Item> {
        let mut items = vec![Item::Close, Item::Undo, Item::Redo];
        if self.output {
            items.extend([Item::Sound, Item::Share]);
        }
        if !self.more.is_empty() {
            items.push(Item::More);
        }
        items.push(Item::Done);
        items
    }

    /// The chrome's width with tool cells `cell` wide.
    fn total(&self, geometry: &RailGeometry, opt_n: usize, k: &K, cell: f32) -> f32 {
        geometry.width_of(self.tool_items().len(), geometry.slots, cell)
            + if self.style { 0.0 } else { geometry.width(opt_n, geometry.slots) }
            + geometry.width(self.action_items().len(), geometry.slots)
            + k.gut
    }
}

fn fallback(w: f32, h: f32, k: &K, state: State) -> ClipPlan {
    let mut out = one_bar(w, h, k, state, false);
    out.plan.fallback = true;
    out
}

fn rails(w: f32, h: f32, k: &K, state: State) -> ClipPlan {
    // The timeline's bar must be affordable on the short axis, and the
    // rails on the long one. Otherwise the one bar is the cheaper
    // structure: in a wide band it holds the track inline.
    if h < timeline_floor(k) {
        return fallback(w, h, k, state);
    }
    let geometry = RailGeometry::new(h, k);
    let mut st = RailState { tools: TOOLS.iter().copied().chain([Item::Crop]).collect(), more_tools: Vec::new(), more: Vec::new(), output: true, style: false };
    let opt_n = if geometry.slots >= k.opt_full { k.opt_full } else { k.opt_short };
    let budget = k.share * w;
    // A name is a readout: the steps are taken on cells without names, so
    // a name never costs a control its place.
    let plain = k.rail_cell(k.labels == Labels::Always);
    for step in 0..3 {
        if st.total(&geometry, opt_n, k, plain) <= budget {
            break;
        }
        match step {
            0 => {
                st.output = false;
                st.more.extend([Item::Sound, Item::Share]);
            }
            1 => st.style = true,
            _ => {
                st.tools.retain(|item| *item != Item::Crop);
                st.more.insert(0, Item::Crop);
            }
        }
    }
    while st.total(&geometry, opt_n, k, plain) > budget && st.tools.len() > 2 {
        let Some(drop) = TOOL_DROP.into_iter().find(|tool| st.tools.contains(tool)) else {
            break;
        };
        st.tools.retain(|item| *item != drop);
        st.more_tools.push(drop);
    }
    if st.total(&geometry, opt_n, k, plain) > budget {
        return fallback(w, h, k, state);
    }
    let labels = match k.labels {
        Labels::Always => true,
        Labels::Never => false,
        Labels::Fit => st.total(&geometry, opt_n, k, k.rail_cell(true)) <= budget,
    };
    place_rails(w, h, k, &geometry, &st, opt_n, labels)
}

/// A rail of `count` slots in columns of `per`, its near edge at `x` when
/// `from_left`, else its far edge.
#[allow(clippy::too_many_arguments)]
fn rail(id: GroupId, items: &[Item], count: usize, per: usize, cell: f32, x: f32, from_left: bool, h: f32, k: &K, done_end: bool) -> Group {
    let cols = count.div_ceil(per).max(1);
    let gw = cols as f32 * cell + 2.0 * k.pad();
    let gx = if from_left { x } else { x - gw };
    let gh = h - 2.0 * k.gut;
    Group { id, rect: Rect::new(gx, k.gut, gw, gh), axis: Axis::Col, cols, slots: 0, items: column_items(items, gx, k.gut, gh, cols, cell, k, done_end) }
}

fn place_rails(w: f32, h: f32, k: &K, geometry: &RailGeometry, st: &RailState, opt_n: usize, labels: bool) -> ClipPlan {
    let left = !k.mirror;
    let cell = k.rail_cell(labels);
    let mut plan = base(Mode::Rails, w, h);
    let tool_items = st.tool_items();
    let tools = rail(GroupId::Tools, &tool_items, tool_items.len(), geometry.slots, cell, if left { k.gut } else { w - k.gut }, left, h, k, false);
    let mut canvas_near = if left { tools.rect.right() } else { tools.rect.x };
    let next = if left { tools.rect.right() + k.gut } else { tools.rect.x - k.gut };
    plan.groups.push(tools);
    if !st.style {
        let mut options = rail(GroupId::Options, &[], opt_n, geometry.slots, k.btn, next, left, h, k, false);
        options.slots = opt_n;
        canvas_near = if left { options.rect.right() } else { options.rect.x };
        plan.groups.push(options);
    }
    let action_items = st.action_items();
    let actions = rail(GroupId::Actions, &action_items, action_items.len(), geometry.slots, k.btn, if left { w - k.gut } else { k.gut }, !left, h, k, true);
    let canvas_far = if left { actions.rect.x - k.gut } else { actions.rect.right() + k.gut };
    plan.groups.push(actions);
    let chrome = st.total(geometry, opt_n, k, cell);
    let cx = if left { canvas_near } else { canvas_far };
    let cw = (w - chrome).max(0.0);
    // The timeline: a bar under the canvas, a gutter from the rails.
    let (timeline, readout, _) = place_timeline(if left { cx + k.gut } else { cx }, h - k.gut - k.bar, cw - k.gut, k);
    plan.groups.push(timeline);
    plan.options = if st.style {
        Options::Popover
    } else if opt_n == k.opt_full {
        Options::Full
    } else {
        Options::Short
    };
    plan.opt_slots = if st.style { 0 } else { opt_n };
    plan.more = st.more.clone();
    plan.more_tools = st.more_tools.clone();
    plan.labels = labels;
    plan.chrome = chrome;
    plan.canvas = Rect::new(cx, 0.0, cw, h - k.bar - k.gut);
    ClipPlan { plan, rows: None, timeline: TimelineAt::Under, readout }
}

// ---- field mode: the text group (Colour, Size, Label, End) takes the tool
// group's place. The timeline stays where the share pays for it.

fn bars_typing(w: f32, h: f32, k: &K) -> ClipPlan {
    let keep_top = two_rows(k) <= k.share * h;
    let keep_timeline = three_rows(k) <= k.share * h;
    let inner = w - 2.0 * k.gut - 2.0 * k.pad();
    let gw = w - 2.0 * k.gut;
    let mut plan = base(Mode::Bars, w, h);
    let mut below_floor = h < k.bar + 2.0 * k.gut || inner < TEXT_GROUP.len() as f32 * k.btn;
    if keep_top {
        let top = top(inner, k);
        plan.groups.push(place_top(&top, k.gut, k.gut, gw, k, k.pad(), GroupId::Top));
        plan.sep = top.sep;
        plan.more = top.more;
        below_floor |= top.below_floor;
    }
    let ty = h - k.gut - k.bar;
    let mut readout = false;
    if keep_timeline {
        let (timeline, inline, lane) = place_timeline(k.gut, ty - row(k), gw, k);
        readout = inline;
        below_floor |= lane < k.btn;
        plan.groups.push(timeline);
    }
    plan.groups.push(place_text_bar(k.gut, ty, gw, k));
    let chrome = if keep_timeline {
        three_rows(k)
    } else if keep_top {
        two_rows(k)
    } else {
        row(k) + k.gut
    };
    plan.typing = true;
    plan.keep_top = keep_top;
    plan.chrome = chrome;
    plan.canvas = Rect::new(k.gut, if keep_top { row(k) + k.gut } else { 0.0 }, gw, (h - chrome).max(0.0));
    plan.below_floor = below_floor;
    let rows = if keep_timeline {
        Rows::TopTimelineText
    } else if keep_top {
        Rows::TopText
    } else {
        Rows::Text
    };
    ClipPlan { plan, rows: Some(rows), timeline: if keep_timeline { TimelineAt::Row } else { TimelineAt::None }, readout }
}

fn rails_typing(w: f32, h: f32, k: &K) -> ClipPlan {
    use Item::*;
    let geometry = RailGeometry::new(h, k);
    let slots = geometry.slots;
    let text_w = geometry.width(TEXT_GROUP.len(), slots);
    let actions = [Close, Undo, Redo, Sound, Share, Done];
    let actions_w = geometry.width(actions.len(), slots);
    let keep_actions = text_w + actions_w + k.gut <= k.share * w;
    let mut chrome = text_w + if keep_actions { actions_w } else { 0.0 } + k.gut;
    // The action side is the right when not mirrored.
    let left = !k.mirror;
    let mut plan = base(Mode::Rails, w, h);
    let mut edge = if left { w - k.gut } else { k.gut };
    if keep_actions {
        let group = rail(GroupId::Actions, &actions, actions.len(), slots, k.btn, edge, !left, h, k, true);
        edge = if left { group.rect.x - k.gut } else { group.rect.right() + k.gut };
        plan.groups.push(group);
    }
    // The text group: a short group at the band's end, rows of BTN,
    // bottom-aligned.
    let cols = TEXT_GROUP.len().div_ceil(slots);
    let rows = TEXT_GROUP.len().div_ceil(cols);
    let gw = cols as f32 * k.btn + 2.0 * k.pad();
    let gh = rows as f32 * k.btn + 2.0 * k.pad();
    let gx = if left { edge - gw } else { edge };
    let gy = (h - k.gut - gh).max(0.0);
    let items = TEXT_GROUP
        .iter()
        .enumerate()
        .map(|(index, &item)| Placed {
            item,
            rect: Rect::new(gx + k.pad() + (index % cols) as f32 * k.btn, gy + k.pad() + (index / cols) as f32 * k.btn, k.btn, k.btn),
        })
        .collect();
    plan.groups.push(Group { id: GroupId::Text, rect: Rect::new(gx, gy, gw, gh), axis: Axis::Grid, cols, slots: 0, items });
    let mut canvas = Rect::new(if left { 0.0 } else { chrome }, 0.0, (w - chrome).max(0.0), h);
    // The timeline: its bar under the canvas where the height pays; in a
    // short band a group at the band's other end, while the canvas keeps
    // its minimum.
    let mut timeline = TimelineAt::None;
    let mut readout = false;
    if h >= timeline_floor(k) {
        let (group, inline, lane) = place_timeline(if left { k.gut } else { canvas.x }, h - k.gut - k.bar, canvas.w - k.gut, k);
        // No room for a lane: it comes back when the text ends.
        if lane >= k.btn {
            canvas.h = h - k.bar - k.gut;
            timeline = TimelineAt::Under;
            readout = inline;
            plan.groups.push(group);
        }
    } else if canvas.w - TL_END_W - k.gut >= TYPING_CANVAS_MIN && h >= k.bar + 2.0 * k.gut {
        let x = if left { k.gut } else { w - k.gut - TL_END_W };
        let (group, inline, _) = place_timeline(x, h - k.gut - k.bar, TL_END_W, k);
        if left {
            canvas.x = x + TL_END_W;
        }
        canvas.w -= TL_END_W + k.gut;
        chrome += TL_END_W + k.gut;
        timeline = TimelineAt::End;
        readout = inline;
        plan.groups.push(group);
    }
    plan.typing = true;
    plan.keep_actions = keep_actions;
    plan.chrome = chrome;
    plan.canvas = canvas;
    plan.below_floor = h < k.btn + 2.0 * k.gut + 2.0 * k.pad() || gx < 0.0 || gx + gw > w;
    ClipPlan { plan, rows: None, timeline, readout }
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;
