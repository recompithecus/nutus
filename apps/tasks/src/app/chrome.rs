use super::*;
const TABS: [(Tab, Icon, &str); 3] = [
    (Tab::Apps, Icon::Apps, "Apps"),
    (Tab::Processes, Icon::Layout, "Processes"),
    (Tab::Graphs, Icon::Progress, "Graphs"),
];
impl Tasks {
    pub(super) fn top_bar(&mut self, cx: &mut Cx) -> Div {
        let p = &self.p;
        let desk = p.wide;
        let offset = -f32::from(self.list.scroll_px_offset_for_scrollbar().y);
        let away = if desk || self.filtering() || self.graphs() {
            0.
        } else {
            self.away.follow(offset, GROUP_HEIGHT + ISLAND_GAP)
        };
        let search = if desk {
            div()
                .rounded(control_radius(&self.look))
                .bg(control_fill(&self.look))
        } else {
            ui::glass_group(&self.look)
        };
        let mut search = search
            .id("filter")
            .cursor_text()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .h(px(if desk { 40. } else { GROUP_HEIGHT }))
            .gap(px(10.))
            .px(px(14.))
            .child(icon(Icon::Search, px(20.), self.dim()))
            .child(div().flex_1().min_w_0().child(self.field.clone()))
            .on_click(cx.listener(|v, _, w, cx| v.search(w, cx)));
        if !self.m.query.is_empty() {
            if p.w > 320. {
                search = search.child(self.label(
                    format!(
                        "{} of {}",
                        self.m.targets.len(),
                        self.m.sample.as_ref().map_or(0, |s| s.procs.len())
                    ),
                    12.,
                ));
            }
            search = search.child(
                self.button("clear", cx, |v, w, cx| v.clear(w, cx))
                    .size(px(34.))
                    .child(icon(Icon::Close, px(18.), self.ink())),
            );
        }
        div()
            .absolute()
            .top(px(p.top - away))
            .left(px(INSET))
            .w(px((if desk { SIDEBAR } else { p.w }) - 2. * INSET))
            .h(px(GROUP_HEIGHT))
            .flex()
            .items_center()
            .justify_end()
            .gap(px(INSET))
            .when(!self.graphs() || desk || p.shape != Shape::Full, |d| {
                d.child(search)
            })
            .child(self.more_button(cx))
    }
    fn more_button(&self, cx: &mut Cx) -> Div {
        let base = if self.p.wide {
            div().size(px(40.))
        } else {
            ui::glass_group(&self.look).size(px(GROUP_HEIGHT))
        };
        base.flex_none()
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                self.button("more", cx, |v, _, _| v.menu = Some(Menu::More))
                    .size_full()
                    .rounded_full()
                    .child(icon(Icon::More, px(23.), self.ink())),
            )
    }
    pub(super) fn tabs(&self, cx: &mut Cx) -> Div {
        let mut bar = div()
            .absolute()
            .left_0()
            .right_0()
            .top(px(self.p.bars))
            .h(px(self.p.h - self.p.bars))
            .occlude()
            .bg(ui::bar_fill(&self.look))
            .backdrop_blur(px(floating::BACKDROP_BLUR))
            .border_t(px(floating::EDGE_WIDTH))
            .border_color(color(
                self.look.palette.foreground,
                self.look.palette.edge_alpha,
            ))
            .flex();
        for (i, (tab, glyph, name)) in
            TABS.into_iter()
                .enumerate()
                .take(if self.p.inline { 2 } else { 3 })
        {
            let active = self.m.tab == tab;
            let pill = div()
                .flex()
                .items_center()
                .justify_center()
                .w(px(56.))
                .h(px(28.))
                .rounded_full()
                .when(active, |d| d.bg(solid(self.look.accent)))
                .child(icon(
                    glyph,
                    px(19.),
                    if active {
                        solid(self.look.on_accent)
                    } else {
                        self.dim()
                    },
                ));
            bar = bar.child(
                self.button(("tab", i), cx, move |v, w, cx| v.switch(tab, w, cx))
                    .flex_1()
                    .flex_col()
                    .h(px(TAB_BAR))
                    .gap(px(1.))
                    .child(pill)
                    .child(self.label(name, 11.).when(active, |d| {
                        d.font_weight(FontWeight::BOLD).text_color(self.ink())
                    })),
            );
        }
        bar
    }
    pub(super) fn sidebar(&self, cx: &mut Cx) -> Div {
        let mut views = island(&self.look).flex_none().overflow_hidden();
        for (i, (tab, glyph, name)) in TABS.into_iter().enumerate() {
            let selected = self.m.tab == tab;
            let summary = self
                .m
                .sample
                .as_ref()
                .map(|s| match tab {
                    Tab::Apps => format!("{} open, {} in all", self.m.open, s.groups.len()),
                    Tab::Processes => format!("{} processes", s.procs.len()),
                    Tab::Graphs => format!(
                        "CPU {}, memory {}",
                        percent(Some(s.system.cpu)),
                        percent(Some(
                            s.system.mem_used as f32 / s.system.mem_total.max(1) as f32
                        ))
                    ),
                })
                .unwrap_or_default();
            if i > 0 {
                views = views.child(self.hairline(59.));
            }
            views = views.child(
                self.button(("nav", i), cx, move |v, w, cx| v.switch(tab, w, cx))
                    .relative()
                    .h(px(57.))
                    .px(px(12.))
                    .gap(px(14.))
                    .justify_start()
                    .when(selected, |d| {
                        d.bg(control_fill(&self.look)).child(
                            div()
                                .absolute()
                                .left(px(4.))
                                .w(px(3.))
                                .h(px(28.))
                                .rounded_full()
                                .bg(solid(self.look.accent)),
                        )
                    })
                    .child(
                        div()
                            .size(px(33.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(8.))
                            .bg(control_fill(&self.look))
                            .child(icon(glyph, px(19.), self.ink())),
                    )
                    .child(div().child(name).child(self.label(summary, 13.))),
            );
        }
        div()
            .absolute()
            .top(px(GROUP_HEIGHT + INSET))
            .bottom(px(self.p.footer))
            .w(px(SIDEBAR))
            .px(px(INSET))
            .child(views)
    }
    pub(super) fn hairline(&self, indent: f32) -> Div {
        div().ml(px(indent)).h(px(1.)).bg(color(
            self.look.palette.separator,
            self.look.palette.separator_alpha,
        ))
    }
    pub(super) fn summary(&self, cx: &mut Cx) -> Div {
        if self.m.tab == Tab::Processes {
            let n = self.m.targets.len();
            return div()
                .flex()
                .items_center()
                .gap(px(INSET))
                .text_size(px(12.))
                .child(ui::chip(&self.look).child(format!("{n} processes")))
                .child(div().flex_1())
                .child(
                    self.button("tree", cx, |v, _, cx| v.tree(cx))
                        .h(px(TOUCH))
                        .child(ui::chip(&self.look).child(if self.m.tree {
                            "Tree"
                        } else {
                            "List"
                        })),
                )
                .when(!self.p.table, |d| d.child(self.sort_button(cx)));
        }
        let mut card = island(&self.look)
            .p(px(INSET))
            .flex()
            .flex_col()
            .gap(px(INSET));
        if self.p.meters {
            card = card.child(self.meters(self.p.content_w));
        }
        match self.p.measure {
            Measure::Chip => card.child(self.sort_button(cx).bg(control_fill(&self.look))),
            Measure::Segments => {
                let mut group = div()
                    .flex()
                    .rounded(control_radius(&self.look))
                    .p(px(3.))
                    .gap(px(3.))
                    .bg(control_fill(&self.look));
                for (i, col) in APPS[..4].iter().copied().enumerate() {
                    group = group.child(
                        self.button(("segment", i), cx, move |v, _, cx| v.sort(col, false, cx))
                            .flex_1()
                            .h(px(36.))
                            .rounded(px(nested_radius(f32::from(control_radius(&self.look)), 3.)))
                            .when(col == self.m.sort, |d| {
                                d.bg(color(
                                    self.look.palette.foreground,
                                    denial_look::PRESSED_FILL,
                                ))
                                .font_weight(FontWeight::BOLD)
                            })
                            .child(if col == Col::Battery {
                                "Battery"
                            } else {
                                col.title()
                            }),
                    );
                }
                card.child(group)
            }
            _ => card,
        }
    }
    fn sort_button(&self, cx: &mut Cx) -> Button {
        self.button("sort", cx, |v, _, _| v.menu = Some(Menu::Sort))
            .h(px(TOUCH))
            .px(px(12.))
            .gap(px(INSET))
            .child(format!("Sort by {}", self.m.sort.title()))
            .child(icon(Icon::Chevron, px(14.), self.dim()))
    }
    pub(super) fn small(&self, cx: &mut Cx) -> Div {
        let mut row = div()
            .size_full()
            .px(px(INSET))
            .flex()
            .items_center()
            .gap(px(INSET));
        let mut count = 1;
        if let Some((m, n)) = self.p.strip {
            row = row.child(div().w(px(m)).child(self.meters(m)));
            count = n;
        }
        for (i, k) in self.m.targets.iter().take(count).enumerate() {
            let key = k.clone();
            let l = &self.m.lines[k];
            row = row.child(
                self.button(("small", i), cx, move |v, _, cx| v.open(key.clone(), cx))
                    .flex_1()
                    .min_w_0()
                    .flex_col()
                    .child(div().truncate().child(l.name.clone()))
                    .child(l.v.text(self.m.sort)),
            );
        }
        if self.p.strip.is_some() {
            row = row.child(
                self.button("find", cx, |v, w, cx| v.search(w, cx))
                    .size(px(TOUCH))
                    .child(icon(Icon::Search, px(20.), self.ink())),
            )
        }
        row.child(self.more_button(cx))
    }
}
