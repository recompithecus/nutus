//! Data Saver and Unrestricted data, built and hidden: they wait for
//! per-app blocking (slice 5), Simon's decision of 2026-12-22. `SHOWN`
//! puts the island at the top of Data usage, as the picked design draws
//! it; the switch then only keeps its value, and nothing blocks an app yet.
//! The Unrestricted data screen is drawn by `unrestricted_parts` and has no
//! route until then.

use denial_look_gpui::Icon;
use gpui::{Context, Div, SharedString, prelude::*};

use super::Settings;

/// Shown on the Data usage page: not until per-app blocking exists.
pub(super) const SHOWN: bool = false;

impl Settings {
    /// The Data Saver switch and the row to the apps it lets through.
    pub(super) fn saver_island(&self, live: bool, cx: &mut Context<Self>) -> Div {
        let on = self.data_usage.saver;
        let saver = self
            .row(
                "data-saver",
                Some(Icon::DataSaver),
                "Data Saver",
                Some(tr_line(
                    "Apps in the background can't use mobile data. Wi-Fi isn't affected.",
                )),
                (true, false),
            )
            .child(self.toggle(on));
        let saver = self.live(saver, live, cx, move |this, _, cx| {
            this.data_usage.saver = !on;
            cx.notify();
        });
        let allowed = self
            .data_usage
            .unrestricted
            .iter()
            .filter(|(_, on)| *on)
            .count();
        let apps = self
            .row(
                "unrestricted",
                Some(Icon::Apps),
                "Unrestricted data",
                Some(tr_line("Allowed in the background")),
                (false, true),
            )
            .child(self.value(denial_look::words::fill(
                "{count} apps",
                &[("count", &allowed.to_string())],
            )))
            .child(self.chevron());
        self.group()
            .child(saver)
            .child(self.separator(self.row_indent()))
            .child(apps)
    }

    /// Unrestricted data: what the switch means, then the allowed apps,
    /// then the others, each with its switch.
    #[allow(dead_code, reason = "routed once per-app blocking exists")]
    pub(super) fn unrestricted_parts(&self, live: bool, cx: &mut Context<Self>) -> Vec<Div> {
        let intro = self
            .body_text(
                "While Data Saver is on, these apps can still use mobile data in the background. The app you have open always can.",
                self.ink2(),
            )
            .px(gpui::px(self.row_pad()));
        let mut parts = vec![intro];
        for (title, allowed) in [("Allowed", true), ("Other apps", false)] {
            let apps: Vec<(usize, &(SharedString, bool))> = self
                .data_usage
                .unrestricted
                .iter()
                .enumerate()
                .filter(|(_, (_, on))| *on == allowed)
                .collect();
            if apps.is_empty() {
                continue;
            }
            parts.push(self.chip_row(title));
            parts.push(
                self.rows_island(apps.into_iter(), 0.0, |(ix, (name, on)), ends| {
                    let on = *on;
                    let row = self
                        .row(("app", ix), None, name.clone(), None, ends)
                        .child(self.toggle(on));
                    self.live(row, live, cx, move |this, _, cx| {
                        if let Some(app) = this.data_usage.unrestricted.get_mut(ix) {
                            app.1 = !on;
                            cx.notify();
                        }
                    })
                }),
            );
        }
        parts
    }
}

fn tr_line(text: &'static str) -> SharedString {
    denial_look::words::tr(text).to_owned().into()
}
