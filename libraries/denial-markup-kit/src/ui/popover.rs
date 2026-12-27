//! Popovers: More, More tools, the tool menu, Style, Colour and Size.
//! Raised islands at window level, never clipped by the group that opened
//! them, with 48 u targets; they open toward the canvas.

use std::time::Instant;

use denial_look::mobile::touch_size;
use denial_look::{decelerate, gutter};
use denial_look_gpui::{
    Icon, color, control_radius, hover_fill, modal_island, pressed_fill, solid,
};
use gpui::{AnyElement, Context, IntoElement, div, prelude::*, px};

use super::chrome::{WIDE_OPTION, item_glyph, item_name, tool_of_item, tool_glyph};
use super::host::Host;
use super::editor::{Editor, Pop};
use super::icons::{Glyph, glyph};
use super::options::{self, Opt, OptItem, pill_fill};
use crate::geom::Rect;
use crate::plan::{Item, Mode, TOOLS};
use crate::style::Tool;

/// A menu's row, and an option's cell.
fn row_height() -> f32 {
    touch_size()
}
/// A menu's rows sit the gutter inside its island, so their corners follow
/// the island's.
fn menu_pad() -> f32 {
    gutter()
}
/// The narrowest menu row: its icon, and room for "Delete mark".
const ROW_MIN: f32 = 184.0;
fn menu_w() -> f32 {
    ROW_MIN + 2.0 * menu_pad()
}
/// A row's icon, the space after it, and the row's ends.
const ROW_ICON: f32 = 20.0;
const ROW_GAP: f32 = 14.0;
const ROW_START: f32 = 12.0;
const ROW_END: f32 = 16.0;
/// From a popover to the control that opened it, and under the header.
const OFFSET: f32 = 10.0;

/// A row of a menu.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Row {
    Item(Item),
    Delete,
    /// A row of Shows: `SHOWS_ROWS`.
    Shows(usize),
    /// Auto-redact, where the options group cannot show Find.
    Find,
}

impl<H: Host> Editor<H> {
    fn menu_rows(&self, kind: Pop) -> Vec<Row> {
        let selected = self.sel.is_some() && self.crop.is_none();
        match kind {
            Pop::More => {
                // Where the options group cannot show the trash, More does.
                let options_inline = self.plan.group(crate::plan::GroupId::Options).is_some();
                let delete = (selected && !options_inline).then_some(Row::Delete);
                let find = (!self.find_inline() && self.values().find == super::ops::FindOpt::Ready).then_some(Row::Find);
                find.into_iter().chain(delete).chain(self.plan.more.iter().map(|&item| Row::Item(item))).collect()
            }
            Pop::MoreTools => self.plan.more_tools.iter().map(|&item| Row::Item(item)).collect(),
            Pop::ToolMenu => TOOLS.iter().map(|&item| Row::Item(item)).collect(),
            Pop::Shows => {
                // Where the options group had no room for the trash, it is a row here.
                let trash_left = self.plan.group(crate::plan::GroupId::Options).is_some_and(|group| self.options_fit(group).1);
                (0..super::host::SHOWS_ROWS.len()).map(Row::Shows).chain(trash_left.then_some(Row::Delete)).collect()
            }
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
                let variants = pick(|o| matches!(o, Opt::Filled | Opt::Label | Opt::Mode(_) | Opt::Aspect(_) | Opt::Reset | Opt::Find));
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
        let row_w = |row: &Vec<OptItem>| row.iter().map(|item| if item.wide { WIDE_OPTION } else { row_height() }).sum::<f32>();
        // Option cells sit `pad` inside the island, so their faces keep
        // the gutter, as in a group; a menu's rows are their own faces.
        let pad = if option_rows.is_empty() { menu_pad() } else { self.k.pad() };
        let (w, h) = if option_rows.is_empty() {
            (menu_w(), rows.len() as f32 * row_height() + 2.0 * pad)
        } else {
            let widest = option_rows.iter().map(row_w).fold(0.0, f32::max);
            let header_rows = if H::shows(self).is_some() { 1 + super::host::SHOWS_ROWS.len() } else { 1 };
            let header_h = if header { header_rows as f32 * row_height() + 2.0 * self.k.pad() } else { 0.0 };
            (widest.max(if header { menu_w() - 2.0 * pad } else { 0.0 }) + 2.0 * pad, option_rows.len() as f32 * row_height() + header_h + 2.0 * pad)
        };
        let r = self.pop_place(anchor, w, h);
        let mut body = modal_island(&self.look)
            .id("popover")
            .absolute()
            .left(px(r.x))
            .top(px(r.y))
            .w(px(w))
            .p(px(pad))
            .flex()
            .flex_col()
            .opacity(decelerate(pop.tween.progress(now)))
            .on_click(|_, _, cx| cx.stop_propagation());
        // Where marks have a time, Style ends with Shows' three rows and,
        // under a line, Delete mark; else Delete mark is its header.
        let timed = header && H::shows(self).is_some();
        let edge = color(self.look.palette.foreground, self.look.palette.edge_alpha);
        let line = px(denial_look::floating::EDGE_WIDTH);
        if header && !timed {
            body = body.child(
                div()
                    .mx(px(menu_pad() - pad))
                    .pb(px(self.k.pad()))
                    .mb(px(self.k.pad()))
                    .border_b(line)
                    .border_color(edge)
                    .child(self.menu_row(Row::Delete, 0, cx)),
            );
        }
        for (index, row) in rows.iter().enumerate() {
            body = body.child(self.menu_row(*row, index, cx));
        }
        for (index, row) in option_rows.iter().enumerate() {
            let mut cells = div().relative().h(px(row_height())).w(px(row_w(row)));
            let mut x = 0.0;
            for (column, item) in row.iter().enumerate() {
                let item_w = if item.wide { WIDE_OPTION } else { row_height() };
                cells = cells.child(self.option_button(*item, Rect::new(x, 0.0, item_w, row_height()), ("pop-opt", index * 16 + column), cx));
                x += item_w;
            }
            body = body.child(cells);
        }
        if timed {
            let shows = (0..super::host::SHOWS_ROWS.len()).map(|index| self.menu_row(Row::Shows(index), index, cx));
            body = body
                .child(div().mx(px(menu_pad() - pad)).mt(px(self.k.pad())).border_t(line).border_color(edge).flex().flex_col().children(shows))
                .child(div().mx(px(menu_pad() - pad)).border_t(line).border_color(edge).child(self.menu_row(Row::Delete, 0, cx)));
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
            let x = if anchor.x < canvas.x { anchor.right() + OFFSET } else { anchor.x - w - OFFSET };
            (x, anchor.y.min(win_h - h - gutter()))
        } else if anchor.bottom() <= canvas.y {
            (anchor.centre()[0] - w / 2.0, anchor.bottom() + OFFSET)
        } else {
            (anchor.centre()[0] - w / 2.0, anchor.y - h - OFFSET)
        };
        Rect::new(x.min(win_w - w - gutter()).max(gutter()), y.min(win_h - h - gutter()).max(gutter()), w, h)
    }

    fn menu_row(&self, row: Row, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let look = &self.look;
        let (icon, label, on) = match row {
            Row::Delete => (Glyph::Shared(Icon::BuiltIn(&Icon::Delete)), "Delete mark", false),
            Row::Shows(index) => (super::host::SHOWS_ROWS[index].1, super::host::SHOWS_ROWS[index].0, false),
            Row::Find => (Glyph::FindText, "Find private info", false),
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
        let pressed = pressed_fill(look);
        let hover = hover_fill(look);
        div()
            .id(("menu", index + if matches!(row, Row::Delete | Row::Find) { 100 } else { 0 } + if matches!(row, Row::Shows(_)) { 200 } else { 0 }))
            .h(px(row_height()))
            .min_w(px(ROW_MIN))
            .pl(px(ROW_START))
            .pr(px(ROW_END))
            .flex()
            .items_center()
            .gap(px(ROW_GAP))
            .rounded(control_radius(look))
            .text_size(px(15.))
            .text_color(solid(look.palette.foreground))
            .cursor_pointer()
            .when(on, |r| r.bg(pill_fill(look)))
            .hover(move |r| r.bg(hover))
            .active(move |r| r.bg(pressed))
            .child(glyph(icon, ROW_ICON, solid(look.palette.secondary)))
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
            Row::Shows(index) => H::pick_shows(self, index, cx),
            Row::Find => self.start_find(cx),
            Row::Item(Item::Tools) => self.open_pop(Pop::ToolMenu, Item::More, cx),
            Row::Item(Item::Style) => self.open_pop(Pop::Style, Item::More, cx),
            Row::Item(item) => self.act(item, cx),
        }
        cx.notify();
    }
}
