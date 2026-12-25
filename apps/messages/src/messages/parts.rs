//! Pieces every screen is built from: avatars, buttons, long presses, the
//! placing of content islands, section chips, blocking states, the action
//! group under a lifted island and the delete or block dialog.

use denial_look::words::{fill, tr};
use std::time::Instant;

use denial_look::mobile::{AVATAR, touch_size};
use denial_look::{gutter, on, palette};
use denial_look_gpui::parts::{Plate, action, ink_on, inset, menu, plate, secondary, secondary_ground, text, weight};
use denial_look_gpui::{Icon, Grounded, control, control_radius, icon, island, solid};
use gpui::{
    Context, Div, FontWeight, HitboxBehavior, LongPressEvent, MouseButton, ObjectFit, Stateful,
    TouchPhase, Window, canvas, div, img, prelude::*, px,
};

use super::{Confirm, Held, Messages, Motion};
use crate::data;

/// Size of an icon in a button.
pub(super) const ICON: f32 = 22.0;
/// Size of an icon in a chip.
pub(super) const CHIP_ICON: f32 = 14.0;

/// What a button looks like.
#[derive(Clone, Copy)]
pub(super) enum Fill {
    /// No fill until pressed: in a glass group or the action group.
    Clear,
    /// Clear, for an action that destroys something: it reads in the error
    /// colour.
    Danger,
    /// The control fill inside an island or group: the foreground, faint.
    Control,
    /// The button that starts what the screen is for.
    Action,
    /// Beside it, the one that leaves things as they are.
    Secondary,
    Destructive,
}

/// What a button shows.
#[derive(Clone, Copy)]
pub(super) enum Face {
    Icon(Icon),
    Label(&'static str),
    Both(Icon, &'static str),
}

impl Messages {
    /// The contact's photo, else initials on the peer's colour, bare on the
    /// frost.
    pub(super) fn avatar(&self, peer: &str, diameter: f32) -> Div {
        let circle = div().flex_none().size(px(diameter));
        if let Some(photo) = self.people.photo(peer) {
            return circle.child(
                img(photo)
                    .size_full()
                    .rounded_full()
                    .object_fit(ObjectFit::Cover),
            );
        }
        let fill = palette::avatar(peer);
        circle
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(solid(fill))
            .text_size(px(diameter * 0.36))
            .font_weight(weight(&self.look, FontWeight::SEMIBOLD))
            .text_color(solid(on(fill)))
            .child(data::initials(self.people.name(peer)))
    }

    /// Shows the press on `element`, drawn with `fill`.
    pub(super) fn press(&self, element: Stateful<Div>, fill: Fill) -> Stateful<Div> {
        let pressed = match self.fill(fill) {
            Some(fill) => denial_look_gpui::pressed_on(&self.look, fill),
            None => {
                let own = denial_look_gpui::pressed_fill(&self.look);
                match fill {
                    Fill::Control => control(&self.look).lit(own),
                    Fill::Secondary => secondary_ground(&self.look).lit(own),
                    _ => own,
                }
            }
        };
        element.cursor_pointer().active(move |s| s.bg(pressed))
    }

    /// The opaque colour of `fill`; none for a clear button or a control,
    /// which takes the tint of the island or group under it.
    fn fill(&self, fill: Fill) -> Option<u32> {
        match fill {
            Fill::Clear | Fill::Danger | Fill::Control | Fill::Secondary => None,
            Fill::Action => Some(action(&self.look)),
            Fill::Destructive => Some(palette::DESTRUCTIVE),
        }
    }

    /// A button inside an island or group.
    pub(super) fn button(
        &self,
        id: impl Into<gpui::ElementId>,
        face: Face,
        fill: Fill,
        live: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        let ink = match (self.fill(fill), fill) {
            (Some(fill), _) => ink_on(&self.look, fill),
            (None, Fill::Danger) => self.look.palette.error,
            (None, Fill::Secondary) => secondary(&self.look).1,
            (None, Fill::Control) => control(&self.look).reads(self.look.palette.foreground),
            (None, _) => self.look.palette.foreground,
        };
        let (glyph, label) = match face {
            Face::Icon(glyph) => (Some(glyph), None),
            Face::Label(label) => (None, Some(label)),
            Face::Both(glyph, label) => (Some(glyph), Some(label)),
        };
        let id = id.into();
        let name = id.clone();
        let mut button = div()
            .id(id)
            .debug_selector(move || format!("button-{name}"))
            .flex_none()
            .h(px(touch_size()))
            .min_w(px(touch_size()))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .rounded(control_radius(&self.look))
            .font_weight(weight(&self.look, FontWeight::SEMIBOLD))
            .text_color(solid(ink))
            .children(glyph.map(|glyph| icon(glyph, px(ICON), solid(ink))))
            .children(label);
        if label.is_some() {
            button = button.px(px(18.));
        }
        if let Some(fill) = self.fill(fill) {
            button = button.bg(solid(fill));
        } else if matches!(fill, Fill::Control) {
            button = button.grounded(control(&self.look));
        } else if matches!(fill, Fill::Secondary) {
            button = button.bg(secondary(&self.look).0);
        }
        if live {
            button = self
                .press(button, fill)
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    action(this, window, cx)
                }));
        }
        button
    }

    /// Lifts `held` on a long press, or on a right click with a mouse.
    pub(super) fn holdable(
        &self,
        element: Stateful<Div>,
        held: Held,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let view = cx.weak_entity();
        let clicked = held.clone();
        element
            .relative()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, _, cx| this.hold(clicked.clone(), cx)),
            )
            .child(
                canvas(
                    |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                    move |_, hitbox, window, _| {
                        window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
                            if phase.bubble()
                                && event.phase == TouchPhase::Started
                                && hitbox.is_hovered(window)
                            {
                                // Claims the touch: it ends in no tap and
                                // scrolls nothing.
                                window.prevent_default();
                                cx.stop_propagation();
                                let held = held.clone();
                                let _ = view.update(cx, |this, cx| this.hold(held, cx));
                            }
                        });
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
    }

    /// The overlay's lift, 0 to 1, when it is `held`.
    pub(super) fn lift(&self, held: &Held, now: Instant) -> Option<f32> {
        match self.overlay.shown() {
            Some(super::Overlay::Held(shown)) if shown == held => Some(self.overlay.progress(now)),
            _ => None,
        }
    }

    /// The action group under a lifted island, fading in with the dim.
    pub(super) fn action_group(&self, now: Instant, buttons: Vec<Stateful<Div>>) -> Div {
        div().pt(px(gutter())).opacity(self.dim(now)).child(
            menu(&self.look)
                .flex()
                .flex_wrap()
                .gap(px(4.))
                .p(px(4.))
                .children(buttons),
        )
    }

    /// A section chip over a list of avatars and islands, in line with the
    /// islands.
    pub(super) fn section(&self, label: impl Into<gpui::SharedString>) -> Div {
        div()
            .pt(px(10.))
            .pl(px(AVATAR) + px(gutter()))
            .flex()
            .child(denial_look_gpui::chip(&self.look).child(label.into()))
    }

    /// A chip that says what blocks something, with its icon; an error reads
    /// in the error colour.
    pub(super) fn reason_chip(
        &self,
        glyph: Icon,
        text: impl Into<gpui::SharedString>,
        error: bool,
    ) -> Div {
        let ink = if error {
            self.look.palette.error
        } else {
            self.look.palette.foreground
        };
        denial_look_gpui::chip(&self.look)
            .text_color(solid(ink))
            .child(icon(glyph, px(CHIP_ICON), solid(ink)))
            .child(text.into())
    }

    /// The one island of a state that blocks the whole screen, with its
    /// action.
    pub(super) fn state_island(
        &self,
        glyph: Icon,
        title: &'static str,
        body: &'static str,
        action: Option<Stateful<Div>>,
    ) -> Div {
        island(&self.look)
            .flex()
            .flex_col()
            .items_start()
            .gap(px(9.))
            .px(inset(&self.look, 21.))
            .pt(inset(&self.look, 24.))
            .pb(inset(&self.look, 20.))
            .child(plate(&self.look, self.tile(46.0, ICON), |size, ink| icon(glyph, size, ink)))
            .child(
                div()
                    .text_size(text(&self.look, 20.))
                    .font_weight(weight(&self.look, FontWeight::SEMIBOLD))
                    .line_height(gpui::relative(1.2))
                    .child(title),
            )
            .child(
                div()
                    .text_color(solid(self.look.palette.secondary))
                    .child(body),
            )
            .children(action.map(|action| div().pt(px(6.)).child(action)))
    }

    /// The tile under a leading glyph, `size` wide.
    pub(super) fn tile(&self, size: f32, glyph: f32) -> Plate {
        Plate {
            size,
            radius: Some(control_radius(&self.look)),
            glyph,
            ink: solid(self.look.palette.foreground),
            telling: false,
        }
    }

    /// The dialog that asks before something that cannot be undone, in the
    /// bottom zone.
    pub(super) fn dialog(&self, confirm: &Confirm, cx: &mut Context<Self>) -> Div {
        let (title, consequence, action, glyph) = match confirm {
            Confirm::DeleteMessage(id) => {
                let peer = self.message_peer(*id).unwrap_or_default();
                (
                    tr("Delete this message?").to_string(),
                    fill(
                        "It is removed from this phone. {name} keeps their copy.",
                        &[("name", &self.people.name(&peer))],
                    ),
                    tr("Delete"),
                    Icon::BuiltIn(&Icon::Delete),
                )
            }
            Confirm::DeleteConversation(_) => (
                tr("Delete this conversation?").to_string(),
                tr("Its messages are removed from this phone.").to_string(),
                tr("Delete"),
                Icon::BuiltIn(&Icon::Delete),
            ),
            Confirm::Block(peer) => (
                fill("Block {name}?", &[("name", &self.people.name(peer))]),
                tr("Their messages go to Blocked messages in settings, without a notification.")
                    .to_string(),
                tr("Block"),
                Icon::BuiltIn(&Icon::Block),
            ),
        };
        let shown = confirm.clone();
        // Where it was on its own island, a gutter in from the sheet's sides.
        div()
            .flex()
            .flex_col()
            .gap(px(7.))
            .px(inset(&self.look, 20.))
            .pt(inset(&self.look, 21.))
            .pb(inset(&self.look, 16.))
            .child(
                div()
                    .text_size(text(&self.look, 20.))
                    .font_weight(weight(&self.look, FontWeight::SEMIBOLD))
                    .child(title),
            )
            .child(
                div()
                    .text_color(solid(self.look.palette.secondary))
                    .child(consequence),
            )
            .child(
                div()
                    .pt(px(9.))
                    .flex()
                    .justify_end()
                    .gap(px(gutter()))
                    .child(self.button(
                        "cancel",
                        Face::Label(tr("Cancel")),
                        Fill::Secondary,
                        true,
                        cx,
                        |this, _, cx| this.dismiss(cx),
                    ))
                    .child(self.button(
                        "confirm",
                        Face::Both(glyph, action),
                        Fill::Destructive,
                        true,
                        cx,
                        move |this, _, cx| this.confirmed(shown.clone(), cx),
                    )),
            )
    }

    /// The peer a message is with, or from, in the blocked folder.
    pub(super) fn message_peer(&self, id: u64) -> Option<String> {
        self.conversations
            .iter()
            .find(|c| c.messages.iter().any(|m| m.id == id))
            .map(|c| c.peer.clone())
            .or_else(|| {
                self.blocked_messages
                    .iter()
                    .find(|row| row.0 == id)
                    .map(|row| row.1.clone())
            })
    }
}

/// Places a content island as `motion` says. It scrolls under the groups,
/// the gesture zone and the keyboard as it is, never faded.
pub(super) fn place(element: impl IntoElement, motion: Motion) -> Div {
    div()
        .relative()
        .top(px(motion.offset))
        .opacity(motion.opacity)
        .child(element)
}
