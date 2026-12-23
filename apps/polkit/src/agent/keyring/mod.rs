//! The keyring prompter: the agent also owns `org.gnome.keyring.SystemPrompter`
//! on the session bus, so the keyring daemon (gnome-keyring or oo7) asks
//! for passwords through Denial's own card instead of gcr's.
//!
//! The protocol is gcr's (`GcrSystemPrompter`): a caller begins prompting
//! with its callback object, the prompter answers `PromptReady` with the
//! first half of a secret exchange, the caller asks `PerformPrompt`
//! (`password` or `confirm`), the prompter answers `PromptReady` with
//! `yes` and the password sealed in the exchange, or `no`, and the caller
//! stops prompting. One caller is served at a time; others wait.
//!
//! Who asks is unknown: GNOME Keyring 50 passes the asking app's window id
//! on empty, so the card says "An app" unless a Denial hint arrives, and a
//! hint is only words. After Cancel, or three wrong passwords, the
//! declined marker (`denial_keyring::declined`) holds unlock prompts back
//! until the next screen unlock or Unlock in Settings: they answer `no` at
//! once, with no card. A new keyring's password is checked against the
//! account password with PAM (`pam`) before it goes to the daemon, unless
//! the user chose one of their own.

mod bus;
#[cfg(test)]
mod live_tests;
mod pam;
mod props;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;

use denial_keyring::exchange::Exchange;
use serde_json::{Value, json};
use zbus::zvariant::OwnedValue;
use zeroize::Zeroizing;

pub use bus::run;
use props::Props;

use super::ui;

/// Wrong passwords before the prompter stops asking.
const ATTEMPTS: u8 = 3;

/// One caller's callback object.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Caller {
    /// Its unique bus name.
    pub name: String,
    pub path: String,
}

/// What reaches the prompter: the bus's calls, the card and PAM.
pub enum Command {
    Begin(Caller),
    Perform {
        caller: Caller,
        kind: String,
        changed: HashMap<String, OwnedValue>,
        exchange: String,
    },
    Stop(Caller),
    /// A bus name left the bus.
    Vanished(String),
    Ui(u64, ui::Input),
    UiClosed(u64),
    /// PAM's verdict on the account password typed on card `id`.
    Checked(u64, bool, Zeroizing<String>),
}

/// What the prompter does outside itself; the bus's in use, a record in
/// the tests.
pub trait Effects {
    /// `PromptReady(reply, properties, exchange)` on the caller's callback.
    fn ready(
        &mut self,
        caller: &Caller,
        reply: &str,
        props: HashMap<String, OwnedValue>,
        exchange: String,
    );
    /// `PromptDone()` on the caller's callback.
    fn done(&mut self, caller: &Caller);
    /// Starts card `id`.
    fn show(&mut self, id: u64) -> Result<Box<dyn Card>, String>;
    /// Checks `password` against the account's with PAM, off this thread,
    /// then sends `Command::Checked(id, ..)`.
    fn check(&mut self, id: u64, password: Zeroizing<String>);
}

/// A card on screen.
pub trait Card {
    fn send(&self, message: Value);
}

impl Card for ui::Ui {
    fn send(&self, message: Value) {
        ui::Ui::send(self, message);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Asked {
    /// Unlock: the keyring's password.
    Unlock,
    /// A new keyring: the account password, or one chosen and typed twice.
    Create,
    /// A yes or no.
    Confirm,
}

/// What the active caller waits for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Waiting {
    /// Its next `PerformPrompt`, or `StopPrompting`.
    Caller,
    /// The card's answer to prompt number `prompt`.
    Card { asked: Asked, prompt: u64 },
    /// PAM's verdict on the account password typed for `prompt`.
    Pam { prompt: u64 },
}

struct Active {
    caller: Caller,
    exchange: Exchange,
    props: Props,
    waiting: Waiting,
    card: Option<(u64, Box<dyn Card>)>,
    failures: u8,
    /// Denial asked right after the first PIN since a restart (its hint
    /// file): the card says so, and Later leaves later prompts free.
    restart: bool,
}

pub struct Prompter<E: Effects> {
    effects: E,
    /// The declined marker; none without a runtime folder, and then nothing
    /// is held back.
    declined: Option<PathBuf>,
    active: Option<Active>,
    waiting: VecDeque<Caller>,
    next_id: u64,
}

impl<E: Effects> Prompter<E> {
    pub fn new(effects: E, declined: Option<PathBuf>) -> Self {
        Self {
            effects,
            declined,
            active: None,
            waiting: VecDeque::new(),
            next_id: 0,
        }
    }

    /// Handles one command; a call from the bus gets its answer back.
    pub fn command(&mut self, command: Command) -> Result<(), String> {
        match command {
            Command::Begin(caller) => self.begin(caller),
            Command::Perform {
                caller,
                kind,
                changed,
                exchange,
            } => self.perform(caller, &kind, &changed, &exchange),
            Command::Stop(caller) => {
                self.stop(&caller);
                Ok(())
            }
            Command::Vanished(name) => {
                self.waiting.retain(|caller| caller.name != name);
                if let Some(caller) = self.active.as_ref().map(|a| a.caller.clone())
                    && caller.name == name
                {
                    self.active = None;
                    self.next();
                }
                Ok(())
            }
            Command::Ui(id, input) => {
                self.card_input(id, input);
                Ok(())
            }
            Command::UiClosed(id) => {
                if self.card_id() == Some(id) {
                    self.card_input(id, ui::Input::Cancel);
                    if let Some(active) = &mut self.active {
                        active.card = None;
                    }
                }
                Ok(())
            }
            Command::Checked(id, ok, password) => {
                self.checked(id, ok, password);
                Ok(())
            }
        }
    }

    fn begin(&mut self, caller: Caller) -> Result<(), String> {
        let known = self.active.as_ref().is_some_and(|a| a.caller == caller)
            || self.waiting.contains(&caller);
        if known {
            return Err("Already begun prompting for this prompt callback".into());
        }
        // A daemon that begins a new prompt while its last one waits on it
        // is done with the last one, though it has not said so: gnome-keyring
        // 50 stops an answered prompt only when it lets the object go.
        if let Some(active) = &self.active
            && active.caller.name == caller.name
            && active.waiting == Waiting::Caller
        {
            let old = active.caller.clone();
            self.stop(&old);
        }
        self.waiting.push_back(caller);
        self.next();
        Ok(())
    }

    /// Serves the next waiting caller once none is active.
    fn next(&mut self) {
        while self.active.is_none() {
            let Some(caller) = self.waiting.pop_front() else {
                return;
            };
            let Ok(exchange) = Exchange::new() else {
                self.effects.done(&caller);
                continue;
            };
            self.effects
                .ready(&caller, "", HashMap::new(), exchange.begin());
            self.active = Some(Active {
                caller,
                exchange,
                props: Props::default(),
                waiting: Waiting::Caller,
                card: None,
                failures: 0,
                restart: false,
            });
        }
    }

    fn perform(
        &mut self,
        caller: Caller,
        kind: &str,
        changed: &HashMap<String, OwnedValue>,
        exchange: &str,
    ) -> Result<(), String> {
        let declined = self.declined.clone();
        let active = match &mut self.active {
            Some(active) if active.caller == caller => active,
            _ => return Err("Not begun prompting for this prompt callback".into()),
        };
        if active.waiting != Waiting::Caller {
            return Err("Already performing a prompt for this prompt callback".into());
        }
        active
            .exchange
            .receive(exchange)
            .map_err(|_| "Invalid secret exchange received".to_owned())?;
        active.props.update(changed);
        let asked = match kind {
            "password" if active.props.password_new => Asked::Create,
            "password" => Asked::Unlock,
            "confirm" => Asked::Confirm,
            _ => return Err("Invalid type argument".into()),
        };
        if asked == Asked::Unlock {
            if active.card.is_none() && active.failures == 0 {
                active.restart = declined
                    .as_deref()
                    .and_then(|marker| marker.parent())
                    .is_some_and(|folder| take_hint(&folder.join(HINT)));
            }
            if !active.restart
                && declined
                    .as_deref()
                    .is_some_and(denial_keyring::declined::is_set_at)
            {
                // Cancelled before: no card until the next screen unlock.
                self.answer(false, None);
                return Ok(());
            }
            if !active.props.warning.is_empty() {
                active.failures += 1;
            }
            if active.failures >= ATTEMPTS {
                if let Some((_, card)) = &active.card {
                    card.send(json!({"type": "failed", "text": "Wrong password three times."}));
                }
                self.decline();
                self.answer(false, None);
                return Ok(());
            }
        }
        self.ask(asked);
        Ok(())
    }

    /// Shows the card for `asked`, starting it when there is none yet.
    fn ask(&mut self, asked: Asked) {
        self.next_id += 1;
        let prompt = self.next_id;
        let Some(active) = &mut self.active else {
            return;
        };
        if active.card.is_none() {
            match self.effects.show(prompt) {
                Ok(card) => active.card = Some((prompt, card)),
                Err(error) => {
                    eprintln!("denial-polkit-agent: keyring prompt: {error}");
                    self.answer(false, None);
                    return;
                }
            }
        }
        let active = self.active.as_mut().expect("still active");
        let (app, target) = active.props.hint();
        let request = json!({
            "type": "request",
            "schema": 1,
            "kind": match asked { Asked::Unlock => "unlock", Asked::Create => "create", Asked::Confirm => "confirm" },
            "prompt": prompt,
            "app": app,
            "for": target,
            "message": active.props.message,
            "description": active.props.description,
            "wrong": !active.props.warning.is_empty() && asked == Asked::Unlock,
            "restart": active.restart && asked == Asked::Unlock,
            "triesLeft": ATTEMPTS - active.failures.min(ATTEMPTS),
            "choice": (!active.props.choice_label.is_empty()).then(|| active.props.choice_label.clone()),
            "continueLabel": active.props.continue_label,
            // What opens the keyring here, so the card asks for that.
            "word": denial_keyring::rule::keyring().unlock_word(),
        });
        if let Some((_, card)) = &active.card {
            card.send(request);
        }
        active.waiting = Waiting::Card { asked, prompt };
    }

    fn card_id(&self) -> Option<u64> {
        self.active.as_ref()?.card.as_ref().map(|(id, _)| *id)
    }

    fn card_input(&mut self, id: u64, input: ui::Input) {
        if self.card_id() != Some(id) {
            return;
        }
        let Some(Waiting::Card { asked, prompt }) = self.active.as_ref().map(|a| a.waiting) else {
            return;
        };
        match input {
            ui::Input::Cancel => {
                let restart = self.active.as_ref().is_some_and(|a| a.restart);
                if asked == Asked::Unlock && !restart {
                    self.decline();
                }
                self.answer(false, None);
            }
            ui::Input::Response {
                prompt: p,
                ref text,
            } if p == prompt => {
                let text = Zeroizing::new(text.clone());
                match asked {
                    Asked::Unlock => self.answer(true, Some(text)),
                    Asked::Confirm => self.answer(true, None),
                    Asked::Create => {
                        if let Some(active) = &mut self.active {
                            active.waiting = Waiting::Pam { prompt };
                        }
                        self.effects.check(id, text);
                    }
                }
            }
            ui::Input::Chosen {
                prompt: p,
                ref text,
            } if p == prompt && asked == Asked::Create => {
                self.answer(true, Some(Zeroizing::new(text.clone())));
            }
            _ => {}
        }
    }

    fn checked(&mut self, id: u64, ok: bool, password: Zeroizing<String>) {
        let Some(Waiting::Pam { prompt }) = self.active.as_ref().map(|a| a.waiting) else {
            return;
        };
        if self.card_id() != Some(id) {
            return;
        }
        if ok {
            return self.answer(true, Some(password));
        }
        let active = self.active.as_mut().expect("checked");
        if let Some((_, card)) = &active.card {
            card.send(json!({"type": "error", "text": "That is not your account password."}));
        }
        // The card keeps its prompt number: the next reply answers it.
        active.waiting = Waiting::Card {
            asked: Asked::Create,
            prompt,
        };
    }

    /// `PromptReady` with `yes` and the password, or `no`.
    fn answer(&mut self, yes: bool, secret: Option<Zeroizing<String>>) {
        let Some(active) = &mut self.active else {
            return;
        };
        let sealed = active.exchange.send(secret.as_ref().map(|s| s.as_bytes()));
        let Ok(sealed) = sealed else {
            return;
        };
        active.waiting = Waiting::Caller;
        if active.props.password_new {
            active.props.password_strength =
                props::strength(secret.as_ref().map_or("", |s| s.as_str()));
        }
        let reply = if yes { "yes" } else { "no" };
        let changed = active.props.changed();
        let caller = active.caller.clone();
        self.effects.ready(&caller, reply, changed, sealed);
        if !yes {
            // The card is gone, as gcr's dialog closes on Cancel: say so
            // with PromptDone and serve the next caller. A caller may still
            // stop prompting after it; that finds nothing to stop.
            self.stop(&caller);
        }
    }

    fn decline(&self) {
        if let Some(marker) = &self.declined
            && let Err(error) = denial_keyring::declined::set_at(marker)
        {
            eprintln!("denial-polkit-agent: could not hold keyring prompts back: {error}");
        }
    }

    fn stop(&mut self, caller: &Caller) {
        self.waiting.retain(|waiting| waiting != caller);
        if self.active.as_ref().is_some_and(|a| &a.caller == caller) {
            // Dropping the card ends its process.
            self.active = None;
            self.effects.done(caller);
        }
        self.next();
    }
}

/// The hint Denial leaves beside the declined marker just before it asks to
/// unlock the keyring after the first PIN since a restart.
const HINT: &str = "after-restart";
/// A hint older than this is stale: it was not for this prompt.
const HINT_FRESH: std::time::Duration = std::time::Duration::from_secs(120);

/// Whether a fresh hint is there; it is used up either way. Words only:
/// any app of the user could leave it.
fn take_hint(path: &std::path::Path) -> bool {
    let fresh = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|at| at.elapsed().ok())
        .is_some_and(|age| age < HINT_FRESH);
    let _ = std::fs::remove_file(path);
    fresh
}
