use super::*;
use gpui::{PathBuilder, canvas, linear_color_stop, linear_gradient, point};
use std::collections::VecDeque;
fn temp(v: Option<f32>) -> String {
    v.map(|x| format!("{x:.0} °C"))
        .unwrap_or_else(|| "–".into())
}
impl Tasks {
    pub(super) fn spark(&self, h: &VecDeque<f32>, height: f32) -> Div {
        let history = h.clone();
        let length = self.m.settings.history();
        let ink = solid(self.look.accent);
        div().flex_1().min_w_0().h(px(height)).child(
            canvas(
                |_, _, _| {},
                move |b, _, w, _| {
                    if history.len() < 2 {
                        return;
                    }
                    let mut line = PathBuilder::stroke(px(1.7));
                    let mut fill = PathBuilder::fill();
                    for (i, &v) in history.iter().enumerate() {
                        let x = b.origin.x
                            + b.size.width
                                * (1. - (history.len() - 1 - i) as f32 / (length - 1) as f32);
                        let y =
                            b.origin.y + px(1.) + (b.size.height - px(2.)) * (1. - v.clamp(0., 1.));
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
                                linear_color_stop(ink.opacity(0.32), 0.),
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
    pub(super) fn history_panel(&self, h: &VecDeque<f32>) -> Div {
        div()
            .flex_none()
            .mt(px(6.))
            .child(div().flex().child(self.spark(h, 56.)))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(self.label(format!("{} s ago", self.m.settings.seconds), 12.))
                    .child(self.label("Now", 12.)),
            )
    }
    fn bar(&self, a: f32, b: f32) -> Div {
        div()
            .flex()
            .h(px(8.))
            .rounded_full()
            .overflow_hidden()
            .bg(control_fill(&self.look))
            .child(
                div()
                    .w(relative(a.clamp(0., 1.)))
                    .bg(solid(self.look.accent)),
            )
            .child(div().w(relative(b.clamp(0., 1.))).bg(self.dim()))
    }
    pub(super) fn meters(&self, width: f32) -> Div {
        let mut row = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(6.))
            .h(px(26.));
        let Some(s) = self.m.sample.as_ref().map(|s| &s.system) else {
            return row;
        };
        let phone = self.m.phone;
        let mem = phone.mem as f32 / s.mem_total.max(1) as f32;
        for (name, value, h) in [
            ("CPU", Some(phone.cpu), Some(&self.m.cpu)),
            ("Memory", Some(mem), None),
            ("GPU", phone.gpu, Some(&self.m.gpu)),
        ] {
            row = row.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .flex_1()
                    .child(self.label(name, 12.))
                    .when(width >= 410., |d| {
                        d.child(match h {
                            Some(h) => self.spark(h, 22.),
                            None => div().flex_1().child(self.bar(mem, 0.)),
                        })
                    })
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(if width < 410. { 13. } else { 16. }))
                            .child(percent(value)),
                    ),
            );
        }
        row
    }
    fn reading(&self, name: &'static str, value: String, extra: String) -> Div {
        island(&self.look)
            .w_full()
            .max_w(px(560.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(16.))
            .child(
                self.label(name, 12.)
                    .text_color(self.accent())
                    .font_weight(FontWeight::BOLD),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(26.))
                            .child(value),
                    )
                    .child(self.label(extra, 13.)),
            )
    }
    fn cpu(&self, s: &denial_procs::System) -> Div {
        let mut cpu = self
            .reading("CPU", percent(Some(s.cpu)), temp(s.temp_cpu))
            .child(self.history_panel(&self.m.cpu));
        for cluster in s.cores.chunk_by(|a, b| a.max_khz == b.max_khz) {
            let hz = cluster[0]
                .max_khz
                .map(|n| format!(", {:.1} GHz", n as f32 / 1e6))
                .unwrap_or_default();
            let mut bars = div().flex().gap(px(4.)).items_end();
            for core in cluster {
                bars = bars.child(
                    div()
                        .rounded_full()
                        .w(px(8.))
                        .h(px(20.))
                        .flex()
                        .items_end()
                        .bg(control_fill(&self.look))
                        .child(
                            div()
                                .rounded_full()
                                .w_full()
                                .h(relative(core.load.clamp(0., 1.)))
                                .bg(solid(self.look.accent)),
                        ),
                );
            }
            cpu = cpu.child(
                div()
                    .flex()
                    .justify_between()
                    .child(self.label(format!("{} cores{hz}", cluster.len()), 13.))
                    .child(bars),
            );
        }
        cpu
    }
    pub(super) fn graphs_page(&self, inline: bool) -> Div {
        let Some(s) = self.m.sample.as_ref().map(|s| &s.system) else {
            return div();
        };
        let total = s.mem_total.max(1) as f32;
        let mem = s.mem_used as f32 / total;
        let memory = self
            .reading(
                "Memory",
                percent(Some(mem)),
                format!("of {}", gb(s.mem_total)),
            )
            .child(self.bar(mem, s.mem_cache as f32 / total))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(self.label(format!("Apps {}", gb(self.m.phone.mem)), 13.))
                    .child(self.label(format!("Cache {}", gb(s.mem_cache)), 13.)),
            )
            .child(self.hairline(0.))
            .child(self.label(
                format!("Swap {} of {}", gb(s.swap_used), gb(s.swap_total)),
                13.,
            ));
        let gpu = self
            .reading("GPU", percent(s.gpu), String::new())
            .when(s.gpu.is_some(), |d| {
                d.child(self.history_panel(&self.m.gpu))
            });
        let battery = if let Some(b) = &s.battery {
            let watts = b.watts.map(|w| format!("{w:.1} W")).unwrap_or_default();
            let left = if b.charging {
                "Charging".into()
            } else {
                b.time_left
                    .map(|t| {
                        format!(
                            "about {} h {} min left",
                            t.as_secs() / 3600,
                            t.as_secs() / 60 % 60
                        )
                    })
                    .unwrap_or_default()
            };
            self.reading("Battery", format!("{:.0}%", b.percent), watts)
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .child(self.label(left, 13.))
                        .child(self.label(temp(b.temp), 13.)),
                )
        } else {
            self.reading("Battery", "–".into(), String::new())
        };
        let p = &self.p;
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
                .gap(px(ISLAND_GAP))
                .px(px(if p.wide { INSET } else { CONTENT_EDGE }))
                .pt(px(p.content_top - p.top))
                .pb(px(p.pad_bottom))
                .child(self.cpu(s))
                .child(memory)
                .child(gpu)
                .child(battery),
        )
    }
}
