//! Pieces every screen of Phone is built from: avatars, buttons, long
//! presses, rows of section islands, blocking states, the action group under
//! a lifted island, the top group's rows, and the sheet that asks first.

use std::time::Instant;

use denial_contacts::dialable;
pub use denial_look::mobile::ROW_AVATAR;
use denial_look::mobile::touch_size;
use denial_look::theme::LabelPlace;
use denial_look::words::tr;
use denial_look::{Look, gutter, lerp_rgb, motion, on, palette};
pub use denial_look_gpui::Segment;
use denial_look_gpui::parts::{
    GroupRow, Name, Plate, Row, action, flow_shadow, glyph_in_row, ink_on, inset, mark_ink, menu,
    named_group, plate, row, secondary, secondary_ground, switch_on, text,
    weight,
};
use denial_look_gpui::{
    Grounded, Icon, chip, chip_ground, color, control, control_radius, glass_group, icon, island,
    modal_layer, modal_sheet, pressed_fill, pressed_on, solid, trusted,
};
use gpui::{
    AnyElement, Context, Div, ElementId, FontWeight, HitboxBehavior, LongPressEvent, MouseButton,
    ObjectFit, SharedString, Stateful, TouchPhase, Window, canvas, div, img, prelude::*, px,
};

use crate::data::{self, Direction};
use crate::people::People;
use crate::stage::{Layer, Motion};

/// Size of an icon in a button.
pub const ICON: f32 = 22.0;
/// Size of an icon in a chip or beside a row's detail.
pub const SMALL_ICON: f32 = 14.0;
/// A row's padding from its island's edge.
pub const ROW_PAD: f32 = 16.0;
/// Between a row's avatar and its text.
pub const ROW_GAP: f32 = 12.0;

/// A row of a section island, as Denial draws it.
pub const ROW: Row = Row {
    inset: ROW_PAD,
    inset_y: 10.0,
    gap: ROW_GAP,
    divider: ROW_PAD + ROW_AVATAR + ROW_GAP,
};
/// One that holds a name alone.
pub const LOW_ROW: Row = Row {
    inset_y: 8.0,
    ..ROW
};

/// What a button looks like.
#[derive(Clone, Copy)]
pub enum Fill {
    /// No fill until pressed: in a glass group or the action group.
    Clear,
    /// Clear, for an action that destroys something: it reads in the error
    /// colour.
    Danger,
    /// Clear, in the accent text colour, for an inline add/action row.
    Link,
    /// The control fill inside an island or group: the foreground, faint.
    Control,
    /// The button that starts what the screen is for.
    Accent,
    /// Beside it, the one that leaves things as they are.
    Secondary,
    Destructive,
    /// The green of placing and answering a call.
    Call,
}

/// What a button shows.
#[derive(Clone, Copy)]
pub enum Face {
    Icon(Icon),
    Label(&'static str),
    Both(Icon, &'static str),
}

/// What stands for a call that went `direction`.
pub fn direction_icon(direction: Direction) -> Icon {
    match direction {
        Direction::Outgoing => Icon::Outgoing,
        Direction::Incoming => Icon::Incoming,
        Direction::Missed | Direction::Declined => Icon::Missed,
    }
}

/// A part of Phone that draws screens: Calls, or the Messages it holds.
pub trait Pieces: Sized + 'static {
    fn look(&self) -> &Look;

    fn people(&self) -> &People;

    /// How far the rest of the screen is dimmed behind an overlay, 0 to 1.
    fn dim(&self, now: Instant) -> f32;

    /// Closes the overlay, if one is open.
    fn dismiss(&mut self, cx: &mut Context<Self>);

    /// Undoes the innermost state, as the top group's back button does.
    fn go_up(&mut self, window: &mut Window, cx: &mut Context<Self>);

    /// Contact `contact`'s photo, else initials on their colour, bare on the
    /// frost; for a number no one has, `number`'s.
    fn avatar(&self, contact: Option<usize>, number: &str, diameter: f32) -> Div {
        let circle = div().flex_none().size(px(diameter));
        if let Some(photo) = contact.and_then(|index| self.people().photo(index)) {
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
                let contact = &self.people().all()[index];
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
            .font_weight(weight(self.look(), FontWeight::SEMIBOLD))
            .text_color(solid(on(fill)))
            .child(data::initials(name))
    }

    /// Shows the press on `element`, drawn with `fill`.
    fn press(&self, element: Stateful<Div>, fill: Fill) -> Stateful<Div> {
        let look = self.look();
        let pressed = match (self.fill(fill), fill) {
            (Some(fill), _) => pressed_on(look, fill),
            (None, Fill::Control) => control(look).lit(pressed_fill(look)),
            (None, Fill::Secondary) => secondary_ground(look).lit(pressed_fill(look)),
            (None, _) => pressed_fill(look),
        };
        element.cursor_pointer().active(move |s| s.bg(pressed))
    }

    /// The opaque colour of `fill`; none for a clear button or a control,
    /// which takes the tint of the island or group under it.
    fn fill(&self, fill: Fill) -> Option<u32> {
        match fill {
            Fill::Clear | Fill::Danger | Fill::Link | Fill::Control | Fill::Secondary => None,
            Fill::Accent => Some(action(self.look())),
            Fill::Destructive => Some(palette::DESTRUCTIVE),
            Fill::Call => Some(palette::CALL),
        }
    }

    /// A button inside an island or group.
    fn button(
        &self,
        id: impl Into<gpui::ElementId>,
        face: Face,
        fill: Fill,
        live: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        let look = self.look();
        let ink = match (self.fill(fill), fill) {
            (Some(fill), _) => solid(ink_on(look, fill)),
            (None, Fill::Danger) => solid(look.palette.error),
            (None, Fill::Link) => mark_ink(look),
            (None, Fill::Secondary) => solid(secondary(look).1),
            (None, Fill::Control) => solid(control(look).reads(look.palette.foreground)),
            (None, _) => solid(look.palette.foreground),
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
            .rounded(control_radius(look))
            .font_weight(weight(look, FontWeight::SEMIBOLD))
            .text_color(ink)
            .children(glyph.map(|glyph| icon(glyph, px(ICON), ink)))
            .children(label);
        if label.is_some() {
            button = button.px(px(18.));
        }
        if let Some(fill) = self.fill(fill) {
            button = button.bg(solid(fill));
        } else if matches!(fill, Fill::Control) {
            button = button.grounded(control(look));
        } else if matches!(fill, Fill::Secondary) {
            button = button.bg(secondary(look).0);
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
    fn round(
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
            .shadow(flow_shadow(self.look()))
    }

    /// Runs `action` on a long press of `element`, or on a right click with
    /// a mouse. The press claims the touch: it ends in no tap and scrolls
    /// nothing.
    fn long_press(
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

    /// The action group under a lifted island, fading in with the dim.
    fn action_group(&self, now: Instant, buttons: Vec<Stateful<Div>>) -> Div {
        div().pt(px(gutter())).opacity(self.dim(now)).child(
            menu(self.look())
                .flex()
                .flex_wrap()
                .gap(px(4.))
                .p(px(4.))
                .children(buttons),
        )
    }

    /// One row's share of a section island, smoke or the opaque `fill`: the
    /// section's name over the first row, a separator from the text column
    /// between rows. `lift` raises it off the frost.
    fn segment(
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
        group.draw(self.look(), &ROW, row)
    }

    /// An island around `content`, under its section's name. `clear` is what
    /// the content lacks over itself where the name is not in the island.
    fn named(&self, name: &'static str, clear: f32, content: impl IntoElement) -> Div {
        let clear = match self.look().theme.parts.label.place {
            LabelPlace::Inside => 0.0,
            LabelPlace::Above => clear,
        };
        let content = div().pt(px(clear)).child(content);
        named_group(self.look(), &ROW, name, island(self.look()), content)
    }

    /// The press of a row in a segment, its corners matching the island's.
    fn segment_row(&self, id: impl Into<gpui::ElementId>, segment: Segment) -> Stateful<Div> {
        row(self.look(), &ROW, id, segment)
    }

    /// The one island of a state that blocks the whole screen, with its
    /// action.
    fn state_island(
        &self,
        glyph: Icon,
        title: &'static str,
        body: &'static str,
        action: Option<AnyElement>,
    ) -> Div {
        island(self.look())
            .flex()
            .flex_col()
            .items_start()
            .gap(px(9.))
            .px(inset(self.look(), 21.))
            .pt(inset(self.look(), 24.))
            .pb(inset(self.look(), 20.))
            .child(plate(self.look(), self.tile(46.0, ICON), |size, ink| {
                icon(glyph, size, ink)
            }))
            .child(
                div()
                    .text_size(text(self.look(), 20.))
                    .font_weight(weight(self.look(), FontWeight::SEMIBOLD))
                    .line_height(gpui::relative(1.2))
                    .child(title),
            )
            .child(
                div()
                    .text_color(solid(self.look().palette.secondary))
                    .child(body),
            )
            .children(action.map(|action| div().pt(px(6.)).child(action)))
    }

    /// The tile under a leading glyph, `size` wide.
    fn tile(&self, size: f32, glyph: f32) -> Plate {
        Plate {
            size,
            radius: Some(control_radius(self.look())),
            glyph,
            ink: solid(self.look().palette.foreground),
            telling: false,
        }
    }

    /// The row inside a top group.
    fn top_row(&self) -> Div {
        div()
            .size_full()
            .flex()
            .items_center()
            .gap(px(8.))
            .pl(px(4.))
            .pr(px(4.))
    }

    fn title(&self, title: impl Into<SharedString>) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(text(self.look(), 20.))
            .font_weight(weight(self.look(), FontWeight::SEMIBOLD))
            .child(title.into())
    }

    /// A top group of a screen under another: Back, then its title.
    fn titled_top(
        &self,
        title: impl Into<SharedString>,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Div {
        self.top_row()
            .child(self.back_button(layer, cx))
            .child(self.title(title))
    }

    /// A button at a row's end.
    fn row_button(
        &self,
        id: impl Into<gpui::ElementId>,
        face: Face,
        fill: Fill,
        live: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        glyph_in_row(self.look(), self.button(id, face, fill, live, cx, action))
    }

    /// A round glass group holding one button, such as the tabs' menu.
    fn round_group(&self, button: Stateful<Div>, diameter: f32) -> Div {
        glass_group(self.look())
            .flex_none()
            .size(px(diameter))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .child(button.size(px(diameter - 8.)).rounded_full())
    }

    fn back_button(&self, layer: Layer, cx: &mut Context<Self>) -> Stateful<Div> {
        self.button(
            "back",
            Face::Icon(Icon::Back),
            Fill::Clear,
            layer.live(),
            cx,
            |this, window, cx| this.go_up(window, cx),
        )
    }

    /// A chip that says what blocks something, with its icon; an error reads
    /// in the error colour.
    fn reason_chip(&self, glyph: Icon, text: impl Into<SharedString>, error: bool) -> Div {
        let on = chip_ground(self.look()).look(self.look());
        let ink = if error {
            on.palette.error
        } else {
            on.palette.foreground
        };
        chip(self.look())
            .text_color(solid(ink))
            .child(icon(glyph, px(SMALL_ICON), solid(ink)))
            .child(text.into())
    }

    /// A switch, sliding to where it is.
    fn toggle(&self, id: impl Into<ElementId>, on: bool) -> AnyElement {
        let track_off = control(self.look()).bare();
        let (accent, on_accent) = switch_on(self.look());
        let off_knob = control(self.look()).reads(self.look().palette.secondary);
        denial_look_gpui::motion::eased(id, self.look(), on, move |t| {
            let track = if t > 0.01 {
                track_off.blend(color(accent, t))
            } else {
                track_off
            };
            let knob = lerp_rgb(off_knob, on_accent, t);
            div()
                .w(px(45.))
                .h(px(26.))
                .relative()
                .rounded_full()
                .bg(track)
                .child(
                    div()
                        .absolute()
                        .top(px(3.))
                        .left(px(3.0 + 19.0 * t))
                        .size(px(20.))
                        .rounded_full()
                        .bg(solid(knob)),
                )
        })
    }

    /// What asks before something that cannot be undone, or adds a lot: the question, what
    /// follows from it, Cancel, and the button that does it.
    fn question(
        &self,
        (title, consequence): (SharedString, SharedString),
        (glyph, action): (Icon, &'static str),
        cx: &mut Context<Self>,
        confirmed: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Div {
        let fill = match glyph {
            Icon::BuiltIn(&Icon::Plus) => Fill::Accent,
            _ => Fill::Destructive,
        };
        // Where it was on its own island, a gutter in from the sheet's sides.
        div()
            .flex()
            .flex_col()
            .gap(px(7.))
            .px(inset(self.look(), 20.))
            .pt(inset(self.look(), 21.))
            .pb(inset(self.look(), 16.))
            .child(
                div()
                    .text_size(text(self.look(), 20.))
                    .font_weight(weight(self.look(), FontWeight::SEMIBOLD))
                    .child(title),
            )
            .child(
                div()
                    .text_color(solid(self.look().palette.secondary))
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
                        fill,
                        true,
                        cx,
                        confirmed,
                    )),
            )
    }

    /// A question over everything: a sheet on the window's edge, the whole
    /// width, running on under the gesture zone and the keyboard while what
    /// it shows stays `inset` lp above the edge, on a clear layer that takes
    /// the touches around it, so the tap that closes it never also presses
    /// what is under the finger. The screen under it dims itself. `appear`
    /// is how far it is up, 0 to 1; it takes taps while `live`.
    fn confirm_layer(
        &self,
        appear: f32,
        inset: f32,
        live: bool,
        question: Div,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        modal_layer(0.0)
            .id("confirm-layer")
            .flex()
            .flex_col()
            .justify_end()
            .when(live, |layer| {
                layer.on_click(cx.listener(|this, _, _, cx| this.dismiss(cx)))
            })
            .child(
                trusted(self.look(), cx, modal_sheet(self.look()))
                    .id("confirm-sheet")
                    .relative()
                    .top(px(motion::BOTTOM_TRAVEL * (1.0 - appear)))
                    .opacity(appear)
                    .px(px(gutter()))
                    .pb(px(inset))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(question),
            )
    }
}

/// Places a content island as `motion` says. It scrolls under the groups,
/// the gesture zone and the keyboard as it is, never faded.
pub fn place(element: impl IntoElement, motion: Motion) -> Div {
    div()
        .relative()
        .top(px(motion.offset))
        .opacity(motion.opacity)
        .child(element)
}
