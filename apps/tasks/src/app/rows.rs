use super::*;
impl Tasks {
    pub(super) fn page(&self, cx: &mut Cx) -> AnyElement {
        let p = &self.p;
        let cols = p.grid.filter(|_| self.filtering()).map(|g| g.0);
        let count = cols.map_or(self.m.rows.len(), |c| self.m.targets.len().div_ceil(c));
        if self.list.item_count() != count {
            let old = self.list.logical_scroll_top();
            self.list.reset(count);
            if old.item_ix < count {
                self.list.scroll_to(old)
            }
        }
        let top = if p.shape != Shape::Full {
            p.top + GROUP_HEIGHT + INSET
        } else {
            p.content_top - if p.wide { 0. } else { p.top }
        };
        let list = ui::island_list(
            &self.list,
            &self.look,
            top,
            p.pad_bottom,
            cx,
            move |v, i, _, cx| {
                if let Some(n) = cols {
                    v.grid(i, n, cx)
                } else {
                    let item = v.item(i, cx);
                    if v.p.wide && i > 0 {
                        v.desk_gap(item)
                    } else {
                        item
                    }
                }
            },
        );
        let width = p.row_width() + 2. * CONTENT_EDGE;
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .w(px(width))
            .left(px(
                p.content_x() - p.main_x - CONTENT_EDGE + (p.content_w - p.row_width()) / 2.
            ))
            .child(list)
            .into_any_element()
    }
    // island_list inserts ISLAND_GAP before separate items. Settings' wide
    // page instead keeps INSET. Only first segments consume the adjustment.
    fn desk_gap(&self, item: Item) -> Item {
        let adjust = px(INSET - ISLAND_GAP);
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
    fn grid(&self, i: usize, n: usize, cx: &mut Cx) -> Item {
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
                .h(px(TOUCH))
                .px(px(PAD))
                .gap(px(GAP))
                .bg(ui::island_fill(&self.look))
                .child(div().flex_1().truncate().child(l.name.clone()))
                .child(l.v.text(self.m.sort))
                .into_any_element()
            });
        Item::apart(ui::grid_row(n, ISLAND_GAP, cells))
    }
    fn item(&self, i: usize, cx: &mut Cx) -> Item {
        let p = &self.p;
        let filter = self.filtering();
        let table = p.table && !filter;
        let rows = &self.m.rows;
        let Some(r) = rows.get(i) else {
            return Item::None;
        };
        let first = i == 0
            || matches!(r, Row::Label(..))
            || !matches!(rows[i - 1], Row::Task(..) | Row::Label(..));
        let last = !matches!(rows.get(i + 1), Some(Row::Task(..) | Row::More(..)));
        let segment = Segment { first, last };
        match r {
            Row::Skeleton => Item::apart(
                island(&self.look).p(px(PAD)).child(
                    div()
                        .bg(control_fill(&self.look))
                        .rounded(control_radius(&self.look))
                        .h(px(36.))
                        .w(relative(0.64)),
                ),
            ),
            Row::Empty(text) => Item::apart(
                island(&self.look)
                    .h(px(136.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .child(*text)
                    .when(filter, |d| {
                        d.child(
                            self.button("clear-result", cx, |v, w, cx| v.clear(w, cx))
                                .h(px(TOUCH))
                                .text_color(self.accent())
                                .child("Clear the filter"),
                        )
                    }),
            ),
            Row::Summary => {
                if (self.m.tab == Tab::Apps && (p.meters || !table))
                    || (self.m.tab == Tab::Processes && !p.wide)
                {
                    Item::apart(self.summary(cx))
                } else {
                    Item::apart(div())
                }
            }
            Row::Header => {
                if table {
                    Item::apart(self.header(cx))
                } else {
                    Item::None
                }
            }
            Row::Label(label, v) => {
                let mut row = div()
                    .flex()
                    .items_center()
                    .px(px(14.))
                    .pt(px(if table { 6. } else { 12. }))
                    .pb(px(2.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::BOLD)
                            .child(label.clone()),
                    );
                if !filter {
                    if table {
                        for &c in p.apps.iter() {
                            row = row.child(self.cell(c, v.text(c), true));
                        }
                    } else {
                        let mut text = v.text(self.m.sort);
                        if self.m.sort == Col::Battery && !text.is_empty() {
                            text = format!("about {text}");
                        }
                        row = row.child(self.label(text, 13.));
                    }
                }
                Item::row(segment, None, row)
            }
            Row::More(section, n) => {
                let s = *section;
                Item::row(
                    segment,
                    None,
                    self.button(("expand", i), cx, move |v, _, cx| {
                        v.m.expanded[s] = true;
                        v.refresh(false, cx)
                    })
                    .w_full()
                    .justify_start()
                    .pl(px(PAD + p.tile + GAP))
                    .h(px(if p.mouse { 30. } else { TOUCH }))
                    .text_size(px(14.))
                    .text_color(self.accent())
                    .child(format!("Show {n} more")),
                )
            }
            Row::Task(k, depth) => {
                let line = &self.m.lines[k];
                let proc = matches!(k, Key::Process(_));
                let indent = if proc {
                    PAD + 12. * (*depth).min(5) as f32
                } else {
                    PAD + p.tile + GAP
                };
                let separator = (!first && matches!(rows[i - 1], Row::Task(..))).then_some(indent);
                Item::row(segment, separator, self.task(i, line, *depth, table, cx))
            }
            Row::Footer => {
                let Some(s) = &self.m.sample else {
                    return Item::None;
                };
                let [a, b, c] = s.system.load;
                Item::apart(
                    self.label(
                        format!(
                            "{} processes, {} threads, load {a:.2}  {b:.2}  {c:.2}",
                            s.procs.len(),
                            s.system.threads
                        ),
                        12.,
                    )
                    .px(px(PAD)),
                )
            }
        }
    }
    fn header(&self, cx: &mut Cx) -> Div {
        let apps = self.m.tab == Tab::Apps;
        let cols = if apps { &self.p.apps } else { &self.p.procs };
        let mut header = div()
            .flex()
            .items_center()
            .px(px(PAD))
            .h(px(if self.p.mouse { 24. } else { TOUCH }))
            .text_size(px(12.))
            .text_color(self.dim())
            .child(
                div()
                    .flex_1()
                    .when(apps, |d| d.pl(px(self.p.tile + GAP)))
                    .child("Name"),
            );
        for (i, &c) in cols.iter().enumerate() {
            let selected = self.m.sort == c;
            header = header.child(
                self.button(("sort-col", i), cx, move |v, _, cx| v.sort(c, true, cx))
                    .w(px(c.width()))
                    .h_full()
                    .justify_end()
                    .when(matches!(c, Col::State | Col::User), |d| {
                        d.justify_start().pl(px(8.))
                    })
                    .when(selected, |d| {
                        d.font_weight(FontWeight::BOLD).text_color(self.ink())
                    })
                    .child(c.title())
                    .when(selected, |d| {
                        d.child(if self.m.ascending { " ↑" } else { " ↓" })
                    }),
            );
        }
        header
    }
    fn cell(&self, c: Col, text: String, dim: bool) -> Div {
        div()
            .w(px(c.width()))
            .flex_none()
            .truncate()
            .text_size(px(if dim { 12. } else { 14. }))
            .when(dim || c == Col::State, |d| d.text_color(self.dim()))
            .text_right()
            .when(matches!(c, Col::State | Col::User), |d| {
                d.text_left().pl(px(8.))
            })
            .child(text)
    }
    pub(super) fn tile(&self, k: &Key, side: f32) -> Div {
        let tile = div()
            .flex_none()
            .size(px(side))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(side * 0.24));
        let Some(g) = self.m.group(k) else {
            return tile;
        };
        if let Some(path) = &g.icon {
            return tile.child(
                gpui::img(path.clone())
                    .size_full()
                    .rounded(px(side * 0.24))
                    .object_fit(gpui::ObjectFit::Contain),
            );
        }
        if matches!(g.kind, Kind::System | Kind::Background) {
            return tile.bg(control_fill(&self.look)).child(icon(
                if g.kind == Kind::Background {
                    Icon::Settings
                } else {
                    Icon::Device
                },
                px(side * 0.56),
                self.dim(),
            ));
        }
        let fill = palette::avatar(g.app_id.as_ref().unwrap_or(&g.name));
        let mut tile = tile
            .bg(solid(fill))
            .text_color(solid(denial_look::on(fill)))
            .font_weight(FontWeight::BOLD)
            .text_size(px(side * 0.42))
            .child(g.name.chars().take(1).collect::<String>().to_uppercase());
        if side >= 32. && matches!(g.kind, Kind::Game | Kind::Android) {
            tile = tile.relative().child(
                div()
                    .absolute()
                    .bottom(px(-2.))
                    .right(px(-2.))
                    .size(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(solid(self.look.palette.glass))
                    .child(icon(
                        if g.kind == Kind::Game {
                            Icon::Gamepad
                        } else {
                            Icon::Android
                        },
                        px(11.),
                        self.ink(),
                    )),
            );
        }
        tile
    }
    fn leading(&self, mut row: Button, k: &Key, depth: usize) -> Button {
        if matches!(k, Key::Group(_)) {
            row = row.child(
                div()
                    .mr(px(GAP))
                    .child(self.tile(k, if self.filtering() { 40. } else { self.p.tile })),
            );
        }
        for _ in 0..depth.min(5) {
            row = row.child(
                div()
                    .w(px(12.))
                    .flex_none()
                    .h_full()
                    .border_l_1()
                    .border_color(control_fill(&self.look)),
            );
        }
        if depth > 5 {
            row = row.child(self.label(format!("+{} ", depth - 5), 11.));
        }
        row
    }
    fn task(&self, i: usize, l: &Line, depth: usize, table: bool, cx: &mut Cx) -> Div {
        let k = &l.key;
        let proc = matches!(k, Key::Process(_));
        let p = &self.p;
        let selected = p.mouse && self.m.selected.as_ref() == Some(k);
        let marked = self.m.marked.contains(k);
        let key = k.clone();
        let right = k.clone();
        let height = if self.filtering() {
            if p.mouse { TOUCH } else { 60. }
        } else {
            p.row
        };
        let mut row = div()
            .id(("task", i))
            .relative()
            .h(px(height
                - if i > 0 && matches!(self.m.rows[i - 1], Row::Task(..)) {
                    1.
                } else {
                    0.
                }))
            .w_full()
            .flex()
            .items_center()
            .px(px(PAD))
            .cursor_pointer()
            .rounded(control_radius(&self.look))
            .when(selected, |d| d.border_1().border_color(self.accent()))
            .when(marked, |d| d.bg(control_fill(&self.look)))
            .hover({
                let fill = control_fill(&self.look);
                move |s| s.bg(fill)
            })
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
        row = self.leading(row, k, depth);
        let closing = self.m.closing.contains_key(k);
        let force = self.m.force_due(k, Instant::now());
        let name = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(px(if table { 14. } else { 16. }))
            .when(!table, |d| d.font_weight(FontWeight::BOLD))
            .child(l.name.clone());
        if table {
            row = row.child(name);
            if closing {
                row = row.child(self.label(if force { "Not closing" } else { "Closing…" }, 12.));
            }
            for &c in if proc { &p.procs } else { &p.apps }.iter() {
                row = row.child(self.cell(c, l.text(c), false));
            }
        } else {
            let measure = self.measure();
            let total = self.m.sample.as_ref().map_or(0, |s| s.system.mem_total);
            let share = l.v.share(measure, total).map(|v| {
                if self.m.settings.top {
                    v / self.m.peak.max(0.000001)
                } else {
                    v
                }
            });
            if self.m.settings.mark == Mark::Fill
                && let Some(v) = share
                && v > 0.
            {
                row = row.child(
                    div()
                        .absolute()
                        .inset_0()
                        .w(relative(v.min(1.)))
                        .rounded(control_radius(&self.look))
                        .bg(color(self.look.accent, self.m.settings.alpha as f32 / 100.)),
                );
            }
            let mut title = div()
                .flex()
                .items_center()
                .h(px(20.))
                .gap(px(8.))
                .child(name);
            if self.m.settings.mark == Mark::Meter
                && p.meter(proc && self.m.tree)
                && !force
                && let Some(x) = share
            {
                title = title.child(self.meter(x));
            }
            let fact = if closing {
                if force { "Not closing" } else { "Closing…" }
            } else {
                &l.fact
            };
            row = row.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        title.child(
                            div()
                                .min_w(px(60.))
                                .text_right()
                                .font_weight(FontWeight::BOLD)
                                .child(l.v.text(measure)),
                        ),
                    )
                    .child(
                        self.label(fact.to_owned(), 13.)
                            .line_height(px(18.))
                            .truncate(),
                    ),
            );
        }
        self.swipe(i, row, k, force, cx)
    }
    pub(super) fn measure(&self) -> Col {
        if APPS[..4].contains(&self.m.sort) {
            self.m.sort
        } else {
            Col::Cpu
        }
    }
    fn meter(&self, x: f32) -> Div {
        div()
            .flex_none()
            .w(px(48.))
            .h(px(4.))
            .rounded_full()
            .bg(control_fill(&self.look))
            .child(
                div()
                    .h_full()
                    .w(relative(x.clamp(0., 1.)))
                    .rounded_full()
                    .bg(solid(self.look.accent)),
            )
    }
}
