//! The detail of one row. On a phone it is denial-look-gpui's `modal_sheet`
//! on a `modal_layer` (denial-apps AGENTS.md, "Dialogs and sheets"; Packages'
//! sheet); beside a wide list it is an island at the side that does not dim
//! the table. Inside it the second tier is Settings' `panel`: `CARD_INSET`
//! from the sheet's edges and from each other.
use super::*;
use denial_procs::EstimateSince;
use gpui::list;

/// How many of a group's processes show before "Show all".
const PROCESSES: usize = 5;
/// A command longer than this offers "Show all".
const COMMAND: usize = 100;
/// The sheet's share of the window's height (`modal_sheet`'s 85%).
pub(super) const SHEET: f32 = 0.85;

/// One item of the detail's virtual list.
enum Part {
    Stats,
    Graph,
    Facts,
    ProcessesLabel,
    Process(usize),
    Command,
}
/// Which parts the open detail has: decided once per frame, read per item.
#[derive(Clone, Copy)]
struct Parts {
    graph: bool,
    facts: bool,
    /// Rows of the processes panel, 0 without one.
    processes: usize,
    command: bool,
}
impl Parts {
    fn count(&self) -> usize {
        1 + usize::from(self.graph)
            + usize::from(self.facts)
            + if self.processes > 0 {
                1 + self.processes
            } else {
                0
            }
            + usize::from(self.command)
    }
    fn at(&self, mut ix: usize) -> Option<Part> {
        if ix == 0 {
            return Some(Part::Stats);
        }
        ix -= 1;
        for (has, part) in [(self.graph, Part::Graph), (self.facts, Part::Facts)] {
            if has {
                if ix == 0 {
                    return Some(part);
                }
                ix -= 1;
            }
        }
        if self.processes > 0 {
            if ix == 0 {
                return Some(Part::ProcessesLabel);
            }
            ix -= 1;
            if ix < self.processes {
                return Some(Part::Process(ix));
            }
            ix -= self.processes;
        }
        (self.command && ix == 0).then_some(Part::Command)
    }
}

impl Tasks {
    fn parts(&self, k: &Key) -> Parts {
        let Some(l) = self.m.lines.get(k) else {
            return Parts {
                graph: false,
                facts: false,
                processes: 0,
                command: false,
            };
        };
        let group = self.m.group(k);
        let count = group.map_or(0, |g| g.pids.len());
        Parts {
            graph: group.is_some() && self.m.history.contains_key(k),
            facts: group.is_none() || self.has_facts(l),
            processes: if self.process_all {
                count
            } else {
                count.min(PROCESSES)
            },
            command: group.is_none_or(|g| g.id != ANDROID_SYSTEM)
                && self.m.proc(l.pid).is_some_and(|p| !p.cmdline.is_empty()),
        }
    }
    fn api(&self) -> bool {
        self.m
            .sample
            .as_ref()
            .is_some_and(|s| s.denial != DenialState::Unavailable)
    }
    /// Whether another user owns this row's leader.
    fn foreign(&self, l: &Line) -> bool {
        self.m.proc(l.pid).is_some_and(|p| p.uid != self.m.uid)
    }
    fn has_facts(&self, l: &Line) -> bool {
        let Some(g) = self.m.group(&l.key) else {
            return true;
        };
        let f = &g.facts;
        g.unit.is_some()
            || (self.foreign(l) && !l.user.is_empty())
            || (self.api() && (f.game_floor.is_some() || f.paused || f.keeps_awake.is_some()))
    }
    /// The detail where `motion` has it: a bottom sheet slides in from
    /// under the window's edge (SLIDE, decelerate) and out again (OUT,
    /// ease-in) while the screen dims; beside a wide list it comes from
    /// the side and fades (IN, decelerate).
    pub(super) fn sheet(
        &self,
        k: &Key,
        motion: &mut layers::SheetMotion,
        now: Instant,
        cx: &mut Cx,
    ) -> Option<AnyElement> {
        let l = self.m.lines.get(k)?;
        let p = &self.p;
        let side = p.side;
        let (down, shade) = if side {
            motion.place(moves::SIDE_TRAVEL, motion::IN, now)
        } else {
            // Its height and its shadow.
            motion.place(p.h * SHEET + gutter(), motion::SLIDE, now)
        };
        let parts = self.parts(k);
        let count = parts.count();
        ui::keep_count(&self.detail_list, count);
        let body = list(
            self.detail_list.clone(),
            cx.processor(move |v, ix: usize, _, cx| {
                v.detail_item(ix, parts, count, cx).into_any_element()
            }),
        )
        .size_full();
        let head = div()
            .relative()
            .flex_none()
            .when(!side, |d| {
                // The grab bar: 36 by 4, the foreground at 0.30.
                d.child(
                    div()
                        .h(px(20.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .w(px(36.))
                                .h(px(4.))
                                .rounded_full()
                                .bg(color(self.look.palette.foreground, 0.30)),
                        ),
                )
            })
            .child(self.sheet_head(l, cx))
            .when(!side, |d| d.child(self.sensor(None, cx)));
        let sheet = if side {
            // Beside the list: from the first island's top to the gutter
            // above the bars, the content's edge from the window's side.
            island(&self.look)
                .absolute()
                .right(px(if p.wide { gutter() } else { content_edge() } - down))
                .opacity(1. - down / moves::SIDE_TRAVEL)
                .top(px(if p.wide { gutter() } else { p.content_top }))
                .bottom(px(p.h - p.bars + gutter()))
                .w(px(SIDE.min(p.w - 2. * content_edge())))
                .pt(px(CARD_INSET))
        } else {
            ui::modal_sheet(&self.look)
                .relative()
                .top(px(down))
                .w_full()
                .h(px(p.h * SHEET))
                .pb(px(p.zone.max(self.keyboard)))
        };
        let sheet = sheet
            .id("detail")
            .overflow_hidden()
            .flex()
            .flex_col()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(head)
            .child(div().flex_1().min_h_0().child(body))
            .children(self.sheet_foot(k, cx));
        Some(if side {
            sheet.into_any_element()
        } else {
            ui::modal_layer(motion::DIM_ALPHA * shade)
                .id("detail-layer")
                .flex()
                .flex_col()
                .justify_end()
                .on_click(cx.listener(|v, _, _, cx| v.close_detail(cx)))
                .child(sheet)
                .into_any_element()
        })
    }
    /// The sheet's head: the row's tile, its name over what it is, its
    /// further actions and Close.
    fn sheet_head(&self, l: &Line, cx: &mut Cx) -> Div {
        let k = &l.key;
        let group = self.m.group(k);
        let what = match group {
            Some(g) => match g.kind {
                Kind::Game if g.facts.korri => "Korri game".to_owned(),
                Kind::Game => "Game".into(),
                Kind::App => "App".into(),
                Kind::Android if g.id == ANDROID_SYSTEM => "Android".into(),
                Kind::Android => "Android app".into(),
                Kind::Background => "Service".into(),
                Kind::System => "System".into(),
            },
            None => format!("pid {}, {}, {}", l.pid, l.user, l.state.to_lowercase()),
        };
        let package = group
            .filter(|g| g.kind == Kind::Android)
            .and_then(|g| g.app_id.clone());
        let key = k.clone();
        div()
            .flex()
            .items_center()
            .gap(px(GAP))
            .pl(px(CARD_INSET + 4.))
            .pr(px(CARD_INSET))
            .py(px(4.))
            .when(group.is_some(), |d| d.child(self.tile(k, 46.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        self.text(l.name.clone(), 20.)
                            .font_weight(FontWeight::BOLD)
                            .line_clamp(2),
                    )
                    .child(self.label(what, 13.).truncate())
                    .children(package.map(|package| self.label(package, 13.).truncate())),
            )
            .child(self.icon_button("actions", Icon::More, cx, move |v, _, _| {
                v.menu = Some(Menu::Actions(key.clone()))
            }))
            .child(
                self.icon_button("dismiss-detail", Icon::Close, cx, |v, _, cx| {
                    v.close_detail(cx)
                }),
            )
    }
    /// The one action, on the sheet's foot whatever the body scrolls to. A
    /// touch high and the sheet's width on a phone; under a pointer a desk
    /// button, as wide as its words, at the trailing edge.
    fn sheet_foot(&self, k: &Key, cx: &mut Cx) -> Option<Div> {
        let force = self.m.force_due(k, Instant::now());
        let request = self.request(k, force)?;
        let key = k.clone();
        let label = match request.action {
            Action::EndGame(_) => "End game session",
            _ => request.verb,
        };
        let ink = solid(self.look.on_accent);
        Some(
            div()
                .flex_none()
                .flex()
                .justify_end()
                .p(px(CARD_INSET))
                .child(
                    self.filled("action", Fill::Accent, cx, move |v, _, _| {
                        v.ask(key.clone(), force)
                    })
                    .when(!self.p.mouse, |d| d.flex_1())
                    .when(request.action.needs_auth(self.m.uid), |d| {
                        d.child(icon(Icon::Lock, px(18.), ink))
                    })
                    .child(label),
                ),
        )
    }
    fn detail_item(&self, ix: usize, parts: Parts, count: usize, cx: &mut Cx) -> Div {
        let item = |gap: f32, part: Div| {
            div()
                .px(px(CARD_INSET))
                .pt(px(gap))
                .when(ix + 1 == count, |d| d.pb(px(CARD_INSET)))
                .child(part)
        };
        let Some(l) = self.detail.as_ref().and_then(|k| self.m.lines.get(k)) else {
            return div();
        };
        match parts.at(ix) {
            Some(Part::Stats) => item(CARD_INSET, self.stats(l)),
            Some(Part::Graph) => item(CARD_INSET, self.cpu_graph(l)),
            Some(Part::Facts) => item(CARD_INSET, self.facts(l)),
            Some(Part::ProcessesLabel) => item(CARD_INSET, self.processes_label(l, cx)),
            Some(Part::Process(at)) => item(0., self.process_row(l, at, parts.processes, cx)),
            Some(Part::Command) => item(CARD_INSET, self.command(l, cx)),
            None => div(),
        }
    }
    fn panel(&self) -> Div {
        div()
            .flex_none()
            .rounded(self.panel_radius())
            .bg(self.panel_fill())
    }
    /// A panel's name, 15 bold, and what stands at its end on the same
    /// baseline.
    fn panel_label(&self, title: impl Into<gpui::SharedString>) -> Div {
        div()
            .h(px(20.))
            .flex()
            .items_start()
            .justify_between()
            .gap(px(GAP))
            .child(
                self.text(title, 15.)
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::BOLD),
            )
    }
    /// One of the four numbers: what it is, the number at Sensors' 26, and
    /// one quiet line, whose room is kept so the four share their lines.
    fn stat(&self, title: &'static str, value: Div, sub: String) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .px(px(PAD))
            .py(px(10.))
            .child(self.label(title, 12.))
            .child(value.h(px(32.)).flex().items_start())
            .child(
                self.label(if sub.is_empty() { "\u{a0}".into() } else { sub }, 12.)
                    .truncate(),
            )
    }
    fn number(&self, text: String) -> Div {
        div()
            .min_w_0()
            .truncate()
            .text_size(px(26.))
            .line_height(px(32.))
            .font_weight(FontWeight::BOLD)
            .child(text)
    }
    /// The four numbers: one panel, a hairline cross.
    fn stats(&self, l: &Line) -> Div {
        let cores = self.m.sample.as_ref().map_or(0, |s| s.system.cores.len());
        let plain = |text: String| div().child(self.number(text));
        // A group's share in cores to a tenth; one process's to a hundredth.
        let busy = l.v.cpu * cores as f32;
        let cpu = self.stat(
            "CPU",
            plain(l.v.text(Col::Cpu)),
            if matches!(l.key, Key::Process(_)) {
                format!("{busy:.2} cores")
            } else {
                format!("{busy:.1} cores")
            },
        );
        let memory = self.stat("Memory", plain(gb(l.v.mem)), String::new());
        let (third, fourth) = if let Some(p) = self
            .m
            .proc(l.pid)
            .filter(|_| matches!(l.key, Key::Process(_)))
        {
            (
                self.stat("Threads", plain(p.threads.to_string()), String::new()),
                self.stat(
                    "Priority",
                    plain(format!("nice {}", p.nice)),
                    if self.p.mouse {
                        "F7 / F8".into()
                    } else {
                        String::new()
                    },
                ),
            )
        } else {
            let since = match self
                .m
                .sample
                .as_ref()
                .and_then(|s| s.system.battery.as_ref())
                .map(|b| b.estimate_since)
            {
                Some(EstimateSince::Unplugged) => "since unplugged",
                Some(EstimateSince::TasksStarted) => "since Tasks started",
                None => "",
            };
            // The share is an estimate: the word stays, small, before it.
            let battery = match l.v.battery.map(|v| 100. * v) {
                None => plain("–".into()),
                Some(v) => div()
                    .child(
                        div()
                            .mr(px(6.))
                            .text_size(px(13.))
                            .line_height(px(on_baseline(13., 26., 32.)))
                            .text_color(self.dim())
                            .child(if v < 1. { "under" } else { "about" }),
                    )
                    .child(self.number(format!("{:.0}%", v.max(1.)))),
            };
            (
                self.stat("GPU", plain(l.v.text(Col::Gpu)), String::new()),
                self.stat("Battery", battery, since.into()),
            )
        };
        let rule = self.separator();
        self.panel()
            .child(
                div()
                    .flex()
                    .child(cpu)
                    .child(memory.border_l_1().border_color(rule)),
            )
            .child(
                div()
                    .flex()
                    .border_t_1()
                    .border_color(rule)
                    .child(third)
                    .child(fourth.border_l_1().border_color(rule)),
            )
    }
    /// The row's CPU over time, drawn against its own peak so a small app
    /// still shows its shape; the peak is said in words.
    fn cpu_graph(&self, l: &Line) -> Div {
        let Some(h) = self.m.history.get(&l.key) else {
            return div();
        };
        let peak = h.iter().copied().fold(0., f32::max);
        self.panel()
            .child(
                div().px(px(PAD)).pt(px(12.)).pb(px(2.)).child(
                    self.panel_label("CPU").child(
                        div()
                            .flex_none()
                            .text_size(px(13.))
                            .line_height(px(on_baseline(13., 15., 20.)))
                            .text_color(self.dim())
                            .child(format!("peak {}", percent(Some(peak)))),
                    ),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .px(px(PAD))
                    .pt(px(6.))
                    .pb(px(12.))
                    .child(
                        div()
                            .flex()
                            .child(self.spark(h, 56., peak.max(0.05) * 1.15, true)),
                    )
                    .child(self.ends(self.ago(), "Now".into())),
            )
    }
    /// What Denial knows about the row, a line each. A glyph sits in a box
    /// one line high, so it centres on the first line of a text that wraps.
    fn facts(&self, l: &Line) -> Div {
        let fact = |glyph, text: String| {
            div()
                .flex()
                .gap(px(GAP))
                .child(self.line_icon(glyph, 18., line(14.), self.dim()))
                .child(self.text(text, 14.).flex_1().min_w_0())
        };
        let mut body = div().flex().flex_col().gap(px(8.)).px(px(PAD)).py(px(4.));
        let group = self.m.group(&l.key);
        if let Some(g) = group.filter(|_| self.api()) {
            if let Some(f) = g.facts.game_floor {
                body = body.child(fact(
                    Icon::Gamepad,
                    format!(
                        "Denial keeps thread {} at least {:.0}% of a big core while the game has focus.",
                        f.tid,
                        f.util_min as f32 / 10.24
                    ),
                ));
            }
            if g.facts.paused {
                body = body.child(fact(
                    Icon::Hold,
                    "Paused by Denial. It does not draw until you open it.".into(),
                ));
                if g.cpu > 0.01 {
                    body = body.child(fact(
                        Icon::Alert,
                        format!("It still uses {} CPU while paused.", percent(Some(g.cpu))),
                    ));
                }
            }
            if let Some(reason) = &g.facts.keeps_awake {
                body = body.child(fact(
                    Icon::Display,
                    match reason.as_str() {
                        "motion" => "Keeps the screen on while it moves in full screen.".into(),
                        "sound" => "Keeps the phone awake while it plays sound.".into(),
                        "recording" => "Keeps the phone awake while it records.".into(),
                        _ => "Keeps the screen on.".to_owned(),
                    },
                ));
            }
        }
        if self.foreign(l) && !l.user.is_empty() {
            body = body.child(fact(Icon::Lock, format!("Runs as {}", l.user)));
        }
        if let Some(unit) = group.and_then(|g| g.unit.as_ref()) {
            body = body.child(fact(Icon::Settings, format!("Unit {}", wrap(unit))));
        }
        if group.is_none()
            && let Some(p) = self.m.proc(l.pid)
        {
            body = body.child(fact(
                Icon::Info,
                format!("{}, parent {}, nice {}", l.state, p.ppid, p.nice),
            ));
        }
        body
    }
    fn processes_label(&self, l: &Line, cx: &mut Cx) -> Div {
        let count = self.m.group(&l.key).map_or(0, |g| g.pids.len());
        div()
            .rounded_t(self.panel_radius())
            .bg(self.panel_fill())
            .px(px(PAD))
            .pt(px(12.))
            .pb(px(2.))
            .child(
                self.panel_label(format!("Processes ({count})"))
                    .when(count > PROCESSES, |d| {
                        d.child(self.link(
                            "all-processes",
                            if self.process_all {
                                "Show fewer"
                            } else {
                                "Show all"
                            },
                            cx,
                            |v, _, _| v.process_all = !v.process_all,
                        ))
                    }),
            )
    }
    /// One process of the group, busiest first by the list's measure: a
    /// touch high, 14 text, its value of that measure quiet at the end; a
    /// hairline over it from where its text starts.
    fn process_row(&self, l: &Line, at: usize, shown: usize, cx: &mut Cx) -> Div {
        let last = at + 1 == shown;
        let radius = self.panel_radius();
        let ground = div()
            .bg(self.panel_fill())
            .when(last, |d| d.rounded_b(radius));
        let measure = self.measure();
        let Some(p) = self.m.members(&l.key, measure).get(at).copied() else {
            return ground.h(px(1.));
        };
        let value = match measure {
            Col::Memory => gb(p.rss),
            Col::Gpu => percent(p.gpu),
            _ => percent(Some(p.cpu)),
        };
        let pid = p.pid;
        ground.when(at > 0, |d| d.child(self.hairline(PAD))).child(
            self.button(("process", at), cx, move |v, _, cx| {
                v.open(Key::Process(pid), cx)
            })
            .h(px(if self.p.mouse { 40. } else { touch_size() }))
            .w_full()
            .px(px(PAD))
            .gap(px(GAP))
            .rounded(px(0.))
            .when(last, |d| d.rounded_b(radius))
            .child(self.text(p.name.clone(), 14.).flex_1().min_w_0().truncate())
            .child(self.label(value, 13.).flex_none()),
        )
    }
    /// The leader's command line: three lines until "Show all", in the
    /// fixed-width face where the system has one.
    fn command(&self, l: &Line, cx: &mut Cx) -> Div {
        let Some(p) = self.m.proc(l.pid) else {
            return div();
        };
        let command = p.cmdline.join(" ");
        let copy = command.clone();
        let long = command.chars().count() > COMMAND;
        let text = self
            .text(wrap(&command), 13.)
            .when_some(self.mono.clone(), |d, mono| d.font_family(mono))
            .when(long && !self.command_all, |d| d.line_clamp(3));
        self.panel()
            .child(
                div().px(px(PAD)).pt(px(12.)).pb(px(2.)).child(
                    self.panel_label("Command").child(
                        div()
                            .flex()
                            .flex_none()
                            .gap(px(16.))
                            .when(long, |d| {
                                d.child(self.link(
                                    "show-command",
                                    if self.command_all {
                                        "Show less"
                                    } else {
                                        "Show all"
                                    },
                                    cx,
                                    |v, _, _| v.command_all = !v.command_all,
                                ))
                            })
                            .child(self.link("copy", "Copy", cx, move |_, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy.clone()))
                            })),
                    ),
                ),
            )
            .child(div().px(px(PAD)).pt(px(6.)).pb(px(12.)).child(text))
    }
}
/// Lets a long word break after `-` and `.` and every 24 characters.
fn wrap(text: &str) -> String {
    let mut s = String::new();
    let mut run = 0;
    for c in text.chars() {
        s.push(c);
        run += 1;
        if c == '-' || c == '.' || run >= 24 {
            s.push('\u{200b}');
            run = 0;
        } else if c.is_whitespace() {
            run = 0;
        }
    }
    s
}
