//! What dmail lists of a conversation, brought into what is shown of it.
//!
//! dmail tells of a message's new state, but not that one is deleted, and it
//! gives a deleted message's number to the next one. So a list read after the
//! last change says what is there now, and one that a change overtook does not.

use std::collections::HashMap;

use ::phone::dmail::MessageRow;
use denial_look::Tween;

use super::Page;
use crate::conversations::Message;

/// The order of reading lists from dmail, and of its changes.
#[derive(Default)]
pub(super) struct Reads {
    clock: u64,
    /// When dmail last told of a change.
    changed: u64,
    /// When the list last taken was asked for, by peer.
    taken: HashMap<String, u64>,
}

impl Reads {
    /// A list is asked for now.
    pub(super) fn start(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    /// dmail told of a change.
    pub(super) fn change(&mut self) {
        self.changed = self.start();
    }

    /// Takes the list of messages with `peer` asked for at `start`: whether it
    /// says what is there now. None when a later one was taken already.
    pub(super) fn take(&mut self, peer: &str, start: u64) -> Option<bool> {
        if self.taken.get(peer).is_some_and(|&later| later > start) {
            return None;
        }
        self.taken.insert(peer.to_owned(), start);
        Some(start > self.changed)
    }
}

/// What bringing a list in came to.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Brought {
    /// The list does not agree with what is shown: dmail has to be asked again.
    pub again: bool,
    /// The numbers whose messages are gone. Another one can have the number.
    pub gone: Vec<u64>,
}

/// Brings `rows`, dmail's newest messages of a conversation, into those shown,
/// oldest first; new ones animate in, each on its SIM in `slots`. `whole` says that the conversation has no
/// others, `now` that the rows say what is there now; `leaves` names those that
/// Phone itself had dmail delete.
///
/// An unsent text that dmail has no more was taken by another app, which will
/// send it: its line stays, and goes once dmail has the same words anew.
pub(super) fn bring(
    messages: &mut Vec<Message>,
    (rows, slots): Page,
    whole: bool,
    now: bool,
    appear: Option<Tween>,
    leaves: impl Fn(&Message) -> bool,
) -> Brought {
    let mut brought = Brought::default();
    // The list ends somewhere in its oldest second, unless it is whole.
    let from = match rows.last() {
        Some(oldest) if !whole => oldest.3 + 1,
        _ => i64::MIN,
    };
    let is = |row: &MessageRow, message: &Message| {
        (row.0, row.1, row.3) == (message.id, message.outgoing, message.time)
            && row.2 == message.text
    };
    // Texts that went out and are not shown yet.
    let mut anew: Vec<&MessageRow> = rows
        .iter()
        .filter(|row| row.1 && !messages.iter().any(|message| is(row, message)))
        .collect();
    messages.retain_mut(|message| {
        let missing = !message.elsewhere()
            && !rows.iter().any(|row| is(row, message))
            && (message.time >= from || rows.iter().any(|row| row.0 == message.id));
        if !missing && !message.elsewhere() {
            return true;
        }
        if !now {
            brought.again |= missing;
            return true;
        }
        if missing {
            brought.gone.push(message.id);
            if message.state != "unsent" || message.text.is_empty() || leaves(message) {
                return false;
            }
            message.take_elsewhere();
        }
        let again = |row: &&MessageRow| row.2 == message.text && row.3 >= message.time;
        match anew.iter().position(again) {
            Some(at) => {
                anew.remove(at);
                false
            }
            None => true,
        }
    });
    for row in rows.into_iter().rev() {
        if let Some(message) = messages.iter_mut().find(|m| m.id == row.0) {
            if now {
                message.state = row.4;
            } else {
                brought.again |= message.state != row.4;
                message.settle(row.4);
            }
            continue;
        }
        let mut message = Message::from_row(row).on(&slots);
        message.appear = appear;
        insert(messages, message);
    }
    brought
}

/// Puts a message in its place by time: the network's time stamps can be older
/// than messages shown.
pub(super) fn insert(messages: &mut Vec<Message>, message: Message) {
    let at = messages.partition_point(|m| (m.time, m.id) < (message.time, message.id));
    messages.insert(at, message);
}

#[cfg(test)]
#[path = "reread_tests.rs"]
mod tests;
