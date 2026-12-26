//! What comes up over the screens to say or ask one thing: the notice and
//! the confirmation.
use super::*;

/// A short word about what just happened. On a phone it is a chip over the
/// tab bar that leaves by itself; on a desk it is a line in the footer, and
/// an error stays there until it is dismissed.
#[derive(Clone, PartialEq)]
pub(super) struct Notice {
    pub text: String,
    pub error: bool,
    at: Instant,
    timed: bool,
}
impl Notice {
    pub fn info(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            error: false,
            at: Instant::now(),
            timed: false,
        }
    }
    pub fn error(text: impl Into<String>) -> Self {
        Self {
            error: true,
            ..Self::info(text)
        }
    }
}

/// A notice's chip fading in, and out again when its time is up.
pub(super) struct Fade {
    /// Which notice: when it came.
    at: Instant,
    shown: denial_look::Tween,
    leaving: Option<denial_look::Tween>,
}
impl Fade {
    fn opacity(&self, now: Instant) -> f32 {
        let come = denial_look::ease_out_cubic(self.shown.progress(now));
        let gone = self.leaving.map_or(0., |leaving| {
            denial_look::ease_out_cubic(leaving.progress(now))
        });
        come * (1. - gone)
    }
    fn running(&self, now: Instant) -> bool {
        self.shown.running(now) || self.leaving.is_some_and(|leaving| leaving.running(now))
    }
}

impl Tasks {
    /// Starts the clock of a notice: it fades in over `CHIP_FADE`; one that
    /// leaves by itself stays `motion::NOTICE`, fades out and goes. A
    /// newer notice has its own clock.
    pub(super) fn time_notice(&mut self, cx: &mut Cx) {
        let stays = self.p.footer > 0.;
        let still = self.still();
        let Some(notice) = self.notice.as_mut() else {
            self.fade = None;
            return;
        };
        if notice.timed {
            return;
        }
        notice.timed = true;
        let at = notice.at;
        self.fade = Some(Fade {
            at,
            shown: self.look.tween(if still { 0 } else { motion::CHIP_FADE }),
            leaving: None,
        });
        // A desk's error stays for Dismiss; a still holds for its shot.
        if (stays && notice.error) || still {
            return;
        }
        let fade =
            Duration::from_secs_f32(motion::CHIP_FADE as f32 * self.look.duration_scale / 1000.);
        cx.spawn(async move |this, cx| {
            let wait = fade + Duration::from_millis(motion::NOTICE);
            cx.background_executor().timer(wait).await;
            // Only the layer over the page draws the fade.
            let _ = this.update(cx, |v, cx| {
                let look = &v.look;
                if let Some(fade) = v.fade.as_mut().filter(|fade| fade.at == at) {
                    fade.leaving = Some(look.tween(motion::CHIP_FADE));
                    v.live.update(cx, |_, cx| cx.notify());
                }
            });
            cx.background_executor().timer(fade).await;
            let _ = this.update(cx, |v, cx| {
                if v.notice.as_ref().is_some_and(|n| n.at == at) {
                    v.notice = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }
    pub(super) fn notice_moving(&self, now: Instant) -> bool {
        self.fade.as_ref().is_some_and(|fade| fade.running(now))
    }
    /// The notice where the shape puts it. Phone: a chip (denial-look-gpui
    /// `chip`: one short line, never the secondary colour; an error in the
    /// error colour with its glyph), centred, the gutter above the tab bar.
    /// Desk: a glass group across the footer.
    pub(super) fn notice_layer(&self, now: Instant, cx: &mut Cx) -> Option<Div> {
        let notice = self.notice.as_ref()?;
        let p = &self.p;
        // The bar across the footer has the chip's tint.
        let on = ui::chip_ground(&self.look).look(&self.look);
        let error = solid(on.palette.error);
        // Chips only fade (MOBILE_APP_MATERIALS.md, Motion).
        let shown = self.fade.as_ref().map_or(1., |fade| fade.opacity(now));
        if p.footer > 0. {
            return Some(
                ui::glass_group(&self.look)
                    .absolute()
                    .left(px(content_edge()))
                    .right(px(content_edge()))
                    .bottom(px(gutter()))
                    .h(px(p.footer - 2. * gutter()))
                    .opacity(shown)
                    .flex()
                    .items_center()
                    .gap(px(GAP))
                    .pl(px(16.))
                    .pr(px(2.))
                    .child(if notice.error {
                        icon(Icon::Alert, px(18.), error)
                    } else {
                        icon(Icon::Info, px(18.), solid(on.palette.secondary))
                    })
                    .child(
                        self.text(notice.text.clone(), 14.)
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    )
                    .child(
                        self.button("dismiss-notice", cx, |v, _, _| v.notice = None)
                            .size(px(36.))
                            .child(icon(Icon::Close, px(18.), self.ink())),
                    ),
            );
        }
        // Never wider than the content: a long message ends in "…" rather
        // than past both edges.
        let chip = ui::chip(&self.look)
            .id("notice")
            .min_w_0()
            .max_w_full()
            .px(px(12.))
            .py(px(6.))
            .line_height(px(line(CHIP_TEXT)))
            .cursor_pointer()
            .when(notice.error, |chip| {
                chip.text_color(error)
                    .child(icon(Icon::Alert, px(14.), error))
            })
            .child(div().min_w_0().truncate().child(notice.text.clone()))
            .on_click(cx.listener(|v, _, _, cx| {
                v.notice = None;
                cx.notify();
            }));
        Some(
            div()
                .absolute()
                .left(px(content_edge()))
                .right(px(content_edge()))
                .bottom(px(p.h - p.bars + gutter()))
                .flex()
                .justify_center()
                .opacity(shown)
                .child(chip),
        )
    }
    /// The confirmation, as Messages' `confirm_sheet` and its `dialog`: a
    /// modal sheet on the window's edge, the whole width (beside Settings'
    /// list on a desk), its dialog a gutter in from the sheet's sides; the
    /// consequence, who it runs as, and a named destructive verb.
    /// It rises from the edge as Messages' and Settings' sheets do: `DIM`,
    /// decelerating, `BOTTOM_TRAVEL` up, while the screen dims.
    pub(super) fn confirm_layer(&self, r: &Request, now: Instant, cx: &mut Cx) -> Button {
        let rise = Moves::sheet(self.moves.confirm.as_ref(), now);
        let req = r.clone();
        let wide = self.p.wide;
        let title = match r.action {
            Action::EndGame(_) => format!("End the {} session?", r.name),
            Action::Nice(t, n) => format!("Set PID {} nice to {n}?", t.pid),
            _ => format!("{} {}?", r.verb, r.name),
        };
        let buttons = div()
            .pt(px(9.))
            .flex()
            .justify_end()
            .flex_wrap()
            .gap(px(gutter()))
            .child(
                self.filled("cancel", Fill::Control, cx, |v, _, _| v.confirm = None)
                    .child("Cancel"),
            )
            .child(
                self.filled("execute", Fill::Destructive, cx, move |v, _, _| {
                    v.dispatch(req.clone())
                })
                .child(r.verb),
            );
        let dialog = div()
            .flex()
            .flex_col()
            .gap(px(7.))
            .px(px(20.))
            .pt(px(21.))
            .pb(px(16.))
            .child(self.text(title, 20.).font_weight(FontWeight::BOLD))
            .child(self.text(r.consequence, 14.))
            .when(r.action.needs_auth(self.m.uid), |d| {
                d.child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(self.line_icon(Icon::Lock, 16., line(14.), self.dim()))
                        .child(
                            self.label(
                                if r.user.is_empty() {
                                    "It runs as another user. Denial asks for your password first."
                                        .to_owned()
                                } else {
                                    format!(
                                        "It runs as {}. Denial asks for your password first.",
                                        r.user
                                    )
                                },
                                14.,
                            )
                            .flex_1()
                            .min_w_0(),
                        ),
                )
            })
            .child(buttons);
        // What the sheet shows stays above the gesture zone, the keys
        // (`mobile::bottom_inset`) or a desk's footer.
        let under = (self.keyboard + gutter()).max(self.p.zone).max(gutter());
        ui::modal_layer(motion::DIM_ALPHA * rise.opacity)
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
                ui::trusted(&self.look, cx, ui::modal_sheet(&self.look))
                    .relative()
                    .top(px(rise.offset))
                    .opacity(rise.opacity)
                    .cull_offscreen()
                    .replay_scroll(|_, _, _| false)
                    .id("dialog")
                    .max_h(px(self.p.h))
                    .overflow_y_scroll()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .px(px(gutter()))
                    .pb(px(under))
                    .child(dialog),
            )
    }
}
