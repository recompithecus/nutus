use super::*;
use crate::conversations::Again;

fn row(id: u64, out: bool, text: &str, time: i64, state: &str) -> MessageRow {
    (id, out, text.into(), time, state.into())
}

/// `super::bring`, from a dmail that does not say which SIM a message is on.
fn bring(
    messages: &mut Vec<Message>,
    rows: Vec<MessageRow>,
    whole: bool,
    now: bool,
    appear: Option<Tween>,
    leaves: impl Fn(&Message) -> bool,
) -> Brought {
    let page = (rows, HashMap::new());
    super::bring(messages, page, whole, now, appear, leaves)
}

/// A message that comes in is on the SIM dmail has for it.
#[test]
fn a_new_one_is_on_its_sim() {
    let mut messages = unsent();
    let page = (
        vec![row(3, false, "ok?", 120, "received")],
        HashMap::from([(3, 2)]),
    );
    super::bring(&mut messages, page, false, true, None, |_| false);
    assert_eq!(messages.last().map(|m| (m.id, m.slot)), Some((3, 2)));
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
        assert!(!bring(&mut messages, rows, true, true, None, |_| false).again);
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
/// one: both are shown, and the old words under a number of their own.
#[test]
fn a_number_can_be_another_messages() {
    let mut messages = unsent();
    let rows = vec![
        row(2, false, "hello?", 150, "received"),
        row(1, false, "where are you?", 100, "received"),
    ];
    let brought = bring(&mut messages, rows, true, true, None, |_| false);
    assert_eq!(brought.gone, [2], "its picture is not the new one's");
    assert!(messages[1].elsewhere() && messages[1].id > 1000);
    assert_eq!(shown(&messages)[2], (2, "hello?", "received"));
    assert!(!messages[2].outgoing);
}

/// Another app took the unsent text back, and sends it a little later: the line
/// says so and offers nothing, until dmail has the new one.
#[test]
fn one_that_another_app_took_stays_until_it_goes() {
    let mut messages = unsent();
    let one = row(1, false, "where are you?", 100, "received");
    let ok = row(2, false, "ok?", 120, "received");
    for rows in [vec![one.clone()], vec![ok.clone(), one.clone()]] {
        bring(&mut messages, rows, true, true, None, |_| false);
        let line = messages.iter().find(|m| m.elsewhere()).unwrap();
        assert_eq!(line.text, "on my way");
        assert_eq!(line.again(false), Again::No);
        let label = ("Another app is handling this text".into(), false);
        assert_eq!(line.label(Again::No), label);
    }
    let rows = vec![row(3, true, "on my way", 150, "sending"), ok, one];
    bring(&mut messages, rows, true, true, None, |_| false);
    let ids: Vec<u64> = messages.iter().map(|m| m.id).collect();
    assert_eq!(ids, [1, 2, 3], "the new one is there, the line is gone");
}

/// The same words that went before are not the text that another app took.
#[test]
fn the_same_words_from_before_do_not_count() {
    let mut messages = unsent();
    let twin = row(3, true, "on my way", 120, "sent");
    messages.push(Message::from_row(twin.clone()));
    let rows = vec![twin, row(1, false, "where are you?", 100, "received")];
    bring(&mut messages, rows, true, true, None, |_| false);
    assert!(messages.iter().any(Message::elsewhere));
}

/// What Phone deletes itself leaves no line, nor does a refused one.
#[test]
fn what_is_deleted_goes() {
    let one = || vec![row(1, false, "where are you?", 100, "received")];
    let mut messages = unsent();
    bring(&mut messages, one(), true, true, None, |_| true);
    assert_eq!(messages.len(), 1);
    let mut messages = unsent();
    messages[1].state = "refused".into();
    bring(&mut messages, one(), true, true, None, |_| false);
    assert_eq!(messages.len(), 1);
}

/// Another app sent the text under a new number: dmail lists the old one no
/// more, and nobody can tap it.
#[test]
fn one_that_dmail_has_no_more_goes() {
    let mut messages = unsent();
    let rows = vec![
        row(3, true, "on my way", 150, "sent"),
        row(1, false, "where are you?", 100, "received"),
    ];
    assert!(!bring(&mut messages, rows, true, true, None, |_| false).again);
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
    bring(&mut messages, rows, false, true, None, |_| false);
    let ids: Vec<u64> = messages.iter().map(|m| m.id).collect();
    assert_eq!(ids, [1, 2, 3, 4], "2 is of the second the page breaks in");
}

/// A list that a change overtook takes nothing back, but dmail is asked again.
#[test]
fn an_overtaken_list_takes_nothing_back() {
    let mut messages = unsent();
    let rows = || vec![row(2, true, "on my way", 110, "sending")];
    assert!(bring(&mut messages, rows(), true, false, None, |_| false).again);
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
