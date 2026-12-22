use std::time::{Duration, Instant};

use denial_ocr::page::{Page, Word};
use denial_ocr::{Engine, Reach};

use super::*;

/// Gives one scripted answer.
struct Fake(Result<Vec<Line>, EngineError>);

impl Engine for Fake {
    fn name(&self) -> &str {
        "fake"
    }
    fn boxes(&self) -> bool {
        true
    }
    fn recognise(&mut self, _: &RgbaImage, _: Instant) -> Result<Page, EngineError> {
        self.0.clone().map(|lines| Page { lines, timing: None })
    }
}

/// One line of words 10 px apart per character, 20 px tall at y 100.
fn line(text: &str) -> Line {
    let mut x = 0.0;
    let words = text
        .split(' ')
        .map(|w| {
            let wd = 10.0 * w.chars().count() as f32;
            let q = [[x, 100.0], [x + wd, 100.0], [x + wd, 120.0], [x, 120.0]];
            x += wd + 10.0;
            Word { text: w.into(), quad: q }
        })
        .collect();
    Line { text: text.into(), score: 0.9, quad: [[0.0, 100.0], [x, 100.0], [x, 120.0], [0.0, 120.0]], words }
}

struct Isolated(Chain, #[allow(dead_code)] tempfile::TempDir);
impl std::ops::Deref for Isolated { type Target=Chain; fn deref(&self)->&Chain { &self.0 } }
impl std::ops::DerefMut for Isolated { fn deref_mut(&mut self)->&mut Chain { &mut self.0 } }

fn chain(answers: Vec<Result<Vec<Line>, EngineError>>) -> Isolated {
    let runtime = tempfile::tempdir().unwrap();
    let names = [(ROUTE_NPU, "This phone (NPU)"), (denial_ocr::source::ROUTE_CPU, "This phone (CPU)")];
    let chain = Chain::new(
        answers
            .into_iter()
            .zip(names)
            .map(|(a, (route, display))| Entry { route: route.into(), display: display.into(), reach: Reach::Phone, budget: Duration::from_secs(1), engine: Box::new(Fake(a)) })
            .collect(),
    ).with_providers(denial_ocr::source::DEFAULT_ORDER, runtime.path().into()).unwrap();
    Isolated(chain, runtime)
}

fn cool() -> Sysfs {
    Sysfs { root: "/nonexistent-sysfs".into() }
}

fn img() -> RgbaImage {
    RgbaImage::new(800, 400)
}

#[test]
fn finds_keep_their_kind_and_boxes_and_drop_kinds_turned_off() {
    let page = vec![line("mail maya@example.com or 10.0.0.1")];
    let mut c = chain(vec![Ok(page)]);
    let got = check(&img(), Context::Screenshot, Mode::Automatic, &Settings::default(), &cool(), &mut c);
    assert_eq!(got.status, Status::Found);
    assert_eq!(got.finds.len(), 1, "IP addresses are off by default");
    assert_eq!(got.finds[0].kind, Detail::Email);
    assert_eq!(got.finds[0].label, "Email");
    let b = got.finds[0].boxes[0];
    assert!(b.x <= 50.0 && b.x + b.w >= 210.0 && b.y < 100.0 && b.y + b.h > 120.0, "{b:?}");
    assert_eq!(got.read_by.as_deref(), Some("This phone (NPU)"));

    let mut with_ip = Settings::default();
    with_ip.kinds[4] = true;
    let mut c = chain(vec![Ok(vec![line("mail maya@example.com or 10.0.0.1")])]);
    let got = check(&img(), Context::Screenshot, Mode::Automatic, &with_ip, &cool(), &mut c);
    assert_eq!(got.finds.iter().map(|f| f.kind).collect::<Vec<_>>(), [Detail::Email, Detail::Ip]);
}

#[test]
fn an_automatic_check_honours_the_switch_and_the_skip_rules() {
    let off = Settings { share: false, ..Settings::default() };
    let mut c = chain(vec![Ok(vec![line("maya@example.com")])]);
    let got = check(&img(), Context::Share, Mode::Automatic, &off, &cool(), &mut c);
    assert_eq!(got.status, Status::Off);
    // Interactive: the user asked, the switch does not apply.
    let got = check(&img(), Context::Share, Mode::Interactive, &off, &cool(), &mut c);
    assert_eq!(got.status, Status::Found);

    let root = std::env::temp_dir().join(format!("denial-privacy-check-{}", std::process::id()));
    let bat = root.join("class/power_supply/b");
    std::fs::create_dir_all(&bat).unwrap();
    std::fs::write(bat.join("type"), "Battery").unwrap();
    std::fs::write(bat.join("capacity"), "9").unwrap();
    std::fs::write(bat.join("status"), "Discharging").unwrap();
    let low = Sysfs { root: root.clone() };
    let got = check(&img(), Context::Screenshot, Mode::Automatic, &Settings::default(), &low, &mut c);
    assert_eq!(got.status, Status::Skipped);
    assert_eq!(got.skip.unwrap().reason, "Battery at 9%, not charging");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_busy_npu_is_a_skip_when_automatic_and_a_failure_when_asked() {
    let busy = EngineError::Timeout("load: busy: a game holds the NPU".into());
    let mut c = chain(vec![Err(busy.clone())]);
    let got = check(&img(), Context::Screenshot, Mode::Automatic, &Settings::default(), &cool(), &mut c);
    assert_eq!(got.status, Status::Skipped);
    assert_eq!(got.skip, Some(Skip::new("npu-busy", "This phone (NPU) was busy: a game was using it")));
    let mut c = chain(vec![Err(EngineError::Timeout("deadline".into()))]);
    let got = check(&img(), Context::Screenshot, Mode::Automatic, &Settings::default(), &cool(), &mut c);
    assert_eq!(got.skip.unwrap().reason, "This phone (NPU) was busy");
    let mut c = chain(vec![Err(EngineError::Unreachable("no socket".into()))]);
    let got = check(&img(), Context::Screenshot, Mode::Automatic, &Settings::default(), &cool(), &mut c);
    assert_eq!(got.skip.unwrap().code, "npu-unavailable");

    let mut c = chain(vec![Err(busy), Err(EngineError::NoModel("no ort".into()))]);
    let got = check(&img(), Context::Share, Mode::Interactive, &Settings::default(), &cool(), &mut c);
    assert_eq!(got.status, Status::Failed);
    let skip = got.skip.unwrap();
    assert_eq!(skip.code, "no-model");
    assert_eq!(skip.reason, "Couldn't read the text: tried This phone (NPU) and This phone (CPU)");
}

#[test]
fn the_automatic_readers_are_the_npu_alone_within_a_second() {
    let auto = readers(Mode::Automatic);
    assert_eq!(auto.iter().map(|e| e.route.as_str()).collect::<Vec<_>>(), [ROUTE_NPU]);
    assert!(auto.iter().all(|e| e.budget == AUTO_DEADLINE));
    assert!(readers(Mode::Interactive).len() >= auto.len());
}

#[test]
fn the_report_says_the_words_only_for_finds() {
    let mut c = chain(vec![Ok(vec![line("call +1 555-201-7788 or maya@example.com")])]);
    let got = check(&img(), Context::Screenshot, Mode::Automatic, &Settings::default(), &cool(), &mut c);
    let r = report("/x.png", &img(), Context::Screenshot, got, 12, Some("/p.png".into()));
    assert_eq!(r.count, 2);
    assert_eq!(r.title.as_deref(), Some("2 private details"));
    assert_eq!(r.kinds_text.as_deref(), Some("Email and phone number"));
    assert_eq!(r.preview.as_deref(), Some("/p.png"));
    let json = serde_json::to_string(&r).unwrap();
    assert!(!json.contains("maya") && !json.contains("7788"), "no recognised text in the report");
    let mut c = chain(vec![Ok(vec![line("nothing here")])]);
    let got = check(&img(), Context::Screenshot, Mode::Automatic, &Settings::default(), &cool(), &mut c);
    let r = report("/x.png", &img(), Context::Screenshot, got, 12, Some("/p.png".into()));
    assert_eq!((r.status, r.title, r.preview), (Status::Nothing, None, None));
}
