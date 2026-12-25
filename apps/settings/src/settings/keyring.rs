//! Lock screen and security › Keyring: Create keyring while there is none
//! (as the first saved key does), whether the keyring is unlocked,
//! with Lock now or Unlock; Ask after a restart (Denial asks for the
//! keyring password after the first PIN since a restart: its
//! `lockScreen.keyringAfterRestart`); the password the keyring takes; and
//! the keys saved in it, by app. Unlock here also lets the keyring ask
//! again after a Cancel (the declined marker). Read off the main thread
//! when the page shows, and again after each action.

use std::cell::Cell;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use denial_look_gpui::Icon;
use gpui::{AnyElement, Context, Div, div, prelude::*, px};

use super::{Layer, Settings};
use crate::keyring::{self, Outcome, Saved, State};
use denial_keyring::backup::{self, Backup};
use denial_keyring::rule::{Keyring, Paths};

/// The page reads again after this long while it shows.
const STALE: Duration = Duration::from_secs(2);

/// What the page's button does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Act {
    Create,
    Unlock,
    Lock,
}

#[derive(Default)]
pub(super) struct KeyringPage {
    state: Option<State>,
    saved: Vec<Saved>,
    /// When Settings saw the keyring unlock, for "Unlocked since".
    since: Option<u64>,
    busy: bool,
    said: Option<&'static str>,
    read_at: Cell<Option<Instant>>,
    /// Which password the keyring takes here, and has (`denial_keyring::rule`).
    rule: Option<Keyring>,
    /// A copy of the keyring from before the move to the PIN is kept.
    backup: bool,
    /// The lock has a PIN.
    pin_set: bool,
    /// Not now on the offer to open it with the PIN, until Settings closes.
    not_now: bool,
}

/// The rule, the backup and the PIN, read off the main thread; a backup
/// whose work is done (the PIN opened the keyring in a later boot) goes.
fn read_rule() -> (Keyring, bool, bool) {
    let Some(paths) = Paths::current() else {
        return (Keyring::Account, false, false);
    };
    let rule = paths.keyring();
    let copy = Backup::in_state(paths.state_dir());
    let opened = rule == Keyring::Pin && keyring::state() == State::Unlocked;
    let _ = copy.prune(&backup::boot_id().unwrap_or_default(), opened);
    (
        rule,
        copy.exists(),
        crate::lock::pin_length().unwrap_or(0) > 0,
    )
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Settings {
    fn keyring_read(&self, force: bool, cx: &mut Context<Self>) {
        let at = Instant::now();
        if !force
            && self
                .keyring
                .read_at
                .get()
                .is_some_and(|t| at.duration_since(t) < STALE)
        {
            return;
        }
        self.keyring.read_at.set(Some(at));
        let reading = cx.background_spawn(async {
            (
                keyring::state(),
                keyring::saved().unwrap_or_default(),
                read_rule(),
            )
        });
        cx.spawn(async move |this, cx| {
            let (state, saved, (rule, backup, pin_set)) = reading.await;
            let _ = this.update(cx, |this, cx| {
                let page = &mut this.keyring;
                if (page.rule, page.backup, page.pin_set) != (Some(rule), backup, pin_set) {
                    (page.rule, page.backup, page.pin_set) = (Some(rule), backup, pin_set);
                    cx.notify();
                }
                if state == State::Unlocked && page.state != Some(State::Unlocked) {
                    page.since = page.state.map(|_| now());
                }
                if page.state != Some(state) || page.saved != saved {
                    page.state = Some(state);
                    page.saved = saved;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Unlock, from this page, a route or a provider: clears the declined
    /// marker and asks for the password through the prompter.
    #[cfg_attr(not(feature = "ai-providers"), allow(dead_code))]
    pub(super) fn keyring_unlock(&mut self, cx: &mut Context<Self>) {
        self.keyring_act(Act::Unlock, cx);
    }

    pub(super) fn keyring_busy(&mut self, busy: bool, cx: &mut Context<Self>) {
        self.keyring.busy = busy;
        self.keyring.said = None;
        if !busy {
            self.keyring_read(true, cx);
        }
        cx.notify();
    }

    pub(super) fn keyring_is_busy(&self) -> bool {
        self.keyring.busy
    }

    pub(super) fn keyring_not_now(&self) -> bool {
        self.keyring.not_now
    }

    pub(super) fn keyring_set_not_now(&mut self, cx: &mut Context<Self>) {
        self.keyring.not_now = true;
        cx.notify();
    }

    pub(super) fn keyring_pin_set(&self) -> bool {
        self.keyring.pin_set
    }

    /// Runs `work` off the main thread, then says `done` or that it failed.
    pub(super) fn keyring_run(
        &mut self,
        cx: &mut Context<Self>,
        work: fn() -> keyring::Result<()>,
        done: &'static str,
    ) {
        self.keyring_busy(true, cx);
        let running = cx.background_spawn(async move { work() });
        cx.spawn(async move |this, cx| {
            let result = running.await;
            let _ = this.update(cx, |this, cx| {
                this.keyring_busy(false, cx);
                this.note(
                    if result.is_ok() {
                        done
                    } else {
                        "That did not work; the journal says why"
                    },
                    cx,
                );
            });
        })
        .detach();
    }

    fn keyring_act(&mut self, act: Act, cx: &mut Context<Self>) {
        self.keyring.busy = true;
        self.keyring.said = None;
        cx.notify();
        let acting = cx.background_spawn(async move {
            let window = "denial:app=org.denialwm.Settings;for=Keyring";
            match act {
                Act::Unlock => keyring::unlock(window),
                Act::Create => keyring::create(window),
                Act::Lock => keyring::lock().map(|_| Outcome::Done),
            }
        });
        cx.spawn(async move |this, cx| {
            let result = acting.await;
            let _ = this.update(cx, |this, cx| {
                this.keyring.busy = false;
                this.keyring.said = match result {
                    Ok(Outcome::Done) if act != Act::Lock => {
                        this.keyring.since = Some(now());
                        None
                    }
                    Ok(Outcome::Done) => None,
                    Ok(Outcome::Dismissed) if act == Act::Create => {
                        Some("Not created: the password was not given")
                    }
                    Ok(Outcome::Dismissed) => Some("Still locked: the password was not given"),
                    Err(_) if act == Act::Create => {
                        Some("The keyring could not be created; the journal says why")
                    }
                    Err(_) => Some("The keyring did not answer"),
                };
                this.keyring_read(true, cx);
                #[cfg(feature = "ai-providers")]
                this.ai_refresh(true, cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn keyring_screen(&self, layer: Layer, cx: &mut Context<Self>) -> Vec<Div> {
        self.keyring_read(false, cx);
        let page = &self.keyring;
        let live = layer.live() && !page.busy;
        let rule = page.rule.unwrap_or(Keyring::Account);
        let pin = matches!(rule, Keyring::Pin | Keyring::AccountWantsPin);
        let twenty_four = crate::catalog::find("time.24").is_some_and(|item| self.on(item));
        let (glyph, title, line, action): (Icon, String, &str, Option<(&'static str, Act)>) =
            match page.state {
                None => (Icon::Lock, "Reading…".into(), "", None),
                Some(State::Unavailable) => (
                    Icon::Alert,
                    "No keyring service".into(),
                    "Nothing on this phone keeps keys yet. Saving a key needs one.",
                    None,
                ),
                Some(State::Missing) => (
                    Icon::Lock,
                    "No keyring yet".into(),
                    if pin {
                        "Your PIN will open it when you unlock the phone."
                    } else {
                        "Create it with your account password. Saving a key creates it too."
                    },
                    Some(("Create keyring", Act::Create)),
                ),
                Some(State::Locked) => (
                    Icon::Lock,
                    "Locked".into(),
                    match rule {
                        Keyring::Pin => {
                            "Unlocking the phone with your PIN opens it. Background jobs skip what needs a key until then."
                        }
                        Keyring::OldPin => {
                            "Only your old PIN opens it. Background jobs skip what needs a key."
                        }
                        _ => {
                            "An app that needs a key asks for the password. Background jobs skip what needs a key."
                        }
                    },
                    Some(("Unlock", Act::Unlock)),
                ),
                Some(State::Unlocked) => (
                    Icon::Unlock,
                    match page.since {
                        Some(at) => format!(
                            "Unlocked since {}",
                            crate::clock::time_text(
                                &crate::clock::local(at as libc::time_t),
                                twenty_four
                            )
                        ),
                        None => "Unlocked".into(),
                    },
                    "Stays unlocked until you restart. Locking the screen does not lock it.",
                    Some(("Lock now", Act::Lock)),
                ),
            };
        let button = action.map(|(label, act)| {
            div()
                .flex_none()
                .child(
                    self.button(
                        "keyring-act",
                        if page.busy { "…" } else { label },
                        crate::settings::parts::Fill::Control,
                        live,
                        cx,
                        move |this, window, cx| {
                            if act == Act::Create && pin {
                                this.ask_keyring_pin(
                                    super::keyring_pin::Ask::Create,
                                    None,
                                    window,
                                    cx,
                                );
                            } else {
                                this.keyring_act(act, cx);
                            }
                        },
                    )
                    .flex_none(),
                )
                .into_any_element()
        });
        let line = page.said.unwrap_or(line);
        let head = self
            .frame_lit("keyring-state", false)
            .flex()
            .items_center()
            .gap(px(self.row_gap()))
            .child(self.tile(glyph, self.tile_size()).self_start())
            .child(self.text_column(title, (!line.is_empty()).then(|| line.into())))
            .children(button);
        let mut parts = vec![self.group().child(head)];
        let missing = page.state == Some(State::Missing);
        parts.extend(self.keyring_pin_island(rule, missing, page.backup, layer, cx));
        let after = Some(if rule == Keyring::Pin || (pin && missing) {
            &crate::catalog::KEYRING_AFTER_RESTART_PIN
        } else {
            &crate::catalog::KEYRING_AFTER_RESTART
        });
        let mut unlocking: Vec<AnyElement> = Vec::new();
        if let Some(item) = after {
            unlocking.push(
                self.setting(item, true, false, layer, cx)
                    .into_any_element(),
            );
        }
        unlocking.push(
            self.row("keyring-password", None, "Password", None, (false, true))
                .child(self.value(match rule {
                    Keyring::Pin => "Your PIN",
                    Keyring::AccountWantsPin if missing => "Your PIN",
                    Keyring::OldPin => "Your old PIN",
                    _ => "Your account password",
                }))
                .into_any_element(),
        );
        let rows = unlocking
            .into_iter()
            .enumerate()
            .fold(self.group(), |group, (ix, row)| {
                group
                    .when(ix > 0, |g| g.child(self.separator(self.row_pad())))
                    .child(row)
            });
        parts.push(self.named(Some("Unlocking".into()), false, rows));
        if page.backup {
            parts.push(self.body_text("A copy of the keyring as it was is kept, owner only, until your PIN has opened the keyring after a restart. Then it is deleted.", self.ink3()).px(px(self.row_pad())));
        }
        let ai: Vec<&str> = page
            .saved
            .iter()
            .filter(|s| s.service == keyring::AI_SERVICE)
            .map(|s| {
                if s.label.is_empty() {
                    s.account.as_str()
                } else {
                    s.label.as_str()
                }
            })
            .collect();
        let count = match ai.len() {
            0 => "None".to_owned(),
            1 => "1 key".to_owned(),
            n => format!("{n} keys"),
        };
        let ai_row = self
            .row(
                "keyring-ai",
                None,
                "AI providers",
                (!ai.is_empty()).then(|| ai.join(", ").into()),
                (true, false),
            )
            .child(self.value(count))
            .child(self.chevron());
        let ai_row = self.live(ai_row, layer.live(), cx, |this, window, cx| {
            if let Some(page) = crate::catalog::page("ai-providers") {
                this.open(super::Screen::Page(page), window, cx);
            }
        });
        let others = page
            .saved
            .iter()
            .filter(|s| s.service != keyring::AI_SERVICE)
            .count();
        let others = match others {
            0 => "None".to_owned(),
            1 => "1 item".to_owned(),
            n => format!("{n} items"),
        };
        let other = self
            .row("keyring-other", None, "Other apps", None, (false, true))
            .child(self.value(others));
        let saved = self
            .group()
            .child(ai_row)
            .child(self.separator(self.row_pad()))
            .child(other);
        parts.push(self.named(Some("Saved keys".into()), false, saved));
        parts
    }
}
