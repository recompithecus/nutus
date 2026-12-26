//! What dmail lists of a conversation, brought into what is shown of it.
//!
//! dmail tells of a message's new state, but not that one is deleted, and it
//! gives a deleted message's number to the next one. So a list read after the
//! last change says what is there now, and one that a change overtook does not.

use std::collections::HashMap;

use ::phone::dmail::MessageRow;
use denial_look::Tween;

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
/// oldest first; new ones animate in. `whole` says that the conversation has no
/// others, `now` that the rows say what is there now.
pub(super) fn bring(
    messages: &mut Vec<Message>,
    rows: Vec<MessageRow>,
    whole: bool,
    now: bool,
    appear: Option<Tween>,
) -> Brought {
    let mut brought = Brought::default();
    // The list ends somewhere in its oldest second, unless it is whole.
    let from = match rows.last() {
        Some(oldest) if !whole => oldest.3 + 1,
        _ => i64::MIN,
    };
    messages.retain(|message| {
        let listed = |row: &MessageRow| {
            row.0 == message.id
                && (row.1, row.3) == (message.outgoing, message.time)
                && row.2 == message.text
        };
        let number = |row: &MessageRow| row.0 == message.id;
        let missing = !rows.iter().any(listed) && (message.time >= from || rows.iter().any(number));
        if missing && now {
            brought.gone.push(message.id);
        }
        brought.again |= missing && !now;
        !(missing && now)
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
        let mut message = Message::from_row(row);
        message.appear = appear;
        // The network's time stamps can be older than messages shown.
        let at = messages.partition_point(|m| (m.time, m.id) < (message.time, message.id));
        messages.insert(at, message);
    }
    brought
}

#[cfg(test)]
#[path = "reread_tests.rs"]
mod tests;
