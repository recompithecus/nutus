//! The keyring and the PIN, where the PIN opens it (`denial_keyring::rule`):
//! the offer to move it (Not now, Use my PIN, with what that means), Create
//! keyring with the PIN, the keyring still on an old PIN (Update, Bring
//! back the copy, Reset keyring), and the keyring's password following a
//! PIN change. Each asks in one dialog (`Dialog::KeyringPin`) and runs off
//! the main thread.

use denial_keyring::rule::Keyring;
use gpui::{Context, Div, Entity, Focusable, SharedString, Window, div, prelude::*, px};

use super::bound::PinRequest;
use super::parts::Fill;
use super::state::Dialog;
use super::{Layer, Settings};
use crate::keyring::to_pin;
use crate::lock::{self, Checked};

/// What the keyring dialog asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::settings) enum Ask {
    /// The account password and the PIN: the move to the PIN.
    Move,
    /// The PIN: a new keyring that the PIN opens.
    Create,
    /// The old PIN and the PIN now: the keyring follows a changed PIN.
    Follow,
    /// The old PIN and the account password: back to the account password.
    Back,
}

/// What it means that the PIN opens the keyring, said before it does.
pub(super) const MEANS: &str = "Whoever knows your PIN can read the saved keys. If you forget the PIN, the saved keys are lost.";

/// After a lock change: the keyring's password follows the PIN where it
/// took the PIN before. What to say about the keyring, if anything.
pub(in crate::settings) fn keyring_follows(
    was: Keyring,
    request: &PinRequest,
) -> Option<&'static str> {
    match (was, request) {
        (Keyring::Pin, PinRequest::Change { current, pin }) => {
            match to_pin::change(current, pin, true) {
                Ok(()) => Some("The PIN is changed, and it opens the keyring"),
                Err(_) => Some("The PIN is changed. The keyring still opens with your old PIN"),
            }
        }
        (Keyring::Pin, PinRequest::Clear { .. }) => {
            Some("The keyring still opens with your old PIN: Keyring can change that")
        }
        (Keyring::OldPin, PinRequest::Set { .. }) => {
            Some("The keyring still opens with your old PIN: Keyring can change that")
        }
        _ => None,
    }
}

impl Settings {
    /// The keyring dialog for `ask`, its fields empty.
    pub(super) fn ask_keyring_pin(
        &mut self,
        ask: Ask,
        error: Option<&'static str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clear_secrets(cx);
        self.pin_again
            .update(cx, |field, cx| field.set_placeholder("Old PIN", cx));
        self.show(Dialog::KeyringPin { ask, error }, cx);
        let first = match ask {
            Ask::Move => &self.password,
            Ask::Create => &self.pin,
            Ask::Follow | Ask::Back => &self.pin_again,
        };
        window.focus(&first.focus_handle(cx), cx);
    }

    /// The dialog's title, words and fields.
    pub(super) fn keyring_pin_dialog(
        &self,
        ask: Ask,
        error: Option<&'static str>,
    ) -> (
        &'static str,
        String,
        Vec<&Entity<denial_look_gpui::input::TextInput>>,
        &'static str,
    ) {
        let said = |s: &str| error.map_or_else(|| s.to_owned(), str::to_owned);
        match ask {
            Ask::Move => (
                "Open the keyring with your PIN",
                said(&format!("Your account password, then your PIN. {MEANS}")),
                vec![&self.password, &self.pin],
                "Use my PIN",
            ),
            Ask::Create => (
                "Create keyring",
                said(&format!("Your PIN opens it. {MEANS}")),
                vec![&self.pin],
                "Create",
            ),
            Ask::Follow => (
                "Open it with your PIN now",
                said("Your old PIN, then your PIN now"),
                vec![&self.pin_again, &self.pin],
                "Update",
            ),
            Ask::Back => (
                "Open it with your account password",
                said("Your old PIN, then your account password"),
                vec![&self.pin_again, &self.password],
                "Update",
            ),
        }
    }

    /// Whether every field of the dialog has something typed.
    pub(super) fn keyring_pin_ready(&self, ask: Ask, cx: &Context<Self>) -> bool {
        self.keyring_pin_dialog(ask, None)
            .2
            .iter()
            .all(|f| !f.read(cx).text().is_empty())
    }

    /// The dialog's answer: checks the PIN with the lock, then runs.
    pub(super) fn submit_keyring_pin(
        &mut self,
        ask: Ask,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = |f: &Entity<denial_look_gpui::input::TextInput>, cx: &Context<Self>| {
            f.read(cx).text().to_owned()
        };
        let (password, pin, old) = (
            text(&self.password, cx),
            text(&self.pin, cx),
            text(&self.pin_again, cx),
        );
        self.clear_secrets(cx);
        self.keyring_busy(true, cx);
        let running = cx.background_spawn(async move {
            // The PIN the keyring takes is the lock's, checked by the lock.
            if matches!(ask, Ask::Move | Ask::Create | Ask::Follow)
                && lock::check_pin(&pin) != Checked::Confirmed
            {
                return Err("That is not your PIN");
            }
            let done = match ask {
                Ask::Move => to_pin::move_to_pin(&password, &pin, &|_| {}),
                Ask::Create => to_pin::create_with_pin(&pin),
                Ask::Follow => to_pin::change(&old, &pin, true),
                Ask::Back => to_pin::change(&old, &password, false),
            };
            done.map_err(|e| match e.as_str() {
                e if e == crate::keyring::REFUSED => "The keyring refused that password or PIN",
                e if e == crate::keyring::UNSUPPORTED => {
                    "This keyring cannot change its password. It keeps the one it has"
                }
                _ => "That did not work; the journal says why. The keyring is as it was",
            })
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = running.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.keyring_busy(false, cx);
                match result {
                    Ok(()) => {
                        this.dismiss(window, cx);
                        this.note(
                            match ask {
                                Ask::Back => "The keyring opens with your account password",
                                _ => "Unlocking with your PIN opens the keyring",
                            },
                            cx,
                        );
                    }
                    Err(error) => this.ask_keyring_pin(ask, Some(error), window, cx),
                }
            });
        })
        .detach();
    }

    /// The island that offers or fixes what the PIN rule wants; none when
    /// nothing is to do.
    pub(super) fn keyring_pin_island(
        &self,
        rule: Keyring,
        missing: bool,
        backup: bool,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let live = layer.live() && !self.keyring_is_busy();
        let (title, said, buttons): (&str, String, Vec<_>) = match rule {
            Keyring::AccountWantsPin if !missing && !self.keyring_not_now() => (
                "Open it with your PIN",
                format!(
                    "Now only your account password opens it. With your PIN, unlocking the phone opens it too. {MEANS}"
                ),
                vec![
                    self.button(
                        "keyring-not-now",
                        "Not now",
                        Fill::Control,
                        live,
                        cx,
                        |this, _, cx| this.keyring_set_not_now(cx),
                    ),
                    self.button(
                        "keyring-use-pin",
                        "Use my PIN",
                        Fill::Control,
                        live,
                        cx,
                        |this, window, cx| this.ask_keyring_pin(Ask::Move, None, window, cx),
                    ),
                ],
            ),
            Keyring::OldPin if !missing => {
                let next = if self.keyring_pin_set() {
                    Ask::Follow
                } else {
                    Ask::Back
                };
                let mut buttons = vec![self.button(
                    "keyring-reset",
                    "Reset keyring",
                    Fill::Danger,
                    live,
                    cx,
                    |this, _, cx| this.ask_reset_keyring(cx),
                )];
                if backup {
                    buttons.push(self.button(
                        "keyring-restore",
                        "Bring back the copy",
                        Fill::Control,
                        live,
                        cx,
                        |this, window, cx| this.restore_keyring_copy(window, cx),
                    ));
                }
                buttons.push(self.button(
                    "keyring-update",
                    "Update",
                    Fill::Control,
                    live,
                    cx,
                    move |this, window, cx| this.ask_keyring_pin(next, None, window, cx),
                ));
                (
                    "It still opens with your old PIN",
                    "Your PIN changed, but the keyring did not. Update it with the old PIN. Forgot it? Reset keyring removes the saved keys.".into(),
                    buttons,
                )
            }
            _ => return None,
        };
        Some(
            self.group().child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(self.m(self.theme().space.gap_line)))
                    .px(px(self.row_pad()))
                    .py(px(self.m(self.theme().space.inset_y)))
                    .child(self.title_text(title))
                    .child(self.body_text(SharedString::from(said), self.ink3()))
                    .child(
                        self.buttons(buttons)
                            .pt(px(self.m(self.theme().space.gap_control))),
                    ),
            ),
        )
    }

    fn ask_reset_keyring(&mut self, cx: &mut Context<Self>) {
        self.show(
            Dialog::Confirm {
                title: "Reset the keyring?".into(),
                consequence: "The saved keys are removed. Apps ask for them again, and the next key you save makes a new keyring.".into(),
                action: "Reset",
                confirm: std::rc::Rc::new(|this, _, cx| this.keyring_run(cx, to_pin::reset, "The keyring is reset")),
            },
            cx,
        );
    }

    fn restore_keyring_copy(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.keyring_run(
            cx,
            to_pin::restore_copy,
            "The copy is back: your account password opens it",
        );
    }
}
