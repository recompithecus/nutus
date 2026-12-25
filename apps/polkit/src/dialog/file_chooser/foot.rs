//! The foot: the action row at the surface's bottom. The name field (Save)
//! or a readout ("3 picked") at its start, the one button at its end, and
//! under it, only when needed, the line that says what will happen.
//! Cancel is not here: the head's close glyph is its one home.

use denial_look::mobile;
use denial_look::palette::DESTRUCTIVE;
use denial_look_gpui::{Grounded, built_in_icons, solid, trusted};
use gpui::{ClickEvent, Context, Div, SharedString, Stateful, div, prelude::*, px};

use super::FileChooser;
use super::fs::{Kind, Listing, file_type};
use super::places;
use super::plan::Plan;
use super::request::{Mode, plain_name};

/// The button's group, for its hover and press.
const BUTTON: &str = "accept";
/// Save many lists this many new names; past it, one fewer and how many more.
const NAMES_LISTED: usize = 4;

/// What the action row says and whether its button works.
struct Act {
    label: String,
    live: bool,
    armed: bool,
    readout: Option<String>,
    /// The line under the row, or Save many's lines.
    note: Vec<String>,
}

impl FileChooser {
    fn folder_ok(&self) -> bool {
        self.at.folder().is_some() && matches!(self.listing, Listing::Ready(_))
    }

    fn act(&self, cx: &gpui::App) -> Option<Act> {
        let request = self.request()?;
        let folder = places::folder_name(&self.places, &self.at);
        let label = request.button_label();
        let act = match request.mode {
            Mode::Save => {
                let name = self.name.read(cx).text().trim().to_owned();
                let bad = name.contains('/');
                let there = self.save_target(cx).is_some_and(|target| target.exists());
                let note = if bad {
                    "A name can\u{2019}t contain /".to_owned()
                } else if self.armed {
                    format!(
                        "\u{201c}{name}\u{201d} is already in {folder}. Replace writes over it."
                    )
                } else if there {
                    format!("Already in {folder}")
                } else {
                    String::new()
                };
                Act {
                    label: if self.armed {
                        "Replace".to_owned()
                    } else {
                        label
                    },
                    live: plain_name(&name) && self.folder_ok(),
                    armed: self.armed,
                    readout: None,
                    note: vec![note]
                        .into_iter()
                        .filter(|note| !note.is_empty())
                        .collect(),
                }
            }
            Mode::SaveFiles => {
                let renamed: Vec<&String> = self
                    .saved_as
                    .iter()
                    .zip(&request.files)
                    .filter(|(saved, asked)| saved != asked)
                    .map(|(saved, _)| saved)
                    .collect();
                let mut note = Vec::new();
                if !self.folder_ok() {
                    note.push("Pick a folder to save in".to_owned());
                } else if !renamed.is_empty() {
                    note.push("Already here, so saved as:".to_owned());
                    if renamed.len() > NAMES_LISTED {
                        let shown = NAMES_LISTED - 1;
                        note.extend(renamed[..shown].iter().map(|name| (*name).clone()));
                        note.push(format!("and {} more", renamed.len() - shown));
                    } else {
                        note.extend(renamed.iter().map(|name| (*name).clone()));
                    }
                }
                let count = request.files.len();
                Act {
                    label,
                    live: self.folder_ok() && count > 0,
                    armed: false,
                    readout: Some(if count == 1 {
                        "1 file".to_owned()
                    } else {
                        format!("{count} files")
                    }),
                    note,
                }
            }
            Mode::Open if request.directory => Act {
                label,
                live: self.folder_ok(),
                armed: false,
                readout: None,
                note: if self.at.folder().is_none() {
                    vec!["Recent is not a folder. Pick one.".to_owned()]
                } else {
                    Vec::new()
                },
            },
            Mode::Open => {
                let count = self.picked.len();
                Act {
                    label,
                    live: count > 0,
                    armed: false,
                    readout: request.multiple.then(|| {
                        if count == 0 {
                            "Pick one or more".to_owned()
                        } else {
                            format!("{count} picked")
                        }
                    }),
                    note: Vec::new(),
                }
            }
        };
        Some(act)
    }

    /// The one button: the second tier, never the accent; the destructive
    /// fill once Save is armed to replace a file.
    fn button(&self, act: &Act, cx: &mut Context<Self>) -> Stateful<Div> {
        let kit = &self.kit;
        let height = kit.m(kit.theme().sizes.segment);
        let ground = kit.tier2();
        let (fill, ink) = if act.armed {
            (solid(DESTRUCTIVE), solid(denial_look::on(DESTRUCTIVE)))
        } else {
            (ground.bare(), ground.ink())
        };
        let (hover, veil) = match act.armed {
            true => (
                denial_look_gpui::hover_on(&kit.look, DESTRUCTIVE),
                denial_look_gpui::pressed_on(&kit.look, DESTRUCTIVE),
            ),
            false => (ground.lit(kit.hover()), ground.lit(kit.veil())),
        };
        let pointer = !kit.touch();
        let button = div()
            .id("accept")
            .relative()
            .group(BUTTON)
            .flex_none()
            .debug_selector(|| "accept".into())
            .min_h(px(height))
            .min_w(px(height))
            .justify_center()
            .px(px(kit.inset()))
            .flex()
            .items_center()
            .rounded_full()
            .bg(fill)
            .text_size(px(kit.body()))
            .font_weight(kit.medium())
            .text_color(ink)
            .whitespace_nowrap()
            .child(
                div()
                    .id("press")
                    .absolute()
                    .inset_0()
                    .rounded_full()
                    .when(pointer && act.live, |press| {
                        press.group_hover(BUTTON, move |s| s.bg(hover))
                    })
                    .when(act.live, |press| {
                        press.group_active(BUTTON, move |s| s.bg(veil))
                    }),
            )
            .child(
                div()
                    .relative()
                    .child(denial_look_gpui::say(act.label.clone())),
            );
        if !act.live {
            return button.opacity(kit.faint());
        }
        button
            .cursor_pointer()
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.accept(cx)))
    }

    /// The name field: the search field's shape in the second tier, led by
    /// the glyph of the type the file will be.
    fn name_field(&self, cx: &gpui::App) -> Div {
        let kit = &self.kit;
        let height = kit.m(kit.theme().sizes.field);
        let name = self.name.read(cx).text().to_owned();
        let mark = super::rows::mark(Kind::File(file_type(&name)));
        let glyph = || mark.draw(px(kit.glyph()), kit.tier2().mark(kit.ink3()));
        // Beside Replace, which writes over a file, it is no theme's drawing.
        let glyph = match self.armed {
            true => built_in_icons(glyph),
            false => glyph(),
        };
        div()
            .debug_selector(|| "name-field".into())
            .flex_1()
            .min_w_0()
            .min_h(px(height))
            .flex()
            .items_center()
            .gap(px(kit.half()))
            .px(px(kit.gap_glyph()))
            .rounded(px(height / 2.0))
            .grounded(kit.tier2())
            .child(glyph)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.name.clone()),
            )
    }

    pub(super) fn foot(
        &self,
        plan: &Plan,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let group = if plan.choices_fold {
            None
        } else {
            self.choices_group(cx)
        };
        let act = if self.tap_answers() {
            None
        } else {
            self.action_row(cx)
        };
        if group.is_none() && act.is_none() {
            return None;
        }
        let kit = &self.kit;
        let keyboard = f32::from(window.keyboard_inset().height) > 0.0;
        let bottom = if self.phone && !keyboard {
            mobile::GESTURE_INSET.max(kit.page_top())
        } else {
            kit.page_top()
        };
        Some(
            div()
                .flex_none()
                .pt(px(kit.page_top()))
                .px(px(plan.edge))
                .pb(px(bottom))
                .children(group)
                .children(act),
        )
    }

    /// The name field or the readout, the one button, and the line under
    /// them.
    fn action_row(&self, cx: &mut Context<Self>) -> Option<Div> {
        let act = self.act(cx)?;
        let kit = &self.kit;
        let saving = self
            .request()
            .is_some_and(|request| request.mode == Mode::Save);
        let mut row = div()
            .flex()
            .items_center()
            .gap(px(kit.gap_glyph()))
            .min_w_0();
        if saving {
            row = row.child(self.name_field(cx));
        } else {
            if let Some(readout) = &act.readout {
                row = row.child(
                    div()
                        .flex_shrink(1.)
                        .min_w_0()
                        .truncate()
                        .pl(px(kit.inset()))
                        .text_size(px(kit.body()))
                        .text_color(kit.ink2())
                        .child(SharedString::from(readout.clone())),
                );
            }
            row = row.child(div().flex_1());
        }
        row = row.child(self.button(&act, cx));
        let note = (!act.note.is_empty()).then(|| {
            let lines = act.note.iter().enumerate().map(|(ix, line)| {
                div()
                    .text_color(if ix == 0 { kit.ink3() } else { kit.ink2() })
                    .child(SharedString::from(line.clone()))
            });
            div()
                .pt(px(kit.half()))
                .px(px(if saving { kit.gap_glyph() } else { kit.inset() }))
                .flex()
                .flex_col()
                .text_size(px(kit.body()))
                .children(lines)
        });
        let row = div().py(px(kit.inset_y())).child(row).children(note);
        // Replace writes over a file: read in no package's letters.
        Some(match act.armed {
            true => trusted(&kit.look, cx, row),
            false => row,
        })
    }
}

#[cfg(test)]
#[path = "foot_tests.rs"]
mod tests;
