//! What moves, and when. `MOTION.md` has the table. Every timing, curve and
//! spring is denial-look's, on Denial's duration scale through `Look::tween`
//! and `Look::spring`, so reduced motion ends each one as it starts.
//!
//! The page, the sheet and what floats over them each ask for their own
//! frames (denial-apps AGENTS.md, rule 4): a move of one never draws the
//! others again.
use super::*;
use denial_look::{Spring, SpringParams, Tween, decelerate, ease_in, ease_out_cubic, stagger};
use std::collections::{HashMap, HashSet};

/// Islands past this many arrive together: further ones are off screen
/// (Settings', Messages' and Calls' `STAGGERED`).
const STAGGERED: usize = 12;
/// A sheet at the side travels this far: Denial's `animations.panelTravel`.
pub(super) const SIDE_TRAVEL: f32 = 32.;

/// LIQUID_MOTION.md, Tuning: "level", the pour of a fill to its new value.
pub(super) fn level() -> SpringParams {
    SpringParams::ratio(300., 0.8)
}
/// LIQUID_MOTION.md, Tuning: a pull of `past` beyond an end gives this much.
pub(super) fn rubber(past: f32) -> f32 {
    28. * (1. - 1. / (1. + past.abs() / 60.))
}

/// Denial's "Liquid animations" (`appearance.liquidAnimations`, on until
/// set off). The shell's liquid widgets read it beside reduced motion
/// (`liquidMotionReducedOf`); here it decides whether a fill pours and a
/// swipe's end gives like rubber. Read when the settings change, never in a
/// frame.
pub(super) fn liquid_animations() -> bool {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".config"))
        })
        .and_then(|dir| std::fs::read(dir.join("denial/settings.json")).ok())
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|settings| settings["appearance"]["liquidAnimations"].as_bool())
        .unwrap_or(true)
}

/// An item of the page on its way in: how far under its place it is, and
/// how much of it shows.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Rise {
    pub offset: f32,
    pub opacity: f32,
}
pub(super) const STILL: Rise = Rise {
    offset: 0.,
    opacity: 1.,
};

/// Island `island` at launch: Settings' `Arrival::item`.
fn launch_rise(launch: &Tween, island: usize, now: Instant) -> Rise {
    let delay = stagger(
        motion::LAUNCH_DELAY,
        motion::LAUNCH_STEP,
        island.min(STAGGERED),
    );
    let t = ease_out_cubic(launch.segment(delay, motion::LAUNCH).progress(now));
    Rise {
        offset: motion::LAUNCH_RISE * (1. - t),
        opacity: t,
    }
}
fn launching(launch: &Tween, now: Instant) -> bool {
    let end = stagger(motion::LAUNCH_DELAY, motion::LAUNCH_STEP, STAGGERED) + motion::LAUNCH;
    launch.segment(end, 0).running(now)
}

/// What the page showed before a tab change, kept to draw it leaving.
pub(super) struct Screen {
    pub tab: Tab,
    pub rows: Vec<Row>,
    pub targets: Vec<Key>,
    pub islands: Vec<u16>,
    pub sort: Col,
    pub ascending: bool,
    pub tree: bool,
    pub query: String,
    pub list: gpui::ListState,
}
impl Screen {
    pub fn graphs(&self) -> bool {
        self.tab == Tab::Graphs && self.query.trim().is_empty()
    }
}

/// Between tabs. On a phone the screens slide side by side in tab order and
/// the tab bar's pill slides along (Packages' `Move`, `How::Tabs`); beside a
/// desk's list the page that leaves fades out, then the islands of the one
/// that comes rise in (Settings' `Arrival::fading` and `rising`).
pub(super) struct Turn {
    clock: Tween,
    from: f32,
    to: f32,
    pub wide: bool,
    pub leaving: Screen,
}
fn index(tab: Tab) -> f32 {
    match tab {
        Tab::Apps => 0.,
        Tab::Processes => 1.,
        Tab::Graphs => 2.,
    }
}
impl Turn {
    pub fn new(look: &Look, to: Tab, wide: bool, leaving: Screen) -> Self {
        Self {
            clock: look.tween(0),
            from: index(leaving.tab),
            to: index(to),
            wide,
            leaving,
        }
    }
    fn slid(&self, now: Instant) -> f32 {
        decelerate(self.clock.segment(0, motion::SLIDE).progress(now))
    }
    /// Where the leaving and the arriving screen are, in pane widths from
    /// their place, while they slide.
    pub fn places(&self, now: Instant) -> Option<(f32, f32)> {
        if self.wide || !self.clock.segment(0, motion::SLIDE).running(now) {
            return None;
        }
        let (t, way) = (self.slid(now), (self.to - self.from).signum());
        Some((-way * t, way * (1. - t)))
    }
    /// Where the tab bar's pill is, in tabs from the left.
    pub fn pill(&self, now: Instant) -> f32 {
        self.from + (self.to - self.from) * self.slid(now)
    }
    /// What is left of the page that leaves beside the list.
    pub fn fading(&self, now: Instant) -> Option<f32> {
        let out = self.clock.segment(0, motion::OUT);
        (self.wide && out.running(now)).then(|| 1. - out.progress(now))
    }
    fn rising(&self, island: usize, now: Instant) -> Rise {
        let delay = stagger(motion::OUT, motion::IN_STEP, island.min(STAGGERED));
        let t = decelerate(self.clock.segment(delay, motion::IN).progress(now));
        Rise {
            offset: motion::IN_RISE * (1. - t),
            opacity: t,
        }
    }
    /// The top group's contents cross-fade: what leaves, and what comes.
    pub fn group(&self, now: Instant) -> (f32, f32) {
        let out = self.clock.segment(0, motion::GROUP_OUT).progress(now);
        let come = self
            .clock
            .segment(motion::GROUP_IN_DELAY, motion::GROUP_IN)
            .progress(now);
        (1. - out, come)
    }
    fn running(&self, now: Instant) -> bool {
        let end = if self.wide {
            stagger(motion::OUT, motion::IN_STEP, STAGGERED) + motion::IN
        } else {
            motion::SLIDE
        };
        self.clock.segment(end, 0).running(now)
    }
}

/// Rows on their way to the places a new order gave them: how far each
/// was from its place when the order changed, and which row it is now.
pub(super) struct Shift {
    clock: Tween,
    from: HashMap<Key, (f32, usize)>,
    /// This frame's rows that are still under their places, by the row
    /// that paints each: how far over that row's top it is.
    guests: HashMap<usize, Vec<(usize, f32)>>,
}
impl Shift {
    fn left(&self, now: Instant) -> f32 {
        1. - decelerate(self.clock.progress(now))
    }
    pub fn offset(&self, key: &Key, now: Instant) -> f32 {
        self.from.get(key).map_or(0., |(dy, _)| dy * self.left(now))
    }
    /// A list paints its rows from the top, each with its share of the
    /// island under it: a row drawn under its place would be painted over
    /// by the rows after it. So each such row is painted by the row whose
    /// place it is over now, `height` a row.
    fn host(&mut self, height: f32, now: Instant) {
        let left = self.left(now);
        self.guests.clear();
        for &(dy, row) in self.from.values() {
            let under = dy * left;
            if under > 0. {
                let rows = (under / height).ceil();
                self.guests
                    .entry(row + rows as usize)
                    .or_default()
                    .push((row, under - rows * height));
            }
        }
    }
    pub fn guests(&self, host: usize) -> &[(usize, f32)] {
        self.guests.get(&host).map_or(&[], Vec::as_slice)
    }
}

/// The row of an app that has gone: it fades, then its place closes up.
pub(super) struct Ghost {
    pub line: Line,
    pub group: denial_procs::Group,
    /// Whether its close was under way: it keeps that look while it goes.
    pub closing: bool,
    above: Option<Key>,
    below: Option<Key>,
    clock: Tween,
}
impl Ghost {
    pub fn shown(&self, now: Instant) -> f32 {
        1. - ease_in(self.clock.segment(0, motion::VANISH).progress(now))
    }
    pub fn height(&self, now: Instant) -> f32 {
        1. - decelerate(self.clock.segment(motion::VANISH, motion::IN).progress(now))
    }
    fn gone(&self, now: Instant) -> bool {
        !self.clock.segment(motion::VANISH, motion::IN).running(now)
    }
}

/// A row lifted by a long press: where it was on the screen, and since when.
pub(super) struct Lift {
    pub key: Key,
    pub bounds: gpui::Bounds<gpui::Pixels>,
    clock: Tween,
}
impl Lift {
    pub fn up(&self, now: Instant) -> f32 {
        ease_out_cubic(self.clock.segment(0, motion::LIFT).progress(now))
    }
    pub fn dim(&self, now: Instant) -> f32 {
        ease_out_cubic(self.clock.segment(0, motion::DIM).progress(now))
    }
    pub fn actions(&self, now: Instant) -> f32 {
        ease_out_cubic(
            self.clock
                .segment(motion::GROUP_IN_DELAY, motion::GROUP_IN)
                .progress(now),
        )
    }
    fn running(&self, now: Instant) -> bool {
        self.clock
            .segment(motion::GROUP_IN_DELAY + motion::GROUP_IN, 0)
            .running(now)
    }
}

#[derive(Default)]
pub(super) struct Moves {
    /// The islands rising in, from the first frame the screen shows.
    pub launch: Option<Tween>,
    launched: bool,
    /// The first frame is drawn and not yet shown: the launch starts over
    /// when it is.
    armed: bool,
    pub turn: Option<Turn>,
    pub shift: Option<Shift>,
    pub ghosts: Vec<Ghost>,
    /// Filter results fading in after a key changed them.
    pub results: Option<Tween>,
    /// The row a swipe let go of, on its way to rest or to its reveal.
    pub swipe: Option<(Key, Spring)>,
    /// The "Closing…" dot.
    pub pulse: ui::motion::Pulse,
    /// Which menu is up, and since when.
    pub menu: Option<(Menu, Tween)>,
    pub lift: Option<Lift>,
    /// Since when the confirmation is up.
    pub confirm: Option<Tween>,
}
impl Moves {
    /// True once, after the first frame was drawn: the window draws it
    /// before the screen shows anything, so the launch waits for the
    /// first frame that is shown (`relaunch`).
    pub fn armed(&mut self) -> bool {
        std::mem::take(&mut self.armed)
    }
    pub fn relaunch(&mut self, look: &Look) {
        if self.launch.is_some() {
            self.launch = Some(look.tween(0));
        }
    }
    pub fn ghost(&self, key: &Key) -> Option<&Ghost> {
        self.ghosts.iter().find(|g| &g.line.key == key)
    }
    /// How much of the filter's results shows.
    pub fn results(&self, now: Instant) -> f32 {
        self.results
            .map_or(1., |fade| ease_out_cubic(fade.progress(now)))
    }
    /// How much of the top group shows while the window launches.
    pub fn group(&self, now: Instant) -> f32 {
        self.launch.map_or(1., |launch| {
            launch.segment(0, motion::GROUP_FADE).progress(now)
        })
    }
    /// How much of a menu that fades in shows.
    pub fn menu(&self, now: Instant) -> f32 {
        self.menu.as_ref().map_or(1., |(_, shown)| {
            ease_out_cubic(shown.segment(0, motion::CHIP_FADE).progress(now))
        })
    }
    /// A sheet that rises from the bottom edge (Settings' `dialog_sheet`,
    /// Messages' `confirm_sheet`): how far under its place, and how much of
    /// it shows.
    pub fn sheet(shown: Option<&Tween>, now: Instant) -> Rise {
        let appear = shown.map_or(1., |shown| {
            decelerate(shown.segment(0, motion::DIM).progress(now))
        });
        Rise {
            offset: motion::BOTTOM_TRAVEL * (1. - appear),
            opacity: appear,
        }
    }
    /// Whether the page has to draw the next frame too.
    fn page(&self, now: Instant) -> bool {
        self.launch.is_some_and(|launch| launching(&launch, now))
            || self.turn.as_ref().is_some_and(|turn| turn.running(now))
            || self
                .shift
                .as_ref()
                .is_some_and(|shift| shift.clock.running(now))
            || !self.ghosts.is_empty()
            || self.results.is_some_and(|fade| fade.running(now))
            || self.swipe.as_ref().is_some_and(|(_, at)| !at.at_rest())
            || self.pulse.running()
    }
    /// Whether what floats over the page has to draw the next frame too.
    fn over(&self, now: Instant) -> bool {
        self.menu.as_ref().is_some_and(|(_, shown)| {
            shown
                .segment(0, motion::CHIP_FADE.max(motion::DIM))
                .running(now)
        }) || self.lift.as_ref().is_some_and(|lift| lift.running(now))
            || self
                .confirm
                .is_some_and(|shown| shown.segment(0, motion::DIM).running(now))
    }
}

fn is_row(row: &Row) -> bool {
    matches!(row, Row::Task(..) | Row::Gone(..))
}
/// Whether row `i` starts an island, or stands apart.
pub(super) fn starts_island(rows: &[Row], i: usize) -> bool {
    let head = |r: &Row| matches!(r, Row::Label(..) | Row::Found(..));
    i == 0 || head(&rows[i]) || !(is_row(&rows[i - 1]) || head(&rows[i - 1]))
}
/// Which island each row is in, counted from the top: the order they rise
/// in. A table's header and the last line come with their neighbours.
fn islands(rows: &[Row]) -> Vec<u16> {
    let mut island = 0u16;
    (0..rows.len())
        .map(|i| {
            let apart = !matches!(rows[i], Row::Header | Row::Footer);
            if i > 0 && apart && starts_island(rows, i) {
                island = island.saturating_add(1);
            }
            island
        })
        .collect()
}
fn key_of(row: &Row) -> Option<&Key> {
    match row {
        Row::Task(key, ..) => Some(key),
        _ => None,
    }
}

impl Tasks {
    /// The frame's bookkeeping, before the page is built: what started,
    /// what ended, and whether the page moves.
    pub(super) fn settle(&mut self) {
        let now = Instant::now();
        self.now = now;
        let moves = &mut self.moves;
        if !moves.launched {
            moves.launched = true;
            // A still for a capture shows the end state at once.
            let still = self.preview.as_ref().is_some_and(|p| !p.plays());
            if !still {
                moves.launch = Some(self.look.tween(0));
                moves.armed = true;
            }
        }
        if moves.launch.is_some_and(|launch| !launching(&launch, now)) {
            moves.launch = None;
        }
        if moves.turn.as_ref().is_some_and(|turn| !turn.running(now)) {
            moves.turn = None;
        }
        if moves
            .shift
            .as_ref()
            .is_some_and(|shift| !shift.clock.running(now))
        {
            moves.shift = None;
        }
        if moves.results.is_some_and(|fade| !fade.running(now)) {
            moves.results = None;
        }
        if let Some(shift) = &mut moves.shift {
            shift.host(self.p.row.max(1.), now);
        }
        self.reap(now);
        // The row a swipe let go of heads for its reveal, or for rest.
        let reveal = self.reveal_distance();
        let mut rested = false;
        if let Some((key, at)) = &mut self.moves.swipe {
            let target = if self.reveal.as_ref() == Some(key) {
                reveal
            } else {
                0.
            };
            if at.target() != target {
                at.set_target(target, now);
            }
            at.advance(now);
            rested = at.at_rest() && target == 0.;
        }
        if rested {
            self.moves.swipe = None;
        }
        // A still holds the dot at full size, as reduced motion does.
        let waiting = !self.graphs()
            && !self.still()
            && self.m.closing.keys().any(|key| !self.m.force_due(key, now));
        self.moves.pulse.set(waiting, &self.look);
        self.page_moving = self.moves.page(now);
    }
    pub(super) fn page_moving(&self) -> bool {
        self.page_moving
    }
    /// Where item `i` of the list is on its way in.
    pub(super) fn rise_of(&self, i: usize) -> Rise {
        if self.drawing_leaving {
            return STILL;
        }
        self.rise_at(usize::from(self.islands.get(i).copied().unwrap_or(0)))
    }
    /// Where island `island` of the shown screen is on its way in: at
    /// launch, and beside a desk's list after a tab change.
    pub(super) fn rise_at(&self, island: usize) -> Rise {
        let mut rise = self
            .moves
            .launch
            .map_or(STILL, |launch| launch_rise(&launch, island, self.now));
        if let Some(turn) = self.moves.turn.as_ref().filter(|turn| turn.wide) {
            let come = turn.rising(island, self.now);
            rise = Rise {
                offset: rise.offset + come.offset,
                opacity: rise.opacity * come.opacity,
            };
        }
        rise
    }
    /// What the page shows now, taken out of the model for a tab change to
    /// draw it leaving.
    pub(super) fn screen(&mut self) -> Screen {
        Screen {
            tab: self.m.tab,
            rows: std::mem::take(&mut self.m.rows),
            targets: std::mem::take(&mut self.m.targets),
            islands: std::mem::take(&mut self.islands),
            sort: self.m.sort,
            ascending: self.m.ascending,
            tree: self.m.tree,
            query: self.m.query.clone(),
            list: std::mem::replace(&mut self.list, ui::list_state(0)),
        }
    }
    /// Puts the leaving screen in the model's place, or back: its rows are
    /// drawn by the same code as the shown ones.
    pub(super) fn swap_screen(&mut self) -> bool {
        let Some(turn) = &mut self.moves.turn else {
            return false;
        };
        let (m, s) = (&mut self.m, &mut turn.leaving);
        std::mem::swap(&mut m.tab, &mut s.tab);
        std::mem::swap(&mut m.rows, &mut s.rows);
        std::mem::swap(&mut m.targets, &mut s.targets);
        std::mem::swap(&mut self.islands, &mut s.islands);
        std::mem::swap(&mut m.sort, &mut s.sort);
        std::mem::swap(&mut m.ascending, &mut s.ascending);
        std::mem::swap(&mut m.tree, &mut s.tree);
        std::mem::swap(&mut m.query, &mut s.query);
        self.drawing_leaving = !self.drawing_leaving;
        true
    }
    /// The rows of apps the next sample no longer has, before it replaces
    /// this one: what their rows showed, and between which rows they stood.
    pub(super) fn leavers(&self, next: &Sample) -> Vec<Ghost> {
        if self.m.tab != Tab::Apps || self.filtering() || self.look.reduced_motion() {
            return vec![];
        }
        let stay: HashSet<&str> = next.groups.iter().map(|g| g.id.as_str()).collect();
        let rows = &self.m.rows;
        let neighbour = |i: Option<usize>| i.and_then(|i| rows.get(i)).and_then(key_of).cloned();
        rows.iter()
            .enumerate()
            .filter_map(|(i, row)| {
                let Row::Task(key @ Key::Group(id), ..) = row else {
                    return None;
                };
                if stay.contains(id.as_str()) {
                    return None;
                }
                Some(Ghost {
                    line: self.m.lines.get(key)?.clone(),
                    group: self.m.group(key)?.clone(),
                    closing: self.m.closing.contains_key(key),
                    above: neighbour(i.checked_sub(1)),
                    below: neighbour(Some(i + 1)),
                    clock: self.look.tween(0),
                })
            })
            .collect()
    }
    /// Puts each ghost back between the rows it stood between; one whose
    /// neighbours went too is dropped.
    fn weave(&mut self) {
        let rows = &mut self.m.rows;
        self.moves.ghosts.retain(|ghost| {
            let at = |key: &Option<Key>| {
                let key = key.as_ref()?;
                rows.iter().position(|row| key_of(row) == Some(key))
            };
            let i = match (at(&ghost.above), at(&ghost.below)) {
                (Some(i), _) => i + 1,
                (None, Some(i)) => i,
                (None, None) => return false,
            };
            rows.insert(i, Row::Gone(ghost.line.key.clone()));
            true
        });
    }
    /// Takes out the ghosts whose places have closed.
    fn reap(&mut self, now: Instant) {
        if !self.moves.ghosts.iter().any(|ghost| ghost.gone(now)) {
            return;
        }
        self.moves.ghosts.retain(|ghost| !ghost.gone(now));
        let ghosts = &self.moves.ghosts;
        let mut i = 0;
        while i < self.m.rows.len() {
            match &self.m.rows[i] {
                Row::Gone(key) if !ghosts.iter().any(|g| &g.line.key == key) => {
                    self.m.rows.remove(i);
                    // The list keeps its place: only this item leaves it.
                    if self.list.item_count() > i {
                        self.list.splice(i..i + 1, 0);
                    }
                }
                _ => i += 1,
            }
        }
        self.islands = islands(&self.m.rows);
    }
    /// What an item takes of the list's height, for the rows a new order
    /// moves: a row, an island's name, "Show N more".
    fn extent(&self, row: &Row) -> f32 {
        match row {
            Row::Task(..) | Row::Gone(..) => self.p.row,
            Row::Label(..) | Row::Found(..) => 34.,
            Row::More(..) if self.p.mouse => 30.,
            Row::More(..) => touch_size(),
            _ => 0.,
        }
    }
    /// After the model rebuilt its rows from `old`: the ghosts go back in,
    /// and where only the order changed, each row near the screen starts
    /// from where it was (`flip`).
    pub(super) fn rebuilt(&mut self, old: Vec<Row>, flip: bool) {
        self.weave();
        self.islands = islands(&self.m.rows);
        let new = &self.m.rows;
        let same = |a: &Row, b: &Row| std::mem::discriminant(a) == std::mem::discriminant(b);
        // The same rows in the same places: what moves goes on moving.
        if old.len() == new.len() && old.iter().zip(new).all(|(a, b)| key_of(a) == key_of(b)) {
            return;
        }
        // Only a new order of the same rows moves them; anything else
        // shows at once, and ends a move that was under way.
        if !flip
            || self.look.reduced_motion()
            || self.filtering()
            || old.len() != new.len()
            || !old.iter().zip(new).all(|(a, b)| same(a, b))
        {
            self.moves.shift = None;
            return;
        }
        let now = Instant::now();
        let was: HashMap<&Key, usize> = old
            .iter()
            .enumerate()
            .filter_map(|(i, row)| key_of(row).map(|key| (key, i)))
            .collect();
        let mut top = 0.;
        let tops: Vec<f32> = new
            .iter()
            .map(|row| {
                let at = top;
                top += self.extent(row);
                at
            })
            .collect();
        // Only rows that end near the screen move: the others are not drawn.
        let first = self.list.logical_scroll_top().item_ix;
        let span = ((self.p.h + 2. * ui::OVERDRAW) / self.p.row.max(1.)) as usize + 2;
        let mut from = HashMap::new();
        for (i, row) in new.iter().enumerate() {
            if i + span < first || i > first + span {
                continue;
            }
            let Some((key, &j)) = key_of(row).and_then(|key| Some((key, was.get(key)?))) else {
                continue;
            };
            let carried = self
                .moves
                .shift
                .as_ref()
                .map_or(0., |shift| shift.offset(key, now));
            let dy = (tops[j] - tops[i] + carried).clamp(-self.p.h, self.p.h);
            if dy.abs() > 0.5 {
                from.insert(key.clone(), (dy, i));
            }
        }
        self.moves.shift = (!from.is_empty()).then(|| Shift {
            clock: self.look.tween(motion::SLIDE),
            from,
            guests: HashMap::new(),
        });
    }
    /// A tick's rows no longer hold every key the leaving screen drew.
    pub(super) fn prune_leaving(&mut self) {
        let Some(turn) = &mut self.moves.turn else {
            return;
        };
        let lines = &self.m.lines;
        let screen = &mut turn.leaving;
        screen
            .rows
            .retain(|row| key_of(row).is_none_or(|key| lines.contains_key(key)));
        screen.targets.retain(|key| lines.contains_key(key));
        screen.islands = islands(&screen.rows);
    }
    /// Lifts row `key` for its actions, as a long press does.
    pub(super) fn lift(&mut self, key: Key) {
        let rows = &self.m.rows;
        let bounds = rows
            .iter()
            .position(|row| key_of(row) == Some(&key))
            .and_then(|i| {
                let item = self.list.bounds_for_item(i)?;
                // The row ends its item; the last item ends with the room
                // under the list.
                let under = if i + 1 == rows.len() {
                    self.p.pad_bottom
                } else {
                    0.
                };
                let height = self.row_height();
                Some(gpui::Bounds::new(
                    gpui::point(
                        item.left() + px(content_edge()),
                        item.bottom() - px(under + height),
                    ),
                    gpui::size(item.size.width - px(2. * content_edge()), px(height)),
                ))
            });
        self.moves.lift = bounds.map(|bounds| Lift {
            key: key.clone(),
            bounds,
            clock: self.look.tween(0),
        });
        self.menu = Some(Menu::Actions(key));
    }
    /// Follows what is up over the page: a menu or a confirmation that
    /// came starts its clock, one that went takes it along. True while any
    /// of them still moves.
    pub(super) fn overlays(&mut self, now: Instant) -> bool {
        let moves = &mut self.moves;
        match &self.menu {
            Some(menu) if moves.menu.as_ref().is_none_or(|(shown, _)| shown != menu) => {
                moves.menu = Some((menu.clone(), self.look.tween(0)));
            }
            None => moves.menu = None,
            _ => {}
        }
        let lifted = matches!(&self.menu, Some(Menu::Actions(key))
            if moves.lift.as_ref().is_some_and(|lift| &lift.key == key));
        if !lifted {
            moves.lift = None;
        }
        match (&self.confirm, moves.confirm) {
            (Some(_), None) => moves.confirm = Some(self.look.tween(0)),
            (None, Some(_)) => moves.confirm = None,
            _ => {}
        }
        moves.over(now)
    }
}

#[cfg(test)]
#[path = "moves_tests.rs"]
mod tests;
