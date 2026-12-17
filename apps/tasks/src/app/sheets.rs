use super::*;
use denial_procs::EstimateSince;
impl Tasks {
    pub(super) fn sheet(&self, k: &Key, y: f32, cx: &mut Cx) -> Option<AnyElement> {
        let l = self.m.lines.get(k)?;
        let p = &self.p;
        let side = p.side;
        let zone = p.zone.max(self.keyboard);
        let count = self.m.group(k).map_or(0, |g| g.pids.len());
        let visible = if self.process_all {
            count
        } else {
            count.min(3)
        };
        ui::keep_count(&self.detail_list, visible + 2);
        let list = ui::island_list(
            &self.detail_list,
            &self.look,
            INSET,
            8.,
            cx,
            move |v, i, _, cx| v.detail_item(i, visible, cx),
        );
        let mut head = div()
            .relative()
            .flex_none()
            .flex()
            .h(px(60.))
            .items_center()
            .gap(px(12.))
            .px(px(PAD));
        if matches!(k, Key::Group(_)) {
            head = head.child(self.tile(k, 40.));
        }
        head = head.child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(18.))
                        .child(l.name.clone()),
                )
                .child(
                    self.label(
                        if self.m.group(k).is_some_and(|g| g.facts.korri) {
                            "Korri game".into()
                        } else {
                            l.fact.clone()
                        },
                        13.,
                    )
                    .truncate(),
                ),
        );
        let key = k.clone();
        head = head
            .child(
                self.button("actions", cx, move |v, _, _| {
                    v.menu = Some(Menu::Actions(key.clone()))
                })
                .size(px(40.))
                .child(icon(Icon::More, px(20.), self.ink())),
            )
            .child(
                self.button("dismiss-detail", cx, |v, _, _| v.detail = None)
                    .size(px(40.))
                    .child(icon(Icon::Close, px(20.), self.ink())),
            );
        if !side {
            head = head
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left(relative(0.45))
                        .w(relative(0.1))
                        .h(px(3.))
                        .bg(self.dim())
                        .rounded_full(),
                )
                .child(self.sensor(None, cx));
        }
        let force = self.m.force_due(k, Instant::now());
        let request = self.request(k, force);
        let key = k.clone();
        let foot = div()
            .flex_none()
            .flex()
            .justify_end()
            .p(px(8.))
            .children(request.map(|request| {
                self.button("action", cx, move |v, _, _| v.ask(key.clone(), force))
                    .h(px(if p.mouse { 36. } else { TOUCH }))
                    .px(px(16.))
                    .when(!p.mouse, |d| d.w_full())
                    .bg(solid(self.look.accent))
                    .text_color(solid(self.look.on_accent))
                    .font_weight(FontWeight::BOLD)
                    .gap(px(INSET))
                    .when(request.action.needs_auth(self.m.uid), |d| {
                        d.child(icon(Icon::Lock, px(16.), solid(self.look.on_accent)))
                    })
                    .child(request.verb)
            }));
        let sheet = if side {
            island(&self.look)
                .absolute()
                .right(px(INSET))
                .top(px(p.top + INSET))
                .bottom(px(zone + INSET))
                .w(px(SIDE))
        } else {
            ui::modal_sheet(&self.look)
                .relative()
                .top(px(y))
                .w_full()
                .h(px(p.h * 0.85))
                .pb(px(zone))
        };
        let sheet = sheet
            .id("detail")
            .overflow_hidden()
            .flex()
            .flex_col()
            .pt(px(INSET))
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(head)
            .child(div().flex_1().min_h_0().child(list))
            .child(foot);
        Some(if side {
            sheet.into_any_element()
        } else {
            ui::modal_layer(motion::DIM_ALPHA)
                .id("detail-layer")
                .flex()
                .flex_col()
                .justify_end()
                .on_click(cx.listener(|v, _, _, cx| {
                    v.detail = None;
                    cx.notify();
                }))
                .child(sheet)
                .into_any_element()
        })
    }
    fn detail_item(&self, i: usize, visible: usize, cx: &mut Cx) -> Item {
        let Some(k) = &self.detail else {
            return Item::None;
        };
        let Some(l) = self.m.lines.get(k) else {
            return Item::None;
        };
        let group = self.m.group(k);
        if i == 0 {
            return Item::apart(self.detail_stats(l, cx));
        }
        if i <= visible {
            let Some(&pid) = group.and_then(|g| g.pids.get(i - 1)) else {
                return Item::None;
            };
            let Some(p) = self.m.proc(pid) else {
                return Item::None;
            };
            return Item::row(
                Segment::at(i - 1, visible),
                Some(PAD),
                self.button(("process", i), cx, move |v, _, cx| {
                    v.open(Key::Process(pid), cx)
                })
                .h(px(TOUCH))
                .w_full()
                .px(px(PAD))
                .text_size(px(14.))
                .child(div().flex_1().min_w_0().truncate().child(p.name.clone()))
                .child(percent(Some(p.cpu))),
            );
        }
        let Some(p) = self.m.proc(l.pid) else {
            return Item::None;
        };
        let command = p.cmdline.join(" ");
        let copy = command.clone();
        let long = command.chars().count() > 100;
        let shown = if long && !self.command_all {
            format!("{}…", command.chars().take(100).collect::<String>())
        } else {
            command
        };
        Item::apart(
            self.panel()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .font_weight(FontWeight::BOLD)
                                .child("Command"),
                        )
                        .when(long, |d| {
                            d.child(
                                self.button("show-command", cx, |v, _, _| {
                                    v.command_all = !v.command_all
                                })
                                .text_color(self.accent())
                                .px(px(INSET))
                                .h(px(TOUCH))
                                .child(if self.command_all {
                                    "Show less"
                                } else {
                                    "Show all"
                                }),
                            )
                        })
                        .child(
                            self.button("copy", cx, move |_, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy.clone()))
                            })
                            .h(px(TOUCH))
                            .text_color(self.accent())
                            .child("Copy"),
                        ),
                )
                .child(self.label(wrap(&shown), 13.)),
        )
    }
    fn panel(&self) -> Div {
        div()
            .flex_none()
            .rounded(px(nested_radius(self.look.group_radius(), 8.)))
            .p(px(12.))
            .bg(color(self.look.palette.foreground, denial_look::HOVER_FILL))
    }
    fn stat(&self, title: &'static str, value: String, sub: String) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .p(px(10.))
            .child(self.label(title, 12.))
            .child(
                div()
                    .truncate()
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(24.))
                    .child(value),
            )
            .child(self.label(sub, 12.))
    }
    fn detail_stats(&self, l: &Line, cx: &mut Cx) -> Div {
        let k = &l.key;
        let cores = self.m.sample.as_ref().map_or(0, |s| s.system.cores.len());
        let stats = self
            .panel()
            .p_0()
            .child(
                div()
                    .flex()
                    .child(self.stat(
                        "CPU",
                        l.v.text(Col::Cpu),
                        format!("{:.1} cores", l.v.cpu * cores as f32),
                    ))
                    .child(self.stat("Memory", gb(l.v.mem), String::new())),
            )
            .child(self.hairline(0.))
            .child(
                div()
                    .flex()
                    .child(self.stat("GPU", l.v.text(Col::Gpu), String::new()))
                    .child(
                        self.stat(
                            "Battery",
                            l.v.text(Col::Battery),
                            match self
                                .m
                                .sample
                                .as_ref()
                                .and_then(|s| s.system.battery.as_ref())
                                .map(|b| b.estimate_since)
                            {
                                Some(EstimateSince::Unplugged) => "about · since unplugged",
                                Some(EstimateSince::TasksStarted) => "about · since Tasks started",
                                None => "",
                            }
                            .into(),
                        ),
                    ),
            );
        let mut body = div().flex().flex_col().gap(px(ISLAND_GAP)).child(stats);
        if let Some(h) = self.m.history.get(k) {
            let peak = h.iter().copied().reduce(f32::max);
            body = body.child(
                self.panel()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child("CPU")
                            .child(self.label(format!("peak {}", percent(peak)), 13.)),
                    )
                    .child(self.history_panel(h)),
            );
        }
        let line = |glyph, text: String| {
            div()
                .flex()
                .gap(px(10.))
                .px(px(10.))
                .text_size(px(14.))
                .child(icon(glyph, px(17.), self.dim()))
                .child(div().flex_1().min_w_0().child(text))
        };
        let group = self.m.group(k);
        if let Some(g) = group
            && self
                .m
                .sample
                .as_ref()
                .is_some_and(|s| s.denial != DenialState::Unavailable)
        {
            if let Some(f) = g.facts.game_floor {
                let msg = format!(
                    "Denial keeps thread {} at least {:.0}% of a big core while the game has focus.",
                    f.tid,
                    f.util_min as f32 / 10.24
                );
                body = body.child(line(Icon::Gamepad, msg));
            }
            if let Some(reason) = &g.facts.keeps_awake {
                body = body.child(line(Icon::Sun, format!("Keeps the screen on: {reason}")));
            }
        }
        body = body.child(line(Icon::Person, format!("Runs as {}", l.user)));
        if let Some(g) = group {
            if let Some(unit) = &g.unit {
                body = body.child(line(Icon::Settings, format!("Unit {}", wrap(unit))));
            }
            let count = g.pids.len();
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(format!("Processes ({count})"))
                    .when(count > 3, |d| {
                        d.child(
                            self.button("all-processes", cx, |v, _, _| {
                                v.process_all = !v.process_all
                            })
                            .h(px(TOUCH))
                            .text_color(self.accent())
                            .child(if self.process_all {
                                "Show less"
                            } else {
                                "Show all"
                            }),
                        )
                    }),
            );
        } else if let Some(p) = self.m.proc(l.pid) {
            body = body.child(line(
                Icon::Info,
                format!(
                    "{} · PID {} · parent {} · nice {}",
                    l.state, p.pid, p.ppid, p.nice
                ),
            ));
        }
        body
    }
    pub(super) fn confirm_layer(&self, r: &Request, cx: &mut Cx) -> Button {
        let req = r.clone();
        let wide = self.p.wide;
        let danger = palette::DESTRUCTIVE;
        let title = match r.action {
            Action::EndGame(_) => format!("End the {} session?", r.name),
            Action::Nice(t, n) => format!("Set PID {} nice to {n}?", t.pid),
            _ => format!("{} {}?", r.verb, r.name),
        };
        let buttons = div()
            .flex()
            .justify_end()
            .flex_wrap()
            .gap(px(INSET))
            .child(
                self.button("cancel", cx, |v, _, _| v.confirm = None)
                    .h(px(TOUCH))
                    .px(px(16.))
                    .bg(control_fill(&self.look))
                    .child("Cancel"),
            )
            .child(
                self.button("execute", cx, move |v, _, _| v.dispatch(req.clone()))
                    .h(px(TOUCH))
                    .px(px(16.))
                    .bg(solid(danger))
                    .text_color(solid(denial_look::on(danger)))
                    .child(r.verb),
            );
        ui::modal_layer(motion::DIM_ALPHA)
            .id("confirmation")
            .flex()
            .flex_col()
            .justify_end()
            .when(wide, |d| d.pl(px(SIDEBAR)))
            .on_click(cx.listener(|v, _, _, cx| {
                v.confirm = None;
                cx.notify();
            }))
            .child(
                ui::modal_sheet(&self.look)
                    .cull_offscreen()
                    .replay_scroll(|_, _, _| false)
                    .id("dialog")
                    .max_h(px(self.p.h))
                    .overflow_y_scroll()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .px(px(INSET + 20.))
                    .pt(px(21.))
                    .pb(px(self.p.zone.max(self.keyboard) + 16.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_size(px(20.))
                                    .child(title),
                            )
                            .child(r.consequence)
                            .when(r.action.needs_auth(self.m.uid), |d| {
                                d.child(self.label(
                                    format!(
                                        "User: {}. Denial asks for your password first.",
                                        r.user
                                    ),
                                    14.,
                                ))
                            })
                            .child(buttons),
                    ),
            )
    }
}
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
