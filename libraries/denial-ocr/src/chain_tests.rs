use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use image::RgbaImage;

use super::*;
use crate::page::Line;

/// A scripted engine: answers from a list, counts calls, and notes how many
/// engines run at once (the chain must never run two).
struct Fake {
    answers: Vec<Result<&'static str, EngineError>>,
    boxes: bool,
    calls: Arc<Mutex<Vec<String>>>,
    running: Arc<AtomicUsize>,
    label: &'static str,
}

impl Engine for Fake {
    fn name(&self) -> &str {
        self.label
    }
    fn boxes(&self) -> bool {
        self.boxes
    }
    fn recognise(&mut self, _img: &RgbaImage, deadline: Instant) -> Result<Page, EngineError> {
        assert!(deadline > Instant::now());
        let now = self.running.fetch_add(1, Ordering::SeqCst) + 1;
        assert_eq!(now, 1, "two engines ran at once");
        self.calls.lock().unwrap().push(self.label.into());
        let answer = if self.answers.len() > 1 {
            self.answers.remove(0)
        } else {
            self.answers[0].clone()
        };
        self.running.fetch_sub(1, Ordering::SeqCst);
        answer.map(|t| Page {
            timing: None,
            lines: vec![Line {
                text: t.into(),
                score: 1.0,
                quad: [[0.0; 2]; 4],
                words: Vec::new(),
            }],
        })
    }
}

struct Rig {
    calls: Arc<Mutex<Vec<String>>>,
    running: Arc<AtomicUsize>,
}

impl Rig {
    fn new() -> Self {
        Self {
            calls: Arc::default(),
            running: Arc::default(),
        }
    }
    fn entry(
        &self,
        label: &'static str,
        reach: Reach,
        boxes: bool,
        answers: Vec<Result<&'static str, EngineError>>,
    ) -> Entry {
        Entry {
            route: label.into(),
            display: format!("{label} (display)"),
            reach,
            budget: Duration::from_secs(2),
            engine: Box::new(Fake {
                answers,
                boxes,
                calls: self.calls.clone(),
                running: self.running.clone(),
                label,
            }),
        }
    }
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

fn img() -> RgbaImage {
    RgbaImage::new(4, 4)
}

fn run(chain: &mut Chain, req: Request) -> (Result<Read, AllFailed>, Vec<Event>) {
    let mut events = Vec::new();
    let r = chain.run(&img(), &req, &mut |e| events.push(e.clone()));
    (r, events)
}

const PHONE: Request = Request {
    limit: Reach::Phone,
    need_boxes: true,
};

#[test]
fn first_entry_serves_and_nothing_else_runs() {
    let rig = Rig::new();
    let mut chain = Chain::new(vec![
        rig.entry("npu", Reach::Phone, true, vec![Ok("hello")]),
        rig.entry("cpu", Reach::Phone, true, vec![Ok("other")]),
    ]);
    let (r, events) = run(&mut chain, PHONE);
    let read = r.unwrap();
    assert_eq!(read.page.text(), "hello");
    assert_eq!(read.served_by, "npu");
    assert_eq!(read.served_by_display, "npu (display)");
    assert_eq!(rig.calls(), ["npu"]);
    assert!(matches!(events.as_slice(), [Event::Served { route, .. }] if route == "npu"));
}

#[test]
fn a_failure_hands_the_same_image_to_the_next_entry() {
    let rig = Rig::new();
    let mut chain = Chain::new(vec![
        rig.entry(
            "npu",
            Reach::Phone,
            true,
            vec![Err(EngineError::Timeout("npud busy".into()))],
        ),
        rig.entry("cpu", Reach::Phone, true, vec![Ok("from cpu")]),
    ]);
    let (r, events) = run(&mut chain, PHONE);
    assert_eq!(r.unwrap().served_by, "cpu");
    assert_eq!(rig.calls(), ["npu", "cpu"]);
    assert_eq!(
        events[0],
        Event::Failover {
            from: "npu".into(),
            to: "cpu".into(),
            error: EngineError::Timeout("npud busy".into())
        }
    );
    assert_eq!(
        chain.notice(&events[0]).unwrap(),
        "npu (display) was busy, so cpu (display) is reading it"
    );
    assert_eq!(chain.notice(&events[1]), None);
}

#[test]
fn never_widens_past_the_limit_when_all_allowed_fail() {
    let rig = Rig::new();
    let mut chain = Chain::new(vec![
        rig.entry(
            "npu",
            Reach::Phone,
            true,
            vec![Err(EngineError::Unreachable("no socket".into()))],
        ),
        rig.entry(
            "cpu",
            Reach::Phone,
            true,
            vec![Err(EngineError::NoModel("no onnxruntime".into()))],
        ),
        rig.entry("aka", Reach::Devices, true, vec![Ok("remote")]),
    ]);
    let (r, events) = run(&mut chain, PHONE);
    let failed = r.unwrap_err();
    assert_eq!(rig.calls(), ["npu", "cpu"], "the remote entry must not run");
    assert_eq!(failed.tried(), ["npu", "cpu"]);
    assert_eq!(failed.code(), "no-model");
    assert!(events.contains(&Event::Skipped {
        route: "aka".into(),
        why: Skip::NotAllowed
    }));
    // The last failure has no failover event: there is no next entry.
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::Failover { .. }))
            .count(),
        1
    );
}

#[test]
fn a_wider_limit_lets_the_remote_entry_run() {
    let rig = Rig::new();
    let mut chain = Chain::new(vec![
        rig.entry(
            "npu",
            Reach::Phone,
            true,
            vec![Err(EngineError::Timeout("busy".into()))],
        ),
        rig.entry("aka", Reach::Devices, true, vec![Ok("remote")]),
    ]);
    let (r, _) = run(
        &mut chain,
        Request {
            limit: Reach::Devices,
            need_boxes: true,
        },
    );
    assert_eq!(r.unwrap().served_by, "aka");
}

#[test]
fn nothing_allowed_is_no_allowed_engine() {
    let rig = Rig::new();
    let mut chain = Chain::new(vec![rig.entry("cloud", Reach::Cloud, true, vec![Ok("x")])]);
    let (r, _) = run(&mut chain, PHONE);
    assert_eq!(r.unwrap_err().code(), "no-allowed-engine");
    assert!(rig.calls().is_empty());
}

#[test]
fn text_only_entries_are_skipped_when_boxes_are_needed() {
    let rig = Rig::new();
    let mut chain = Chain::new(vec![
        rig.entry("vlm", Reach::Phone, false, vec![Ok("text only")]),
        rig.entry("cpu", Reach::Phone, true, vec![Ok("boxes")]),
    ]);
    let (r, events) = run(&mut chain, PHONE);
    assert_eq!(r.unwrap().served_by, "cpu");
    assert_eq!(
        events[0],
        Event::Skipped {
            route: "vlm".into(),
            why: Skip::NoBoxes
        }
    );
    let (r, _) = run(
        &mut chain,
        Request {
            limit: Reach::Phone,
            need_boxes: false,
        },
    );
    assert_eq!(r.unwrap().served_by, "vlm");
}

#[test]
fn redact_defaults_to_this_phone_and_follows_the_setting() {
    assert_eq!(
        Request::redact(None),
        Request {
            limit: Reach::Phone,
            need_boxes: true
        }
    );
    assert_eq!(Request::redact(Some(Reach::Devices)).limit, Reach::Devices);
}

#[test]
fn entries_stay_for_the_next_read() {
    let rig = Rig::new();
    let mut chain = Chain::new(vec![rig.entry(
        "npu",
        Reach::Phone,
        true,
        vec![Err(EngineError::Timeout("busy".into())), Ok("second")],
    )]);
    assert!(run(&mut chain, PHONE).0.is_err());
    assert_eq!(run(&mut chain, PHONE).0.unwrap().page.text(), "second");
}
