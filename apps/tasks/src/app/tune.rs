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
            self.m.gpu.clear();
        }
        self.interval.store(s.tick, Ordering::Relaxed);
        self.m.settings = s;
        self.refresh(false, cx);
    }
    fn dial(&self, i: usize, d: &'static Dial, cx: &mut Cx) -> Div {
        let n = *(d.get)(&mut self.m.settings.clone());
        let mut row = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(INSET))
            .child(div().flex_1().min_w(px(94.)).child(d.label));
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
                    self.label(format!("{n}{}", d.unit), 13.)
                        .min_w(px(68.))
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
                .size(px(TOUCH))
                .opacity(if enabled { 1. } else { 0.35 })
                .child(icon(
                    if plus { Icon::Plus } else { Icon::Minus },
                    px(18.),
                    self.ink(),
                )),
            );
        }
        div().flex_none().child(row).child(
            div().h(px(3.)).bg(control_fill(&self.look)).child(
                div()
                    .h_full()
                    .w(relative((n - d.min) as f32 / (d.max - d.min) as f32))
                    .bg(solid(self.look.accent)),
            ),
        )
    }
    pub(super) fn tune_panel(&self, cx: &mut Cx) -> Button {
        let s = self.m.settings;
        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(INSET))
            .child(div().flex_1().font_weight(FontWeight::BOLD).child("Tune"))
            .child(
                self.button("reset", cx, |v, _, cx| v.apply(Settings::default(), cx))
                    .h(px(TOUCH))
                    .child("Reset"),
            )
            .child(
                self.button("copy-tune", cx, |v, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(json(v.m.settings)))
                })
                .px(px(12.))
                .h(px(TOUCH))
                .bg(solid(self.look.accent))
                .text_color(solid(self.look.on_accent))
                .child("Copy"),
            )
            .child(
                self.button("done", cx, |v, _, _| v.menu = None)
                    .h(px(TOUCH))
                    .child("Done"),
            );
        let mut body = div().flex().flex_col().gap(px(ISLAND_GAP));
        for (i, d) in DIALS.iter().enumerate() {
            body = body.child(self.dial(i, d, cx));
        }
        for (i, (mark, label)) in [
            (Mark::Meter, "Meter by the value"),
            (Mark::Fill, "Row content fills"),
            (Mark::None, "Value only"),
        ]
        .into_iter()
        .enumerate()
        {
            body = body.child(
                self.button(("mark", i), cx, move |v, _, cx| {
                    v.apply(
                        Settings {
                            mark,
                            ..v.m.settings
                        },
                        cx,
                    )
                })
                .h(px(TOUCH))
                .when(mark == s.mark, |d| d.bg(control_fill(&self.look)))
                .child(label),
            );
        }
        body = body
            .child(
                self.button("scale", cx, |v, _, cx| {
                    v.apply(
                        Settings {
                            top: !v.m.settings.top,
                            ..v.m.settings
                        },
                        cx,
                    )
                })
                .h(px(TOUCH))
                .child(if s.top {
                    "Share of top row"
                } else {
                    "Share of phone"
                }),
            )
            .child(
                self.button("page", cx, |v, _, cx| {
                    v.apply(
                        Settings {
                            contract: !v.m.settings.contract,
                            ..v.m.settings
                        },
                        cx,
                    )
                })
                .h(px(TOUCH))
                .child(if s.contract {
                    "Desk page: 36% down"
                } else {
                    "Desk page: at the top"
                }),
            );
        ui::modal_layer(motion::DIM_ALPHA)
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
                    .cull_offscreen()
                    .replay_scroll(|_, _, _| false)
                    .id("tune")
                    .w_full()
                    .max_w(px(560.))
                    .max_h(px(self.p.h * 0.85))
                    .overflow_y_scroll()
                    .p(px(12.))
                    .pb(px(self.p.zone + INSET))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(header)
                    .child(body),
            )
    }
}
