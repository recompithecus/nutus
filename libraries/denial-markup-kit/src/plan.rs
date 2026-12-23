//! Markup's layout: one pure function of the container's width and height,
//! in the app's units, and one state flag, `editing_text`. No device,
//! orientation, input or image goes in. Every constant is a guess until
//! measured on the phone.
//!
//! Ported from the approved mock-up's `plan.js`; the tests in `plan_tests.rs`
//! are its boundary tests.

use crate::geom::Rect;

/// Where the tools carry their names under their icons. A name is a
/// readout: it may leave when it cannot keep its inset or would cost a
/// control, and then it shows as a chip when its tool is picked and as a
/// hint under the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Labels {
    /// At every size, on cells made for them: a name may then cost a
    /// control its place, or sit closer to its pill's edge than
    /// `label_inset`.
    Always,
    /// Icons alone at every size.
    Never,
    /// Where every name keeps `label_inset` inside its pill and costs no
    /// control its place.
    Fit,
}

/// The rule in use. The other two are the candidates it was chosen over.
pub const LABELS: Labels = Labels::Fit;

/// The constants `plan` decides with. `Default` holds the approved values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct K {
    /// The gutter: `denial_look::gutter`.
    pub gut: f32,
    /// Every chrome hit target, touch or pointer: `mobile::touch_size`.
    pub btn: f32,
    /// A bar's height or a rail's width: `mobile::group_height`.
    pub bar: f32,
    /// Space between groups in a bar; it yields to 0 first.
    pub sep: f32,
    /// The options row in bars: a bar, its controls `pad` from its edges.
    pub opt_row: f32,
    /// Chrome takes at most this share of the axis it lies on.
    pub share: f32,
    /// At `w / h` from this, rails; below, bars.
    pub rail_aspect: f32,
    /// Options with inline swatches: 6 colours, 3 widths, 1 variant.
    pub opt_full: usize,
    /// Options with a colour button: colour, 3 widths, 1 variant.
    pub opt_short: usize,
    /// Denial's 32 lp Back strip over 1.125: the image keeps this far from
    /// the window's left and right edges.
    pub edge_guard: f32,
    /// Between the canvas edge and the fitted image.
    pub img_pad: f32,
    /// Rails: actions on the left, tools on the right.
    pub mirror: bool,
    /// Done at the top of the action rail.
    pub done_top: bool,
    /// Where the tools carry their names: `LABELS`.
    pub labels: Labels,
    /// A name keeps this far from the edge of the pill it sits in: the
    /// gutter, `denial_look::gutter`.
    pub label_inset: f32,
    /// The widest tool name at the label's size ("Marker", "Redact"), as
    /// DejaVu Sans sets it, the widest of Denial's fallback fonts.
    pub label_w: f32,
    /// The widest option name ("Pixelate", "Original"), likewise.
    pub opt_label_w: f32,
}

impl Default for K {
    fn default() -> Self {
        Self {
            gut: 6.0,
            btn: 48.0,
            bar: 56.0,
            sep: 8.0,
            opt_row: 56.0,
            share: 0.34,
            rail_aspect: 1.0,
            opt_full: 10,
            opt_short: 5,
            edge_guard: 29.0,
            img_pad: 12.0,
            mirror: false,
            done_top: false,
            labels: LABELS,
            label_inset: 6.0,
            label_w: 38.0,
            opt_label_w: 44.0,
        }
    }
}

impl K {
    /// Padding between a group's edge and its buttons.
    pub fn pad(&self) -> f32 {
        (self.bar - self.btn) / 2.0
    }

    /// How far a control's face (a pill, a pressed fill) sits inside its
    /// hit cell: faces then keep the gutter from their group's edge, as
    /// `denial_look_gpui::control_radius` expects, and twice this from each
    /// other.
    pub fn face_inset(&self) -> f32 {
        self.gut - self.pad()
    }

    /// The narrowest pill that holds a name `label` u wide at `label_inset`.
    pub fn label_pill(&self, label: f32) -> f32 {
        label + 2.0 * self.label_inset
    }

    /// Whether a pill `pill` u wide holds a name `label` u wide.
    pub fn label_fits(&self, pill: f32, label: f32) -> bool {
        pill >= self.label_pill(label)
    }

    /// A tool's cell in a rail: a button, or wide enough that its pill
    /// holds its name.
    pub fn rail_cell(&self, labelled: bool) -> f32 {
        if labelled { (self.label_pill(self.label_w) + 2.0 * self.face_inset()).max(self.btn) } else { self.btn }
    }

    /// The face of a hit cell: the cell less `face_inset` all round, at
    /// most `PILL_MAX` wide.
    pub fn pill(&self, cell: Rect) -> Rect {
        let inset = self.face_inset();
        let w = (cell.w - 2.0 * inset).min(PILL_MAX);
        Rect::new(cell.x + (cell.w - w) / 2.0, cell.y + inset, w, cell.h - 2.0 * inset)
    }
}

/// The widest tool cell in a bar; the rest centres the row.
pub const TOOL_CELL_MAX: f32 = 80.0;
/// The widest pill in a bar.
pub const PILL_MAX: f32 = 64.0;

/// Everything the chrome can place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    Close,
    Crop,
    Undo,
    Redo,
    Copy,
    Share,
    Done,
    More,
    MoreTools,
    Style,
    /// The current tool, which opens the tool menu (one bar).
    Tool,
    /// "Tools" as a row in More (one bar, when the tool button left).
    Tools,
    Pen,
    Marker,
    Arrow,
    Box,
    Text,
    Redact,
    /// The text group, while a text is edited.
    Colour,
    Size,
    Label,
    End,
    /// A recording's sound, kept or dropped (Clip).
    Sound,
    /// Play or pause (Clip).
    Play,
    /// The track: the scrubber, the trim and a mark's range (Clip).
    Track,
    /// The time readout beside the track (Clip).
    Time,
    /// Swaps the one bar for Play and the track (Clip).
    TimeToggle,
    /// "Timeline" as a row in More (Clip).
    Timeline,
}

impl Item {
    pub fn is_tool(self) -> bool {
        matches!(self, Item::Pen | Item::Marker | Item::Arrow | Item::Box | Item::Text | Item::Redact)
    }
}

pub const TOOLS: [Item; 6] = [Item::Pen, Item::Marker, Item::Arrow, Item::Box, Item::Text, Item::Redact];
/// Tools leave for More tools in this order; Pen never leaves.
pub const TOOL_DROP: [Item; 5] = [Item::Marker, Item::Redact, Item::Box, Item::Text, Item::Arrow];
pub const TEXT_GROUP: [Item; 4] = [Item::Colour, Item::Size, Item::Label, Item::End];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Bars,
    Rails,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rows {
    /// Top bar, options row, tool bar.
    Full,
    /// Top bar and tool bar; options behind Style.
    Two,
    /// One bottom bar.
    One,
    /// Typing: the top bar and the text bar.
    TopText,
    /// Typing: the text bar alone.
    Text,
}

/// How the current tool's options show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Options {
    /// Inline swatches.
    Full,
    /// A colour button.
    Short,
    /// Behind the Style button.
    Popover,
    /// While typing, the text group carries them.
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupId {
    Top,
    Options,
    Tools,
    /// The one bottom bar.
    Bottom,
    Actions,
    Text,
    /// Play, the track and the readout (Clip).
    Timeline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Row,
    Col,
    Grid,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub item: Item,
    pub rect: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub id: GroupId,
    pub rect: Rect,
    pub axis: Axis,
    pub cols: usize,
    /// For the options group: how many slots it has.
    pub slots: usize,
    pub items: Vec<Placed>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub mode: Mode,
    pub typing: bool,
    pub rows: Option<Rows>,
    pub sep: f32,
    pub tool_rows: usize,
    pub options: Options,
    pub opt_slots: usize,
    /// What More holds, in order.
    pub more: Vec<Item>,
    /// What More tools holds, in order.
    pub more_tools: Vec<Item>,
    /// The tools show their names under their icons.
    pub labels: bool,
    pub groups: Vec<Group>,
    /// What the chrome takes of the axis it lies on, u.
    pub chrome: f32,
    pub canvas: Rect,
    pub below_floor: bool,
    pub keep_top: bool,
    pub keep_actions: bool,
    /// Rails that went over the share with every step taken fell back to
    /// one bar.
    pub fallback: bool,
    pub w: f32,
    pub h: f32,
}

impl Plan {
    /// Every item placed inline, in group order.
    pub fn inline(&self) -> impl Iterator<Item = Item> + '_ {
        self.groups.iter().flat_map(|group| group.items.iter().map(|placed| placed.item))
    }

    pub fn has(&self, item: Item) -> bool {
        self.inline().any(|inline| inline == item)
    }

    pub fn group(&self, id: GroupId) -> Option<&Group> {
        self.groups.iter().find(|group| group.id == id)
    }

    /// Where `item` sits, when it is inline.
    pub fn rect_of(&self, item: Item) -> Option<Rect> {
        self.groups
            .iter()
            .flat_map(|group| group.items.iter())
            .find(|placed| placed.item == item)
            .map(|placed| placed.rect)
    }

    /// The chrome's share of the axis it lies on.
    pub fn share(&self) -> f32 {
        self.chrome / if self.mode == Mode::Rails { self.w } else { self.h }
    }
}

/// The layout for a `w` × `h` u container.
pub fn plan(w: f32, h: f32, editing_text: bool, k: &K) -> Plan {
    let wide = w / h.max(f32::MIN_POSITIVE) >= k.rail_aspect;
    match (editing_text, wide) {
        (true, true) => rails_typing(w, h, k),
        (true, false) => bars_typing(w, h, k),
        (false, true) => rails(w, h, k),
        (false, false) => bars(w, h, k),
    }
}

pub fn base(mode: Mode, w: f32, h: f32) -> Plan {
    Plan {
        mode,
        typing: false,
        rows: None,
        sep: 0.0,
        tool_rows: 0,
        options: Options::None,
        opt_slots: 0,
        more: Vec::new(),
        more_tools: Vec::new(),
        labels: false,
        groups: Vec::new(),
        chrome: 0.0,
        canvas: Rect::default(),
        below_floor: false,
        keep_top: false,
        keep_actions: false,
        fallback: false,
        w,
        h,
    }
}

// ---- bars: narrow-tall. Height decides the rows; width decides what fits.

fn full_rows(k: &K) -> f32 {
    2.0 * (k.gut + k.bar) + k.opt_row + 2.0 * k.gut
}

fn two_rows(k: &K) -> f32 {
    2.0 * (k.gut + k.bar) + k.gut
}

fn rows_for(h: f32, k: &K) -> Rows {
    if full_rows(k) <= k.share * h {
        Rows::Full
    } else if two_rows(k) <= k.share * h {
        Rows::Two
    } else {
        Rows::One
    }
}

fn bars(w: f32, h: f32, k: &K) -> Plan {
    let inner = w - 2.0 * k.gut - 2.0 * k.pad();
    let rows = rows_for(h, k);
    if rows == Rows::One {
        return one_bar(w, h, k, inner);
    }
    let top = pack_top(inner, k);
    let options_inline = rows == Rows::Full;
    let base_h = if options_inline { full_rows(k) } else { two_rows(k) };
    let extra: &[Item] = if options_inline { &[] } else { &[Item::Style] };
    let tools = pack_tools(inner, h, k, extra, base_h);
    let bottom_h = k.bar + (tools.rows as f32 - 1.0) * k.btn;
    let chrome = base_h + bottom_h - k.bar;
    let mut plan = base(Mode::Bars, w, h);
    plan.groups.push(place_top(&top, k.gut, k.gut, w - 2.0 * k.gut, k, k.pad(), GroupId::Top));
    let tools_y = h - k.gut - bottom_h;
    if options_inline {
        let slots = if (inner / k.btn).floor() as usize >= k.opt_full { k.opt_full } else { k.opt_short };
        plan.groups.push(Group {
            id: GroupId::Options,
            rect: Rect::new(k.gut, tools_y - k.gut - k.opt_row, w - 2.0 * k.gut, k.opt_row),
            axis: Axis::Row,
            cols: 1,
            slots,
            items: Vec::new(),
        });
        plan.opt_slots = slots;
        plan.options = if slots == k.opt_full { Options::Full } else { Options::Short };
    } else {
        plan.options = Options::Popover;
    }
    plan.groups.push(place_tool_rows(&tools.items, k.gut, tools_y, w - 2.0 * k.gut, bottom_h, tools.rows, k));
    plan.rows = Some(rows);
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
    plan.canvas = Rect::new(k.gut, k.gut + k.bar + k.gut, w - 2.0 * k.gut, (h - chrome).max(0.0));
    plan.below_floor = top.below_floor || tools.below_floor;
    plan
}

pub fn width_of(groups: &[Vec<Item>], sep: f32, btn: f32) -> f32 {
    let count: usize = groups.iter().map(Vec::len).sum();
    count as f32 * btn + groups.len().saturating_sub(1) as f32 * sep
}

/// A packed bar: its groups in order, what left for More, the space between
/// groups.
#[derive(Clone, Debug, PartialEq)]
pub struct Packed {
    pub groups: Vec<Vec<Item>>,
    pub more: Vec<Item>,
    pub sep: f32,
    pub below_floor: bool,
}

/// The top bar: close | crop | undo redo | copy share | done. Space yields
/// first (SEP to 0), then groups leave whole to More: output, then crop.
pub fn pack_top(inner: f32, k: &K) -> Packed {
    pack_top_with(inner, k, [Item::Copy, Item::Share])
}

/// The top bar with `output` as its output pair.
pub fn pack_top_with(inner: f32, k: &K, output: [Item; 2]) -> Packed {
    use Item::*;
    let mut groups = vec![vec![Close], vec![Crop], vec![Undo, Redo], output.to_vec(), vec![Done]];
    let mut more = Vec::new();
    let mut order = vec![output.to_vec(), [Crop].to_vec()].into_iter();
    loop {
        if width_of(&groups, k.sep, k.btn) <= inner {
            return Packed { groups, more, sep: k.sep, below_floor: false };
        }
        if width_of(&groups, 0.0, k.btn) <= inner {
            return Packed { groups, more, sep: 0.0, below_floor: false };
        }
        let Some(next) = order.next() else {
            return Packed { groups, more, sep: 0.0, below_floor: true };
        };
        let Some(at) = groups.iter().position(|group| group[0] == next[0]) else {
            continue;
        };
        groups.remove(at);
        // More shows Crop first, then Copy and Share.
        if next[0] == Crop {
            more.insert(0, Crop);
        } else {
            more.extend(next);
        }
        if !groups.iter().any(|group| group[0] == More) {
            let at = groups.len() - 1;
            groups.insert(at, vec![More]);
        }
    }
}

/// The left part packed from the left, the right part from the right,
/// history centred between them. Spare space goes to the gaps around
/// history.
pub fn place_top(top: &Packed, x: f32, y: f32, w: f32, k: &K, pad: f32, id: GroupId) -> Group {
    let mut items = Vec::new();
    let history = top.groups.iter().position(|group| group[0] == Item::Undo).unwrap_or(top.groups.len());
    let (left, rest) = top.groups.split_at(history);
    let (mid, right) = match rest.split_first() {
        Some((mid, right)) => (mid.as_slice(), right),
        None => (&[][..], &[][..]),
    };
    let row_y = y + pad;
    let mut cx = x + pad;
    for group in left {
        for &item in group {
            items.push(Placed { item, rect: Rect::new(cx, row_y, k.btn, k.btn) });
            cx += k.btn;
        }
        cx += top.sep;
    }
    let left_end = cx - top.sep;
    let mut rx = x + w - pad;
    let mut right_items = Vec::new();
    for group in right.iter().rev() {
        for &item in group.iter().rev() {
            rx -= k.btn;
            right_items.insert(0, Placed { item, rect: Rect::new(rx, row_y, k.btn, k.btn) });
        }
        rx -= top.sep;
    }
    let right_start = rx + top.sep;
    let mid_w = mid.len() as f32 * k.btn;
    let centred = x + w / 2.0 - mid_w / 2.0;
    let mx = centred.max(left_end + top.sep).min(right_start - top.sep - mid_w);
    for (index, &item) in mid.iter().enumerate() {
        items.push(Placed { item, rect: Rect::new(mx + index as f32 * k.btn, row_y, k.btn, k.btn) });
    }
    items.extend(right_items);
    Group { id, rect: Rect::new(x, y, w, k.bar), axis: Axis::Row, cols: 1, slots: 0, items }
}

pub struct Tools {
    pub items: Vec<Item>,
    pub more_tools: Vec<Item>,
    pub rows: usize,
    pub below_floor: bool,
}

/// Tools in the bottom bar. A second row only if the height pays for it;
/// otherwise the tail leaves for More tools, one at a time.
pub fn pack_tools(inner: f32, h: f32, k: &K, extra: &[Item], base_h: f32) -> Tools {
    let mut tools = TOOLS.to_vec();
    let mut more_tools = Vec::new();
    let mut rows = 1;
    let items = |tools: &[Item], more_tools: &[Item]| {
        let mut items = tools.to_vec();
        if !more_tools.is_empty() {
            items.push(Item::MoreTools);
        }
        items.extend_from_slice(extra);
        items
    };
    loop {
        let count = items(&tools, &more_tools).len();
        if (count as f32 / rows as f32).ceil() * k.btn <= inner {
            return Tools { items: items(&tools, &more_tools), more_tools, rows, below_floor: false };
        }
        if rows == 1 && base_h + k.btn <= k.share * h {
            rows = 2;
            continue;
        }
        let Some(drop) = TOOL_DROP.into_iter().find(|tool| tools.contains(tool)) else {
            return Tools { items: items(&tools, &more_tools), more_tools, rows, below_floor: true };
        };
        tools.retain(|tool| *tool != drop);
        more_tools.push(drop);
    }
}

/// The width of a tool cell in a bar with `inner` u between its paddings
/// and `per` cells a row.
pub fn tool_cell(inner: f32, per: usize) -> f32 {
    TOOL_CELL_MAX.min(inner / per.max(1) as f32)
}

pub fn place_tool_rows(ids: &[Item], x: f32, y: f32, w: f32, h: f32, rows: usize, k: &K) -> Group {
    let per = ids.len().div_ceil(rows.max(1)).max(1);
    let inner = w - 2.0 * k.pad();
    let cell = tool_cell(inner, per);
    let mut items = Vec::new();
    for (row_index, row) in ids.chunks(per).enumerate() {
        let x0 = x + k.pad() + (inner - cell * row.len() as f32) / 2.0;
        for (index, &item) in row.iter().enumerate() {
            let rect = Rect::new(x0 + index as f32 * cell, y + k.pad() + row_index as f32 * k.btn, cell, k.btn);
            items.push(Placed { item, rect });
        }
    }
    Group { id: GroupId::Tools, rect: Rect::new(x, y, w, h), axis: Axis::Row, cols: 1, slots: 0, items }
}

/// One bottom bar: close | tool | style | undo redo | more | done. Style
/// goes into More if this does not fit, then the tool button.
fn one_bar(w: f32, h: f32, k: &K, inner: f32) -> Plan {
    use Item::*;
    let mut groups = vec![vec![Close], vec![Tool], vec![Style], vec![Undo, Redo], vec![More], vec![Done]];
    let mut more = vec![Crop, Copy, Share];
    for leave in [Style, Tool] {
        if width_of(&groups, 0.0, k.btn) <= inner {
            break;
        }
        groups.retain(|group| group[0] != leave);
        more.insert(0, if leave == Tool { Tools } else { Style });
    }
    let mut below_floor = width_of(&groups, 0.0, k.btn) > inner;
    let sep = if below_floor || width_of(&groups, k.sep, k.btn) > inner { 0.0 } else { k.sep };
    // Below the floor: one bar at BTN.
    let short = h < 2.0 * k.btn + k.gut;
    below_floor |= short;
    let bar_h = if short { k.btn } else { k.bar };
    let pad = if short { 0.0 } else { k.pad() };
    let y = (h - k.gut - bar_h).max(0.0);
    let packed = Packed { groups, more: Vec::new(), sep, below_floor };
    let mut group = place_top(&packed, k.gut, y, w - 2.0 * k.gut, k, pad, GroupId::Bottom);
    group.rect.h = bar_h;
    let chrome = k.gut + bar_h + k.gut;
    let mut plan = base(Mode::Bars, w, h);
    plan.rows = Some(Rows::One);
    plan.sep = sep;
    plan.options = Options::Popover;
    plan.more = more;
    plan.groups = vec![group];
    plan.chrome = chrome;
    plan.canvas = Rect::new(k.gut, 0.0, w - 2.0 * k.gut, (h - chrome).max(0.0));
    plan.below_floor = below_floor;
    plan
}

// ---- rails: wide-short. Chrome goes to the plentiful axis.

/// Buttons a rail holds in one column, and a rail's width for `n` items
/// in columns of `per`.
pub struct RailGeometry {
    pub slots: usize,
    btn: f32,
    pad: f32,
    gut: f32,
}

impl RailGeometry {
    pub fn new(h: f32, k: &K) -> Self {
        let room = h - 2.0 * k.gut - 2.0 * k.pad();
        Self { slots: ((room / k.btn).floor() as usize).max(1), btn: k.btn, pad: k.pad(), gut: k.gut }
    }

    pub fn width(&self, n: usize, per: usize) -> f32 {
        self.width_of(n, per, self.btn)
    }

    /// The width of a rail whose `n` cells are `cell` wide, with the gutter
    /// beside it.
    pub fn width_of(&self, n: usize, per: usize, cell: f32) -> f32 {
        if n == 0 { 0.0 } else { n.div_ceil(per) as f32 * cell + 2.0 * self.pad + self.gut }
    }
}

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
            items.extend([Item::Copy, Item::Share]);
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

fn rails(w: f32, h: f32, k: &K) -> Plan {
    let geometry = RailGeometry::new(h, k);
    let mut state = RailState {
        tools: TOOLS.iter().copied().chain([Item::Crop]).collect(),
        more_tools: Vec::new(),
        more: Vec::new(),
        output: true,
        style: false,
    };
    let opt_n = if geometry.slots >= k.opt_full { k.opt_full } else { k.opt_short };
    let budget = k.share * w;
    // A name is a readout: the steps below are taken on cells without
    // names, so a name never costs a control its place.
    let cell = k.rail_cell(k.labels == Labels::Always);
    for step in 0..3 {
        if state.total(&geometry, opt_n, k, cell) <= budget {
            break;
        }
        match step {
            0 => {
                state.output = false;
                state.more.extend([Item::Copy, Item::Share]);
            }
            1 => state.style = true,
            _ => {
                state.tools.retain(|item| *item != Item::Crop);
                state.more.insert(0, Item::Crop);
            }
        }
    }
    while state.total(&geometry, opt_n, k, cell) > budget && state.tools.len() > 2 {
        let Some(drop) = TOOL_DROP.into_iter().find(|tool| state.tools.contains(tool)) else {
            break;
        };
        state.tools.retain(|item| *item != drop);
        state.more_tools.push(drop);
    }
    // Still over the share with every step taken: the one bar is the
    // cheaper structure. Nothing may overlap.
    if state.total(&geometry, opt_n, k, cell) > budget {
        let mut plan = one_bar(w, h, k, w - 2.0 * k.gut - 2.0 * k.pad());
        plan.fallback = true;
        return plan;
    }
    // The names come back where the wider cells still fit the share.
    let labels = match k.labels {
        Labels::Always => true,
        Labels::Never => false,
        Labels::Fit => state.total(&geometry, opt_n, k, k.rail_cell(true)) <= budget,
    };
    place_rails(w, h, k, &geometry, &state, opt_n, labels)
}

struct RailPlacer<'a> {
    k: &'a K,
    h: f32,
    left: bool,
    x: f32,
}

impl RailPlacer<'_> {
    /// A rail of `count` slots in columns of `per`, at the placer's edge:
    /// the near side for tools and options, the far side for actions.
    fn place(&mut self, id: GroupId, items: &[Item], count: usize, per: usize, cell: f32, far: bool) -> Group {
        let k = self.k;
        let cols = count.div_ceil(per).max(1);
        let gw = cols as f32 * cell + 2.0 * k.pad();
        let gx = if self.left != far { self.x } else { self.x - gw };
        let gh = self.h - 2.0 * k.gut;
        let placed = column_items(items, gx, k.gut, gh, cols, cell, k, far);
        Group { id, rect: Rect::new(gx, k.gut, gw, gh), axis: Axis::Col, cols, slots: 0, items: placed }
    }
}

fn place_rails(w: f32, h: f32, k: &K, geometry: &RailGeometry, state: &RailState, opt_n: usize, labels: bool) -> Plan {
    let left = !k.mirror;
    let mut placer = RailPlacer { k, h, left, x: if left { k.gut } else { w - k.gut } };
    let mut plan = base(Mode::Rails, w, h);
    let cell = k.rail_cell(labels);
    let tool_items = state.tool_items();
    let tools = placer.place(GroupId::Tools, &tool_items, tool_items.len(), geometry.slots, cell, false);
    placer.x = if left { tools.rect.right() + k.gut } else { tools.rect.x - k.gut };
    let mut canvas_near = if left { tools.rect.right() } else { tools.rect.x };
    plan.groups.push(tools);
    if !state.style {
        let mut options = placer.place(GroupId::Options, &[], opt_n, geometry.slots, k.btn, false);
        options.slots = opt_n;
        canvas_near = if left { options.rect.right() } else { options.rect.x };
        plan.groups.push(options);
    }
    placer.x = if left { w - k.gut } else { k.gut };
    let action_items = state.action_items();
    let actions = placer.place(GroupId::Actions, &action_items, action_items.len(), geometry.slots, k.btn, true);
    let canvas_far = if left { actions.rect.x - k.gut } else { actions.rect.right() + k.gut };
    plan.groups.push(actions);
    let chrome = state.total(geometry, opt_n, k, cell);
    let cx = if left { canvas_near } else { canvas_far };
    plan.options = if state.style {
        Options::Popover
    } else if opt_n == k.opt_full {
        Options::Full
    } else {
        Options::Short
    };
    plan.opt_slots = if state.style { 0 } else { opt_n };
    plan.more = state.more.clone();
    plan.more_tools = state.more_tools.clone();
    plan.labels = labels;
    plan.chrome = chrome;
    plan.canvas = Rect::new(cx, 0.0, (w - chrome).max(0.0), h);
    plan.below_floor = h < k.btn + 2.0 * k.gut + 2.0 * k.pad();
    plan
}

/// Items in a rail, column by column and balanced: n items in c columns,
/// ceil(n / c) rows, in cells `cell` wide. Done sits at the rail's far end,
/// the bottom by default.
#[allow(clippy::too_many_arguments)]
pub fn column_items(ids: &[Item], x: f32, y: f32, h: f32, cols: usize, cell: f32, k: &K, done_end: bool) -> Vec<Placed> {
    if ids.is_empty() {
        return Vec::new();
    }
    let has_done = done_end && ids.contains(&Item::Done);
    let mut list: Vec<Item> = ids.iter().copied().filter(|item| !(has_done && *item == Item::Done)).collect();
    if has_done {
        if k.done_top {
            list.insert(0, Item::Done);
        } else {
            list.push(Item::Done);
        }
    }
    let per = list.len().div_ceil(cols).max(1);
    list.iter()
        .enumerate()
        .map(|(index, &item)| {
            let (col, row) = (index / per, index % per);
            let mut iy = y + k.pad() + row as f32 * k.btn;
            if item == Item::Done && has_done && !k.done_top {
                iy = y + h - k.pad() - k.btn;
            }
            Placed { item, rect: Rect::new(x + k.pad() + col as f32 * cell, iy, cell, k.btn) }
        })
        .collect()
}

// ---- field mode: the text group (Colour, Size, Label, End) takes the tool
// group's place.

fn bars_typing(w: f32, h: f32, k: &K) -> Plan {
    let keep_top = two_rows(k) <= k.share * h;
    let inner = w - 2.0 * k.gut - 2.0 * k.pad();
    let mut plan = base(Mode::Bars, w, h);
    let mut top_below_floor = false;
    if keep_top {
        let top = pack_top(inner, k);
        plan.groups.push(place_top(&top, k.gut, k.gut, w - 2.0 * k.gut, k, k.pad(), GroupId::Top));
        plan.sep = top.sep;
        plan.more = top.more;
        top_below_floor = top.below_floor;
    }
    plan.groups.push(place_text_bar(k.gut, h - k.gut - k.bar, w - 2.0 * k.gut, k));
    let chrome = if keep_top { two_rows(k) } else { k.gut + k.bar + k.gut };
    let canvas_y = if keep_top { k.gut + k.bar + k.gut } else { 0.0 };
    plan.typing = true;
    plan.rows = Some(if keep_top { Rows::TopText } else { Rows::Text });
    plan.keep_top = keep_top;
    plan.chrome = chrome;
    plan.canvas = Rect::new(k.gut, canvas_y, w - 2.0 * k.gut, (h - chrome).max(0.0));
    plan.below_floor = top_below_floor || h < k.bar + 2.0 * k.gut;
    plan
}

/// Colour, Size, Label at the start; End at the far end, by the thumb.
pub fn place_text_bar(x: f32, y: f32, w: f32, k: &K) -> Group {
    let mut items: Vec<Placed> = TEXT_GROUP[..3]
        .iter()
        .enumerate()
        .map(|(index, &item)| Placed {
            item,
            rect: Rect::new(x + k.pad() + index as f32 * k.btn, y + k.pad(), k.btn, k.btn),
        })
        .collect();
    items.push(Placed { item: Item::End, rect: Rect::new(x + w - k.pad() - k.btn, y + k.pad(), k.btn, k.btn) });
    Group { id: GroupId::Text, rect: Rect::new(x, y, w, k.bar), axis: Axis::Row, cols: 1, slots: 0, items }
}

fn rails_typing(w: f32, h: f32, k: &K) -> Plan {
    use Item::*;
    let geometry = RailGeometry::new(h, k);
    let text_w = geometry.width(TEXT_GROUP.len(), geometry.slots);
    let actions = [Close, Undo, Redo, Copy, Share, Done];
    let actions_w = geometry.width(actions.len(), geometry.slots);
    let keep_actions = text_w + actions_w + k.gut <= k.share * w;
    let chrome = text_w + if keep_actions { actions_w } else { 0.0 } + k.gut;
    let left = !k.mirror;
    let mut plan = base(Mode::Rails, w, h);
    let mut edge = if left { w - k.gut } else { k.gut };
    if keep_actions {
        let cols = actions.len().div_ceil(geometry.slots);
        let gw = cols as f32 * k.btn + 2.0 * k.pad();
        let gx = if left { edge - gw } else { edge };
        let gh = h - 2.0 * k.gut;
        plan.groups.push(Group {
            id: GroupId::Actions,
            rect: Rect::new(gx, k.gut, gw, gh),
            axis: Axis::Col,
            cols,
            slots: 0,
            items: column_items(&actions, gx, k.gut, gh, cols, k.btn, k, true),
        });
        edge = if left { gx - k.gut } else { gx + gw + k.gut };
    }
    // The text group: a short group at the band's end, rows of BTN,
    // bottom-aligned.
    let cols = TEXT_GROUP.len().div_ceil(geometry.slots);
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
            rect: Rect::new(
                gx + k.pad() + (index % cols) as f32 * k.btn,
                gy + k.pad() + (index / cols) as f32 * k.btn,
                k.btn,
                k.btn,
            ),
        })
        .collect();
    plan.groups.push(Group { id: GroupId::Text, rect: Rect::new(gx, gy, gw, gh), axis: Axis::Grid, cols, slots: 0, items });
    plan.typing = true;
    plan.keep_actions = keep_actions;
    plan.chrome = chrome;
    plan.canvas = Rect::new(if left { 0.0 } else { chrome }, 0.0, (w - chrome).max(0.0), h);
    plan.below_floor = h < k.btn + 2.0 * k.gut + 2.0 * k.pad();
    plan
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;
