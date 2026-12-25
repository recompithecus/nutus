//! The keyring card: the keyring prompter's dialog (schema 1 of its socket,
//! `DENIAL_KEYRING_SOCKET`). Drawn as Denial's password card is, a sheet on
//! the keyboard with the rest dimmed, in the Settings design language: who
//! asks on the leading side, one sentence of why, a dot field, Cancel and
//! the one filled button at the end, in the control tier, never the
//! accent. A wrong password shakes the card and says so in words.
//!
//! It opens with the field focused and asks for the keyboard at once, so
//! the on-screen keyboard comes up for it with the password purpose
//! (denial#482: the authentication card waited for a tap).
//!
//! Who asks is a hint at most: with none, the card says "An app".

use denial_look::Input;
use denial_look::theme::Metric;
use denial_look_gpui::input::{Submitted, TextInput};
use denial_look_gpui::motion::Shake;
use denial_look_gpui::{Grounded, Icon, control, icon, say, solid};
use gpui::{
    ClickEvent, Context, Div, Entity, FocusHandle, Focusable, FontWeight, SharedString, Stateful,
    Window, div, prelude::*, px,
};
use serde_json::{Value, json};

use super::link::Link;
use super::{Cancel, Confirm, Frame, Receive};

/// What the card asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asked {
    Unlock,
    /// Unlock, right after the first PIN since a restart: Denial asked.
    Restart,
    /// A new keyring, with the account password.
    Create,
    /// A new keyring, with a password of its own, typed twice.
    CreateOwn,
    Confirm,
}

/// The card's words, worked out from the request alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    pub who: String,
    pub what: String,
    pub fields: Vec<&'static str>,
    pub go: &'static str,
    /// What turns the card down: Cancel, or Later after a restart.
    pub cancel: &'static str,
    pub other: Option<&'static str>,
    pub note: Option<&'static str>,
}

/// The words for `asked`; `app` and `target` are the caller's hint, when
/// one came. `word` is what opens the keyring here: "PIN", "old PIN" or
/// "account password" (`denial_keyring::rule`).
pub fn words(
    asked: Asked,
    app: Option<&str>,
    target: Option<&str>,
    message: &str,
    word: &str,
) -> Words {
    let keeps = match target {
        Some(target) => format!("It keeps the key for {target}."),
        None => "It keeps the keys your apps save.".to_owned(),
    };
    match asked {
        Asked::Unlock => Words {
            who: match app {
                Some(app) => format!("{app} needs your keyring"),
                None => "An app wants to use your keyring".to_owned(),
            },
            what: match word {
                "PIN" => format!("{keeps} Type your PIN; it stays unlocked until you restart."),
                "old PIN" => format!("{keeps} It still opens with your old PIN: type that one. Settings can change it on the Keyring page."),
                _ => format!("{keeps} Type the keyring password; it stays unlocked until you restart."),
            },
            fields: vec![field(word)],
            go: "Unlock",
            cancel: "Cancel",
            other: None,
            note: None,
        },
        Asked::Restart => Words {
            who: "Unlock your keyring too".to_owned(),
            what: match word {
                "PIN" => "Your saved keys stay locked after a restart, and your PIN did not open them. Type your PIN once more.".to_owned(),
                "old PIN" => "Your saved keys stay locked after a restart. They still open with your old PIN: type that one. Settings can change it on the Keyring page.".to_owned(),
                _ => "Your saved keys stay locked after a restart. Type your account password once; your PIN works for every unlock after it.".to_owned(),
            },
            fields: vec![match word {
                "PIN" | "old PIN" => field(word),
                _ => "Account password",
            }],
            go: "Unlock",
            cancel: "Later",
            other: None,
            note: None,
        },
        Asked::Create => Words {
            who: "Create your keyring".to_owned(),
            what: format!(
                "{keeps} Use your account password, so typing it at the lock screen unlocks the keyring too."
            ),
            fields: vec!["Account password"],
            go: "Create",
            cancel: "Cancel",
            other: Some("Use a different password"),
            note: None,
        },
        Asked::CreateOwn => Words {
            who: "Create your keyring".to_owned(),
            what: format!("{keeps} Choose a password for the keyring alone."),
            fields: vec!["New password", "Repeat it"],
            go: "Create",
            cancel: "Cancel",
            other: None,
            note: Some("You will type it once after each restart, when an app first needs a key."),
        },
        Asked::Confirm => Words {
            who: match app {
                Some(app) => format!("{app} asks"),
                None => "The keyring asks".to_owned(),
            },
            what: if message.trim().is_empty() {
                "Go ahead?".to_owned()
            } else {
                message.trim().to_owned()
            },
            fields: vec![],
            go: "Continue",
            cancel: "Cancel",
            other: None,
            note: None,
        },
    }
}

/// The field for `word`: the keyring's password where no PIN opens it.
fn field(word: &str) -> &'static str {
    match word {
        "PIN" => "PIN",
        "old PIN" => "Old PIN",
        _ => "Keyring password",
    }
}

/// The error line after a wrong password.
pub fn wrong(left: u64, word: &str) -> String {
    let what = match word {
        "PIN" | "old PIN" => "PIN",
        _ => "password",
    };
    match left {
        0 | 1 => format!("Wrong {what}. 1 try left."),
        n => format!("Wrong {what}. {n} tries left."),
    }
}

pub struct Keyring {
    frame: Frame,
    link: Link,
    focus: FocusHandle,
    fields: [Entity<TextInput>; 2],
    asked: Asked,
    app: Option<String>,
    target: Option<String>,
    message: String,
    /// What opens the keyring here, as the agent said it.
    word: String,
    prompt: Option<u64>,
    error: Option<String>,
    /// A reply went out; its verdict has not come.
    waiting: bool,
    failed: bool,
    shake: Shake,
    input: Input,
}

impl Keyring {
    pub fn new(frame: Frame, link: Link, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = |cx: &mut Context<Self>| {
            let field = cx.new(|cx| {
                let mut field = TextInput::new(SharedString::default(), &frame.look, 1, cx);
                field.set_secret(true, cx);
                field
            });
            cx.subscribe(&field, |this, _, _: &Submitted, cx| this.confirm(cx))
                .detach();
            field
        };
        let fields = [field(cx), field(cx)];
        let focus = cx.focus_handle();
        // The field takes the keyboard as the card opens: the input method
        // sees a password field and the keyboard comes up.
        window.focus(&fields[0].focus_handle(cx), cx);
        let input = if frame.phone {
            Input::Touch
        } else {
            Input::Pointer
        };
        Self {
            frame,
            link,
            focus,
            fields,
            asked: Asked::Unlock,
            app: None,
            target: None,
            message: String::new(),
            word: "account password".into(),
            prompt: None,
            error: None,
            waiting: false,
            failed: false,
            shake: Shake::default(),
            input,
        }
    }

    fn m(&self, metric: Metric) -> f32 {
        metric.at(self.input)
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        if self.failed || self.link.send(&json!({"type": "cancel"})).is_err() {
            cx.quit();
        }
    }

    fn other(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.asked == Asked::Create {
            self.asked = Asked::CreateOwn;
            self.error = None;
            for field in &self.fields {
                field.update(cx, |field, cx| field.clear(cx));
            }
            window.focus(&self.fields[0].focus_handle(cx), cx);
            cx.notify();
        }
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        let Some(prompt) = self.prompt.filter(|_| !self.waiting && !self.failed) else {
            return;
        };
        let first = self.fields[0].read(cx).text().to_owned();
        let sent = match self.asked {
            Asked::Confirm => self.link.respond(prompt, ""),
            Asked::Unlock | Asked::Restart | Asked::Create if first.is_empty() => return,
            Asked::Unlock | Asked::Restart | Asked::Create => self.link.respond(prompt, &first),
            Asked::CreateOwn => {
                let second = self.fields[1].read(cx).text().to_owned();
                if first.is_empty() {
                    return;
                }
                if first != second {
                    self.error = Some("The two passwords differ.".into());
                    self.shake.start(&self.frame.look);
                    self.fields[1].update(cx, |field, cx| field.clear(cx));
                    cx.notify();
                    return;
                }
                self.link.chosen(prompt, &first)
            }
        };
        if sent.is_err() {
            return cx.quit();
        }
        self.waiting = true;
        self.error = None;
        cx.notify();
    }
}

impl Receive for Keyring {
    fn receive(&mut self, message: Value, window: &mut Window, cx: &mut Context<Self>) {
        let text = |key: &str| message[key].as_str().map(str::to_owned);
        match message["type"].as_str() {
            Some("request") => {
                let asked = match message["kind"].as_str() {
                    Some("create") => Asked::Create,
                    _ if message["restart"].as_bool() == Some(true) => Asked::Restart,
                    Some("confirm") => Asked::Confirm,
                    _ => Asked::Unlock,
                };
                // A retry keeps the password the user chose to type twice.
                if !(asked == Asked::Create && self.asked == Asked::CreateOwn) {
                    self.asked = asked;
                }
                self.app = text("app");
                self.target = text("for");
                self.message = text("message").unwrap_or_default();
                self.word = text("word").unwrap_or_else(|| "account password".into());
                self.prompt = message["prompt"].as_u64();
                let retry = self.waiting && message["wrong"].as_bool() == Some(true);
                self.waiting = false;
                for field in &self.fields {
                    field.update(cx, |field, cx| field.clear(cx));
                }
                if retry {
                    self.error = Some(wrong(
                        message["triesLeft"].as_u64().unwrap_or(1),
                        &self.word,
                    ));
                    self.shake.start(&self.frame.look);
                }
                window.focus(&self.fields[0].focus_handle(cx), cx);
            }
            Some("error") => {
                self.waiting = false;
                self.error = text("text");
                self.shake.start(&self.frame.look);
                self.fields[0].update(cx, |field, cx| field.clear(cx));
            }
            Some("failed") => {
                self.failed = true;
                self.waiting = false;
                self.error = Some("Wrong password three times. Apps skip what needs a key until you unlock the screen.".into());
                self.shake.start(&self.frame.look);
            }
            _ => return,
        }
        cx.notify();
    }
}

impl Keyring {
    /// Who asks: a key on a plate in the control tier, the size of the
    /// password card's account picture on a phone.
    fn head(&self, words: &Words) -> Div {
        let look = &self.frame.look;
        let theme = look.theme;
        let plate = 56.0;
        div()
            .flex()
            .items_start()
            .gap(px(self.m(theme.space.gap_glyph)))
            .child(
                div()
                    .flex_none()
                    .size(px(plate))
                    .rounded_full()
                    .grounded(control(look))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(
                        if self.asked == Asked::Restart {
                            Icon::BuiltIn(&Icon::Lock)
                        } else {
                            Icon::BuiltIn(&Icon::Key)
                        },
                        px(self.m(theme.sizes.glyph)),
                        control(look).secondary(),
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(self.m(theme.space.gap_line)))
                    .child(
                        div()
                            .text_size(px(self.m(theme.type_scale.title)))
                            .font_weight(FontWeight(theme.weights.medium))
                            .child(say(words.who.clone())),
                    )
                    .child(
                        div()
                            .text_size(px(self.m(theme.type_scale.body)))
                            .line_height(gpui::relative(1.35))
                            .text_color(solid(look.palette.tertiary))
                            .child(say(words.what.clone())),
                    ),
            )
    }

    /// A password field: the control tier, the field's height, its dots.
    fn field(
        &self,
        index: usize,
        label: &'static str,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let look = &self.frame.look;
        let theme = look.theme;
        let height = self.m(theme.sizes.field);
        let empty = self.fields[index].read(cx).text().is_empty();
        let focused = self.fields[index].focus_handle(cx).is_focused(window);
        div()
            .relative()
            .debug_selector(move || format!("field-{index}"))
            .min_h(px(height))
            .rounded(denial_look_gpui::control_radius(look))
            .grounded(control(look))
            .px(px(self.m(theme.space.gap_glyph)))
            .flex()
            .items_center()
            .text_size(px(self.m(theme.type_scale.title)))
            .child(div().flex_1().min_w_0().child(self.fields[index].clone()))
            .when(empty && !focused, |field| {
                field.child(
                    div()
                        .absolute()
                        .left(px(self.m(theme.space.gap_glyph)))
                        .text_color(control(look).secondary())
                        .child(say(label)),
                )
            })
    }

    fn text_button(&self, id: &'static str, label: &'static str) -> Stateful<Div> {
        let look = &self.frame.look;
        let theme = look.theme;
        let foreground = look.palette.foreground;
        let hover = denial_look_gpui::tint(look, foreground, 0.06);
        div()
            .id(id)
            .debug_selector(move || id.into())
            .min_h(px(self.m(theme.sizes.target)))
            .min_w(px(self.m(theme.sizes.target)))
            .justify_center()
            .max_w_full()
            .px(px(self.m(theme.space.inset)))
            .flex()
            .items_center()
            .rounded_full()
            .cursor_pointer()
            .whitespace_nowrap()
            .text_size(px(self.m(theme.type_scale.body)))
            .font_weight(FontWeight(theme.weights.medium))
            .text_color(solid(look.palette.secondary))
            .hover(move |s| s.bg(hover))
            .child(say(label))
    }

    /// The one filled button: the control tier, never the accent.
    fn go_button(&self, label: &'static str, live: bool) -> Stateful<Div> {
        let look = &self.frame.look;
        let theme = look.theme;
        let height = self.m(theme.sizes.target);
        div()
            .id("go")
            .debug_selector(|| "go".into())
            .min_h(px(height))
            .min_w(px(height))
            .justify_center()
            .max_w_full()
            .px(px(self.m(theme.space.inset) * 1.5))
            .flex()
            .items_center()
            .rounded(px(height / 2.0))
            .grounded(control(look))
            .whitespace_nowrap()
            .text_size(px(self.m(theme.type_scale.body)))
            .font_weight(FontWeight(theme.weights.medium))
            .when(!live, |button| button.opacity(theme.states.disabled))
            .when(live, |button| button.cursor_pointer())
            .child(say(label))
    }
}

impl Render for Keyring {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = std::time::Instant::now();
        denial_look_gpui::motion::drive(window, self.shake.running(now));
        let words = words(
            self.asked,
            self.app.as_deref(),
            self.target.as_deref(),
            &self.message,
            &self.word,
        );
        let theme = self.frame.look.theme;
        let gap = self.m(theme.space.gap_control);
        let fields: Vec<Div> = words
            .fields
            .iter()
            .enumerate()
            .map(|(index, label)| self.field(index, label, window, cx))
            .collect();
        let quiet = |text: String, ink: u32| {
            div()
                .mt(px(gap))
                .text_size(px(self.m(theme.type_scale.body)))
                .line_height(gpui::relative(1.35))
                .text_color(solid(ink))
                .child(say(text))
        };
        let live = self.prompt.is_some() && !self.waiting && !self.failed;
        let mut buttons = div()
            .mt(px(self.m(theme.space.label_above)))
            .flex()
            .items_center()
            .justify_end()
            .gap(px(gap))
            .flex_wrap();
        if let Some(other) = words.other {
            buttons =
                buttons.child(self.text_button("other", other).mr_auto().on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.other(window, cx)),
                ));
        }
        // Cancel and the go-ahead move as one: when the row is too narrow
        // for all three, the other choice takes a line of its own.
        let answers = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_end()
            .gap(px(gap))
            .max_w_full()
            .ml_auto()
            .child(
                self.text_button("cancel", if self.failed { "Close" } else { words.cancel })
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.cancel(cx))),
            )
            .when(!self.failed, |row| {
                row.child(
                    self.go_button(
                        if self.waiting {
                            "Checking…"
                        } else {
                            words.go
                        },
                        live,
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.confirm(cx))),
                )
            });
        buttons = buttons.child(answers);
        let look = &self.frame.look;
        let content = div()
            .flex()
            .flex_col()
            .child(self.head(&words))
            .when(!fields.is_empty(), |content| {
                content.child(
                    div()
                        .mt(px(self.m(theme.space.label_above)))
                        .flex()
                        .flex_col()
                        .gap(px(gap))
                        .children(fields),
                )
            })
            .children(
                self.error
                    .clone()
                    .map(|error| quiet(error, look.palette.foreground)),
            )
            .children(
                words
                    .note
                    .map(|note| quiet(note.to_owned(), look.palette.tertiary)),
            )
            .child(buttons);
        let card = self.frame.canvas(self.shake.offset(now), content, window);
        card.track_focus(&self.focus)
            .key_context("Dialog")
            .on_action(cx.listener(|this, _: &Cancel, _, cx| this.cancel(cx)))
            .on_action(cx.listener(|this, _: &Confirm, _, cx| this.confirm(cx)))
    }
}

impl Focusable for Keyring {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_hint_the_card_claims_no_caller() {
        let w = words(Asked::Unlock, None, None, "", "account password");
        assert_eq!(w.who, "An app wants to use your keyring");
        assert!(!w.what.contains("for "));
        let w = words(
            Asked::Unlock,
            Some("Dictation"),
            Some("aka"),
            "",
            "account password",
        );
        assert_eq!(w.who, "Dictation needs your keyring");
        assert!(w.what.starts_with("It keeps the key for aka."));
    }

    #[test]
    fn creating_asks_the_account_password_first() {
        let w = words(Asked::Create, None, None, "", "account password");
        assert_eq!(
            (w.fields.len(), w.go, w.other),
            (1, "Create", Some("Use a different password"))
        );
        assert_eq!(
            words(Asked::CreateOwn, None, None, "", "account password").fields,
            ["New password", "Repeat it"]
        );
    }

    #[test]
    fn after_a_restart_the_card_offers_later() {
        let w = words(Asked::Restart, None, None, "", "account password");
        assert_eq!(
            (w.who.as_str(), w.cancel, w.go),
            ("Unlock your keyring too", "Later", "Unlock")
        );
    }

    #[test]
    fn where_the_pin_opens_it_the_card_asks_for_the_pin() {
        let w = words(Asked::Unlock, None, None, "", "PIN");
        assert_eq!(w.fields, ["PIN"]);
        assert!(w.what.contains("Type your PIN"));
        assert!(!w.what.contains("account password"));
        let w = words(Asked::Restart, None, None, "", "PIN");
        assert_eq!(w.fields, ["PIN"]);
        assert!(!w.what.contains("account password"));
        let w = words(Asked::Unlock, None, None, "", "old PIN");
        assert_eq!(w.fields, ["Old PIN"]);
        assert!(w.what.contains("old PIN"));
        assert_eq!(wrong(2, "PIN"), "Wrong PIN. 2 tries left.");
    }

    #[test]
    fn wrong_counts_down() {
        assert_eq!(
            wrong(2, "account password"),
            "Wrong password. 2 tries left."
        );
        assert_eq!(wrong(1, "account password"), "Wrong password. 1 try left.");
    }
}
