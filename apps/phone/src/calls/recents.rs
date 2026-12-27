//! The tab bar, the tabs' menu, and Recents: the call log in day islands,
//! Today, Yesterday and Earlier, each with its label inside.

use denial_look::words::tr;
use std::time::Instant;

use denial_contacts::dialable;
use denial_look::gutter;
use denial_look::mobile::{content_edge, group_height};
use denial_look_gpui::parts::{self, Name, detail_ink, menu, text};
use denial_look_gpui::{Icon, icon, solid};
use gpui::{AnyElement, Context, Div, Window, div, list, prelude::*, px};

use super::parts::{Face, Fill, Pieces, ROW_AVATAR, SMALL_ICON, Segment, direction_icon, place};
use super::{Calls, Confirm, Held, Layer, Overlay, Screen};
use crate::data::{self, Direction};

/// The tabs, left to right.
const TABS: [(Screen, Icon, &str); 4] = [
    (Screen::Recents, Icon::Recent, "Recents"),
    (Screen::Messages, Icon::Message, "Messages"),
    (Screen::Contacts, Icon::Person, "Contacts"),
    (Screen::Keypad, Icon::Keypad, "Keypad"),
];

/// What `tab` is remembered as.
pub(super) fn tab_name(tab: &Screen) -> &'static str {
    let named = TABS.iter().find(|(screen, ..)| screen == tab);
    named.map_or("", |(.., name)| name)
}

/// The tab remembered as `name`, Recents when there is none.
pub(super) fn tab_named(name: &str) -> Screen {
    let named = TABS.into_iter().find(|(.., known)| *known == name);
    named.map_or(Screen::Recents, |(screen, ..)| screen)
}

/// The day island a call lists in, in list order.
#[derive(Clone, Copy, PartialEq)]
enum Day {
    Today,
    Yesterday,
    Earlier,
}

impl Day {
    fn of(time: i64, now: i64) -> Self {
        match data::days_ago(time, now) {
            ..=0 => Day::Today,
            1 => Day::Yesterday,
            _ => Day::Earlier,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Day::Today => tr("Today"),
            Day::Yesterday => tr("Yesterday"),
            Day::Earlier => tr("Earlier"),
        }
    }
}

impl Calls {
    /// The call log, newest first, with a state in its place when it is
    /// empty.
    pub(super) fn recents_list(
        &self,
        layer: Layer,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.log.is_empty() {
            let island = self.state_island(
                Icon::Phone,
                tr("No calls yet"),
                tr("Calls you make and get show here."),
                Some(
                    self.button(
                        "open-keypad",
                        Face::Both(Icon::Keypad, tr("Open the keypad")),
                        Fill::Accent,
                        layer.live(),
                        cx,
                        |this, window, cx| this.open(Screen::Keypad, window, cx),
                    )
                    .into_any_element(),
                ),
            );
            return div()
                .px(px(content_edge()))
                .pt(px(self.screen_top()))
                .child(place(island, self.item_motion(layer, 0, false, now)))
                .into_any_element();
        }
        let first = self.recents.logical_scroll_top().item_ix;
        let bottom = self.bottom_padding(&Screen::Recents, now);
        list(
            self.recents.clone(),
            cx.processor(move |this, ix: usize, _, cx| {
                let count = this.log.len();
                let Some(call) = this.log.get(ix) else {
                    return div().into_any_element();
                };
                let today = data::now();
                let day = |ix: usize| Day::of(this.log[ix].time, today);
                let segment = Segment::of(ix, count, day);
                let label = segment.first.then(|| Name::at(ix, day(ix).label()));
                let lift = this.lift(&Held::Call(call.id), now);
                let motion = this.item_motion(layer, ix.saturating_sub(first), lift.is_some(), now);
                place(
                    div()
                        .px(px(content_edge()))
                        .when(ix == 0, |item| item.pt(px(this.first_item_top())))
                        .when(ix + 1 == count, |item| item.pb(px(bottom)))
                        .child(this.recent_row(ix, segment, label, layer, lift, now, cx)),
                    motion,
                )
                .into_any_element()
            }),
        )
        .size_full()
        .into_any_element()
    }

    /// Call `ix` of the log as a row of its day island: who, what happened
    /// and when, and a button that calls back. Tapped, it opens whom it was
    /// with; held, it lifts and its actions show under it.
    #[allow(clippy::too_many_arguments)]
    fn recent_row(
        &self,
        ix: usize,
        segment: Segment,
        label: Option<Name>,
        layer: Layer,
        lift: Option<f32>,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> Div {
        let call = &self.log[ix];
        let palette = &self.look.palette;
        let missed = call.direction == Direction::Missed;
        let ink = if missed {
            solid(palette.error)
        } else {
            detail_ink(&self.look)
        };
        let glyph = direction_icon(call.direction);
        let mut detail = vec![call.direction.label().to_owned()];
        detail.extend(
            self.people
                .kind(&call.number)
                .map(|kind| tr(kind.label()).to_owned()),
        );
        if call.talked > 0 {
            detail.push(data::length(call.talked));
        }
        let contact = self.people.find(&call.number);
        let (id, number) = (call.id, call.number.clone());
        let live = layer.live();
        let dial = number.clone();
        let mut row = self
            .segment_row(("call", id as usize), segment)
            .child(self.avatar(contact, &number, ROW_AVATAR))
            .child(
                self.row_text(
                    self.people.name(&number).to_owned(),
                    missed.then_some(palette.error),
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .child(icon(glyph, px(SMALL_ICON), ink))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(detail.join(" · ")),
                        ),
                ),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(text(&self.look, 12.))
                    .text_color(detail_ink(&self.look))
                    .child(data::list_time(call.time, data::now())),
            )
            .child(self.row_button(
                ("dial", id as usize),
                Face::Icon(Icon::Phone),
                Fill::Clear,
                live,
                cx,
                move |this, window, cx| this.dial(dial.clone(), window, cx),
            ));
        if live {
            let who = self.who(&number);
            row = row.on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                if this.overlay.is_some() {
                    return this.dismiss(cx);
                }
                this.open(Screen::Person(who.clone()), window, cx);
            }));
            row = self.holdable(row, Held::Call(id), cx);
        }
        div()
            .child(self.segment(segment, label, None, lift, row))
            .children(lift.map(|_| self.call_actions(id, &number, now, cx)))
    }

    /// The actions under a held call: Call, Message, Add contact (for unknown
    /// numbers), Copy the number, and Delete it from the log.
    fn call_actions(&self, id: u64, number: &str, now: Instant, cx: &mut Context<Self>) -> Div {
        let (dial, write, copy) = (number.to_owned(), number.to_owned(), number.to_owned());
        let mut buttons = vec![
            self.button(
                "call",
                Face::Both(Icon::Phone, tr("Call")),
                Fill::Clear,
                true,
                cx,
                move |this, window, cx| this.dial(dial.clone(), window, cx),
            ),
            self.button(
                "message",
                Face::Both(Icon::Message, tr("Message")),
                Fill::Clear,
                true,
                cx,
                move |this, window, cx| this.message(&write, window, cx),
            ),
        ];
        if self.people.find(number).is_none() && dialable(number).is_some() {
            let save = number.to_owned();
            buttons.push(self.button(
                "add-contact",
                Face::Both(Icon::Plus, tr("Add contact")),
                Fill::Clear,
                true,
                cx,
                move |this, window, cx| {
                    this.overlay = None;
                    this.new_contact(Some(save.clone()), window, cx);
                },
            ));
        }
        buttons.push(self.button(
            "copy",
            Face::Both(Icon::Copy, tr("Copy")),
            Fill::Clear,
            true,
            cx,
            move |this, _, cx| this.copy(copy.clone(), tr("Number copied"), cx),
        ));
        buttons.push(self.button(
            "delete",
            Face::Both(Icon::Delete, tr("Delete")),
            Fill::Danger,
            true,
            cx,
            move |this, _, cx| this.show(Overlay::Confirm(Confirm::DeleteCall(id)), cx),
        ));
        self.action_group(now, buttons)
    }

    /// The tab bar, anchored at the bottom, the mark of the shown tab
    /// sliding along as the tabs do.
    pub(super) fn tab_bar(&self, shown: &Screen, layer: Layer, cx: &mut Context<Self>) -> Div {
        let live = layer.live();
        let tabs = TABS.into_iter().map(|(_, glyph, name)| parts::Tab {
            name: tr(name).into(),
            glyph: Box::new(move |ink| icon(glyph, px(parts::TAB_ICON), ink).into_any_element()),
            badge: None,
        });
        let shown_tab = parts::Shown {
            sliding: self.tab_indicator.value(),
            chosen: TABS.iter().position(|(screen, ..)| screen == shown),
            window: None,
        };
        parts::tab_bar(&self.look, shown_tab, tabs.collect(), |tab, ix| {
            let (screen, _, name) = TABS[ix].clone();
            let tab = tab.id(name);
            if !live || *shown == screen {
                return tab;
            }
            tab.cursor_pointer()
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.open(screen.clone(), window, cx)
                }))
        })
        .w_full()
    }

    /// The tabs' menu button, round, at the top on the right.
    pub(super) fn menu_button(&self, live: bool, cx: &mut Context<Self>) -> Div {
        let button = self.button(
            "menu",
            Face::Icon(Icon::More),
            Fill::Clear,
            live,
            cx,
            |this, _, cx| this.show(Overlay::Menu, cx),
        );
        self.round_group(button, group_height())
    }

    /// The menu under the top group: New contact, Import/Export contacts,
    /// copying the SIM's contacts to the phone, and
    /// showing or hiding the samples.
    pub(super) fn menu(&self, now: Instant, cx: &mut Context<Self>) -> Option<Div> {
        if !matches!(self.overlay, Some((Overlay::Menu, _))) {
            return None;
        }
        let shown = self.samples_shown.on();
        let has_saved = self.has_saved_contacts();
        let item = |id: &'static str,
                    face: Face,
                    cx: &mut Context<Self>,
                    action: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            self.button(id, face, Fill::Clear, true, cx, action)
                .justify_start()
        };
        let mut group = menu(&self.look)
            .flex()
            .flex_col()
            .items_stretch()
            .p(px(4.))
            .child(item(
                "menu-new-contact",
                Face::Both(Icon::Plus, tr("New contact")),
                cx,
                |this, window, cx| {
                    this.overlay = None;
                    this.new_contact(None, window, cx);
                },
            ))
            .child(item(
                "menu-import-contacts",
                Face::Both(Icon::Update, tr("Import contacts")),
                cx,
                |this, _, cx| this.import_contacts(cx),
            ));
        if has_saved {
            group = group.child(item(
                "menu-export-contacts",
                Face::Both(Icon::Share, tr("Export contacts")),
                cx,
                |this, _, cx| this.export_contacts(cx),
            ));
        }
        if self
            .sim_contacts
            .as_ref()
            .is_some_and(|sim| !sim.is_empty())
        {
            group = group.child(item(
                "menu-copy-sim",
                Face::Both(Icon::Sim, tr("Copy SIM contacts to phone")),
                cx,
                |this, _, cx| {
                    let contacts = this.sim_contacts.clone().unwrap_or_default();
                    this.copy_to_phone(contacts, cx)
                },
            ));
        }
        group = group.child(item(
            "samples",
            Face::Both(
                Icon::Person,
                if shown {
                    tr("Hide samples")
                } else {
                    tr("Show samples")
                },
            ),
            cx,
            |this, _, cx| {
                this.overlay = None;
                let shown = this.samples_shown.on();
                this.show_samples(!shown, cx);
            },
        ));
        Some(
            div()
                .absolute()
                .top(
                    px(self.status_top + gutter() * 2. - self.top_away.away()) + px(group_height()),
                )
                .right(px(gutter()))
                .opacity(self.dim(now))
                .child(group),
        )
    }
}
