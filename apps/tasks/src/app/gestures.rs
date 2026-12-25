//! Touch on the rows and on the sheet. The finger is direct: what it holds
//! is set from it, never chased by a spring; springs take over at release,
//! with the finger's speed (LIQUID_MOTION.md, principle 5).
use super::moves::rubber;
use super::*;
use denial_look::springs;
use gpui::{TouchDragEvent, TouchPhase, canvas};

/// A release faster than this is taken as this fast, lp a second.
const FASTEST: f32 = 3000.;

pub(super) struct Drag {
    key: Key,
    at: Instant,
    x: f32,
    y: f32,
    moved: bool,
    /// The finger's speed along the row, lp a second, and its last sample.
    speed: f32,
    seen: (Instant, f32),
}
impl Tasks {
    /// The row over its swipe action. The action is the accent's: red is
    /// only for the confirm button of what cannot be undone (denial-look
    /// `palette::DESTRUCTIVE`), and the confirm follows where it is needed.
    pub(super) fn swipe(&self, i: usize, row: Button, k: &Key, cx: &mut Cx) -> Div {
        // Under the finger; let go and on its spring; or at rest, revealed.
        let offset = match (&self.drag, &self.moves.swipe) {
            (Some(d), _) if &d.key == k => d.x,
            // BOUNCY passes its end a little and comes back.
            (_, Some((key, at))) if key == k => at.value(),
            _ if self.reveal.as_ref() == Some(k) => self.reveal_distance(),
            _ => 0.,
        };
        // The action comes up as the row nears its reveal.
        let shown = ((offset / self.reveal_distance().max(1.) - 0.6) / 0.4).clamp(0., 1.);
        let key = k.clone();
        let available = self.m.group(k).is_none_or(|g| {
            !g.targets.is_empty()
                && (g.unit.is_some() || matches!(g.kind, Kind::App | Kind::Android))
        });
        let mut outer = div().relative().overflow_hidden();
        if offset > 0. {
            outer = outer.child(
                self.filled(("close", i), Fill::Accent, cx, move |v, _, cx| {
                    if available {
                        v.ask(key.clone(), false)
                    } else {
                        v.open(key.clone(), cx)
                    }
                })
                .absolute()
                .top(px(gutter()))
                .bottom(px(gutter()))
                .right(px(gutter()))
                .h_auto()
                .min_w(px(96.))
                .opacity(shown)
                .child(if available { "Close" } else { "Details" }),
            );
        }
        // The row slides as one opaque piece: its action shows only where
        // the row has left.
        outer
            .child(
                row.left(px(-offset))
                    .when(offset > 0., |row| row.bg(ui::island_fill(&self.look))),
            )
            .child(self.sensor(Some(k.clone()), cx))
    }
    // After claiming a touch its row may scroll out of the virtual list. Keep
    // tracking from the root, independent of where the start hitbox is now.
    pub(super) fn drag_tracker(&self, cx: &Cx) -> impl IntoElement + use<> {
        let view = cx.weak_entity();
        canvas(
            |_, _, _| {},
            move |_, _, w, _| {
                w.on_mouse_event(move |event: &TouchDragEvent, phase, _, cx| {
                    if phase.bubble() && event.phase != TouchPhase::Started {
                        let _ = view.update(cx, |v, cx| {
                            let x = f32::from(event.start_position.x - event.position.x);
                            let y = f32::from(event.position.y - event.start_position.y);
                            v.update_drag(x, y, event.phase, cx);
                        });
                    }
                });
            },
        )
        .absolute()
        .inset_0()
    }
    pub(super) fn sensor(&self, key: Option<Key>, cx: &Cx) -> impl IntoElement + use<> {
        let view = cx.weak_entity();
        canvas(
            |bounds, w, _| w.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
            move |_, hit, w, _| {
                w.on_mouse_event(move |event: &TouchDragEvent, phase, w, cx| {
                    if !phase.bubble() || !hit.is_hovered(w) {
                        return;
                    }
                    let _ = view.update(cx, |v, cx| {
                        let y = f32::from(event.position.y - event.start_position.y);
                        if let Some(k) = &key {
                            if event.phase == TouchPhase::Started {
                                let start = f32::from(event.start_position.x);
                                let guard =
                                    v.m.settings.edge as f32 / (w.zoom() * v.compositor_scale);
                                v.m.touched = Some(Instant::now());
                                if start < guard || start > v.p.w - guard || v.reveal.is_some() {
                                    return;
                                }
                                w.prevent_default();
                                v.begin(k.clone(), cx);
                            }
                        } else {
                            if event.phase == TouchPhase::Started {
                                w.prevent_default();
                            }
                            let now = Instant::now();
                            let (look, far) = (&v.look, v.p.h * sheets::SHEET / 4.);
                            // Past a quarter of the sheet, or flung, it
                            // closes; else it springs back.
                            let close = v.sheet.update(cx, |layer, cx| {
                                cx.notify();
                                match event.phase {
                                    TouchPhase::Ended => layer.motion.release(look, far, now),
                                    TouchPhase::Cancelled => {
                                        layer.motion.release(look, f32::MAX, now)
                                    }
                                    _ => {
                                        layer.motion.drag(y.max(0.), now);
                                        false
                                    }
                                }
                            });
                            if close {
                                v.close_detail(cx);
                            }
                        }
                    });
                });
            },
        )
        .absolute()
        .inset_0()
    }
    pub(super) fn begin(&mut self, key: Key, cx: &mut Cx) {
        let at = Instant::now();
        self.drag = Some(Drag {
            key,
            at,
            x: 0.,
            y: 0.,
            moved: false,
            speed: 0.,
            seen: (at, 0.),
        });
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(400))
                .await;
            let _ = this.update(cx, |v, cx| {
                if let Some(d) = &v.drag
                    && d.at == at
                    && !d.moved
                {
                    // The row lifts, the rest dims, its actions come up.
                    let key = d.key.clone();
                    v.drag = None;
                    v.lift(key);
                    cx.notify();
                }
            });
        })
        .detach();
    }
    pub(super) fn reveal_distance(&self) -> f32 {
        (self.p.row_width() * self.m.settings.reveal())
            .max(122.)
            .min(self.p.row_width())
    }
    pub(super) fn update_drag(&mut self, x: f32, y: f32, phase: TouchPhase, cx: &mut Cx) {
        let reveal = self.reveal_distance();
        let now = Instant::now();
        let liquid = self.liquid;
        let Some(d) = &mut self.drag else { return };
        let width = self.p.row_width();
        let k = d.key.clone();
        let ordinary = self.m.group(&k).is_some_and(|g| {
            matches!(g.kind, Kind::App | Kind::Android)
                && !g.facts.korri
                && g.unit.is_none()
                && !g.targets.is_empty()
        });
        let previous = d.x;
        let mut scrolled = false;
        let swipe = x > y.abs() && matches!(k, Key::Group(_));
        d.moved |= x.abs().max(y.abs()) > 6.;
        if swipe {
            // A row that only shows its action stretches past it like rubber
            // (LIQUID_MOTION.md, principle 5), or stops there with Liquid
            // animations off. An app's row goes as far as the finger.
            let end = if ordinary { width } else { reveal };
            d.x = match x - end {
                past if past <= 0. => x,
                past if liquid => end + rubber(past),
                _ => end,
            };
            let (at, last) = d.seen;
            let dt = now.saturating_duration_since(at).as_secs_f32();
            if dt > 0. {
                d.speed = 0.6 * d.speed + 0.4 * (x - last) / dt;
            }
            d.seen = (now, x);
        } else if d.moved {
            let old = self.list.logical_scroll_top();
            self.list.scroll_by(px(d.y - y));
            let new = self.list.logical_scroll_top();
            scrolled = old.item_ix != new.item_ix || old.offset_in_item != new.offset_in_item;
            d.x = 0.;
        }
        d.y = y;
        let (offset, speed) = (d.x, d.speed.clamp(-FASTEST, FASTEST));
        if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled) {
            self.drag = None;
            self.m.touched = Some(Instant::now());
            let before = self.visible();
            if phase == TouchPhase::Ended && swipe && x >= self.m.settings.reveal() * width {
                if ordinary && x >= self.m.settings.commit() * width {
                    if self.m.needs_auth(&k) {
                        self.ask(k.clone(), false);
                    } else if let Some(r) = self.request(&k, false) {
                        self.dispatch(r);
                    }
                } else {
                    self.reveal = Some(k.clone());
                }
            }
            // The spring takes over, with the finger's speed: to the
            // reveal, or back to rest. A close sends the row back too.
            if offset != 0. {
                let mut at = self.look.spring(springs::BOUNCY, offset).pixels();
                at.kick(speed, now);
                let to = if self.reveal.as_ref() == Some(&k) {
                    reveal
                } else {
                    0.
                };
                at.set_target(to, now);
                self.moves.swipe = Some((k, at));
            }
            if previous == 0. && !scrolled && before == self.visible() {
                return;
            }
        } else if previous == offset && !scrolled {
            return;
        }
        cx.notify();
    }
}
