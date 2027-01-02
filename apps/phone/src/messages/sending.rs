//! What goes out: a text from the composer, and one that did not go, again.

use denial_look::words::tr;
use std::collections::HashSet;
use std::time::Duration;

use ::phone::dmail::Messages1Proxy;
use gpui::Context;

use super::stands::{self, Now, PATIENCE, Shown, stands, within};
use super::{Messages, Screen, send_on};
use crate::conversations::{self, Again, Conversation, Message};

impl Messages {
    pub(super) fn send(&mut self, cx: &mut Context<Self>) {
        let Screen::Thread(peer) = self.screen.clone() else {
            return;
        };
        let text = self.composer.read(cx).text().trim().to_owned();
        if text.is_empty()
            || self.cannot_send_to(&peer).is_some()
            || !conversations::replyable(&peer)
        {
            return;
        }
        if self.is_sample(&peer) {
            self.composer.update(cx, |composer, cx| composer.clear(cx));
            self.drafts.set(&peer, "");
            self.thread_list.scroll_to_end();
            return self.add_sample_message(&peer, text);
        }
        let Some(dmail) = self.dmail() else {
            return;
        };
        self.composer.update(cx, |composer, cx| composer.clear(cx));
        self.drafts.set(&peer, "");
        self.thread_list.scroll_to_end();
        let slot = self.sim_for(&peer);
        cx.spawn(async move |this, cx| {
            let sent = send_on(&dmail, slot, &peer, &text).await;
            let _ = this.update(cx, |view, cx| match sent {
                // MessageChanged settles its state.
                Ok(_) => {
                    view.sent_on(&peer, slot);
                    view.refresh(&peer, cx)
                }
                Err(error) => view.unsent(&peer, text, error, cx),
            });
        })
        .detach();
    }

    /// dmail refused a message, or gave no answer: it goes back into the
    /// composer, unless something new was typed there.
    fn unsent(&mut self, peer: &str, text: String, error: zbus::Error, cx: &mut Context<Self>) {
        eprintln!("phone: sending: {error}");
        let open = matches!(&self.screen, Screen::Thread(open) if open == peer);
        if open && self.composer.read(cx).text().is_empty() {
            self.composer
                .update(cx, |composer, cx| composer.set_text(text, cx));
        }
        let note = match kept_nothing(&error) {
            true => tr("Not sent"),
            false => tr("May not have been sent"),
        };
        self.note(note, cx);
    }

    /// How `message` goes again: not while dmail is asked to send it, nor when
    /// it has a picture or another file.
    pub(super) fn again(&self, message: &Message) -> Again {
        let files = |c: &Conversation| c.attachments.get(&message.id).map(Vec::is_empty);
        let open = self.open_thread().map(|index| &self.conversations[index]);
        let attached = open.and_then(files) == Some(false);
        message.again(attached || self.asked.holds(message))
    }

    /// Sends a message that did not go out or arrive again, as a new one in
    /// place of it.
    pub(super) fn retry(&mut self, id: u64, cx: &mut Context<Self>) {
        let Screen::Thread(peer) = self.screen.clone() else {
            return;
        };
        if let Some((_, reason)) = self.cannot_send_to(&peer) {
            return self.note(reason, cx);
        }
        let Some(message) = self.message(id).filter(|m| self.again(m) != Again::No) else {
            return;
        };
        let old = Shown::of(&peer, message);
        if self.is_sample(&peer) {
            self.forget(id);
            return self.add_sample_message(&peer, old.text);
        }
        let Some(dmail) = self.dmail() else {
            return;
        };
        if !self.asked.start(&old) {
            return;
        }
        // It reads as on its way until dmail answers.
        cx.notify();
        let slot = self.sim_for(&peer);
        cx.spawn(async move |this, cx| {
            let went = again(&dmail, slot, &old, PATIENCE).await;
            let _ = this.update(cx, |view, cx| {
                view.asked.end(&old);
                if matches!(went, Went::New | Went::Twofold(_)) {
                    view.sent_on(&peer, slot);
                }
                match went {
                    Went::New => view.forget(id),
                    Went::Twofold(error) => {
                        eprintln!("phone: deleting what went again: {error}");
                        view.asked.went(&old);
                        view.note(tr("Not deleted"), cx);
                    }
                    Went::Gone => view.taken_elsewhere(id),
                    // Rereading the thread shows what it is now.
                    Went::Changed | Went::Attached => {}
                    Went::Unasked(error) => {
                        eprintln!("phone: before sending again: {error}");
                        view.note(tr("The modem does not answer"), cx);
                    }
                    Went::Not(error) => {
                        eprintln!("phone: sending again: {error}");
                        view.note(tr("Not sent"), cx);
                    }
                    Went::Unclear(error) => {
                        eprintln!("phone: sending again: {error}");
                        view.doubt(id);
                        view.note(tr("May not have been sent"), cx);
                    }
                }
                view.refresh(&peer, cx);
            });
        })
        .detach();
    }

    /// Deletes message `id` in dmail, or the one of the blocked folder.
    pub(super) fn delete_message(&mut self, id: u64, cx: &mut Context<Self>) {
        // dmail has no such number: a sample, or a text another app took.
        if crate::sample_messages::is_sample_id(id) {
            return self.forget(id);
        }
        let (Some(dmail), Some(shown)) = (self.dmail(), self.shown_message(id)) else {
            return;
        };
        self.asked.deletes(&shown);
        cx.spawn(async move |this, cx| {
            let deleted = stands::delete(&dmail, &shown).await;
            let _ = this.update(cx, |view, cx| {
                view.asked.end(&shown);
                match deleted {
                    Ok(()) => view.forget(id),
                    Err(error) => {
                        eprintln!("phone: deleting: {error}");
                        view.note(tr("Not deleted"), cx);
                    }
                }
                if !shown.blocked {
                    view.refresh(&shown.peer, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Message `id` of the open thread, or of the blocked folder while that is
    /// open.
    fn shown_message(&self, id: u64) -> Option<Shown> {
        if let Some(row) = self.blocked_row(id) {
            return Some(Shown {
                peer: row.1.clone(),
                id,
                outgoing: false,
                text: row.2.clone(),
                time: row.3,
                state: String::new(),
                blocked: true,
            });
        }
        let peer = &self.conversations[self.open_thread()?].peer;
        Some(Shown::of(peer, self.message(id)?))
    }

    /// Another app took message `id` out of dmail: its line stays until dmail
    /// has the text anew.
    fn taken_elsewhere(&mut self, id: u64) {
        let Some(index) = self.open_thread() else {
            return;
        };
        let mut messages = self.conversations[index].messages.iter_mut();
        if let Some(message) = messages.find(|m| m.id == id) {
            message.take_elsewhere();
            self.let_go(&[id]);
            self.retime();
        }
    }

    /// Nobody knows whether message `id` went: until dmail says more, it reads
    /// so, and a tap does not send it.
    fn doubt(&mut self, id: u64) {
        let messages = self.conversations.iter_mut().flat_map(|c| &mut c.messages);
        for message in messages.filter(|m| m.id == id) {
            message.state = "failed".into();
        }
    }
}

/// What became of a message that was to go again.
#[derive(Debug)]
enum Went {
    /// dmail has the new one, and the old one is gone.
    New,
    /// dmail has the new one, and could not delete the old one.
    Twofold(zbus::Error),
    /// Nothing went: dmail has the old one no more. Another app took it, and
    /// may send it itself.
    Gone,
    /// Nothing went: dmail has the old one in another state by now.
    Changed,
    /// Nothing went: dmail did not say, or not in time, what it has.
    Unasked(zbus::Error),
    /// Nothing went: it has a picture or another file, and `Send` takes words
    /// alone.
    Attached,
    /// Nothing went.
    Not(zbus::Error),
    /// dmail may have the new one: its answer never came.
    Unclear(zbus::Error),
}

/// Has dmail send `old` again, on the SIM in `slot` where there are two, and
/// deletes it once dmail has the new one.
///
/// dmail is asked first what it has now. Another app can have taken the text
/// back to send it itself (Whomever does), of which dmail tells nobody; and
/// dmail gives a deleted message's number to the next one.
async fn again(
    dmail: &Messages1Proxy<'_>,
    slot: Option<u8>,
    old: &Shown,
    patience: Duration,
) -> Went {
    let has = async { Ok((stands(dmail, old).await?, attached(dmail, old.id).await?)) };
    match within(patience, has).await {
        Err(error) => return Went::Unasked(error),
        Ok((Now::Other, _)) => return Went::Gone,
        Ok((Now::Same(state), _)) if state != old.state => return Went::Changed,
        Ok((_, true)) => return Went::Attached,
        Ok((Now::Same(_), false)) => {}
    }
    match send_on(dmail, slot, &old.peer, &old.text).await {
        Ok(_) => {}
        Err(error) if kept_nothing(&error) => return Went::Not(error),
        Err(error) => return Went::Unclear(error),
    }
    // Another app can have deleted the old one meanwhile, and then the new one
    // or a received one has its number.
    match stands::delete(dmail, old).await {
        Ok(()) => Went::New,
        Err(error) if is(&error, &["org.dmail.Error.InvalidArgs"]) => Went::New,
        Err(error) => Went::Twofold(error),
    }
}

/// Whether message `id` came with a picture or another file.
async fn attached(dmail: &Messages1Proxy<'_>, id: u64) -> zbus::Result<bool> {
    match dmail.list_parts(id).await {
        Ok(parts) => Ok(!parts.is_empty()),
        // A dmail from before pictures has none.
        Err(error) if is(&error, &["org.freedesktop.DBus.Error.UnknownMethod"]) => Ok(false),
        Err(error) => Err(error),
    }
}

/// Whether an error is one of `names` on the bus.
fn is(error: &zbus::Error, names: &[&str]) -> bool {
    matches!(error, zbus::Error::MethodError(name, ..) if names.contains(&name.as_str()))
}

/// Whether a failed `Send` proves that dmail did not take the message. An
/// answer that never came, or a dmail that ends, proves nothing.
fn kept_nothing(error: &zbus::Error) -> bool {
    is(
        error,
        &[
            "org.dmail.Error.InvalidArgs",
            "org.dmail.Error.NotReady",
            "org.dmail.Error.NotSupported",
            "org.freedesktop.DBus.Error.AccessDenied",
            "org.freedesktop.DBus.Error.NameHasNoOwner",
            "org.freedesktop.DBus.Error.ServiceUnknown",
            "org.freedesktop.DBus.Error.UnknownMethod",
        ],
    )
}

/// The messages dmail was asked to send again or delete, by number and time: dmail gives
/// a deleted message's number to another one.
#[derive(Default)]
pub(super) struct Asked {
    /// Those it has not answered yet.
    waiting: HashSet<(u64, i64)>,
    /// Those that went, but that dmail could not delete.
    gone: HashSet<(u64, i64)>,
    /// Those it was asked to delete.
    deleted: HashSet<(u64, i64)>,
}

impl Asked {
    /// Whether to ask for `old` now: not twice before dmail answers, and not
    /// for one that went.
    fn start(&mut self, old: &Shown) -> bool {
        let key = (old.id, old.time);
        !self.gone.contains(&key) && self.waiting.insert(key)
    }

    /// dmail answered.
    fn end(&mut self, old: &Shown) {
        self.waiting.remove(&(old.id, old.time));
        self.deleted.remove(&(old.id, old.time));
    }

    /// dmail is asked to delete `old`.
    fn deletes(&mut self, old: &Shown) {
        self.deleted.insert((old.id, old.time));
    }

    /// `message` leaves dmail because Phone asked for that.
    pub(super) fn leaves(&self, message: &Message) -> bool {
        self.waits(message) || self.deleted.contains(&(message.id, message.time))
    }

    /// `old` went, and is still in dmail.
    fn went(&mut self, old: &Shown) {
        self.gone.insert((old.id, old.time));
    }

    /// dmail has not said yet whether it takes `message`.
    pub(super) fn waits(&self, message: &Message) -> bool {
        self.waiting.contains(&(message.id, message.time))
    }

    /// Whether `message` must not go once more.
    pub(super) fn holds(&self, message: &Message) -> bool {
        self.waits(message) || self.gone.contains(&(message.id, message.time))
    }
}

#[cfg(test)]
#[path = "sending_tests.rs"]
mod tests;
