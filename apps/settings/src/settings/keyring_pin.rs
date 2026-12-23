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
    /// The move, when a second keyring `login` (made by a PIN unlock) opens
    /// with an older PIN: that PIN too, so its keys stay.
    MoveOther,
    /// The PIN: a new keyring that the PIN opens.
    Create,
    /// The old PIN and the PIN now: the keyring follows a changed PIN.
    Follow,
    /// The old PIN and the account password: back to the account password.
    Back,
}

/// What it means that the PIN opens the keyring, said before it does.
pub(super) const MEANS: &str = "Whoever knows your PIN can read the saved keys. If you forget the PIN, the saved keys are lost.";

/// The PIN typed is not the lock's.
pub(super) const WRONG_PIN: &str = "That is not your PIN. Type the PIN that unlocks the phone.";
/// The account password did not open the keyring to move.
pub(super) const WRONG_PASSWORD: &str =
    "That is not your account password. Nothing changed; your keyring is as it was.";
/// A second keyring `login` opens with an older PIN and holds keys.
pub(super) const OTHER_SAY: &str = "A second keyring, made when you unlocked with an older PIN, holds keys too. Type that older PIN as well, so they stay. Nothing changed yet.";
/// The older PIN did not open the second keyring.
pub(super) const WRONG_OTHER_PIN: &str = "That older PIN does not open the second keyring. Nothing is lost; your keyring is as it was.";
/// The old PIN did not open the keyring.
pub(super) const WRONG_OLD_PIN: &str =
    "That is not the old PIN. Nothing changed; the keyring still opens with it.";
/// The move stopped after it began and before the PIN keyring became the
/// default: the old keyring is whole and still the one in use.
pub(super) const HALFWAY: &str = "The move stopped halfway. Your keys are still in the keyring your account password opens; nothing is lost. Try again.";
/// The move stopped after the PIN keyring became the default, before the
/// old one went.
pub(super) const ALMOST: &str = "Your PIN opens the keyring now, but the old keyring is still there. Try again to finish.";
/// A keyring service that cannot change a password.
pub(super) const UNSUPPORTED: &str =
    "This keyring cannot change its password. It keeps the one it has.";
/// Anything else.
pub(super) const OTHER: &str = "That did not work; the journal says why. The keyring is as it was.";

/// What the dialog says when `ask` failed with `error`, `reached` the last
/// step of a move that completed.
pub(super) fn failed(ask: Ask, reached: Option<to_pin::Step>, error: &str) -> &'static str {
    use to_pin::Step;
    let refused = error == crate::keyring::REFUSED;
    match (ask, reached) {
        (Ask::Move | Ask::MoveOther, None) if refused => WRONG_PASSWORD,
        (Ask::MoveOther, Some(Step::Cleared)) if refused => WRONG_OTHER_PIN,
        (Ask::Move | Ask::MoveOther, Some(Step::Defaulted | Step::Removed)) => ALMOST,
        (Ask::Move | Ask::MoveOther, Some(_)) => HALFWAY,
        (Ask::Follow | Ask::Back, _) if refused => WRONG_OLD_PIN,
        _ if error == crate::keyring::UNSUPPORTED => UNSUPPORTED,
        _ => OTHER,
    }
}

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
            Ask::Move | Ask::MoveOther => &self.password,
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
        let busy = self.keyring_is_busy();
        let said = |s: &str| {
            if busy {
                // While it runs: what is happening, not what to type.
                match ask {
                    Ask::Move | Ask::MoveOther => "Moving your keys to the keyring your PIN opens…",
                    Ask::Create => "Creating the keyring…",
                    Ask::Follow | Ask::Back => "Changing the keyring's password…",
                }
                .to_owned()
            } else {
                error.map_or_else(|| s.to_owned(), str::to_owned)
            }
        };
        match ask {
            Ask::Move => (
                "Open the keyring with your PIN",
                said(&format!("Your account password, then your PIN. {MEANS}")),
                vec![&self.password, &self.pin],
                "Use my PIN",
            ),
            Ask::MoveOther => (
                "Open the keyring with your PIN",
                said(OTHER_SAY),
                vec![&self.password, &self.pin, &self.pin_again],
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
            if matches!(ask, Ask::Move | Ask::MoveOther | Ask::Create | Ask::Follow)
                && lock::check_pin(&pin) != Checked::Confirmed
            {
                return Err((ask, WRONG_PIN));
            }
            let reached = std::sync::Mutex::new(None);
            let began = std::time::Instant::now();
            let done = match ask {
                Ask::Move | Ask::MoveOther => to_pin::move_to_pin(
                    &password,
                    &pin,
                    (ask == Ask::MoveOther).then_some(old.as_str()),
                    &|step| {
                    *reached.lock().unwrap_or_else(|e| e.into_inner()) = Some(step);
                    // A move that hangs stops at its next step, never goes on
                    // unseen: the dialog stays until it ends.
                    if began.elapsed() > to_pin::LIMIT {
                        return Err(to_pin::TIMED_OUT.into());
                    }
                    Ok(())
                    },
                ),
                Ask::Create => to_pin::create_with_pin(&pin),
                Ask::Follow => to_pin::change(&old, &pin, true),
                Ask::Back => to_pin::change(&old, &password, false),
            };
            let reached = *reached.lock().unwrap_or_else(|e| e.into_inner());
            done.map_err(|e| {
                if ask == Ask::Move && e == to_pin::OTHER_PIN {
                    // Nothing changed yet: ask again, with the older PIN.
                    (Ask::MoveOther, OTHER_SAY)
                } else {
                    (ask, failed(ask, reached, &e))
                }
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
                    Err((next, error)) => this.ask_keyring_pin(next, Some(error), window, cx),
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
            // A copy is kept from the move's start until the PIN opened the
            // keyring; with no PIN record yet, the move did not finish.
            Keyring::AccountWantsPin if !missing && backup => (
                "The move to your PIN stopped",
                "It stopped before it finished. Your keys are still in the keyring your account password opens; nothing is lost.".into(),
                vec![self.button(
                    "keyring-use-pin",
                    "Try again",
                    Fill::Control,
                    live,
                    cx,
                    |this, window, cx| this.ask_keyring_pin(Ask::Move, None, window, cx),
                )],
            ),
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
                buttons.push(self.button(
                    "keyring-update",
                    "Update",
                    Fill::Control,
                    live,
                    cx,
                    move |this, window, cx| this.ask_keyring_pin(next, None, window, cx),
                ));
                if backup {
                    // On a row of its own: three do not fit a phone's width.
                    buttons.push(self.button(
                        "keyring-restore",
                        "Bring back the copy",
                        Fill::Control,
                        live,
                        cx,
                        |this, window, cx| this.restore_keyring_copy(window, cx),
                    ));
                }
                (
                    "It still opens with your old PIN",
                    if backup {
                        "Your PIN changed, but the keyring did not. Update it with the old PIN. Forgot it? Bring back the copy from before the move, or Reset keyring to remove the saved keys.".into()
                    } else {
                        "Your PIN changed, but the keyring did not. Update it with the old PIN. Forgot it? Reset keyring removes the saved keys.".into()
                    },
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
                    .child(self.button_rows(buttons)),
            ),
        )
    }

    /// The island's buttons, two to a row.
    fn button_rows(&self, buttons: Vec<gpui::Stateful<Div>>) -> Div {
        let gap = px(self.m(self.theme().space.gap_control));
        let mut rows = div().flex().flex_col().gap(gap).pt(gap);
        let mut left = buttons.into_iter().peekable();
        while left.peek().is_some() {
            rows = rows.child(self.buttons(left.by_ref().take(2)));
        }
        rows
    }

    /// While a keyring dialog's work runs, nothing closes the dialog:
    /// neither Cancel, nor Back, nor a tap beside it. The work goes on
    /// either way, and its end is what the dialog says.
    pub(super) fn dialog_held(&self) -> bool {
        self.keyring_is_busy()
            && matches!(self.dialog.active(), Some(Dialog::KeyringPin { .. }))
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
        self.show(
            Dialog::Confirm {
                title: "Bring back the copy?".into(),
                consequence: "The keyring goes back to how it was before the move to your PIN, and your account password opens it. Keys saved since the move are lost.".into(),
                action: "Bring back",
                confirm: std::rc::Rc::new(|this, _, cx| {
                    this.keyring_run(
                        cx,
                        to_pin::restore_copy,
                        "The copy is back: your account password opens it",
                    )
                }),
            },
            cx,
        );
    }

    /// Debug builds: `SETTINGS_DIALOG` opens a keyring dialog on the
    /// Keyring page for stills (tools/headless), where taps do not reach
    /// the window: `keyring-move`, `keyring-create`, `keyring-follow`,
    /// `keyring-back`, `keyring-reset`, `keyring-restore`. A suffix sets
    /// its state: `:typed` (every field filled), `:moving`,
    /// `:wrong-password`, `:wrong-pin`, `:wrong-old-pin`, `:halfway`.
    #[cfg(debug_assertions)]
    pub(super) fn debug_keyring_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = std::env::var("SETTINGS_DIALOG").unwrap_or_default();
        let (dialog, state) = wanted.split_once(':').unwrap_or((wanted.as_str(), ""));
        let ask = match dialog {
            "keyring-move" => Ask::Move,
            "keyring-move-other" => Ask::MoveOther,
            "keyring-create" => Ask::Create,
            "keyring-follow" => Ask::Follow,
            "keyring-back" => Ask::Back,
            "keyring-reset" => return self.ask_reset_keyring(cx),
            "keyring-restore" => return self.restore_keyring_copy(window, cx),
            _ => return,
        };
        let error = match state {
            "wrong-password" => Some(WRONG_PASSWORD),
            "wrong-pin" => Some(WRONG_PIN),
            "wrong-old-pin" => Some(WRONG_OLD_PIN),
            "halfway" => Some(HALFWAY),
            _ => None,
        };
        self.ask_keyring_pin(ask, error, window, cx);
        if state == "typed" {
            for field in self.keyring_pin_dialog(ask, None).2.into_iter().cloned().collect::<Vec<_>>() {
                field.update(cx, |field, cx| field.set_text("still-only".into(), cx));
            }
        }
        if state == "moving" {
            // Busy, as while the move runs; nothing runs.
            self.keyring_busy(true, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keyring::{REFUSED, UNSUPPORTED as NO_CHANGE};
    use to_pin::Step;

    #[test]
    fn a_failed_move_says_how_far_it_got() {
        assert_eq!(failed(Ask::Move, None, REFUSED), WRONG_PASSWORD);
        for step in [Step::Opened, Step::BackedUp, Step::Created, Step::CopiedOne, Step::Checked] {
            assert_eq!(failed(Ask::Move, Some(step), "copy"), HALFWAY, "{step:?}");
        }
        assert_eq!(failed(Ask::Move, Some(Step::Defaulted), "remove"), ALMOST);
        assert_eq!(failed(Ask::Follow, None, REFUSED), WRONG_OLD_PIN);
        assert_eq!(failed(Ask::Back, None, REFUSED), WRONG_OLD_PIN);
        assert_eq!(failed(Ask::Follow, None, NO_CHANGE), UNSUPPORTED);
        assert_eq!(failed(Ask::Create, None, "bus"), OTHER);
    }
}
