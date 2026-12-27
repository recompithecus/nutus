//! The approved plan.js in Denial app units. No device or orientation tests.
use denial_look::{gutter, mobile::*};
pub const SIDEBAR: f32 = 320.;
const PAGE_MIN: f32 = 480.;
const PAGE_MAX: f32 = 960.;
pub const SIDE: f32 = 400.;
pub const GRAPH_COLUMN: f32 = 340.;
const INLINE_HEIGHT: f32 = 600.;
const SEGMENTS: f32 = 380.;
const SHORT: f32 = 560.;
const STRIP_HEIGHT: f32 = 260.;
const STRIP_WIDTH: f32 = 600.;
const TINY: f32 = 240.;
const BAND: f32 = 160.;
const RESULT: f32 = 280.;
pub const PREVIEW_SCALE: f32 = 1.25;
pub const PAD: f32 = 12.;
pub const GAP: f32 = 12.;
const NAME: f32 = 200.;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Col {
    Cpu,
    Memory,
    Gpu,
    Battery,
    State,
    User,
    Threads,
    Pid,
}
use Col::*;
pub const APPS: [Col; 6] = [Cpu, Memory, Gpu, Battery, State, User];
pub const PROCS: [Col; 6] = [Cpu, Memory, Threads, Pid, User, State];
impl Col {
    pub fn width(self) -> f32 {
        match self {
            Cpu => 64.,
            Memory | User => 84.,
            Gpu => 60.,
            Battery => 116.,
            State => 112.,
            Threads | Pid => 76.,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Cpu => "CPU",
            Memory => "Memory",
            User => "User",
            Gpu => "GPU",
            Battery => "Battery estimate",
            State => "State",
            Threads => "Threads",
            Pid => "PID",
        }
    }
}
// Build every width variant when visibility changes. Resize, input and side
// sheet changes only look up an existing slice, even on a layout cache miss.
use std::rc::Rc;
struct Widths(Vec<(f32, Rc<[Col]>)>);
impl Widths {
    fn new(order: &[Col], hidden: &[Col]) -> Self {
        let mut variants = Vec::new();
        let mut cols = Vec::new();
        let mut width = NAME;
        for &c in order {
            if c != Cpu && hidden.contains(&c) {
                continue;
            }
            cols.push(c);
            width += c.width();
            variants.push((width, Rc::from(cols.as_slice())));
        }
        Self(variants)
    }
    fn at(&self, width: f32) -> Rc<[Col]> {
        let count = self.0.partition_point(|(min, _)| *min <= width);
        self.0[count.saturating_sub(1)].1.clone()
    }
}
pub struct Columns {
    apps: Widths,
    procs: Widths,
}
impl Columns {
    pub fn new(hidden: &[Col]) -> Self {
        Self {
            apps: Widths::new(&APPS, hidden),
            procs: Widths::new(&PROCS, hidden),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Full,
    Strip,
    Tiny,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    Segments,
    Chip,
    Headers,
    More,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tune {
    pub desk: bool,
    pub mouse: bool,
    pub top: f32,
    pub bottom: f32,
    /// The shell's gesture zone as this window shows it. `bottom` is
    /// denial-look's `GESTURE_INSET`, which is the zone only at apps scale 1.
    pub gesture: f32,
    pub keyboard: f32,
    pub footer: f32,
    pub detail: bool,
    pub table_min: f32,
    pub inline_min: f32,
    pub pointer: f32,
    pub touch: f32,
    pub contract_gap: bool,
}
impl Default for Tune {
    fn default() -> Self {
        Self {
            desk: false,
            mouse: false,
            top: 0.,
            bottom: 0.,
            gesture: 0.,
            keyboard: 0.,
            footer: 0.,
            detail: false,
            table_min: 720.,
            inline_min: 1100.,
            pointer: 30.,
            touch: 60.,
            contract_gap: false,
        }
    }
}
#[derive(Clone, Debug)]
pub struct Plan {
    pub w: f32,
    pub h: f32,
    pub shape: Shape,
    pub wide: bool,
    pub mouse: bool,
    pub table: bool,
    pub inline: bool,
    pub meters: bool,
    pub side: bool,
    pub top: f32,
    pub content_top: f32,
    pub bars: f32,
    /// How much lower than Packages' the tabs sit in their bar, so they
    /// stand on the shell's gesture zone at any apps scale.
    pub tab_lift: f32,
    pub pad_bottom: f32,
    pub zone: f32,
    pub footer: f32,
    pub main_x: f32,
    pub main_w: f32,
    pub content_w: f32,
    pub row: f32,
    pub tile: f32,
    pub measure: Measure,
    pub grid: Option<(usize, usize)>,
    pub strip: Option<(f32, usize)>,
    pub apps: std::rc::Rc<[Col]>,
    pub procs: std::rc::Rc<[Col]>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Apps,
    Processes,
    Graphs,
    Filter,
    CloseTop,
    Columns,
    Sort,
    Idle,
    Tree,
    Keys,
    Tune,
}
impl Plan {
    /// What More holds. `tree` says whether the process tree shows: its
    /// switch belongs to that view alone.
    pub fn more(&self, tree: bool) -> impl Iterator<Item = Command> + use<> {
        use Command::*;
        let small = self.shape != Shape::Full;
        let tiny = self.shape == Shape::Tiny;
        [
            Apps, Processes, Graphs, Filter, CloseTop, Columns, Sort, Idle, Tree, Keys, Tune,
        ]
        .into_iter()
        .filter({
            let table = self.table;
            move |cmd| match cmd {
                Apps | Processes | Graphs => small,
                Filter | CloseTop => tiny,
                Columns => table,
                Tree => tree,
                _ => true,
            }
        })
    }
    pub fn tabs(&self) -> &'static [Command] {
        use Command::*;
        if self.shape != Shape::Full {
            &[]
        } else if self.inline {
            &[Apps, Processes]
        } else {
            &[Apps, Processes, Graphs]
        }
    }

    pub fn row_width(&self) -> f32 {
        self.content_w.min(PAGE_MAX)
    }
    pub fn content_x(&self) -> f32 {
        self.main_x + (self.main_w - self.content_w) / 2.
    }
    pub fn meter(&self, tree: bool) -> bool {
        self.content_w >= if tree { 420. } else { 300. }
    }
}
fn reveal_gap(h: f32, top: f32) -> f32 {
    ((h * 0.36).clamp(160., 280.) - top).max(56.)
}
pub fn plan(width: f32, height: f32, t: Tune, columns: &Columns) -> Plan {
    let (w, h) = (width.round(), height.round());
    let shape = if h <= STRIP_HEIGHT && w >= STRIP_WIDTH {
        Shape::Strip
    } else if w <= TINY || h <= TINY {
        Shape::Tiny
    } else {
        Shape::Full
    };
    let full = shape == Shape::Full;
    let wide = full && t.desk && w >= SIDEBAR + PAGE_MIN;
    let footer = if full && t.desk {
        t.footer.min((h / 2.).floor())
    } else {
        0.
    };
    let inline = full && !wide && w >= t.inline_min && h >= INLINE_HEIGHT;
    let main_x = if wide {
        SIDEBAR
    } else if inline {
        content_edge() + GRAPH_COLUMN
    } else {
        0.
    };
    let page = if wide { w - SIDEBAR } else { w };
    let side = t.detail && page >= PAGE_MIN + SIDE;
    let main_w = w
        - main_x
        - if side {
            SIDE + if wide { gutter() } else { island_gap() }
        } else {
            0.
        };
    let content_w = if wide {
        (main_w - 2. * gutter()).min(PAGE_MAX)
    } else {
        main_w - 2. * content_edge()
    };
    let table = full && page - if wide { 2. * gutter() } else { 0. } >= t.table_min;
    let measure = if !full {
        Measure::More
    } else if table {
        Measure::Headers
    } else if (if wide { content_w } else { w }) >= SEGMENTS {
        Measure::Segments
    } else {
        Measure::Chip
    };
    let row = match (t.mouse, table || !full) {
        (true, true) => t.pointer,
        (false, false) => t.touch,
        _ => touch_size(),
    };
    let tile = if table {
        if t.mouse { 22. } else { 32. }
    } else {
        40.
    };
    let inner = content_w.min(PAGE_MAX) - 2. * PAD - tile - GAP;
    let top = if wide { 0. } else { t.top + gutter() };
    let content_top = if wide {
        gutter()
            + if t.contract_gap {
                reveal_gap(h, 0.).round()
            } else {
                0.
            }
    } else if full {
        top + content_top()
    } else {
        top
    };
    let zone = footer + if wide { 0. } else { t.bottom };
    let bars = h - zone - if full && !wide { TAB_BAR } else { 0. };
    let tab_lift = if full && !wide {
        (t.bottom - t.gesture.min(t.bottom)).max(0.)
    } else {
        0.
    };
    let pad_bottom = gutter() + t.keyboard.max(if wide || !full { 0. } else { h - bars });
    let avail = h - t.keyboard - content_top - gutter();
    let grid = (full && !wide && t.keyboard > 0. && avail < BAND).then(|| {
        let cols = ((w - 2. * content_edge() + island_gap()) / (RESULT + island_gap()))
            .floor()
            .max(1.);
        let rows = ((avail + gutter()) / (touch_size() + gutter())).floor().max(1.);
        (cols as usize, rows as usize)
    });
    let strip = (shape == Shape::Strip).then(|| {
        let m = (w * 0.3).min(420.);
        let cells = ((w - m - 2. * touch_size() - gutter() - 3. * content_edge()) / 220.)
            .floor()
            .clamp(1., 5.);
        (m, cells as usize)
    });
    Plan {
        w,
        h,
        shape,
        wide,
        mouse: t.mouse,
        table,
        inline,
        meters: wide || (full && !inline && h >= SHORT),
        side,
        top,
        content_top,
        bars,
        tab_lift,
        pad_bottom,
        zone,
        footer,
        main_x,
        main_w,
        content_w,
        row,
        tile,
        measure,
        grid,
        strip,
        apps: columns.apps.at(inner),
        procs: columns.procs.at(inner),
    }
}
#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;
