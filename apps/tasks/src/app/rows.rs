//! The list: one virtual column of islands, a row at a time. A row follows
//! Packages' (`pressable`: tile 40, pad 12, gap 12, text at 64): the name and
//! the value share one 20 line box, and name 20 + 2 + second line 18 make the
//! 40 of the tile.
use super::*;
/// The name's line box, and the second line's.
const NAME_LINE: f32 = 20.;
const SECOND_LINE: f32 = 18.;
/// One level of the process tree's guides, and the room a "+N" takes.
const GUIDE: f32 = 12.;
const DEEP: f32 = 22.;
/// The guides show this many levels; deeper rows say how many more.
const GUIDES: usize = 5;
/// The value column holds the widest value of its measure (`<0.1%`, or
/// `12.4 GB` for memory), so every track and value edge is on one x.
fn value_width(measure: Col) -> f32 {
    if measure == Col::Memory { 72. } else { 60. }
}
/// In a table the meter ends the name cell while the cell is wider than
/// this: a name keeps 200 beside the meter's 56 and their gaps.
const METER_CELL: f32 = 300.;

/// Where a row stands in its list.
#[derive(Clone, Copy)]
struct Place {
    /// Its level in the process tree, 0 outside one.
    depth: usize,
    /// Whether it is its parent's last child.
    elbow: bool,
    table: bool,
    /// The island's last row.
    last: bool,
}
/// What one row shows, decided once for its parts.
struct Draw<'a> {
    table: bool,
    touch_table: bool,
    proc: bool,
    /// Whether a second line stands under the name.
    two: bool,
    closing: bool,
    force: bool,
    cols: &'a [Col],
    measure: Col,
    share: Option<f32>,
    /// What leads the name, and the gap after it.
    lead_width: f32,
    height: f32,
    /// How much of the row shows: half while a close is under way.
    fade: f32,
}

impl Tasks {
    /// Where a row's text starts: the hairline between rows and a table's
    /// labels start there too (Packages' `ROW_TEXT`).
    pub(super) fn name_x(&self) -> f32 {
        PAD + self.p.tile + GAP
    }
    /// The list of the shown screen, or of the one a tab change leaves.
    pub(super) fn page(&self, leaving: bool, cx: &mut Cx) -> AnyElement {
        let p = &self.p;
        let screen = self
            .moves
            .turn
            .as_ref()
            .map(|turn| &turn.leaving)
            .filter(|_| leaving);
        let cols = p.grid.filter(|_| self.filtering() && !leaving).map(|g| g.0);
        let list = screen.map_or(&self.list, |screen| &screen.list);
        let count = match (screen, cols) {
            (Some(screen), _) => screen.rows.len(),
            (None, Some(cols)) => self.m.targets.len().div_ceil(cols),
            (None, None) => self.m.rows.len(),
        };
        if list.item_count() != count {
            let old = list.logical_scroll_top();
            list.reset(count);
            if old.item_ix < count {
                list.scroll_to(old)
            }
        }
        let top = if p.shape != Shape::Full {
            p.top + group_height() + gutter()
        } else {
            p.content_top - if p.wide { 0. } else { p.top }
        };
        let list = ui::island_list(
            list,
            &self.look,
            top,
            p.pad_bottom,
            cx,
            move |v, i, _, cx| {
                if let Some(n) = cols {
                    return v.grid(i, n, cx);
                }
                // The leaving screen's rows stand in the model's place
                // while they are built.
                if leaving && !v.swap_screen() {
                    return Item::None;
                }
                let item = v.item(i, cx);
                let item = if v.p.wide && i > 0 {
                    v.desk_gap(item)
                } else {
                    item
                };
                let item = v.arrive(i, item);
                if leaving {
                    v.swap_screen();
                }
                item
            },
        );
        let width = p.row_width() + 2. * content_edge();
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .w(px(width))
            .left(px(
                p.content_x() - p.main_x - content_edge() + (p.content_w - p.row_width()) / 2.
            ))
            .child(list)
            .into_any_element()
    }
    // island_list inserts island_gap before separate items. Settings' wide
    // page instead keeps gutter. Only first segments consume the adjustment.
    fn desk_gap(&self, item: Item) -> Item {
        let adjust = px(gutter() - island_gap());
        match item {
            Item::Apart(child) => Item::apart(div().mt(adjust).child(child)),
            Item::Row { segment, row, .. } if segment.first => {
                let r = px(self.look.group_radius());
                let mut first = div()
                    .mt(adjust)
                    .rounded_t(r)
                    .bg(ui::island_fill(&self.look))
                    .when(segment.last, |d| d.rounded_b(r));
                if let Some(edge) = ui::island_edge(&self.look) {
                    let width = px(floating::EDGE_WIDTH);
                    first = first
                        .border_color(edge)
                        .border_t(width)
                        .border_l(width)
                        .border_r(width)
                        .when(segment.last, |d| d.border_b(width));
                }
                Item::apart(first.child(row))
            }
            rest => rest,
        }
    }
    /// A row's share of its island, as `island_list` draws it: the smoke,
    /// the edge, the corners, and the separator over it.
    fn piece(&self, segment: Segment, separator: Option<f32>, row: AnyElement) -> Div {
        let radius = px(self.look.group_radius());
        let mut island = div()
            .bg(ui::island_fill(&self.look))
            .when(segment.first, |d| d.rounded_t(radius))
            .when(segment.last, |d| d.rounded_b(radius));
        if let Some(edge) = ui::island_edge(&self.look) {
            let width = px(floating::EDGE_WIDTH);
            island = island
                .border_color(edge)
                .border_l(width)
                .border_r(width)
                .when(segment.first, |d| d.border_t(width))
                .when(segment.last, |d| d.border_b(width));
        }
        island
            .children(
                separator
                    .filter(|_| !segment.first)
                    .map(|indent| self.hairline(indent)),
            )
            .child(row)
    }
    /// Item `i` where it is on its way in: an island rises and fades as
    /// one, so a row comes with its own share of the island.
    fn arrive(&self, i: usize, item: Item) -> Item {
        let rise = self.rise_of(i);
        if rise == moves::STILL {
            return item;
        }
        let moved = |gap: f32, element: AnyElement| {
            Item::apart(
                div()
                    .mt(px(gap))
                    .relative()
                    .top(px(rise.offset))
                    .opacity(rise.opacity)
                    .child(element),
            )
        };
        match item {
            Item::Apart(element) => moved(0., element),
            Item::Row {
                segment,
                separator,
                row,
            } => moved(
                // `island_list` sets a gap over what stands apart.
                if segment.first || i == 0 {
                    0.
                } else {
                    -island_gap()
                },
                self.piece(segment, separator, row).into_any_element(),
            ),
            Item::Under(element) => Item::Under(element),
            Item::None => Item::None,
        }
    }
    /// Results beside the keyboard in a short window: cells a touch high.
    fn grid(&self, i: usize, n: usize, cx: &mut Cx) -> Item {
        let measure = self.measure();
        let cells = self
            .m
            .targets
            .iter()
            .skip(i * n)
            .take(n)
            .enumerate()
            .map(|(j, k)| {
                let key = k.clone();
                let l = &self.m.lines[k];
                self.button(("result", i * n + j), cx, move |v, _, cx| {
                    v.open(key.clone(), cx)
                })
                .h(px(touch_size()))
                .px(px(PAD))
                .gap(px(GAP))
                .bg(ui::island_fill(&self.look))
                .when(matches!(k, Key::Group(_)), |d| d.child(self.tile(k, 32.)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::BOLD)
                        .child(l.name.clone()),
                )
                .child(self.value(l, measure))
                .into_any_element()
            });
        Item::apart(ui::grid_row(n, island_gap(), cells))
    }
    fn item(&self, i: usize, cx: &mut Cx) -> Item {
        let p = &self.p;
        let filter = self.filtering();
        let table = p.table && !filter;
        let rows = &self.m.rows;
        let Some(r) = rows.get(i) else {
            return Item::None;
        };
        let first = moves::starts_island(rows, i);
        let last = !matches!(
            rows.get(i + 1),
            Some(Row::Task(..) | Row::Gone(..) | Row::More(..))
        );
        let segment = Segment { first, last };
        let after_row = i > 0 && matches!(rows[i - 1], Row::Task(..) | Row::Gone(..));
        // An item that draws nothing still takes the list's gap above it.
        let nothing = || Item::apart(div().mt(px(-island_gap())));
        match r {
            Row::Skeleton => Item::row(
                Segment::at(i, rows.len()),
                Some(self.name_x()),
                self.skeleton(),
            ),
            Row::Empty(text) => Item::apart(self.empty(text, filter, cx)),
            Row::Summary => {
                if self.m.tab == Tab::Apps && (p.meters || !table) {
                    Item::apart(self.summary(cx))
                } else if self.m.tab == Tab::Processes && !p.wide {
                    Item::apart(self.chips(cx))
                } else {
                    // The first item keeps the room over the list.
                    Item::apart(div())
                }
            }
            Row::Header => {
                if !table {
                    return Item::None;
                }
                // With nothing over it, the header starts the list.
                let bare = self.m.tab == Tab::Apps && !p.meters;
                Item::apart(
                    self.header(cx)
                        .when(bare, |header| header.mt(px(-island_gap()))),
                )
            }
            Row::Label(label, v) => Item::row(
                segment,
                None,
                if table {
                    self.table_label(label.clone(), v)
                } else {
                    self.label_row(label.clone(), v.total(self.measure(), true), 14.)
                },
            ),
            Row::Found(label, count) => Item::row(
                segment,
                None,
                // An island of rows without tiles names itself on their text edge.
                self.label_row(
                    *label,
                    count.to_string(),
                    if matches!(rows.get(i + 1), Some(Row::Task(Key::Process(_), ..))) {
                        PAD
                    } else {
                        14.
                    },
                ),
            ),
            Row::More(section, n) => {
                let s = *section;
                Item::row(
                    segment,
                    None,
                    // A row that is an action (Settings' `Kind::Action`).
                    self.button(("expand", i), cx, move |v, _, cx| {
                        v.m.expanded[s] = true;
                        v.refresh(false, cx)
                    })
                    .w_full()
                    .justify_start()
                    .rounded(px(0.))
                    .rounded_b(px(self.look.group_radius()))
                    .pl(px(self.name_x()))
                    .h(px(if p.mouse { 30. } else { touch_size() }))
                    .text_size(px(if p.mouse { 13. } else { 15. }))
                    .font_weight(FontWeight::BOLD)
                    .text_color(self.accent())
                    .child(format!("Show {n} more")),
                )
            }
            Row::Task(k, depth, _) => {
                let tree = matches!(k, Key::Process(_)) && self.m.tree && !filter;
                let depth = if tree { *depth } else { 0 };
                let separator = (!first && after_row).then(|| {
                    if matches!(k, Key::Group(_)) {
                        PAD + self.row_tile() + GAP
                    } else {
                        PAD + leading_width(depth)
                    }
                });
                match self.row_at(i, cx) {
                    Some(row) => Item::row(segment, separator, self.shifted(i, k, row, cx)),
                    None => Item::None,
                }
            }
            // Its own separator went with it; the next row's stays.
            Row::Gone(k) => match self.moves.ghost(k) {
                Some(ghost) => Item::row(segment, None, self.ghost_row(ghost, last)),
                None => Item::None,
            },
            Row::Footer => {
                let Some(s) = self.m.sample.as_ref().filter(|_| table) else {
                    return nothing();
                };
                let [a, b, c] = s.system.load;
                Item::apart(
                    self.label(
                        format!(
                            "{} processes, {} threads, load {a:.2} {b:.2} {c:.2}",
                            s.procs.len(),
                            s.system.threads
                        ),
                        12.,
                    )
                    .pl(px(if self.m.tab == Tab::Apps {
                        self.name_x()
                    } else {
                        PAD
                    })),
                )
            }
        }
    }
    /// Row `i` of the list, where its place is.
    fn row_at(&self, i: usize, cx: &mut Cx) -> Option<Div> {
        let rows = &self.m.rows;
        let Row::Task(k, depth, elbow) = rows.get(i)? else {
            return None;
        };
        let filter = self.filtering();
        let tree = matches!(k, Key::Process(_)) && self.m.tree && !filter;
        let place = Place {
            depth: if tree { *depth } else { 0 },
            elbow: *elbow,
            table: self.p.table && !filter,
            last: !matches!(
                rows.get(i + 1),
                Some(Row::Task(..) | Row::Gone(..) | Row::More(..))
            ),
        };
        Some(self.task(i, self.m.lines.get(k)?, place, cx))
    }
    /// Row `i` after a new order: on its way to its place from above it,
    /// or, while it is still under its place, left out here and painted
    /// by the row it is over (`Shift::host`). With it, the rows this one
    /// paints.
    fn shifted(&self, i: usize, key: &Key, row: Div, cx: &mut Cx) -> Div {
        let Some(shift) = &self.moves.shift else {
            return row;
        };
        let under = shift.offset(key, self.now);
        let guests = shift.guests(i);
        if under == 0. && guests.is_empty() {
            return row;
        }
        let own = if under > 0. {
            div().h(px(self.row_height() - self.separated(i)))
        } else {
            row.top(px(under))
        };
        let mut slot = div().relative().child(own);
        for &(guest, over) in guests {
            if let Some(row) = self.row_at(guest, cx) {
                slot = slot.child(div().absolute().left_0().right_0().top(px(over)).child(row));
            }
        }
        slot
    }
    /// What the separator over row `i` takes of its height.
    fn separated(&self, i: usize) -> f32 {
        let after_row = i > 0 && matches!(self.m.rows[i - 1], Row::Task(..) | Row::Gone(..));
        if after_row { 1. } else { 0. }
    }
    /// The name of an island, inside it: Packages' `group_label` (15 bold,
    /// the foreground, sentence case; 12 above, 2 under). At the row's end,
    /// in the value column, the island's total for the measure.
    fn label_row(&self, label: impl Into<gpui::SharedString>, total: String, start: f32) -> Div {
        div()
            .pl(px(start))
            .pr(px(PAD))
            .pt(px(12.))
            .pb(px(2.))
            .child(
                div()
                    .h(px(NAME_LINE))
                    .flex()
                    .items_start()
                    .gap(px(GAP))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(15.))
                            .line_height(px(NAME_LINE))
                            .font_weight(FontWeight::BOLD)
                            .child(label.into()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(13.))
                            .line_height(px(on_baseline(13., 15., NAME_LINE)))
                            .text_color(self.dim())
                            .child(total),
                    ),
            )
    }
    /// One row of a loading island: a tile and two lines still to come.
    fn skeleton(&self) -> Div {
        let bar = |width: f32, height: f32| {
            div()
                .w(relative(width))
                .h(px(height))
                .rounded_full()
                .bg(control(&self.look).bare())
        };
        div()
            .h(px(self.p.row.max(touch_size())))
            .flex()
            .items_center()
            .px(px(PAD))
            .gap(px(GAP))
            .child(
                div()
                    .flex_none()
                    .size(px(self.p.tile))
                    .rounded(px(self.p.tile * 0.24))
                    .bg(control(&self.look).bare()),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(bar(0.38, 12.))
                    .when(!self.p.table, |d| d.child(bar(0.56, 10.))),
            )
    }
    /// A state that has its island to itself: Packages' `notice` (a 46 tile,
    /// the title at 20, a line in the secondary colour). Beside a desk's list
    /// it sits in the middle, as Settings' empty page does.
    fn empty(&self, text: &'static str, filter: bool, cx: &mut Cx) -> Div {
        let (glyph, body) = match text {
            "No apps are open" => (Icon::Apps, "Background services still run. They are below."),
            "No matches" => (
                Icon::Search,
                "No app or process has this in its name, user or command.",
            ),
            _ => (Icon::Tree, ""),
        };
        let centred = self.p.wide;
        island(&self.look)
            .flex()
            .flex_col()
            .items_start()
            .gap(px(9.))
            .px(px(21.))
            .pt(px(24.))
            .pb(px(20.))
            .when(centred, |d| d.items_center().text_center().py(px(32.)))
            .child(
                div()
                    .size(px(46.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(control_radius(&self.look))
                    .grounded(control(&self.look))
                    .child(icon(glyph, px(ICON), control(&self.look).ink())),
            )
            .child(self.text(text, 20.).font_weight(FontWeight::BOLD))
            .when(!body.is_empty(), |d| {
                d.child(self.label(body, 16.).line_height(px(22.)).max_w(px(360.)))
            })
            .when(filter, |d| {
                d.child(
                    self.filled("clear-result", Fill::Control, cx, |v, w, cx| v.clear(w, cx))
                        .mt(px(7.))
                        .child("Clear the filter"),
                )
            })
    }
    /// A result row's tile: Packages' 40 on a touch screen, the 32 that
    /// fits a touch-high row under a pointer.
    fn row_tile(&self) -> f32 {
        match (self.filtering(), self.p.mouse) {
            (false, _) => self.p.tile,
            (true, false) => 40.,
            (true, true) => 32.,
        }
    }
    /// What leads a row: an app's tile, or a process's place in the tree as
    /// guides one separator wide, an elbow at a last child, and "+N" past
    /// the fifth level.
    fn leading(&self, k: &Key, depth: usize, elbow: bool) -> Option<Div> {
        if matches!(k, Key::Group(_)) {
            return Some(self.tile(k, self.row_tile()));
        }
        if depth == 0 {
            return None;
        }
        let shown = depth.min(GUIDES);
        let mut guides = div()
            .relative()
            .flex_none()
            .w(px(GUIDE * shown as f32))
            .h_full();
        for level in 0..shown {
            let x = GUIDE * level as f32 + 5.;
            let turns = elbow && level + 1 == shown;
            let rule = div()
                .absolute()
                .left(px(x))
                .top_0()
                .w(px(1.))
                .bg(self.separator());
            guides = guides.child(if turns {
                rule.h(relative(0.5))
            } else {
                rule.bottom_0()
            });
            if turns {
                guides = guides.child(
                    div()
                        .absolute()
                        .left(px(x))
                        .top(relative(0.5))
                        .w(px(8.))
                        .h(px(1.))
                        .bg(self.separator()),
                );
            }
        }
        let mut lead = div()
            .flex_none()
            .h_full()
            .flex()
            .items_center()
            .child(guides);
        if depth > GUIDES {
            lead = lead.child(
                self.label(format!("+{}", depth - GUIDES), 11.)
                    .flex_none()
                    .w(px(DEEP)),
            );
        }
        Some(lead)
    }
    /// A row's value in its measure: bold, or quiet where it is zero or
    /// unknown.
    fn value(&self, l: &Line, measure: Col) -> Div {
        let quiet = l.v.quiet(measure);
        div()
            .flex_none()
            .text_right()
            .line_height(px(NAME_LINE))
            .whitespace_nowrap()
            .when(self.p.mouse, |d| d.text_size(px(14.)))
            .when(quiet, |d| d.text_color(self.dim()))
            .when(!quiet, |d| d.font_weight(FontWeight::BOLD))
            .child(l.v.text(measure))
    }
    /// The row's second line: its Denial fact with a glyph, or how its close
    /// is going.
    fn second(&self, l: &Line, closing: bool, force: bool) -> Div {
        let line = div()
            .h(px(SECOND_LINE))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(13.))
            .line_height(px(SECOND_LINE));
        if force {
            let error = solid(self.look.palette.error);
            return line
                .text_color(error)
                .child(icon(Icon::Alert, px(14.), error))
                .child("Not closing");
        }
        if closing {
            // The dot swells and shrinks while the app is given its time
            // (`motion::pulse`); it holds at full size with reduced motion.
            let dot = 8. * self.moves.pulse.size(0, self.now);
            return line
                .text_color(self.dim())
                .child(
                    div()
                        .flex_none()
                        .size(px(8.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .size(px(dot))
                                .rounded_full()
                                .bg(solid(self.look.accent)),
                        ),
                )
                .child("Closing…");
        }
        let glyph = l.sign.map(|sign| match sign {
            Sign::Floor => Icon::Gamepad,
            Sign::Paused => Icon::Hold,
            Sign::Awake => Icon::Display,
        });
        line.text_color(self.dim())
            .children(glyph.map(|glyph| icon(glyph, px(14.), self.dim())))
            .child(div().min_w_0().truncate().child(l.fact.clone()))
    }
    /// The height of a row of the list as it shows now.
    pub(super) fn row_height(&self) -> f32 {
        match (self.filtering(), self.p.mouse) {
            (false, _) => self.p.row,
            (true, true) => touch_size(),
            (true, false) => 60.,
        }
    }
    /// What one row shows, decided once for its parts. `closing` says
    /// whether its close is under way.
    fn shape(&self, l: &Line, place: Place, closing: bool) -> Draw<'_> {
        let k = &l.key;
        let p = &self.p;
        let proc = matches!(k, Key::Process(_));
        let table = place.table;
        let force = closing && self.m.force_due(k, self.now);
        let cols: &[Col] = match (table, proc) {
            (false, _) => &[],
            (true, true) => &p.procs,
            (true, false) => &p.apps,
        };
        let measure = self.measure();
        let total = self.m.sample.as_ref().map_or(0, |s| s.system.mem_total);
        Draw {
            table,
            touch_table: table && !p.mouse,
            proc,
            // A touch table that lost its State column keeps the fact under
            // the name: a readout moves, it does not vanish.
            two: if table {
                !p.mouse && !proc && !l.fact.is_empty() && !cols.contains(&Col::State)
            } else {
                closing || !l.fact.is_empty()
            },
            closing,
            force,
            cols,
            measure,
            share: l.v.share(measure, total).map(|v| {
                if self.m.settings.top {
                    v / self.m.peak.max(0.000001)
                } else {
                    v
                }
            }),
            lead_width: if proc {
                leading_width(place.depth)
            } else {
                self.row_tile() + GAP
            },
            height: self.row_height(),
            // While a close is under way the row steps back; its action
            // does not.
            fade: if closing { 0.5 } else { 1. },
        }
    }
    /// The "Row content fills" mark: the row's content box, filled from
    /// under the tile by its share.
    fn poured(&self, l: &Line, shape: &Draw) -> Option<Div> {
        let share = shape
            .share
            .filter(|v| *v > 0. && !shape.table && self.m.settings.mark == Mark::Fill)?;
        let tile = self.row_tile();
        let level = self.fill_level(&l.key, share.min(1.));
        Some(
            div()
                .absolute()
                .left(px(PAD))
                .top(px((shape.height - tile) / 2.))
                .h(px(tile))
                .w(px(tile + level * (self.p.row_width() - 2. * PAD - tile)))
                .rounded(control_radius(&self.look))
                .bg(color(self.look.accent, self.m.settings.alpha as f32 / 100.)),
        )
    }
    /// Puts in `row` what a row holds: what leads it, its name over its
    /// second line, `action` where it has one, and on the name's line its
    /// meter and value, or a table's cells.
    fn face<E: ParentElement>(
        &self,
        row: E,
        l: &Line,
        lead: Option<Div>,
        shape: &Draw,
        action: Option<AnyElement>,
    ) -> E {
        row.children(lead.map(|lead| lead.opacity(shape.fade)))
            .child(self.row_names(l, shape).opacity(shape.fade))
            .children(action)
            // Everything on the name's line starts at its top: in a two-line
            // row the block is as high as both lines.
            .child(
                div()
                    .flex_none()
                    .h(px(if shape.two {
                        NAME_LINE + 2. + SECOND_LINE
                    } else {
                        NAME_LINE
                    }))
                    .child(self.row_trail(l, shape).opacity(shape.fade)),
            )
    }
    /// One row, pressed and swiped.
    fn task(&self, i: usize, l: &Line, place: Place, cx: &mut Cx) -> Div {
        let k = &l.key;
        let shape = self.shape(l, place, self.m.closing.contains_key(k));
        let mut row = self.row_ground(i, k, shape.height, place.last, cx);
        if let Some(fill) = self.poured(l, &shape) {
            row = row.child(fill);
        }
        let action = (shape.force && !shape.table).then(|| {
            let key = k.clone();
            self.filled(("force", i), Fill::Control, cx, move |v, _, _| {
                v.ask(key.clone(), true)
            })
            .h(px(36.))
            .px(px(16.))
            .text_size(px(14.))
            .child("Force close")
            .into_any_element()
        });
        let lead = self.leading(k, place.depth, place.elbow);
        let row = self.face(row, l, lead, &shape, action);
        self.swipe(i, row, k, cx)
    }
    /// The row of an app that has gone: what it showed fades, then its
    /// place closes and the rows under it come up.
    fn ghost_row(&self, ghost: &moves::Ghost, last: bool) -> Div {
        let place = Place {
            depth: 0,
            elbow: false,
            table: self.p.table,
            last,
        };
        let shape = self.shape(&ghost.line, place, ghost.closing);
        let lead = self.tile_of(Some(&ghost.group), self.row_tile());
        let row = div()
            .h(px(shape.height))
            .w_full()
            .flex()
            .items_center()
            .px(px(PAD))
            .gap(px(GAP))
            .opacity(ghost.shown(self.now));
        div()
            .h(px(shape.height * ghost.height(self.now)))
            .overflow_hidden()
            .child(self.face(row, &ghost.line, Some(lead), &shape, None))
    }
    /// What row `key` shows, for the island a long press lifts.
    pub(super) fn lifted_row(&self, key: &Key) -> Option<Div> {
        let l = self.m.lines.get(key)?;
        let (depth, elbow) = self.m.rows.iter().find_map(|row| match row {
            Row::Task(k, depth, elbow) if k == key => Some((*depth, *elbow)),
            _ => None,
        })?;
        let filter = self.filtering();
        let tree = matches!(key, Key::Process(_)) && self.m.tree && !filter;
        let place = Place {
            depth: if tree { depth } else { 0 },
            elbow,
            table: self.p.table && !filter,
            last: true,
        };
        let shape = self.shape(l, place, self.m.closing.contains_key(key));
        let lead = self.leading(key, place.depth, place.elbow);
        let row = div()
            .size_full()
            .flex()
            .items_center()
            .px(px(PAD))
            .gap(px(GAP));
        Some(self.face(row, l, lead, &shape, None))
    }
    /// What a row is pressed on: its press fills, the island's corners on a
    /// last row, a tap for the detail, a right click for its actions, and
    /// the focus ring under a pointer.
    fn row_ground(&self, i: usize, k: &Key, height: f32, last: bool, cx: &mut Cx) -> Button {
        let selected = self.p.mouse && self.m.selected.as_ref() == Some(k);
        let key = k.clone();
        let right = k.clone();
        let (hover, pressed) = (self.hover(), self.pressed());
        let row = div()
            .id(("task", i))
            .relative()
            .h(px(height - self.separated(i)))
            .w_full()
            .flex()
            .items_center()
            .px(px(PAD))
            .gap(px(GAP))
            .cursor_pointer()
            .when(last, |d| d.rounded_b(px(self.look.group_radius())))
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed))
            .on_click(cx.listener(move |v, e: &gpui::ClickEvent, w, cx| {
                w.focus(&v.focus, cx);
                let changed = v.m.selected.as_ref() != Some(&key);
                v.m.selected = Some(key.clone());
                v.m.touched = Some(Instant::now());
                let dismissed = v.reveal.take().is_some();
                if !dismissed && (w.last_input_was_touch() || !v.p.mouse || e.click_count() > 1) {
                    v.open(key.clone(), cx);
                } else if dismissed || (v.p.mouse && changed) {
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |v, _, _, cx| {
                    v.menu = Some(Menu::Actions(right.clone()));
                    cx.notify();
                }),
            );
        if !selected {
            return row;
        }
        // The ring sits inside the row at a panel's corner, drawn over the
        // row so the row's contents keep their places.
        row.child(
            div()
                .absolute()
                .top(px(1.))
                .bottom(px(1.))
                .left(px(1.))
                .right(px(1.))
                .rounded(self.panel_radius())
                .border_2()
                .border_color(solid(self.look.accent)),
        )
    }
    /// The name on its line, with a mark's dot before it and, in a table,
    /// how a close is going and the meter after it; under it the second line.
    fn row_names(&self, l: &Line, shape: &Draw) -> Div {
        let table = shape.table;
        let shown_teller = table && !shape.two && !shape.closing && l.teller.is_some();
        let mut title = div()
            .h(px(NAME_LINE))
            .flex()
            .items_center()
            .gap(px(GAP))
            .when(self.m.marked.contains(&l.key), |d| {
                d.child(
                    div()
                        .flex_none()
                        .size(px(8.))
                        .rounded_full()
                        .bg(solid(self.look.accent)),
                )
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .line_height(px(NAME_LINE))
                    // Beside a teller the name keeps its own width.
                    .map(|d| {
                        if shown_teller {
                            d.flex_initial()
                        } else {
                            d.flex_1()
                        }
                    })
                    // Under a pointer names are 14 and regular, as Settings'
                    // wide list; on a touch screen 16 and bold.
                    .when(self.p.mouse, |d| d.text_size(px(14.)))
                    .when(!self.p.mouse, |d| d.font_weight(FontWeight::BOLD))
                    .child(l.name.clone()),
            );
        if table {
            // A table without the second line keeps what tells the row apart
            // beside its name, as "Closing…".
            if let Some(teller) = l.teller.clone().filter(|_| shown_teller) {
                title = title.child(self.label(teller, 12.).flex_1().min_w_0().truncate());
            }
            if shape.closing && !shape.two {
                title = title.child(self.label(
                    if shape.force {
                        "Not closing"
                    } else {
                        "Closing…"
                    },
                    12.,
                ));
            }
            // The meter belongs to the sort column: it ends the name cell
            // while the cell has room for a name beside it.
            let cell = self.p.row_width()
                - 2. * PAD
                - shape.lead_width
                - shape.cols.iter().map(|c| c.width() + GAP).sum::<f32>();
            if self.has_meter(shape) && cell > METER_CELL {
                title = title.child(self.meter(&l.key, shape.share, shape.fade));
            }
        }
        let names = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(title);
        if shape.two {
            names.child(self.second(l, shape.closing, shape.force))
        } else {
            names
        }
    }
    fn has_meter(&self, shape: &Draw) -> bool {
        self.m.settings.mark == Mark::Meter && !shape.force
    }
    /// What ends the name's line: a table's cells, each on the name's
    /// baseline, or the meter and the value in the value column.
    fn row_trail(&self, l: &Line, shape: &Draw) -> Div {
        let mut trail = div()
            .flex_none()
            .h(px(NAME_LINE))
            .flex()
            .items_start()
            .gap(px(if shape.table { GAP } else { 8. }));
        if shape.table {
            let beside = if shape.touch_table { 16. } else { 14. };
            for &c in shape.cols {
                let quiet = l.v.quiet(c) || (c == Col::State && l.rest);
                trail = trail.child(self.cell(
                    c,
                    l.text(c),
                    quiet,
                    14.,
                    on_baseline(14., beside, NAME_LINE),
                ));
            }
            return trail;
        }
        if self.has_meter(shape) && self.p.meter(shape.proc && self.m.tree) {
            trail = trail.child(
                div()
                    .h(px(NAME_LINE))
                    .flex()
                    .items_center()
                    .child(self.meter(&l.key, shape.share, shape.fade)),
            );
        }
        trail.child(
            self.value(l, shape.measure)
                .w(px(value_width(shape.measure))),
        )
    }
    pub(super) fn measure(&self) -> Col {
        if APPS[..4].contains(&self.m.sort) {
            self.m.sort
        } else {
            Col::Cpu
        }
    }
}
/// The room a process row's guides and "+N" take, and the gap to its name.
fn leading_width(depth: usize) -> f32 {
    if depth == 0 {
        return 0.;
    }
    GUIDE * depth.min(GUIDES) as f32 + if depth > GUIDES { DEEP } else { 0. } + GAP
}
