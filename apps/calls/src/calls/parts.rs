//! Pieces every screen is built from, as Messages has them: avatars,
//! buttons, long presses, rows of section islands, blocking states, the
//! action group under a lifted island, the top group's rows and the dialog.

use denial_look::words::tr;
use std::time::Instant;

use denial_contacts::dialable;
pub(super) use denial_look::mobile::ROW_AVATAR;
use denial_look::mobile::touch_size;
use denial_look::{gutter, motion, on, palette};
use denial_look_gpui::parts::{
    GroupRow, Name, Plate, Row, action, detail_ink, flow_shadow, glyph_in_row, inset, mark_ink, ink_on, line_gap, menu, plate, row, secondary, secondary_ground, text, weight,
};
use denial_look_gpui::{
    Icon, Grounded, control, control_radius, glass_group, icon, island, solid,
};
use gpui::{
    Context, Div, FontWeight, HighlightStyle, HitboxBehavior, LongPressEvent, MouseButton,
    ObjectFit, SharedString, Stateful, TouchPhase, Window, canvas, div, img, prelude::*, px,
};

use super::{Back, Calls, Confirm, Held, Layer, Motion};
use crate::data;

/// Size of an icon in a button.
pub(super) const ICON: f32 = 22.0;
/// Size of an icon in a chip or beside a row's detail.
pub(super) const SMALL_ICON: f32 = 14.0;
/// A row's padding from its island's edge.
pub(super) const ROW_PAD: f32 = 16.0;
/// Between a row's avatar and its text.
pub(super) const ROW_GAP: f32 = 12.0;
/// A row of a section island, as Denial draws it.
pub(super) const ROW: Row = Row {
    inset: ROW_PAD,
    inset_y: 10.0,
    gap: ROW_GAP,
    divider: ROW_PAD + ROW_AVATAR + ROW_GAP,
};
/// One that holds a name alone.
pub(super) const LOW_ROW: Row = Row {
    inset_y: 8.0,
    ..ROW
};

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
    /// The green of placing and answering a call.
    Call,
}

/// What a button shows.
#[derive(Clone, Copy)]
pub(super) enum Face {
    Icon(Icon),
    Label(&'static str),
    Both(Icon, &'static str),
}

pub(super) use denial_look_gpui::Segment;

impl Calls {
    /// Contact `contact`'s photo, else initials on their colour, bare on the
    /// frost; for a number no one has, `number`'s.
    pub(super) fn avatar(&self, contact: Option<usize>, number: &str, diameter: f32) -> Div {
        let circle = div().flex_none().size(px(diameter));
        if let Some(photo) = contact.and_then(|index| self.people.photo(index)) {
            return circle.child(
                img(photo)
                    .size_full()
                    .rounded_full()
                    .object_fit(ObjectFit::Cover),
            );
        }
        // Coloured by number as Messages colours its conversations, so a
        // person looks the same in both.
        let (name, key) = match contact {
            Some(index) => {
                let contact = &self.people.all()[index];
                let first = contact
                    .phones
                    .first()
                    .and_then(|phone| dialable(&phone.number));
                (
                    contact.name.as_str(),
                    first.unwrap_or_else(|| contact.name.clone()),
                )
            }
            None => (
                number,
                dialable(number).unwrap_or_else(|| number.to_owned()),
            ),
        };
        let fill = palette::avatar(&key);
        circle
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(solid(fill))
            .text_size(px(diameter * 0.36))
            .font_weight(weight(&self.look, FontWeight::SEMIBOLD))
            .text_color(solid(on(fill)))
            .child(data::initials(name))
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
    pub(super) fn fill(&self, fill: Fill) -> Option<u32> {
        match fill {
            Fill::Clear | Fill::Danger | Fill::Control | Fill::Secondary => None,
            Fill::Action => Some(action(&self.look)),
            Fill::Destructive => Some(palette::DESTRUCTIVE),
            Fill::Call => Some(palette::CALL),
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

    /// A round island of `diameter` in `fill`, such as Call, Answer and
    /// End, with the floating shadow.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn round(
        &self,
        id: &'static str,
        glyph: Icon,
        fill: Fill,
        diameter: f32,
        live: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        self.button(id, Face::Icon(glyph), fill, live, cx, action)
            .size(px(diameter))
            .rounded_full()
            .shadow(flow_shadow(&self.look))
    }

    /// Runs `action` on a long press of `element`, or on a right click with
    /// a mouse. The press claims the touch: it ends in no tap and scrolls
    /// nothing.
    pub(super) fn long_press(
        &self,
        element: Stateful<Div>,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Context<Self>) + Clone + 'static,
    ) -> Stateful<Div> {
        let view = cx.weak_entity();
        let clicked = action.clone();
        element
            .relative()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    clicked(this, cx)
                }),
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
                                window.prevent_default();
                                cx.stop_propagation();
                                let action = action.clone();
                                let _ = view.update(cx, |this, cx| action(this, cx));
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

    /// Lifts `held` on a long press.
    pub(super) fn holdable(
        &self,
        element: Stateful<Div>,
        held: Held,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.long_press(element, cx, move |this, cx| this.hold(held.clone(), cx))
    }

    /// The overlay's lift, 0 to 1, when it is `held`.
    pub(super) fn lift(&self, held: &Held, now: Instant) -> Option<f32> {
        match &self.overlay {
            Some((super::Overlay::Held(shown), lift)) if shown == held => Some(
                denial_look::ease_out_cubic(lift.segment(0, motion::LIFT).progress(now)),
            ),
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

    /// One row's share of a section island, smoke or the opaque `fill`: the
    /// label over the first row, a separator from the text column between
    /// rows. `lift` raises it off the frost.
    pub(super) fn segment(
        &self,
        segment: Segment,
        name: Option<Name>,
        fill: Option<u32>,
        lift: Option<f32>,
        row: impl IntoElement,
    ) -> Div {
        let group = GroupRow {
            segment,
            name,
            fill: fill.map(solid),
            lift,
        };
        group.draw(&self.look, &ROW, row)
    }

    /// What marks the part of a name or number that matched.
    pub(super) fn mark_style(&self) -> HighlightStyle {
        HighlightStyle {
            color: Some(mark_ink(&self.look)),
            font_weight: Some(FontWeight::BOLD),
            ..Default::default()
        }
    }


    /// The press of a row in a segment, its corners matching the island's.
    pub(super) fn segment_row(
        &self,
        id: impl Into<gpui::ElementId>,
        segment: Segment,
    ) -> Stateful<Div> {
        row(&self.look, &ROW, id, segment)
    }

    /// A row's two lines of text: `title`, and under it `detail` in the
    /// secondary colour, `title_ink` when given.
    pub(super) fn row_text(
        &self,
        title: impl IntoElement,
        title_ink: Option<u32>,
        detail: impl IntoElement,
    ) -> Div {
        let palette = &self.look.palette;
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(line_gap(&self.look, 2.))
            .child(
                div()
                    .truncate()
                    .text_size(text(&self.look, 16.))
                    .font_weight(weight(&self.look, FontWeight::SEMIBOLD))
                    .text_color(solid(title_ink.unwrap_or(palette.foreground)))
                    .child(title),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .min_w_0()
                    .text_size(text(&self.look, 14.))
                    .text_color(detail_ink(&self.look))
                    .child(detail),
            )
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
            Confirm::DeleteCall(_) => (
                tr("Delete this call?"),
                tr("It is removed from Recents on this phone."),
                tr("Delete"),
                Icon::BuiltIn(&Icon::Delete),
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

    /// The row inside a top group.
    pub(super) fn top_row(&self) -> Div {
        div()
            .size_full()
            .flex()
            .items_center()
            .gap(px(8.))
            .pl(px(4.))
            .pr(px(4.))
    }

    pub(super) fn title(&self, title: impl Into<SharedString>) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(text(&self.look, 20.))
            .font_weight(weight(&self.look, FontWeight::SEMIBOLD))
            .child(title.into())
    }

    /// A top group of a screen under another: Back, then its title.
    pub(super) fn titled_top(
        &self,
        title: impl Into<SharedString>,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Div {
        self.top_row()
            .child(self.back_button(layer, cx))
            .child(self.title(title))
    }

    /// A round glass group holding one button, such as the tabs' menu.
    /// A button at a row's end.
    pub(super) fn row_button(
        &self,
        id: impl Into<gpui::ElementId>,
        face: Face,
        fill: Fill,
        live: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        glyph_in_row(&self.look, self.button(id, face, fill, live, cx, action))
    }

    pub(super) fn round_group(&self, button: Stateful<Div>, diameter: f32) -> Div {
        glass_group(&self.look)
            .flex_none()
            .size(px(diameter))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .child(button.size(px(diameter - 8.)).rounded_full())
    }

    pub(super) fn back_button(&self, layer: Layer, cx: &mut Context<Self>) -> Stateful<Div> {
        self.button(
            "back",
            Face::Icon(Icon::Back),
            Fill::Clear,
            layer.live(),
            cx,
            |this, window, cx| this.back(&Back, window, cx),
        )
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
