use crate::operation::{Operation, Target};
use std::io;
fn parse(args: &[String]) -> Option<(Operation, Vec<Target>)> {
    let [kind, value, ids @ ..] = args else {
        return None;
    };
    let n = value.parse().ok()?;
    let op = match kind.as_str() {
        "signal" => Operation::Signal(n),
        "nice" if ids.len() == 1 => Operation::Nice(n),
        _ => return None,
    };
    op.validate().ok()?;
    if ids.is_empty() || ids.len() > 4096 {
        return None;
    }
    let targets = ids
        .iter()
        .map(|s| {
            let mut parts = s.split(':');
            let pid = parts.next()?.parse().ok()?;
            let start = parts.next()?.parse().ok()?;
            let uid = parts.next()?.parse().ok()?;
            (parts.next().is_none() && (2..=i32::MAX as u32).contains(&pid)).then_some(Target {
                pid,
                start_time: start,
                uid,
            })
        })
        .collect::<Option<_>>()?;
    Some((op, targets))
}
pub fn run() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (op, targets) = parse(&args).ok_or(io::ErrorKind::InvalidInput)?;
    // Authentication can take minutes. Verify the entire batch before acting.
    let changed: Vec<_> = targets
        .iter()
        .filter(|t| t.verify().is_err())
        .map(|t| t.pid)
        .collect();
    if !changed.is_empty() {
        return Err(io::Error::other(format!(
            "Skipped changed or missing processes: {changed:?}"
        )));
    }
    for target in targets {
        target
            .apply(op)
            .map_err(|e| io::Error::new(e.kind(), format!("PID {}: {e}", target.pid)))?;
    }
    Ok(())
}
#[test]
fn only_supported_actions() {
    for line in [
        "signal 9 0:1:1000",
        "signal 9 1:2:3",
        "signal 9 -1:100:1000",
        "nice -21 3:400:0",
        "nice 20 3:400:0",
        "nice 5 3:400:0 5:400:0",
        "signal 11 3:400:0",
        "signal 9 3:1:0:x",
        "signal 9",
        "shell 0 1:1:1",
    ] {
        assert!(
            parse(
                &line
                    .split_whitespace()
                    .map(String::from)
                    .collect::<Vec<_>>()
            )
            .is_none(),
            "{line}"
        )
    }
    assert!(parse(&["signal".into(), "15".into(), "42:100:1000".into()]).is_some())
}
