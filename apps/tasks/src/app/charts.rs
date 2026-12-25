//! The lines and the Graphs view, drawn as Sensors draws a reading: the
//! label in accent text, the reading at 26, the graph with its ends named
//! under it, bars 8 high on the control fill, PAD 16 and 10 between parts.
use super::*;
use gpui::{PathBuilder, canvas, linear_color_stop, linear_gradient, point};
use std::collections::VecDeque;
/// Sensors' `PAD` and `COLUMN`.
const GRAPH_PAD: f32 = 16.;
const COLUMN: f32 = 560.;
fn temp(v: Option<f32>) -> String {
    v.map(|x| format!("{x:.0} °C"))
        .unwrap_or_else(|| "–".into())
}
impl Tasks {
    /// A line over time, the newest sample at the right; `top` is the value
    /// at the upper edge. Two drawings: a meter's (1.5 line, the accent at
    /// 0.35 fading under it) and Sensors' graph (2 line, 0.32).
    pub(super) fn spark(&self, h: &VecDeque<f32>, height: f32, top: f32, graph: bool) -> Div {
        let history = h.clone();
        let length = self.m.settings.history();
        let ink = solid(self.look.accent);
        let (width, shade) = if graph { (2., 0.32) } else { (1.5, 0.35) };
        div().flex_1().min_w_0().h(px(height)).child(
            canvas(
                |_, _, _| {},
                move |b, _, w, _| {
                    if history.len() < 2 || length < 2 {
                        return;
                    }
                    let mut line = PathBuilder::stroke(px(width));
                    let mut fill = PathBuilder::fill();
                    for (i, &v) in history.iter().enumerate() {
                        let x = b.origin.x
                            + b.size.width
                                * (1. - (history.len() - 1 - i) as f32 / (length - 1) as f32);
                        let y = b.origin.y
                            + px(1.)
                            + (b.size.height - px(2.)) * (1. - (v / top).clamp(0., 1.));
                        let p = point(x, y);
                        if i == 0 {
                            line.move_to(p);
                            fill.move_to(point(x, b.bottom()));
                        } else {
                            line.line_to(p);
                        }
                        fill.line_to(p);
                    }
                    fill.line_to(point(b.right(), b.bottom()));
                    fill.close();
                    if let Ok(path) = fill.build() {
                        w.paint_path(
                            path,
                            linear_gradient(
                                180.,
                                linear_color_stop(ink.opacity(shade), 0.),
                                linear_color_stop(ink.opacity(0.), 1.),
                            ),
                        );
                    }
                    if let Ok(path) = line.build() {
                        w.paint_path(path, ink);
                    }
                },
            )
            .size_full(),
        )
    }
    /// What the two ends of a graph are, under it.
    pub(super) fn ends(&self, left: String, right: String) -> Div {
        div()
            .flex()
            .justify_between()
            .gap(px(GAP))
            .child(self.label(left, 12.))
            .child(self.label(right, 12.))
    }
    pub(super) fn ago(&self) -> String {
        format!("{} s ago", self.m.settings.seconds)
    }
    /// A graph `height` high with its ends named: Sensors sets the graph 6
    /// further from the reading than the parts are from each other.
    fn history(&self, h: &VecDeque<f32>) -> Div {
        div()
            .flex_none()
            .mt(px(6.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(div().flex().child(self.spark(h, 64., 1., true)))
            .child(self.ends(self.ago(), "Now".into()))
    }
    /// A bar 8 high whose parts are the foreground at 0.9 and 0.35: a split
    /// of one quantity, not two readings.
    fn bar(&self, a: f32, b: f32) -> Div {
        let fg = self.look.palette.foreground;
        div()
            .flex()
            .h(px(8.))
            .rounded_full()
            .overflow_hidden()
            .bg(control(&self.look).bare())
            .child(div().w(relative(a.clamp(0., 1.))).bg(color(fg, 0.9)))
            .child(
                div()
                    .w(relative(b.clamp(0., 1. - a.clamp(0., 1.))))
                    .bg(color(fg, 0.35)),
            )
    }
    fn reading(&self, name: &'static str, value: String, extra: String) -> Div {
        island(&self.look)
            .w_full()
            .max_w(px(COLUMN))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(GRAPH_PAD))
            .child(
                self.text(name, 12.)
                    .text_color(self.accent())
                    .font_weight(FontWeight::BOLD),
            )
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(GAP))
                    .h(px(32.))
                    .child(
                        div()
                            .text_size(px(26.))
                            .line_height(px(32.))
                            .font_weight(FontWeight::BOLD)
                            .child(value),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(on_baseline(13., 26., 32.)))
                            .text_color(self.dim())
                            .child(extra),
                    ),
            )
    }
    fn cpu(&self, s: &denial_procs::System) -> Div {
        let mut cpu = self
            .reading("CPU", percent(Some(s.cpu.min(1.))), temp(s.temp_cpu))
            .child(self.history(&self.m.cpu));
        for cluster in s.cores.chunk_by(|a, b| a.max_khz == b.max_khz) {
            let hz = cluster[0]
                .max_khz
                .map(|n| format!(", {:.1} GHz", n as f32 / 1e6))
                .unwrap_or_default();
            let mut bars = div().flex().flex_none().gap(px(4.));
            for core in cluster {
                // One slim bar per core; its level is cut by the bar's shape.
                bars = bars.child(
                    div()
                        .relative()
                        .rounded_full()
                        .overflow_hidden()
                        .w(px(8.))
                        .h(px(20.))
                        .bg(control(&self.look).bare())
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .bottom_0()
                                .h(relative(core.load.clamp(0., 1.)))
                                .bg(solid(self.look.accent)),
                        ),
                );
            }
            cpu = cpu.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(GAP))
                    .child(self.label(
                        format!(
                            "{} core{}{hz}",
                            cluster.len(),
                            if cluster.len() == 1 { "" } else { "s" }
                        ),
                        13.,
                    ))
                    .child(bars),
            );
        }
        cpu
    }
    fn memory(&self, s: &denial_procs::System, inner: f32) -> Div {
        let total = s.mem_total.max(1) as f32;
        let mem = (s.mem_used as f32 / total).min(1.);
        let apps = (self.m.phone.mem as f32 / total).min(1.);
        let swap = s.swap_used as f32 / s.swap_total.max(1) as f32;
        // "Cache" starts under its part of the bar, clear of "Apps" and of
        // the island's edge.
        let cache_x = (apps * inner).clamp(100., (inner - 96.).max(100.));
        self.reading(
            "Memory",
            percent(Some(mem)),
            format!("of {}", gb(s.mem_total)),
        )
        .child(self.bar(apps, s.mem_cache as f32 / total))
        .child(
            div()
                .relative()
                .child(self.label(format!("Apps {}", gb(self.m.phone.mem)), 12.))
                .child(
                    self.label(format!("Cache {}", gb(s.mem_cache)), 12.)
                        .absolute()
                        .top_0()
                        .left(px(cache_x)),
                ),
        )
        .child(
            div()
                .h(px(2.))
                .rounded_full()
                .overflow_hidden()
                .bg(control(&self.look).bare())
                .child(
                    div()
                        .h_full()
                        .w(relative(swap.clamp(0., 1.)))
                        .bg(self.ink()),
                ),
        )
        .child(self.label(
            format!(
                "Swap {} of {}",
                // Under 0.01 GB is nothing worth a number.
                if s.swap_used < 5_000_000 {
                    "0".into()
                } else {
                    gb(s.swap_used).replace(" GB", "")
                },
                gb(s.swap_total)
            ),
            13.,
        ))
    }
    fn battery(&self, s: &denial_procs::System) -> Div {
        let Some(b) = &s.battery else {
            return self.reading("Battery", "–".into(), String::new());
        };
        let watts = b.watts.map(|w| format!("{w:.1} W")).unwrap_or_default();
        let left = if b.charging {
            "Charging".into()
        } else {
            b.time_left
                .map(|t| match (t.as_secs() / 3600, t.as_secs() / 60 % 60) {
                    (0, m) => format!("About {m} min left"),
                    (h, 0) => format!("About {h} h left"),
                    (h, m) => format!("About {h} h {m} min left"),
                })
                .unwrap_or_default()
        };
        self.reading("Battery", format!("{:.0}%", b.percent), watts)
            .child(self.ends(left, temp(b.temp)))
    }
    /// The four readings. Where the page `arrives`, its islands rise in
    /// one after another: at launch, and beside a desk's list after a tab
    /// change; the screen a tab change leaves holds still.
    pub(super) fn graphs_page(&self, inline: bool, arrives: bool) -> Div {
        let Some(s) = self.m.sample.as_ref().map(|s| &s.system) else {
            return div();
        };
        let p = &self.p;
        let edge = if p.wide { gutter() } else { content_edge() };
        let column = if inline { p.main_x } else { p.main_w };
        let inner = (column - 2. * edge).min(COLUMN) - 2. * GRAPH_PAD;
        let gpu = self
            .reading("GPU", percent(s.gpu.map(|v| v.min(1.))), String::new())
            .when(s.gpu.is_some(), |d| d.child(self.history(&self.m.gpu)));
        let place = |island: usize, reading: Div| {
            let rise = if arrives {
                self.rise_at(island)
            } else {
                moves::STILL
            };
            div()
                .w_full()
                .flex_none()
                .flex()
                .flex_col()
                .items_center()
                .relative()
                .top(px(rise.offset))
                .opacity(rise.opacity)
                .child(reading)
        };
        div().size_full().child(
            div()
                .cull_offscreen()
                .replay_scroll(|_, _, _| false)
                .id(if inline { "inline-graphs" } else { "graphs" })
                .size_full()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(island_gap()))
                .px(px(edge))
                .pt(px(p.content_top - p.top))
                .pb(px(p.pad_bottom))
                .child(place(0, self.cpu(s)))
                .child(place(1, self.memory(s, inner)))
                .child(place(2, gpu))
                .child(place(3, self.battery(s))),
        )
    }
}
