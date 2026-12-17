use super::*;
use gpui::{TouchDragEvent, TouchPhase, canvas};

pub(super) struct Drag {
    key: Key,
    at: Instant,
    x: f32,
    y: f32,
    moved: bool,
}
impl Tasks {
    /// The row over its swipe action. The action is the accent's: red is
    /// only for the confirm button of what cannot be undone (denial-look
    /// `palette::DESTRUCTIVE`), and the confirm follows where it is needed.
    pub(super) fn swipe(&self, i: usize, row: Button, k: &Key, cx: &mut Cx) -> Div {
        let offset = if self.reveal.as_ref() == Some(k) {
            self.reveal_distance()
        } else {
            self.drag
                .as_ref()
                .filter(|d| &d.key == k)
                .map_or(0., |d| d.x)
        };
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
                .top(px(INSET))
                .bottom(px(INSET))
                .right(px(INSET))
                .h_auto()
                .min_w(px(96.))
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
                            let end =
                                matches!(event.phase, TouchPhase::Ended | TouchPhase::Cancelled);
                            if event.phase == TouchPhase::Ended && y > v.p.h * 0.85 / 4. {
                                v.detail = None;
                                cx.notify();
                            }
                            let y = if end { 0. } else { y.max(0.) };
                            v.sheet.update(cx, |s, cx| {
                                if s.y != y {
                                    s.y = y;
                                    cx.notify();
                                }
                            });
                        }
                    });
                });
            },
        )
        .absolute()
        .inset_0()
    }
    fn begin(&mut self, key: Key, cx: &mut Cx) {
        let at = Instant::now();
        self.drag = Some(Drag {
            key,
            at,
            x: 0.,
            y: 0.,
            moved: false,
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
                    v.menu = Some(Menu::Actions(d.key.clone()));
                    v.drag = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn reveal_distance(&self) -> f32 {
        (self.p.row_width() * self.m.settings.reveal())
            .max(122.)
            .min(self.p.row_width())
    }
    fn update_drag(&mut self, x: f32, y: f32, phase: TouchPhase, cx: &mut Cx) {
        let reveal = self.reveal_distance();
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
            d.x = x.min(if ordinary { width } else { reveal });
        } else if d.moved {
            let old = self.list.logical_scroll_top();
            self.list.scroll_by(px(d.y - y));
            let new = self.list.logical_scroll_top();
            scrolled = old.item_ix != new.item_ix || old.offset_in_item != new.offset_in_item;
            d.x = 0.;
        }
        d.y = y;
        let offset = d.x;
        if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled) {
            self.drag = None;
            self.m.touched = Some(Instant::now());
            let before = self.visible();
            if phase == TouchPhase::Ended && swipe && x >= self.m.settings.reveal() * width {
                if ordinary && x >= self.m.settings.commit() * width {
                    if self.m.needs_auth(&k) {
                        self.ask(k, false);
                    } else if let Some(r) = self.request(&k, false) {
                        self.dispatch(r);
                    }
                } else {
                    self.reveal = Some(k);
                }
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
