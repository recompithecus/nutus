//! Popovers: More, More tools, the tool menu, Style, Colour and Size.
//! Raised islands at window level, never clipped by the group that opened
//! them, with 48 u targets; they open toward the canvas.

use std::time::Instant;

use denial_look::{CONTROL_FILL, decelerate};
use denial_look_gpui::{Icon, color, island, solid};
use gpui::{AnyElement, Context, IntoElement, div, prelude::*, px};

use super::chrome::{item_glyph, item_name, tool_of_item, tool_glyph};
use super::editor::{Editor, Pop};
use super::icons::{Glyph, glyph};
use super::options::{self, Opt, OptItem, pill_fill};
use crate::geom::Rect;
use crate::plan::{Item, Mode, TOOLS};
use crate::style::Tool;

const ROW: f32 = 48.0;
const MENU_W: f32 = 196.0;
const PAD: f32 = 6.0;

/// A row of a menu.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Row {
    Item(Item),
    Delete,
}

impl Editor {
    fn menu_rows(&self, kind: Pop) -> Vec<Row> {
        let selected = self.sel.is_some() && self.crop.is_none();
        match kind {
            Pop::More => {
                // Where the options group cannot show the trash, More does.
                let options_inline = self.plan.group(crate::plan::GroupId::Options).is_some();
                let delete = (selected && !options_inline).then_some(Row::Delete);
                delete.into_iter().chain(self.plan.more.iter().map(|&item| Row::Item(item))).collect()
            }
            Pop::MoreTools => self.plan.more_tools.iter().map(|&item| Row::Item(item)).collect(),
            Pop::ToolMenu => TOOLS.iter().map(|&item| Row::Item(item)).collect(),
            _ => Vec::new(),
        }
    }

    /// The option rows of Style, and of Colour and Size from the text bar.
    fn option_rows(&self, kind: Pop) -> Vec<Vec<OptItem>> {
        let v = self.values();
        let all = options::items(&v, self.styles.aspect, true, false);
        let pick = |keep: fn(&Opt) -> bool| all.iter().copied().filter(|item| keep(&item.opt)).collect::<Vec<_>>();
        match kind {
            Pop::Colour => vec![pick(|o| matches!(o, Opt::Swatch(_)))],
            Pop::Size => vec![pick(|o| matches!(o, Opt::Size(_)))],
            Pop::Style => {
                let colours = pick(|o| matches!(o, Opt::Swatch(_)));
                let steps = pick(|o| matches!(o, Opt::Width(_) | Opt::Size(_) | Opt::Strength(_)));
                let variants = pick(|o| matches!(o, Opt::Filled | Opt::Label | Opt::Mode(_) | Opt::Aspect(_) | Opt::Reset));
                [colours, steps, variants].into_iter().filter(|row| !row.is_empty()).collect()
            }
            _ => Vec::new(),
        }
    }

    /// The popover, placed beside the control that opened it.
    pub fn popover(&self, now: Instant, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pop = self.pop.as_ref()?;
        let anchor = pop.at.or_else(|| self.item_rect(pop.anchor)).or_else(|| self.item_rect(Item::More))?;
        let rows = self.menu_rows(pop.kind);
        let option_rows = self.option_rows(pop.kind);
        let header = pop.kind == Pop::Style && self.sel.is_some() && self.crop.is_none();
        let row_w = |row: &Vec<OptItem>| row.iter().map(|item| if item.wide { 64.0 } else { 48.0 }).sum::<f32>();
        let (w, h) = if option_rows.is_empty() {
            (MENU_W, rows.len() as f32 * ROW + 2.0 * PAD)
        } else {
            let widest = option_rows.iter().map(row_w).fold(0.0, f32::max);
            let header_h = if header { ROW + 8.0 } else { 0.0 };
            (widest.max(if header { 184.0 } else { 0.0 }) + 2.0 * PAD, option_rows.len() as f32 * ROW + header_h + 2.0 * PAD)
        };
        let r = self.pop_place(anchor, w, h);
        let mut body = island(&self.look)
            .id("popover")
            .occlude()
            .absolute()
            .left(px(r.x))
            .top(px(r.y))
            .w(px(w))
            .p(px(PAD))
            .flex()
            .flex_col()
            .opacity(decelerate(pop.tween.progress(now)))
            .on_click(|_, _, cx| cx.stop_propagation());
        if header {
            body = body.child(
                div()
                    .pb(px(4.))
                    .mb(px(4.))
                    .border_b(px(denial_look::floating::EDGE_WIDTH))
                    .border_color(color(self.look.palette.foreground, self.look.palette.edge_alpha))
                    .child(self.menu_row(Row::Delete, 0, cx)),
            );
        }
        for (index, row) in rows.iter().enumerate() {
            body = body.child(self.menu_row(*row, index, cx));
        }
        for (index, row) in option_rows.iter().enumerate() {
            let mut line = div().relative().h(px(ROW)).w(px(row_w(row)));
            let mut x = 0.0;
            for (column, item) in row.iter().enumerate() {
                let item_w = if item.wide { 64.0 } else { 48.0 };
                line = line.child(self.option_button(*item, Rect::new(x, 0.0, item_w, ROW), ("pop-opt", index * 16 + column), cx));
                x += item_w;
            }
            body = body.child(line);
        }
        Some(body.into_any_element())
    }

    /// Opens toward the canvas: above a bottom group, below the top bar,
    /// beside a rail; always inside the window.
    fn pop_place(&self, anchor: Rect, w: f32, h: f32) -> Rect {
        let canvas = self.canvas_rect();
        let (win_w, win_h) = self.window_size;
        let in_rail = self.plan.mode == Mode::Rails && !self.plan.typing;
        let (x, y) = if in_rail {
            let x = if anchor.x < canvas.x { anchor.right() + 10.0 } else { anchor.x - w - 10.0 };
            (x, anchor.y.min(win_h - h - 6.0))
        } else if anchor.y < canvas.y + 8.0 {
            (anchor.centre()[0] - w / 2.0, anchor.bottom() + 10.0)
        } else {
            (anchor.centre()[0] - w / 2.0, anchor.y - h - 10.0)
        };
        Rect::new(x.min(win_w - w - 6.0).max(6.0), y.min(win_h - h - 6.0).max(6.0), w, h)
    }

    fn menu_row(&self, row: Row, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let look = &self.look;
        let (icon, label, on) = match row {
            Row::Delete => (Glyph::Shared(Icon::Delete), "Delete mark", false),
            Row::Item(item) => {
                let on = match tool_of_item(item) {
                    Some(tool) => tool == self.tool && (tool != Tool::Crop || self.crop.is_some()),
                    None => false,
                };
                let icon = match item {
                    Item::Tools => tool_glyph(self.tool),
                    item => item_glyph(item),
                };
                (icon, item_name(item), on)
            }
        };
        let pressed = solid(look.palette.control);
        let hover = color(look.palette.foreground, CONTROL_FILL);
        div()
            .id(("menu", index + if row == Row::Delete { 100 } else { 0 }))
            .h(px(ROW))
            .min_w(px(184.))
            .pl(px(12.))
            .pr(px(16.))
            .flex()
            .items_center()
            .gap(px(14.))
            .rounded(px(12.))
            .text_size(px(15.))
            .text_color(solid(look.palette.foreground))
            .cursor_pointer()
            .when(on, |r| r.bg(pill_fill(look)))
            .hover(move |r| r.bg(hover))
            .active(move |r| r.bg(pressed))
            .child(glyph(icon, 20.0, solid(look.palette.secondary)))
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.menu_pick(row, cx);
            }))
            .into_any_element()
    }

    fn menu_pick(&mut self, row: Row, cx: &mut Context<Self>) {
        self.close_pop();
        match row {
            Row::Delete => self.delete_selected(cx),
            Row::Item(Item::Tools) => self.open_pop(Pop::ToolMenu, Item::More, cx),
            Row::Item(Item::Style) => self.open_pop(Pop::Style, Item::More, cx),
            Row::Item(item) => self.act(item, cx),
        }
        cx.notify();
    }
}
