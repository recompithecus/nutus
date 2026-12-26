use super::*;

fn row(id: u64, out: bool, text: &str, time: i64, state: &str) -> MessageRow {
    (id, out, text.into(), time, state.into())
}

/// What is shown, oldest first: number, words and state.
fn shown(messages: &[Message]) -> Vec<(u64, &str, &str)> {
    messages
        .iter()
        .map(|m| (m.id, m.text.as_str(), m.state.as_str()))
        .collect()
}

/// A conversation that shows an unsent text under number 2.
fn unsent() -> Vec<Message> {
    [
        row(1, false, "where are you?", 100, "received"),
        row(2, true, "on my way", 110, "unsent"),
    ]
    .map(Message::from_row)
    .into()
}

/// Whomever deletes its unsent text and sends it again, and dmail gives it the
/// same number: it is on its way, and a tap must not send it once more.
#[test]
fn a_failed_text_sent_again_under_its_number_is_on_its_way() {
    for state in ["sending", "sent", "delivered"] {
        let mut messages = unsent();
        let rows = vec![
            row(2, true, "on my way", 140, state),
            row(1, false, "where are you?", 100, "received"),
        ];
        assert!(!bring(&mut messages, rows, true, true, None).again);
        assert_eq!(shown(&messages)[1], (2, "on my way", state));
        assert_eq!(messages[1].time, 140, "{state}: the time it went");
    }
}

/// dmail tells of the change itself.
#[test]
fn what_dmail_tells_of_a_failed_text_counts() {
    for from in ["unsent", "refused", "failed"] {
        for state in ["sending", "sent", "delivered"] {
            let mut message = Message::from_row(row(2, true, "on my way", 110, from));
            message.told(state.into());
            assert_eq!(message.state, state, "{from}");
        }
    }
    let mut message = Message::from_row(row(2, true, "on my way", 110, "delivered"));
    message.told("sent".into());
    assert_eq!(message.state, "delivered", "one that arrived stays so");
}

/// The number of a deleted text is another message's by now, here a received
/// one: that one is shown, not the old words in a new state.
#[test]
fn a_number_can_be_another_messages() {
    let mut messages = unsent();
    let rows = vec![
        row(2, false, "hello?", 150, "received"),
        row(1, false, "where are you?", 100, "received"),
    ];
    let brought = bring(&mut messages, rows, true, true, None);
    assert_eq!(brought.gone, [2], "its picture is not the new one's");
    let expected = [(1, "where are you?", "received"), (2, "hello?", "received")];
    assert_eq!(shown(&messages), expected);
    assert!(!messages[1].outgoing);
}

/// Another app deleted the unsent text, or sent it under a new number: dmail
/// lists it no more, and nobody can tap it.
#[test]
fn one_that_dmail_has_no_more_goes() {
    let mut messages = unsent();
    let rows = vec![
        row(3, true, "on my way", 150, "sent"),
        row(1, false, "where are you?", 100, "received"),
    ];
    assert!(!bring(&mut messages, rows, true, true, None).again);
    let expected = [(1, "where are you?", "received"), (3, "on my way", "sent")];
    assert_eq!(shown(&messages), expected);
}

/// What is older than the page dmail listed is not in it, and stays.
#[test]
fn older_messages_stay() {
    let mut messages = unsent();
    let rows = vec![
        row(4, false, "ok", 160, "received"),
        row(3, true, "soon", 110, "sent"),
    ];
    bring(&mut messages, rows, false, true, None);
    let ids: Vec<u64> = messages.iter().map(|m| m.id).collect();
    assert_eq!(ids, [1, 2, 3, 4], "2 is of the second the page breaks in");
}

/// A list that a change overtook takes nothing back, but dmail is asked again.
#[test]
fn an_overtaken_list_takes_nothing_back() {
    let mut messages = unsent();
    let rows = || vec![row(2, true, "on my way", 110, "sending")];
    assert!(bring(&mut messages, rows(), true, false, None).again);
    assert_eq!(shown(&messages)[1].2, "unsent");
    assert_eq!(messages.len(), 2, "nor does it take a message away");

    let mut reads = Reads::default();
    let early = reads.start();
    reads.change();
    assert_eq!(reads.take("a", early), Some(false));
    let (first, second) = (reads.start(), reads.start());
    assert_eq!(reads.take("a", second), Some(true));
    assert_eq!(reads.take("a", first), None, "a later one is there");
    assert_eq!(
        reads.take("b", first),
        Some(true),
        "of another conversation"
    );
}
