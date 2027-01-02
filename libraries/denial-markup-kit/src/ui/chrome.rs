//! The chrome: glass groups and their controls, placed from `plan`. Only
//! ✓ Done is filled. The selected tool has a pressed-fill pill.

use std::rc::Rc;
use std::time::{Duration, Instant};

use denial_look::{HOVER_FILL, Look, PRESSED_FILL, motion};
use denial_look_gpui::{Icon, chip, color, control_radius, glass_group, solid};
use gpui::{AnyElement, AnyView, App, Context, IntoElement, Render, SharedString, Stateful, Window, div, prelude::*, px};

use super::host::Host;
use super::editor::{Editor, Pop};
use super::icons::{Glyph, glyph};
use super::options::{self, Opt, OptItem, pill_fill};
use super::ops::StyleChange;
use crate::geom::Rect;
use crate::plan::{Axis, Group, GroupId, Item, Placed};
use crate::style::{INKS, Tool};

/// A hover hint shows after this long, with the name and the key.
const HINT_DELAY: Duration = Duration::from_millis(600);
/// An icon in a bar or a rail, as Camera's bars have them.
const ICON: f32 = 24.0;
/// ✓ Done's accent face: the one fill, a step inside the other faces.
const DONE_FACE: f32 = 40.0;
/// A labelled option's cell in a row.
pub const WIDE_OPTION: f32 = 64.0;

/// The hint under a pointer: a chip with the name and the shortcut.
struct Hint {
    text: SharedString,
    key: Option<&'static str>,
    look: Rc<Look>,
}

impl Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        chip(&self.look).child(self.text.clone()).children(self.key)
    }
}

pub fn item_name(item: Item) -> &'static str {
    match item {
        Item::Close => "Close",
        Item::Crop => "Crop",
        Item::Undo => "Undo",
        Item::Redo => "Redo",
        Item::Copy => "Copy",
        Item::Share => "Share",
        Item::Done => "Done",
        Item::More => "More",
        Item::MoreTools => "More tools",
        Item::Style => "Style",
        Item::Tool | Item::Tools => "Tools",
        Item::Pen => "Pen",
        Item::Marker => "Marker",
        Item::Arrow => "Arrow",
        Item::Box => "Box",
        Item::Text => "Text",
        Item::Redact => "Redact",
        Item::Colour => "Colour",
        Item::Size => "Size",
        Item::Label => "Label",
        Item::End => "Done editing",
        Item::Sound => "Sound",
        Item::Play => "Play",
        Item::Track | Item::Timeline | Item::TimeToggle => "Timeline",
        Item::Time => "Time",
    }
}

fn item_key(item: Item) -> Option<&'static str> {
    Some(match item {
        Item::Undo => "Ctrl+Z",
        Item::Redo => "Ctrl+Shift+Z",
        Item::Copy => "Ctrl+C",
        Item::Done => "Ctrl+Enter",
        Item::Close => "Esc",
        item => tool_of_item(item)?.key(),
    })
}

pub fn tool_of_item(item: Item) -> Option<Tool> {
    Some(match item {
        Item::Pen => Tool::Pen,
        Item::Marker => Tool::Marker,
        Item::Arrow => Tool::Arrow,
        Item::Box => Tool::Box,
        Item::Text => Tool::Text,
        Item::Redact => Tool::Redact,
        Item::Crop => Tool::Crop,
        _ => return None,
    })
}

pub fn item_glyph(item: Item) -> Glyph {
    match item {
        Item::Close => Glyph::Shared(Icon::Close),
        Item::Crop => Glyph::Crop,
        Item::Undo => Glyph::Undo,
        Item::Redo => Glyph::Redo,
        Item::Copy => Glyph::Shared(Icon::Copy),
        Item::Share => Glyph::Shared(Icon::Share),
        Item::Done | Item::End => Glyph::Shared(Icon::Read),
        Item::More | Item::MoreTools => Glyph::Shared(Icon::More),
        Item::Style => Glyph::Tune,
        Item::Tool | Item::Tools | Item::Pen => Glyph::Shared(Icon::New),
        Item::Marker => Glyph::Marker,
        Item::Arrow => Glyph::Arrow,
        Item::Box => Glyph::Box,
        Item::Text => Glyph::Text,
        Item::Redact => Glyph::Redact,
        Item::Colour => Glyph::Tune,
        Item::Size => Glyph::Size,
        Item::Label => Glyph::Label,
        Item::Sound => Glyph::Sound,
        Item::Play => Glyph::Play,
        Item::Track | Item::Time | Item::Timeline | Item::TimeToggle => Glyph::Timeline,
    }
}

pub fn tool_glyph(tool: Tool) -> Glyph {
    match tool {
        Tool::Pen => Glyph::Shared(Icon::New),
        Tool::Marker => Glyph::Marker,
        Tool::Arrow => Glyph::Arrow,
        Tool::Box => Glyph::Box,
        Tool::Text => Glyph::Text,
        Tool::Redact => Glyph::Redact,
        Tool::Crop => Glyph::Crop,
    }
}

fn place<E: Styled>(element: E, r: Rect) -> E {
    element.absolute().left(px(r.x)).top(px(r.y)).w(px(r.w)).h(px(r.h))
}

impl<H: Host> Editor<H> {
    pub fn hinted(&self, element: Stateful<gpui::Div>, text: String, key: Option<&'static str>) -> Stateful<gpui::Div> {
        let look = self.look.clone();
        let text = SharedString::from(text);
        // No hints over a sheet: the pointer that opened it still hovers.
        if self.sheet.is_some() {
            return element;
        }
        element
            .tooltip(move |_, cx: &mut App| -> AnyView { cx.new(|_| Hint { text: text.clone(), key, look: look.clone() }).into() })
            .tooltip_show_delay(HINT_DELAY)
    }

    /// The groups and their controls, in window u.
    pub fn chrome(&self, now: Instant, cx: &mut Context<Self>) -> AnyElement {
        let top = self.status_top;
        let shift = |r: Rect| Rect::new(r.x, r.y + top, r.w, r.h);
        let mut layer = div().absolute().inset_0();
        if let Some(tween) = self.chrome_in {
            layer = layer.opacity(tween.progress(now));
        }
        // While auto-redact's panel is up, the rest of the chrome is inactive
        // (Back and Cancel leave the panel); the panel takes the bottom groups.
        let panel = self.find_panel(cx);
        let mut groups = div().absolute().inset_0().when(panel.is_some(), |g| g.opacity(0.4));
        for group in &self.plan.groups {
            groups = groups.child(place(glass_group(&self.look), shift(group.rect)));
            if group.id == GroupId::Tools {
                groups = groups.children(self.travelling_pill(group, now));
            }
            if group.id == GroupId::Options {
                groups = groups.children(self.options_group(group, shift(group.rect), cx));
            }
            for placed in &group.items {
                groups = groups.child(self.item(group, placed, shift(placed.rect), now, cx));
            }
        }
        groups = groups.children(self.auto_badge(now));
        layer.child(groups).children(panel).into_any_element()
    }

    fn is_on(&self, item: Item) -> bool {
        match item {
            Item::Crop => self.crop.is_some(),
            Item::Label => self.values().label,
            item => self.pop.as_ref().is_some_and(|pop| pop.anchor == item),
        }
    }

    fn enabled(&self, item: Item) -> bool {
        match item {
            Item::Undo => self.can_undo(),
            Item::Redo => self.can_redo(),
            _ => true,
        }
    }

    fn item(&self, group: &Group, placed: &Placed, r: Rect, now: Instant, cx: &mut Context<Self>) -> AnyElement {
        let item = placed.item;
        if let Some(own) = H::item(self, placed, r, now, cx) {
            return own;
        }
        let as_tool = item.is_tool() || (item == Item::Crop && group.id == GroupId::Tools);
        if as_tool {
            return self.tool_cell(item, r, cx);
        }
        let look = &self.look;
        let own = H::item_look(self, item);
        let on = own.map_or_else(|| self.is_on(item), |(_, on, _)| on);
        let enabled = own.map_or_else(|| self.enabled(item), |(_, _, enabled)| enabled);
        let ink = solid(if on || matches!(item, Item::Tool | Item::Play) { look.palette.foreground } else { look.palette.secondary });
        let pressed = color(look.palette.foreground, PRESSED_FILL);
        let hover = color(look.palette.foreground, HOVER_FILL);
        let content: AnyElement = match item {
            Item::Done => {
                let shake = self.shake.offset(now);
                div()
                    .size(px(DONE_FACE))
                    .ml(px(shake))
                    .rounded_full()
                    .bg(solid(look.accent))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(glyph(Glyph::Shared(Icon::Read), ICON, solid(look.on_accent)))
                    .into_any_element()
            }
            Item::Tool => {
                let tool = if self.crop.is_some() { Tool::Crop } else { self.tool };
                div().flex().items_center().child(glyph(tool_glyph(tool), 22.0, ink)).child(glyph(Glyph::ChevronDown, 14.0, ink)).into_any_element()
            }
            Item::Style => self.style_glyph(),
            Item::Colour => options::swatch(look, self.values().color, false, ICON).into_any_element(),
            Item::Label => glyph(if self.values().label { Glyph::Label } else { Glyph::Plain }, ICON, ink).into_any_element(),
            item => glyph(own.map_or_else(|| item_glyph(item), |(glyph, _, _)| glyph), ICON, ink).into_any_element(),
        };
        let own_name = H::item_name(self, item);
        let name = match item {
            _ if own_name.is_some() => own_name.map_or_else(String::new, |(name, _)| name.to_owned()),
            Item::Tool => format!("Tool: {}", if self.crop.is_some() { "Crop" } else { self.tool.name() }),
            Item::Colour => format!("Colour: {}", INKS[self.values().color.min(5)].name),
            item => item_name(item).to_owned(),
        };
        // The face is round, the gutter from the group's edge; the whole
        // cell takes the tap.
        let group = item_name(item);
        let face = self.k.pill(r);
        let face = div()
            .id(("face", item as usize))
            .w(px(face.w))
            .h(px(face.h))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .when(on, |f| f.bg(pill_fill(look)))
            .when(enabled && item != Item::Done, |f| f.group_hover(group, move |f| f.bg(hover)).group_active(group, move |f| f.bg(pressed)))
            .child(content);
        let button = place(div().id(("chrome", item as usize)), r)
            .group(group)
            .flex()
            .items_center()
            .justify_center()
            .when(!enabled, |b| b.opacity(0.4))
            .when(enabled, |b| b.cursor_pointer())
            .child(face)
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.act(item, cx);
            }));
        // The popover it opened names it already, and the hint would cover it.
        if self.pop.as_ref().is_some_and(|pop| pop.anchor == item) {
            return button.into_any_element();
        }
        self.hinted(button, name, own_name.map_or_else(|| item_key(item), |(_, key)| key)).into_any_element()
    }

    /// The Style button: a swatch with a dot of the current width inside.
    fn style_glyph(&self) -> AnyElement {
        let look = &self.look;
        let v = self.values();
        match v.kind {
            Tool::Redact | Tool::Crop => glyph(tool_glyph(v.kind), ICON, solid(look.palette.secondary)).into_any_element(),
            _ => {
                let step = if v.kind == Tool::Text { v.size } else { v.width };
                let dot = [4.0, 8.0, 12.0][step.min(2)];
                let inner = if v.color == 4 { 0x000000 } else { 0xFFFFFF };
                div()
                    .size(px(26.))
                    .rounded_full()
                    .bg(solid(crate::style::ink(v.color)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(div().size(px(dot)).rounded_full().bg(solid(inner)))
                    .into_any_element()
            }
        }
    }

    /// The pill moving between two tool cells, while it moves.
    fn travelling_pill(&self, group: &Group, now: Instant) -> Option<AnyElement> {
        let (from, tween) = self.pill.filter(|(_, t)| t.running(now))?;
        let cell = |tool: Tool| group.items.iter().find(|p| tool_of_item(p.item) == Some(tool)).map(|p| self.k.pill(p.rect));
        let (a, b) = (cell(from)?, cell(self.tool)?);
        let t = denial_look::decelerate(tween.progress(now));
        let mix = |p: f32, q: f32| p + (q - p) * t;
        let r = Rect::new(mix(a.x, b.x), mix(a.y, b.y) + self.status_top, mix(a.w, b.w), mix(a.h, b.h));
        Some(place(div(), r).rounded(control_radius(&self.look)).bg(pill_fill(&self.look)).into_any_element())
    }

    /// A tool cell: its icon, and its name where the plan shows names. The
    /// selected one has the pill, the gutter from the group's edge; the
    /// whole cell takes the tap.
    fn tool_cell(&self, item: Item, r: Rect, cx: &mut Context<Self>) -> AnyElement {
        let look = &self.look;
        let on = tool_of_item(item) == Some(self.tool);
        let travelling = self.pill.is_some_and(|(_, t)| t.running(Instant::now()));
        let ink = solid(if on { look.palette.foreground } else { look.palette.secondary });
        let pill = self.k.pill(r);
        let hover = color(look.palette.foreground, HOVER_FILL);
        let pressed = color(look.palette.foreground, PRESSED_FILL);
        let group = item_name(item);
        let face = div()
            .id(("face", item as usize))
            .w(px(pill.w))
            .h(px(pill.h))
            .rounded(control_radius(look))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(options::LABEL_GAP))
            .when(on && !travelling, |f| f.bg(pill_fill(look)))
            .when(!on, |f| f.group_hover(group, move |f| f.bg(hover)).group_active(group, move |f| f.bg(pressed)))
            .child(glyph(item_glyph(item), if self.plan.labels { options::NAMED_ICON } else { ICON }, ink))
            .children(self.plan.labels.then(|| options::label(item_name(item)).text_color(ink)));
        let cell = place(div().id(("tool", item as usize)), r)
            .group(group)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .child(face)
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.act(item, cx);
            }));
        self.hinted(cell, item_name(item).to_owned(), item_key(item)).into_any_element()
    }

    /// The options group's items, fitted to its slots: cells `pad` from the
    /// group's edge, a labelled one wider in a row.
    /// The options the group shows, and whether the far-end option (the
    /// trash, or Find) had to leave it for More and Style.
    pub fn options_fit(&self, group: &Group) -> (Vec<OptItem>, bool) {
        let (pad, btn) = (self.k.pad(), self.k.btn);
        let row = group.axis == Axis::Row;
        let per_col = (((group.rect.h - 2.0 * pad) / btn).floor() as usize).max(1);
        let cap = if row { ((group.rect.w - 2.0 * pad) / btn).floor() as usize } else { group.cols.max(1) * per_col };
        options::fit(&self.values(), self.styles.aspect, group.slots == self.k.opt_full, cap, row)
    }

    fn options_group(&self, group: &Group, r: Rect, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (pad, btn) = (self.k.pad(), self.k.btn);
        let row = group.axis == Axis::Row;
        let per_col = (((r.h - 2.0 * pad) / btn).floor() as usize).max(1);
        let (list, _) = self.options_fit(group);
        let mut x = r.x + pad;
        let mut out = Vec::new();
        for (index, item) in list.iter().enumerate() {
            let w = match item.opt {
                Opt::Find if row => options::FIND_OPTION,
                _ if row && item.wide => WIDE_OPTION,
                _ => btn,
            };
            let at = if row {
                if options::at_end(item.opt) {
                    x = x.max(r.right() - pad - w);
                }
                let at = Rect::new(x, r.y + pad, w, btn);
                x += w;
                at
            } else {
                let (col, rr) = (index / per_col, index % per_col);
                let y = if options::at_end(item.opt) { r.bottom() - pad - btn } else { r.y + pad + rr as f32 * btn };
                Rect::new(r.x + pad + col as f32 * btn, y, btn, btn)
            };
            out.push(self.option_button(*item, at, ("opt", index), cx));
        }
        out
    }

    /// One option, as a button in the cell `r`: its face the gutter from
    /// the group's edge, its name under its icon where the face holds it.
    pub fn option_button(&self, item: OptItem, r: Rect, id: (&'static str, usize), cx: &mut Context<Self>) -> AnyElement {
        let look = &self.look;
        let v = self.values();
        let pressed = color(look.palette.foreground, PRESSED_FILL);
        let hover = color(look.palette.foreground, HOVER_FILL);
        let pill = item.on && !matches!(item.opt, Opt::Swatch(_));
        let face = self.k.pill(r);
        let label_w = if item.opt == Opt::Find { options::FIND_LABEL_W } else { self.k.opt_label_w };
        let named = item.wide && self.k.label_fits(face.w, label_w);
        // Find waits, inactive, while a read is under way; the chip says so.
        let waiting = item.opt == Opt::Find && v.find == super::ops::FindOpt::Reading;
        let group = SharedString::from(format!("{}-{}", id.0, id.1));
        let face = div()
            .id(("face", id.1))
            .w(px(face.w))
            .h(px(face.h))
            .flex()
            .items_center()
            .justify_center()
            .rounded(control_radius(look))
            .text_color(solid(if item.on { look.palette.foreground } else { look.palette.secondary }))
            .when(pill, |f| f.bg(pill_fill(look)))
            .when(!pill, |f| f.group_hover(group.clone(), move |f| f.bg(hover)))
            .group_active(group.clone(), move |f| f.bg(pressed))
            .child(options::content(look, &item, &v, named));
        let button = place(div().id(id), r)
            .group(group)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .when(waiting, |b| b.opacity(0.4))
            .child(face)
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.pick(item.opt, Some(r), cx);
                // A name the face could not hold is said once it is picked.
                if item.wide && !named {
                    let said = item.label(&this.values());
                    this.show_chip(said, false);
                }
            }));
        if item.opt == Opt::Colour && self.pop.as_ref().is_some_and(|pop| pop.kind == Pop::Colour) {
            return button.into_any_element();
        }
        self.hinted(button, item.label(&v), None).into_any_element()
    }

    /// An option chosen, in a group or a popover.
    pub fn pick(&mut self, opt: Opt, at: Option<Rect>, cx: &mut Context<Self>) {
        if self.find_panel_up() {
            return;
        }
        let v = self.values();
        match opt {
            Opt::Swatch(i) => self.set_style(StyleChange::Color(i), cx),
            Opt::Colour => {
                self.open_pop(Pop::Colour, Item::Colour, cx);
                if let Some(pop) = &mut self.pop {
                    pop.at = at.filter(|_| self.plan.rect_of(Item::Colour).is_none());
                }
            }
            Opt::Width(i) => self.set_style(StyleChange::Width(i), cx),
            Opt::WidthCycle => self.set_style(StyleChange::Width((v.width + 1) % 3), cx),
            Opt::Size(i) => self.set_style(StyleChange::Size(i), cx),
            Opt::Filled => self.set_style(StyleChange::Filled(!v.filled), cx),
            Opt::Label => self.set_style(StyleChange::Label(!v.label), cx),
            Opt::Mode(mode) => self.set_style(StyleChange::Mode(mode), cx),
            Opt::Strength(i) => self.set_style(StyleChange::Strength(i), cx),
            Opt::Aspect(aspect) => self.set_aspect(aspect, cx),
            Opt::Reset => self.reset_crop(cx),
            Opt::Trash => self.delete_selected(cx),
            Opt::Shows => {
                self.open_pop(Pop::Shows, Item::Style, cx);
                if let Some(pop) = &mut self.pop {
                    pop.at = at;
                }
            }
            Opt::Find => self.start_find(cx),
        }
        // A choice in Colour or Size closes it; inside Style it stays open.
        if matches!(self.pop.as_ref().map(|p| p.kind), Some(Pop::Colour | Pop::Size)) && !matches!(opt, Opt::Colour) {
            self.close_pop();
        }
        if options::at_end(opt) {
            self.close_pop();
        }
        cx.notify();
    }

    /// A chrome item tapped.
    pub fn act(&mut self, item: Item, cx: &mut Context<Self>) {
        if (self.busy && matches!(item, Item::Done | Item::Copy | Item::Share)) || self.find_panel_up() {
            return;
        }
        if H::act(self, item, cx) {
            cx.notify();
            return;
        }
        match item {
            Item::Crop => {
                if self.crop.is_some() {
                    self.exit_crop(true, cx);
                } else {
                    self.set_tool(Tool::Crop, cx);
                }
            }
            Item::Undo => self.undo(cx),
            Item::Redo => self.redo(cx),
            Item::Copy => self.copy(cx),
            Item::Share => self.open_sheet(super::sheets::Sheet::Share, cx),
            Item::Done => self.done(cx),
            Item::Close => self.close_ask(cx),
            Item::More => self.open_pop(Pop::More, item, cx),
            Item::MoreTools => self.open_pop(Pop::MoreTools, item, cx),
            Item::Style => self.open_pop(Pop::Style, item, cx),
            Item::Tool | Item::Tools => self.open_pop(Pop::ToolMenu, Item::Tool, cx),
            Item::Colour => self.open_pop(Pop::Colour, item, cx),
            Item::Size => self.open_pop(Pop::Size, item, cx),
            Item::Label => self.pick(Opt::Label, None, cx),
            Item::End => self.end_text(cx),
            tool => {
                if let Some(tool) = tool_of_item(tool) {
                    self.set_tool(tool, cx);
                }
            }
        }
        cx.notify();
    }

    pub fn open_pop(&mut self, kind: Pop, anchor: Item, cx: &mut Context<Self>) {
        if self.pop.as_ref().is_some_and(|pop| pop.kind == kind) {
            self.close_pop();
        } else {
            self.pop = Some(super::editor::PopState { kind, anchor, at: None, tween: self.look.tween(motion::OUT) });
        }
        cx.notify();
    }

    pub fn close_pop(&mut self) {
        self.pop = None;
    }
}
