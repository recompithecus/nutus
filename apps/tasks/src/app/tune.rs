//! Settings take effect immediately and never persist prototype controls as system preferences.
use super::*;
struct Dial {
    label: &'static str,
    key: &'static str,
    get: fn(&mut Settings) -> &mut u32,
    min: u32,
    max: u32,
    step: u32,
    unit: &'static str,
}
macro_rules! dial {
    ($field:ident,$key:literal,$label:literal,$min:literal,$max:literal,$step:literal,$unit:literal) => {
        Dial {
            label: $label,
            key: $key,
            get: |s| &mut s.$field,
            min: $min,
            max: $max,
            step: $step,
            unit: $unit,
        }
    };
}
const DIALS: &[Dial] = &[
    dial!(tick, "tickMs", "Update every", 500, 3000, 100, " ms"),
    dial!(resort, "resortMs", "Re-sort every", 1000, 10000, 500, " ms"),
    dial!(
        hold,
        "holdMs",
        "Hold order after touch",
        0,
        5000,
        250,
        " ms"
    ),
    dial!(reveal, "swipeReveal", "Show Close at", 20, 60, 1, "%"),
    dial!(commit, "swipeCommit", "Close at", 50, 90, 1, "%"),
    dial!(
        edge,
        "edgeDead",
        "Swipe dead zone at edges",
        0,
        48,
        1,
        " lp"
    ),
    dial!(
        grace,
        "closeGraceMs",
        "Offer Force close after",
        2000,
        15000,
        500,
        " ms"
    ),
    dial!(alpha, "fillAlpha", "Row fill strength", 6, 30, 1, "%"),
    dial!(touch, "rowTouch", "Phone row height", 56, 84, 1, ""),
    dial!(pointer, "rowPointer", "Desk row height", 24, 40, 1, ""),
    dial!(seconds, "sparkSeconds", "Graph length", 30, 300, 10, " s"),
    dial!(table, "tableMinW", "Columns from width", 560, 960, 10, ""),
    dial!(
        inline,
        "graphsInlineW",
        "Graph column from width",
        960,
        1400,
        10,
        ""
    ),
];
fn json(mut s: Settings) -> String {
    let mut values = vec![];
    for d in DIALS {
        let n = *(d.get)(&mut s);
        let value = if d.key == "fillAlpha" {
            n as f32 / 100.
        } else {
            n as f32
        };
        values.push(format!("\"{}\":{value}", d.key));
    }
    let mark = match s.mark {
        Mark::Meter => "meter",
        Mark::Fill => "fill",
        Mark::None => "none",
    };
    let scale = if s.top { "top" } else { "phone" };
    let page = if s.contract { "contract" } else { "commands" };
    format!(
        "{{{},\"shareMark\":\"{mark}\",\"fillScale\":\"{scale}\",\"sheetTop\":\"{page}\"}}",
        values.join(",")
    )
}
impl Tasks {
    fn apply(&mut self, s: Settings, cx: &mut Cx) {
        if self.m.settings == s {
            return;
        }
        if self.m.settings.tick != s.tick {
            self.m.history.clear();
            self.m.cpu.clear();
            self.m.mem.clear();
            self.m.gpu.clear();
        }
        self.interval.store(s.tick, Ordering::Relaxed);
        self.m.settings = s;
        self.refresh(false, cx);
    }
    /// One value: its name, the value in bold, a step down and a step up,
    /// and where it is in its range.
    fn dial(&self, i: usize, d: &'static Dial, cx: &mut Cx) -> Div {
        let n = *(d.get)(&mut self.m.settings.clone());
        let mut row = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(gutter()))
            .child(self.label(d.label, 15.).flex_1().min_w(px(94.)));
        for plus in [false, true] {
            let next = if plus {
                (n + d.step).min(d.max)
            } else {
                n.saturating_sub(d.step).max(d.min)
            };
            let enabled = next != n
                && match d.key {
                    "swipeReveal" => next < self.m.settings.commit,
                    "swipeCommit" => next > self.m.settings.reveal,
                    _ => true,
                };
            if plus {
                row = row.child(
                    self.text(format!("{n}{}", d.unit), 15.)
                        .font_weight(FontWeight::BOLD)
                        .min_w(px(72.))
                        .text_center(),
                );
            }
            row = row.child(
                self.button(("step", 2 * i + usize::from(plus)), cx, move |v, _, cx| {
                    if enabled {
                        let mut s = v.m.settings;
                        *(d.get)(&mut s) = next;
                        v.apply(s, cx);
                    }
                })
                .size(px(touch_size()))
                .grounded(control(&self.look))
                .opacity(if enabled { 1. } else { 0.45 })
                .child(icon(
                    if plus { Icon::Plus } else { Icon::Minus },
                    px(18.),
                    control(&self.look).ink(),
                )),
            );
        }
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(gutter()))
            .child(row)
            .child(
                div()
                    .h(px(4.))
                    .rounded_full()
                    .overflow_hidden()
                    .bg(control(&self.look).bare())
                    .child(
                        div()
                            .h_full()
                            .w(relative((n - d.min) as f32 / (d.max - d.min) as f32))
                            .bg(solid(self.look.accent)),
                    ),
            )
    }
    /// One of a set of options: the picked one on the pressed fill, as
    /// Settings' segment marker; the others on the control fill.
    fn choice(
        &self,
        id: impl Into<gpui::ElementId>,
        label: &'static str,
        picked: bool,
        cx: &mut Cx,
        change: impl Fn(Settings) -> Settings + 'static,
    ) -> Button {
        self.filled(
            id,
            if picked { Fill::Pressed } else { Fill::Control },
            cx,
            move |v, _, cx| v.apply(change(v.m.settings), cx),
        )
        .font_weight(if picked {
            FontWeight::BOLD
        } else {
            FontWeight::NORMAL
        })
        .child(label)
    }
    /// Tune rides on the window's edge and leaves the app live above it:
    /// 0.42 of the height, no dim, so a changed value shows at once.
    /// It rises from the edge as a sheet does (`Moves::sheet`).
    pub(super) fn tune_panel(&self, now: Instant, cx: &mut Cx) -> Button {
        let shown = self.moves.menu.as_ref().map(|(_, shown)| shown);
        let rise = Moves::sheet(shown, now);
        let s = self.m.settings;
        let heading = |text: &'static str| {
            self.text(text, 15.)
                .font_weight(FontWeight::BOLD)
                .pt(px(8.))
        };
        let header = div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .px(px(16.))
            .pb(px(8.))
            .child(
                self.text("Tune", 20.)
                    .flex_1()
                    .font_weight(FontWeight::BOLD),
            )
            .child(
                self.filled("reset", Fill::Control, cx, |v, _, cx| {
                    v.apply(Settings::default(), cx)
                })
                .child("Reset"),
            )
            .child(
                self.filled("copy-tune", Fill::Accent, cx, |v, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(json(v.m.settings)))
                })
                .child("Copy"),
            )
            .child(
                self.filled("done", Fill::Control, cx, |v, _, _| v.menu = None)
                    .child("Done"),
            );
        let mut body = div().flex().flex_col().gap(px(16.));
        for (i, d) in DIALS.iter().enumerate() {
            body = body.child(self.dial(i, d, cx));
        }
        let mut marks = div().flex().flex_wrap().gap(px(8.));
        for (i, (mark, label)) in [
            (Mark::Meter, "Meter by the value"),
            (Mark::Fill, "Row content fills"),
            (Mark::None, "Value only"),
        ]
        .into_iter()
        .enumerate()
        {
            marks = marks.child(
                self.choice(("mark", i), label, mark == s.mark, cx, move |s| Settings {
                    mark,
                    ..s
                }),
            );
        }
        let mut scales = div().flex().flex_wrap().gap(px(8.));
        for (i, (top, label)) in [
            (false, "Share of the phone"),
            (true, "Share of the top row"),
        ]
        .into_iter()
        .enumerate()
        {
            scales = scales.child(
                self.choice(("scale", i), label, top == s.top, cx, move |s| Settings {
                    top,
                    ..s
                }),
            );
        }
        let mut pages = div().flex().flex_wrap().gap(px(8.));
        for (i, (contract, label)) in [(false, "At the top"), (true, "36% down")]
            .into_iter()
            .enumerate()
        {
            pages = pages.child(self.choice(
                ("page", i),
                label,
                contract == s.contract,
                cx,
                move |s| Settings { contract, ..s },
            ));
        }
        body = body
            .child(heading("Share mark"))
            .child(marks)
            .child(heading("The meter measures"))
            .child(scales)
            .child(heading("Desk: where the page starts"))
            .child(pages);
        let height = (self.p.h * 0.42).max(320.).min(self.p.h - self.p.top);
        ui::modal_layer(0.)
            .id("tune-layer")
            .flex()
            .flex_col()
            .justify_end()
            .items_end()
            .on_click(cx.listener(|v, _, _, cx| {
                v.menu = None;
                cx.notify();
            }))
            .child(
                ui::modal_sheet(&self.look)
                    .relative()
                    .top(px(rise.offset))
                    .opacity(rise.opacity)
                    .id("tune")
                    .w_full()
                    .max_w(px(560.))
                    .h(px(height))
                    .flex()
                    .flex_col()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex_none()
                            .h(px(24.))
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
                    .child(header)
                    .child(
                        div()
                            .cull_offscreen()
                            .replay_scroll(|_, _, _| false)
                            .id("tune-body")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .px(px(16.))
                            .pb(px(self.p.zone + 24.))
                            .child(body),
                    ),
            )
    }
}
