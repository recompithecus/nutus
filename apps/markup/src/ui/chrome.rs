//! The chrome: glass groups and their controls, placed from `plan`. Only
//! ✓ Done is filled. The selected tool has a pressed-fill pill.

use std::time::{Duration, Instant};

use denial_look::{HOVER_FILL, motion};
use denial_look_gpui::{Icon, color, glass_group, solid};
use gpui::{AnyElement, AnyView, App, Context, FontWeight, IntoElement, Render, SharedString, Stateful, Window, div, prelude::*, px};

use super::editor::{Editor, Pop};
use super::icons::{Glyph, glyph};
use super::options::{self, Opt, OptItem, pill_fill};
use super::ops::StyleChange;
use crate::geom::Rect;
use crate::plan::{Axis, Group, GroupId, Item, Placed};
use crate::style::{INKS, Tool};

/// A hover hint shows after this long, with the name and the key.
const HINT_DELAY: Duration = Duration::from_millis(600);

/// The hint under a pointer: a chip with the name and the shortcut.
struct Hint {
    text: SharedString,
    key: Option<&'static str>,
    /// Foreground, secondary, chip fill, edge.
    inks: [gpui::Hsla; 4],
}

impl Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let [foreground, secondary, fill, edge] = self.inks;
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(9.))
            .py(px(3.))
            .rounded_full()
            .bg(fill)
            .border(px(denial_look::floating::EDGE_WIDTH))
            .border_color(edge)
            .text_size(px(denial_look::mobile::CHIP_TEXT))
            .text_color(foreground)
            .whitespace_nowrap()
            .child(self.text.clone())
            .children(self.key.map(|key| div().text_color(secondary).child(key)))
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

/// A tool cell's face, where its pill sits: at most 64 u wide in a bar.
fn pill_rect(cell: Rect, row: bool) -> Rect {
    let w = if row { (cell.w - 4.0).min(64.0) } else { cell.w };
    let h = cell.h.min(48.0);
    Rect::new(cell.x + (cell.w - w) / 2.0, cell.y + (cell.h - h) / 2.0, w, h)
}

fn place<E: Styled>(element: E, r: Rect) -> E {
    element.absolute().left(px(r.x)).top(px(r.y)).w(px(r.w)).h(px(r.h))
}

impl Editor {
    fn hinted(&self, element: Stateful<gpui::Div>, text: String, key: Option<&'static str>) -> Stateful<gpui::Div> {
        let p = &self.look.palette;
        let inks = [solid(p.foreground), solid(p.secondary), color(p.glass, self.look.chip_alpha()), color(p.foreground, p.edge_alpha)];
        let text = SharedString::from(text);
        // No hints over a sheet: the pointer that opened it still hovers.
        if self.sheet.is_some() {
            return element;
        }
        element
            .tooltip(move |_, cx: &mut App| -> AnyView { cx.new(|_| Hint { text: text.clone(), key, inks }).into() })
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
        for group in &self.plan.groups {
            layer = layer.child(place(glass_group(&self.look), shift(group.rect)));
            if group.id == GroupId::Tools {
                layer = layer.children(self.travelling_pill(group, now));
            }
            if group.id == GroupId::Options {
                layer = layer.children(self.options_group(group, shift(group.rect), cx));
            }
            for placed in &group.items {
                layer = layer.child(self.item(group, placed, shift(placed.rect), now, cx));
            }
        }
        layer.into_any_element()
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
        let as_tool = item.is_tool() || (item == Item::Crop && group.id == GroupId::Tools);
        if as_tool {
            return self.tool_cell(item, r, group.axis == Axis::Row, cx);
        }
        let look = &self.look;
        let on = self.is_on(item);
        let enabled = self.enabled(item);
        let ink = solid(if on || matches!(item, Item::Tool) { look.palette.foreground } else { look.palette.secondary });
        let pressed = solid(look.palette.control);
        let hover = color(look.palette.foreground, HOVER_FILL);
        let content: AnyElement = match item {
            Item::Done => {
                let shake = self.shake.offset(now);
                div()
                    .size(px(40.))
                    .ml(px(shake))
                    .rounded_full()
                    .bg(solid(look.accent))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(glyph(Glyph::Shared(Icon::Read), 24.0, solid(look.on_accent)))
                    .into_any_element()
            }
            Item::Tool => {
                let tool = if self.crop.is_some() { Tool::Crop } else { self.tool };
                div().flex().items_center().child(glyph(tool_glyph(tool), 22.0, ink)).child(glyph(Glyph::ChevronDown, 14.0, ink)).into_any_element()
            }
            Item::Style => self.style_glyph(),
            Item::Colour => options::swatch(look, self.values().color, false, 24.0).into_any_element(),
            Item::Label => glyph(if self.values().label { Glyph::Label } else { Glyph::Plain }, 24.0, ink).into_any_element(),
            item => glyph(item_glyph(item), 24.0, ink).into_any_element(),
        };
        let name = match item {
            Item::Tool => format!("Tool: {}", if self.crop.is_some() { "Crop" } else { self.tool.name() }),
            Item::Colour => format!("Colour: {}", INKS[self.values().color.min(5)].name),
            item => item_name(item).to_owned(),
        };
        let button = place(div().id(("chrome", item as usize)), r)
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .when(on, |b| b.bg(pill_fill(look)))
            .when(!enabled, |b| b.opacity(0.4))
            .when(enabled && item != Item::Done, |b| b.cursor_pointer().hover(move |b| b.bg(hover)).active(move |b| b.bg(pressed)))
            .when(item == Item::Done, |b| b.cursor_pointer())
            .child(content)
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.act(item, cx);
            }));
        self.hinted(button, name, item_key(item)).into_any_element()
    }

    /// The Style button: a swatch with a dot of the current width inside.
    fn style_glyph(&self) -> AnyElement {
        let look = &self.look;
        let v = self.values();
        match v.kind {
            Tool::Redact | Tool::Crop => glyph(tool_glyph(v.kind), 24.0, solid(look.palette.secondary)).into_any_element(),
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
        let row = group.axis == Axis::Row;
        let cell = |tool: Tool| group.items.iter().find(|p| tool_of_item(p.item) == Some(tool)).map(|p| pill_rect(p.rect, row));
        let (a, b) = (cell(from)?, cell(self.tool)?);
        let t = denial_look::decelerate(tween.progress(now));
        let mix = |p: f32, q: f32| p + (q - p) * t;
        let r = Rect::new(mix(a.x, b.x), mix(a.y, b.y) + self.status_top, mix(a.w, b.w), mix(a.h, b.h));
        Some(place(div(), r).rounded(denial_look_gpui::control_radius(&self.look)).bg(pill_fill(&self.look)).into_any_element())
    }

    /// A labelled tool cell: icon and word; the selected one has the pill.
    fn tool_cell(&self, item: Item, r: Rect, row: bool, cx: &mut Context<Self>) -> AnyElement {
        let look = &self.look;
        let on = tool_of_item(item) == Some(self.tool);
        let travelling = self.pill.is_some_and(|(_, t)| t.running(Instant::now()));
        let ink = solid(if on { look.palette.foreground } else { look.palette.secondary });
        let face_rect = pill_rect(r, row);
        let hover = color(look.palette.foreground, HOVER_FILL);
        let pressed = color(look.palette.foreground, denial_look::CONTROL_FILL);
        let face = div()
            .w(px(face_rect.w))
            .h(px(face_rect.h))
            .rounded(denial_look_gpui::control_radius(look))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(2.))
            .when(on && !travelling, |f| f.bg(pill_fill(look)))
            .when(!on, |f| f.hover(move |f| f.bg(hover)))
            .child(glyph(item_glyph(item), 24.0, ink))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(14.))
                    .text_color(ink)
                    .whitespace_nowrap()
                    .child(item_name(item)),
            );
        let cell = place(div().id(("tool", item as usize)), r)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .active(move |c| c.opacity(1.0).bg(pressed).rounded(px(12.)))
            .child(face)
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.act(item, cx);
            }));
        self.hinted(cell, item_name(item).to_owned(), item_key(item)).into_any_element()
    }

    /// The options group's items, fitted to its slots.
    fn options_group(&self, group: &Group, r: Rect, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let v = self.values();
        let row = group.axis == Axis::Row;
        let per_col = (((r.h - 8.0) / 48.0).floor() as usize).max(1);
        let cap = if row { ((r.w - 8.0) / 48.0).floor() as usize } else { group.cols.max(1) * per_col };
        let (list, _) = options::fit(&v, self.styles.aspect, group.slots == self.k.opt_full, cap, row);
        let mut x = r.x + 4.0;
        let mut out = Vec::new();
        for (index, item) in list.iter().enumerate() {
            let w = if row && item.wide { 64.0 } else { 48.0 };
            let at = if row {
                if item.opt == Opt::Trash {
                    x = x.max(r.right() - 4.0 - 48.0);
                }
                let at = Rect::new(x, r.y + 4.0, w, 48.0);
                x += w;
                at
            } else {
                let (col, rr) = (index / per_col, index % per_col);
                let y = if item.opt == Opt::Trash { r.bottom() - 4.0 - 48.0 } else { r.y + 4.0 + rr as f32 * 48.0 };
                Rect::new(r.x + 4.0 + col as f32 * 48.0, y, 48.0, 48.0)
            };
            out.push(self.option_button(*item, at, ("opt", index), cx));
        }
        out
    }

    /// One option, as a button at `r`.
    pub fn option_button(&self, item: OptItem, r: Rect, id: (&'static str, usize), cx: &mut Context<Self>) -> AnyElement {
        let look = &self.look;
        let v = self.values();
        let pressed = solid(look.palette.control);
        let hover = color(look.palette.foreground, HOVER_FILL);
        let pill = item.on && !matches!(item.opt, Opt::Swatch(_));
        let button = place(div().id(id), r)
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(12.))
            .cursor_pointer()
            .text_color(solid(if item.on { look.palette.foreground } else { look.palette.secondary }))
            .when(pill, |b| b.bg(pill_fill(look)))
            .when(!pill, |b| b.hover(move |b| b.bg(hover)))
            .active(move |b| b.bg(pressed))
            .child(options::content(look, &item, &v))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.pick(item.opt, Some(r), cx);
            }));
        self.hinted(button, item.label(&v), None).into_any_element()
    }

    /// An option chosen, in a group or a popover.
    pub fn pick(&mut self, opt: Opt, at: Option<Rect>, cx: &mut Context<Self>) {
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
        }
        // A choice in Colour or Size closes it; inside Style it stays open.
        if matches!(self.pop.as_ref().map(|p| p.kind), Some(Pop::Colour | Pop::Size)) && !matches!(opt, Opt::Colour) {
            self.close_pop();
        }
        if opt == Opt::Trash {
            self.close_pop();
        }
        cx.notify();
    }

    /// A chrome item tapped.
    pub fn act(&mut self, item: Item, cx: &mut Context<Self>) {
        if self.busy && matches!(item, Item::Done | Item::Copy | Item::Share) {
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
