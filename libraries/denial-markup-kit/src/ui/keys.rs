//! Desk shortcuts. Tool keys follow Satty and Flameshot: P M A R T B C.
//! Esc is Back: the drag, the text, a sheet, a popover, crop's changes,
//! the selection, then close and keep a draft.

use gpui::{Context, KeyDownEvent, KeyUpEvent, Window, actions};

use super::host::Host;
use super::editor::Editor;
use crate::style::Tool;

actions!(markup, [Back]);

impl<H: Host> Editor<H> {
    pub fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if self.text.is_some() {
            if self.text_key(key, window, cx) {
                cx.stop_propagation();
            }
            return;
        }
        if self.sheet.is_some() {
            if key.key == "escape" {
                self.close_sheet(cx);
                cx.stop_propagation();
            }
            return;
        }
        // Auto-redact's panel: Enter applies it, Back and Esc leave it (the
        // Back action); other keys wait until it is gone.
        if self.find_panel_up() {
            if key.key == "enter" {
                self.apply_find(cx);
                cx.stop_propagation();
            }
            return;
        }
        if self.handle_key(key, cx) {
            cx.stop_propagation();
            cx.notify();
        }
    }

    pub fn key_up(&mut self, event: &KeyUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "space" && self.space {
            self.space = false;
            cx.notify();
        }
    }

    /// True when the key was Markup's.
    fn handle_key(&mut self, key: &gpui::Keystroke, cx: &mut Context<Self>) -> bool {
        if H::key(self, key, cx) {
            return true;
        }
        let m = &key.modifiers;
        let ctrl = m.control || m.platform;
        let name = key.key.as_str();
        if ctrl {
            match name {
                "z" if m.shift => self.redo(cx),
                "z" => self.undo(cx),
                "y" => self.redo(cx),
                "c" => self.copy(cx),
                "s" => self.save(cx),
                "enter" => self.done(cx),
                "0" => self.zoom_fit(),
                "1" => self.zoom_to(1.0),
                "=" | "+" => self.zoom_to(self.zoom_factor() * 1.25),
                "-" => self.zoom_to(self.zoom_factor() / 1.25),
                _ => return false,
            }
            return true;
        }
        if !self.ready() {
            return false;
        }
        match name {
            "space" => self.space = true,
            "enter" => {
                if self.crop.is_some() {
                    self.exit_crop(true, cx);
                } else if let Some(id) = self.selected().filter(|m| matches!(m.shape, crate::doc::Shape::Text { .. })).map(|m| m.id) {
                    self.edit_text(id, None, cx);
                } else {
                    return false;
                }
            }
            "delete" | "backspace" => self.delete_selected(cx),
            "p" => self.set_tool(Tool::Pen, cx),
            "m" => self.set_tool(Tool::Marker, cx),
            "a" => self.set_tool(Tool::Arrow, cx),
            "r" => self.set_tool(Tool::Box, cx),
            "t" => self.set_tool(Tool::Text, cx),
            "b" => self.set_tool(Tool::Redact, cx),
            "c" => self.set_tool(Tool::Crop, cx),
            "1" | "2" | "3" | "4" | "5" | "6" => {
                if self.values().kind.has_colour() {
                    let index = name.parse::<usize>().unwrap_or(1) - 1;
                    self.set_style(super::ops::StyleChange::Color(index), cx);
                }
            }
            "[" => self.step_size(false, cx),
            "]" => self.step_size(true, cx),
            "x" => self.toggle_variant(cx),
            "left" | "right" | "up" | "down" => {
                let n = if m.shift { 10.0 } else { 1.0 };
                let d = match name {
                    "left" => [-n, 0.0],
                    "right" => [n, 0.0],
                    "up" => [0.0, -n],
                    _ => [0.0, n],
                };
                self.nudge(d, cx);
            }
            _ => return false,
        }
        true
    }
}
