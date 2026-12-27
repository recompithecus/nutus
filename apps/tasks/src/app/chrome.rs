//! What stays in place: the top (Calls' search bar and round menu button on
//! a phone, Settings' list top on a desk), the tab bar (Packages'), the desk
//! list of views, and the Phone island with its meters and measure.
use super::*;
const TABS: [(Tab, Icon, &str); 3] = [
    (Tab::Apps, Icon::Apps, "Apps"),
    (Tab::Processes, Icon::Tree, "Processes"),
    (Tab::Graphs, Icon::Graph, "Graphs"),
];
/// Packages' tab bar: the pill, and how far under the bar's edge it sits.
const PILL_WIDTH: f32 = 56.;
const PILL_HEIGHT: f32 = 28.;
const PILL_TOP: f32 = 6.;
/// The meters draw their lines from this much island (the mock-up's
/// `drawPhoneIsland`): under it they would be stubs beside the words.
const SPARK_MIN: f32 = 480.;
/// Settings' `SEGMENT_GAP`.
const SEGMENT_GAP: f32 = 3.;

impl Tasks {
    /// How far up and away the phone's top group is: it leaves with the
    /// list and comes back as soon as the list scrolls back.
    pub(super) fn top_away(&mut self) -> f32 {
        if self.p.wide || self.filtering() || self.graphs() {
            return 0.;
        }
        let offset = -f32::from(self.list.scroll_px_offset_for_scrollbar().y);
        self.away.follow(offset, group_height() + island_gap())
    }
    pub(super) fn top_bar(&mut self, cx: &mut Cx) -> Div {
        let away = self.top_away();
        let p = &self.p;
        let desk = p.wide;
        let now = self.now;
        // The field is the top of Apps and Processes; the Graphs have none.
        // Between them it fades as a group's contents do, and the menu
        // button stays (MOBILE_APP_MATERIALS.md, Motion).
        let fielded = !self.graphs() || desk || p.shape != Shape::Full;
        let turn = self.moves.turn.as_ref().filter(|_| !desk);
        let field = match turn.map(|turn| (turn.leaving.graphs(), turn.group(now))) {
            Some((true, (_, come))) if fielded => come,
            Some((false, (left, _))) if !fielded => left,
            _ if fielded => 1.,
            _ => 0.,
        };
        let using = !self.m.query.is_empty();
        // Calls' `search_bar`: the glyph at 16, 10 to the field, 16 at the
        // end, or 4 with its Close. Settings' field on a desk: 40 high on
        // the control fill.
        let search = if desk {
            div()
                .rounded(control_radius(&self.look))
                .bg(panel_fill(&self.look))
                .h(px(40.))
                .gap(px(8.))
                .px(px(11.))
        } else {
            ui::glass_group(&self.look)
                .h(px(group_height()))
                .gap(px(10.))
                .pl(px(16.))
                .pr(px(if using { 4. } else { 16. }))
        };
        let mut search = search
            .id("filter")
            .cursor_text()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .child(icon(Icon::Search, px(ICON), self.dim()))
            .child(div().flex_1().min_w_0().child(self.field.clone()))
            .on_click(cx.listener(|v, _, w, cx| v.search(w, cx)));
        if using {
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
            // Calls keeps Close in the bar; beside Settings' list it stands
            // after the field.
            if !desk {
                search = search
                    .child(self.icon_button("clear", Icon::Close, cx, |v, w, cx| v.clear(w, cx)));
            }
        } else if desk && p.mouse {
            // The key that starts a filter: Packages' `trailing` note.
            search = search.child(
                self.label("/", 12.)
                    .flex_none()
                    .px(px(9.))
                    .py(px(3.))
                    .rounded_full()
                    .bg(control(&self.look).bare())
                    .text_color(control(&self.look).secondary()),
            );
        }
        div()
            .absolute()
            .top(px(p.top - away))
            .left(px(gutter()))
            .w(px((if desk { SIDEBAR } else { p.w }) - 2. * gutter()))
            .h(px(group_height()))
            .flex()
            .items_center()
            .justify_end()
            .gap(px(if desk { 8. } else { gutter() }))
            // At launch the top fades in as glass groups do.
            .opacity(self.moves.group(now))
            .when(field > 0., |d| d.child(search.opacity(field)))
            .when(desk && using, |d| {
                d.child(self.icon_button("clear", Icon::Close, cx, |v, w, cx| v.clear(w, cx)))
            })
            .child(self.more_button(cx))
    }
    /// Calls' `round_group`: a round glass group holding one button. On a
    /// desk the button stands in the list's top row, as Settings' does.
    pub(super) fn more_button(&self, cx: &mut Cx) -> Div {
        let button = self.icon_button("more", Icon::More, cx, |v, _, _| v.menu = Some(Menu::More));
        if self.p.wide {
            return div().flex_none().child(button);
        }
        ui::glass_group(&self.look)
            .flex_none()
            .size(px(group_height()))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .child(button.size(px(group_height() - 8.)).rounded_full())
    }
    /// Packages' `tab_bar`: anchored, the window's full width from the
    /// bottom edge up, the gesture zone under its tabs, the shown tab's
    /// glyph on the accent pill, which slides from tab to tab. Its top edge
    /// cuts the list; nothing fades. The tabs stand `tab_lift` lower than
    /// Packages': on the shell's own gesture zone at any apps scale.
    pub(super) fn tabs(&self, cx: &mut Cx) -> Div {
        let palette = &self.look.palette;
        let lift = self.p.tab_lift;
        let count = self.p.tabs().len();
        let shown = TABS
            .iter()
            .position(|(tab, ..)| *tab == self.m.tab)
            .unwrap_or(0) as f32;
        // Where the pill is, in tabs from the left.
        let pill = self
            .moves
            .turn
            .as_ref()
            .map_or(shown, |turn| turn.pill(self.now))
            .min(count.saturating_sub(1) as f32);
        let cell = self.p.w / count.max(1) as f32;
        let mut tabs = div().relative().h(px(TAB_BAR + lift)).flex().child(
            div()
                .absolute()
                .top(px(PILL_TOP + lift))
                .left(px(pill * cell + (cell - PILL_WIDTH) / 2.))
                .w(px(PILL_WIDTH))
                .h(px(PILL_HEIGHT))
                .rounded_full()
                .bg(solid(self.look.accent)),
        );
        for (index, (tab, glyph, name)) in TABS.into_iter().take(count).enumerate() {
            let active = self.m.tab == tab;
            // The glyph takes the pill's ink as the pill comes over it.
            let under = (1. - (pill - index as f32).abs()).clamp(0., 1.);
            let ink = denial_look::lerp_rgb(palette.secondary, self.look.on_accent, under);
            let glyph = div()
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .w(px(PILL_WIDTH))
                .h(px(PILL_HEIGHT))
                .child(icon(glyph, px(20.), solid(ink)));
            tabs = tabs.child(
                div()
                    .id(name)
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .pt(px(PILL_TOP + lift))
                    .gap(px(2.))
                    .text_size(px(11.))
                    // Packages' label box: GPUI's own line height.
                    .line_height(gpui::phi())
                    .font_weight(if active {
                        FontWeight::BOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(solid(if active {
                        palette.foreground
                    } else {
                        palette.secondary
                    }))
                    .cursor_pointer()
                    .on_click(cx.listener(move |v, _, w, cx| {
                        cx.stop_propagation();
                        v.switch(tab, w, cx)
                    }))
                    .child(glyph)
                    .child(div().max_w_full().truncate().child(name)),
            );
        }
        div()
            .absolute()
            .left_0()
            .right_0()
            .top(px(self.p.bars))
            // To the window's own edge: the plan's height is a whole number,
            // the window's need not be.
            .bottom_0()
            .occlude()
            .bg(ui::bar_fill(&self.look))
            .backdrop_blur(px(floating::BACKDROP_BLUR))
            .border_t(px(floating::EDGE_WIDTH))
            .border_color(color(palette.foreground, palette.edge_alpha))
            .child(tabs)
    }
    /// The views in Settings' wide list: one island of rows, each a 33 tile
    /// on the control fill, its name and a line of what the view holds; the
    /// shown one on the control fill with the accent mark at its side.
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
                .unwrap_or_else(|| "Loading".into());
            if i > 0 {
                views = views.child(self.hairline(59.));
            }
            views = views.child(
                self.button(("nav", i), cx, move |v, w, cx| v.switch(tab, w, cx))
                    .relative()
                    .min_h(px(57.))
                    .px(px(12.))
                    .py(px(4.))
                    .gap(px(14.))
                    .justify_start()
                    .rounded(px(0.))
                    .when(selected, |d| {
                        d.bg(panel_fill(&self.look)).child(
                            div()
                                .absolute()
                                .left(px(4.))
                                .top(px(12.))
                                .bottom(px(12.))
                                .w(px(3.))
                                .rounded_full()
                                .bg(solid(self.look.accent)),
                        )
                    })
                    .child(
                        div()
                            .flex_none()
                            .size(px(33.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(control_radius(&self.look))
                            .grounded(control(&self.look))
                            .child(icon(glyph, px(19.), control(&self.look).ink())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(self.text(name, 16.).truncate())
                            .child(self.label(summary, 14.).line_height(px(18.)).truncate()),
                    ),
            );
        }
        div()
            .absolute()
            .top(px(group_height() + gutter()))
            .bottom(px(self.p.footer))
            .w(px(SIDEBAR))
            .px(px(gutter()))
            .child(views)
    }
    /// The Phone island: the meters, and under them the measure the list is
    /// ranked by (a control lives in an island).
    pub(super) fn summary(&self, cx: &mut Cx) -> Div {
        let mut card = island(&self.look).flex().flex_col();
        if self.p.meters {
            // The first caption starts on the tiles' edge, the last value
            // ends on the values' edge.
            card = card.child(
                div()
                    .px(px(PAD))
                    .pt(px(12.))
                    .pb(px(8.))
                    .child(self.meters(self.p.content_w)),
            );
        }
        let control = match self.p.measure {
            Measure::Chip => self.sort_button(cx).into_any_element(),
            Measure::Segments => self.segments(cx).into_any_element(),
            _ => return card,
        };
        card.child(
            div()
                .px(px(gutter()))
                .pb(px(gutter()))
                .when(!self.p.meters, |d| d.pt(px(gutter())))
                .child(control),
        )
    }
    /// Settings' `segmented` track: the control fill, the control radius,
    /// options 36 high and 3 apart. The picked one is on the pressed fill,
    /// not the accent: the accent is the data's (the row meters). Its
    /// marker slides to another option on Settings' control spring.
    fn segments(&self, cx: &mut Cx) -> Div {
        let radius = px(nested_radius(
            f32::from(control_radius(&self.look)),
            SEGMENT_GAP,
        ));
        let measures = &APPS[..4];
        let count = measures.len() as f32;
        let at = measures
            .iter()
            .position(|col| *col == self.m.sort)
            .unwrap_or(0);
        let fill = self.pressed();
        // Its box is an option and the gap after it wide (Settings'
        // `segmented`).
        let marker = div()
            .absolute()
            .top(px(SEGMENT_GAP))
            .bottom(px(SEGMENT_GAP))
            .left(px(SEGMENT_GAP))
            .right_0()
            .child(self.sprung("measure", at as f32, move |at| {
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(relative(at.clamp(0., count - 1.) / count))
                    .w(relative(1. / count))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left_0()
                            .right(px(SEGMENT_GAP))
                            .rounded(radius)
                            .bg(fill),
                    )
            }));
        let mut group = div()
            .relative()
            .flex()
            .rounded(control_radius(&self.look))
            .p(px(SEGMENT_GAP))
            .gap(px(SEGMENT_GAP))
            .bg(panel_fill(&self.look))
            .child(marker);
        for (i, col) in measures.iter().copied().enumerate() {
            let picked = col == self.m.sort;
            group =
                group.child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .h(px(36.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(radius)
                        .text_color(if picked { self.ink() } else { self.dim() })
                        .when(picked, |d| d.font_weight(FontWeight::BOLD))
                        .child(div().max_w_full().px(px(8.)).truncate().child(
                            if col == Col::Battery {
                                "Battery"
                            } else {
                                col.title()
                            },
                        ))
                        // A touch high: the island's own 6 under it, 6 over it.
                        .child(self.hit(("segment", i), 6., 0., cx, move |v, _, cx| {
                            v.sort(col, false, cx)
                        })),
                );
        }
        group
    }
    /// The measure as one button where four segments do not fit.
    fn sort_button(&self, cx: &mut Cx) -> Button {
        self.button("sort", cx, |v, _, _| v.menu = Some(Menu::Sort))
            .w_full()
            .h(px(42.))
            .px(px(12.))
            .gap(px(8.))
            .justify_start()
            .grounded(control(&self.look))
            .child(self.text("Sort by", 16.).text_color(control(&self.look).secondary()))
            .child(
                self.text(self.measure_name(), 16.)
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::BOLD),
            )
            .child(self.chevron(true, 16., control(&self.look).secondary()))
    }
    pub(super) fn measure_name(&self) -> &'static str {
        if self.m.sort == Col::Battery {
            "Battery"
        } else {
            self.m.sort.title()
        }
    }
    /// The phone's three readings: caption, line and value each. The caption
    /// and the value share a baseline; under `SPARK_MIN` of island the lines
    /// yield and the readings stay.
    pub(super) fn meters(&self, width: f32) -> Div {
        let lines = width >= SPARK_MIN;
        let mut row = div()
            .flex()
            .justify_between()
            .gap(px(if lines { 16. } else { 8. }))
            .h(px(22.));
        let Some(s) = self.m.sample.as_ref().map(|s| &s.system) else {
            return row;
        };
        let phone = self.m.phone;
        let mem = (phone.mem as f32 / s.mem_total.max(1) as f32).min(1.);
        // The shell's top-bar caption: secondary, 35% toward the accent.
        let caption = solid(denial_look::lerp_rgb(
            self.look.palette.secondary,
            self.look.accent,
            0.35,
        ));
        for (name, value, history) in [
            ("CPU", Some(phone.cpu.min(1.)), &self.m.cpu),
            ("Memory", Some(mem), &self.m.mem),
            ("GPU", phone.gpu.map(|v| v.min(1.)), &self.m.gpu),
        ] {
            row = row.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(6.))
                    .min_w_0()
                    .when(lines, |d| d.flex_1())
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(12.))
                            .line_height(px(on_baseline(12., 15., 22.)))
                            .text_color(caption)
                            .child(name),
                    )
                    .when(lines, |d| d.child(self.spark(history, 22., 1., false)))
                    .child(
                        div()
                            .flex_none()
                            .when(lines, |d| d.min_w(px(40.)))
                            .text_right()
                            .text_size(px(15.))
                            .line_height(px(22.))
                            .font_weight(FontWeight::BOLD)
                            .child(percent(value)),
                    ),
            );
        }
        row
    }
    pub(super) fn small(&self, cx: &mut Cx) -> Div {
        let mut row = div()
            .size_full()
            .px(px(gutter()))
            .flex()
            .items_center()
            .gap(px(gutter()));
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
                    .child(
                        div()
                            .max_w_full()
                            .truncate()
                            .font_weight(FontWeight::BOLD)
                            .child(l.name.clone()),
                    )
                    .child(l.v.text(self.measure())),
            );
        }
        if self.p.strip.is_some() {
            row = row.child(self.icon_button("find", Icon::Search, cx, |v, w, cx| v.search(w, cx)))
        }
        row.child(self.more_button(cx))
    }
}
