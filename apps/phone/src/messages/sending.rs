//! What goes out: a text from the composer, and one that did not go, again.

use denial_look::words::tr;
use std::collections::HashSet;

use ::phone::dmail::{MessageRow, Messages1Proxy};
use gpui::Context;

use super::{Messages, PAGE, Screen};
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
        cx.spawn(async move |this, cx| {
            let sent = dmail.send(&peer, &text).await;
            let _ = this.update(cx, |view, cx| match sent {
                // MessageChanged settles its state.
                Ok(_) => view.refresh(&peer, cx),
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
        let id = message.id;
        let files = |c: &Conversation| c.attachments.get(&id).is_some_and(|f| !f.is_empty());
        let attached = self.conversations.iter().any(files);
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
        let old = Old::of(message);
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
        cx.spawn(async move |this, cx| {
            let went = again(&dmail, &peer, &old).await;
            let _ = this.update(cx, |view, cx| {
                view.asked.end(&old);
                match went {
                    Went::New => view.forget(id),
                    Went::Twofold(error) => {
                        eprintln!("phone: deleting what went again: {error}");
                        view.asked.went(&old);
                        view.note(tr("Not deleted"), cx);
                    }
                    Went::Gone => {
                        view.forget(id);
                        view.note(tr("Removed by another app"), cx);
                    }
                    // Rereading the thread shows what it is now.
                    Went::Changed | Went::Attached => {}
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
}

impl Messages {
    /// Nobody knows whether message `id` went: until dmail says more, it reads
    /// so, and a tap does not send it.
    fn doubt(&mut self, id: u64) {
        let messages = self.conversations.iter_mut().flat_map(|c| &mut c.messages);
        for message in messages.filter(|m| m.id == id) {
            message.state = "failed".into();
        }
    }
}

/// A message that is to go again, as it is shown.
pub(super) struct Old {
    id: u64,
    text: String,
    time: i64,
    state: String,
}

impl Old {
    fn of(message: &Message) -> Self {
        Self {
            id: message.id,
            text: message.text.clone(),
            time: message.time,
            state: message.state.clone(),
        }
    }

    /// It as dmail lists it.
    fn row(&self) -> MessageRow {
        let (text, state) = (self.text.clone(), self.state.clone());
        (self.id, true, text, self.time, state)
    }
}

/// What became of a message that was to go again.
#[derive(Debug)]
enum Went {
    /// dmail has the new one, and the old one is gone.
    New,
    /// dmail has the new one, and could not delete the old one.
    Twofold(zbus::Error),
    /// Nothing went: dmail has the old one no more. Another app deleted it,
    /// and may send it itself.
    Gone,
    /// Nothing went: dmail says something else of the old one by now.
    Changed,
    /// Nothing went: it has a picture or another file, and `Send` takes words
    /// alone.
    Attached,
    /// Nothing went.
    Not(zbus::Error),
    /// dmail may have the new one: its answer never came.
    Unclear(zbus::Error),
}

/// Has dmail send `old` again, and deletes it once dmail has the new one.
///
/// dmail is asked first what it has now. Another app can have taken the text
/// back to send it itself (Whomever does), of which dmail tells nobody; and
/// dmail gives a deleted message's number to the next one.
async fn again(dmail: &Messages1Proxy<'_>, peer: &str, old: &Old) -> Went {
    // dmail lists by second, older than `before`.
    let rows = match dmail.list_messages(peer, old.time + 1, PAGE).await {
        Ok(rows) => rows,
        Err(error) => return Went::Not(error),
    };
    match rows.into_iter().find(|row| row.0 == old.id) {
        None => return Went::Gone,
        Some(row) if row != old.row() => return Went::Changed,
        Some(_) => {}
    }
    match dmail.list_parts(old.id).await {
        Ok(parts) if parts.is_empty() => {}
        Ok(_) => return Went::Attached,
        // A dmail from before pictures has none.
        Err(error) if is(&error, &["org.freedesktop.DBus.Error.UnknownMethod"]) => {}
        Err(error) => return Went::Not(error),
    }
    match dmail.send(peer, &old.text).await {
        Ok(_) => {}
        Err(error) if kept_nothing(&error) => return Went::Not(error),
        Err(error) => return Went::Unclear(error),
    }
    match dmail.delete(old.id).await {
        Ok(()) => Went::New,
        Err(error) if is(&error, &["org.dmail.Error.InvalidArgs"]) => Went::New,
        Err(error) => Went::Twofold(error),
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

/// The messages dmail was asked to send again, by number and time: dmail gives
/// a deleted message's number to another one.
#[derive(Default)]
pub(super) struct Asked {
    /// Those it has not answered yet.
    waiting: HashSet<(u64, i64)>,
    /// Those that went, but that dmail could not delete.
    gone: HashSet<(u64, i64)>,
}

impl Asked {
    /// Whether to ask for `old` now: not twice before dmail answers, and not
    /// for one that went.
    fn start(&mut self, old: &Old) -> bool {
        let key = (old.id, old.time);
        !self.gone.contains(&key) && self.waiting.insert(key)
    }

    /// dmail answered.
    fn end(&mut self, old: &Old) {
        self.waiting.remove(&(old.id, old.time));
    }

    /// `old` went, and is still in dmail.
    fn went(&mut self, old: &Old) {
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
