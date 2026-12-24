//! The screens' words for the mock's story: aka dropped off Tailscale at
//! 10:41, so the 10:42 dictation fell back to the phone's CPU.

use denial_ai_providers::Record;

use super::*;
const STORY: &str = r#"
version = 1

[[provider]]
id = "aka"
name = "aka"
kind = "openai-compatible"
base_url = "http://desk.example-tailnet.ts.net:8000/v1"
key = "secret-service:denial-ai/aka"
reach = "devices"
offers.speech = ["whisper-large-v3-turbo"]
offers.assistant = ["qwen3-32b"]
offers.ocr = ["olmocr-7b"]

[[provider]]
id = "phone-cpu"
kind = "on-device"
runtime = "cpu"
offers.speech = ["Moonshine Medium Streaming"]
offers.ocr = ["PP-OCRv5"]

[[provider]]
id = "phone-npu"
kind = "on-device"
runtime = "npu"
offers.speech = ["Live speech"]
offers.ocr = ["PP-OCRv5"]

[[provider]]
id = "openai"
name = "OpenAI (personal)"
kind = "openai-compatible"
base_url = "https://api.openai.com/v1"
key = "secret-service:denial-ai/openai"
offers.speech = ["gpt-4o-mini-transcribe"]
offers.assistant = ["gpt-5-mini"]

[capability.speech]
ceiling = "devices"
routes = [
  { provider = "aka", model = "whisper-large-v3-turbo", timeout_ms = 8000 },
  { provider = "phone-cpu", model = "Moonshine Medium Streaming" },
  { provider = "phone-npu", model = "Live speech" },
  { provider = "openai", model = "gpt-4o-mini-transcribe" },
]
"#;

fn registry() -> Registry {
    Registry::parse(STORY, std::env::temp_dir()).unwrap()
}

fn clock(at: u64) -> String {
    format!("{:02}:{:02}", at / 3600 % 24, at / 60 % 60)
}

const T1041: u64 = 10 * 3600 + 41 * 60;
const T1042: u64 = T1041 + 60;

fn aka_down(id: &str) -> Option<Health> {
    (id == "aka").then_some(Health {
        failure: Failure::Unreachable,
        at: T1041,
        retry_at: None,
    })
}

fn history(task: Capability) -> History {
    if task != Capability::Speech {
        return History::default();
    }
    let fell_back = Record {
        service: Service::Speech,
        at: T1042,
        elapsed_ms: 8400,
        served: Some("phone-cpu/Moonshine Medium Streaming".into()),
        skipped: vec![(
            "aka/whisper-large-v3-turbo".into(),
            Skip::Failed(Failure::Timeout),
        )],
    };
    History {
        last_used: Some(fell_back.clone()),
        recent: vec![fell_back],
    }
}

fn live(keyring: Keyring) -> Live<'static> {
    Live {
        health: &aka_down,
        history: &history,
        keyring,
        time: &clock,
    }
}

#[test]
fn the_speech_page_tells_the_story() {
    let page = task_page(&registry(), Capability::Speech, &live(Keyring::Unlocked));
    let rows: Vec<(&str, Option<&str>, bool)> = page
        .rows
        .iter()
        .map(|r| (r.name.as_str(), r.status.as_deref(), r.faint))
        .collect();
    assert_eq!(
        rows,
        [
            ("aka", Some("Unreachable since 10:41"), false),
            (
                "This phone (CPU)",
                Some("Answered the last request, 10:42"),
                false
            ),
            (
                "This phone (NPU)",
                Some("No NPU model for live speech yet"),
                true
            ),
            (
                "OpenAI (personal)",
                Some("Not allowed: this task stays on your devices"),
                true
            ),
        ]
    );
    assert_eq!(page.rows[2].model_line, None, "the reason says it all");
    assert_eq!(page.limit, Reach::Devices);
    assert_eq!(page.contexts[0].value, Reach::Phone);
    assert_eq!(page.recent[0].title, "Dictation, 10:42");
    assert_eq!(
        page.recent[0].line,
        "This phone (CPU). aka did not answer in time"
    );
}

#[test]
fn a_locked_keyring_skips_keyed_routes_and_offers_unlock() {
    let page = task_page(&registry(), Capability::Speech, &live(Keyring::Locked));
    assert_eq!(
        page.rows[0].status.as_deref(),
        Some("Keyring locked: skipped")
    );
    assert_eq!(page.rows[0].action, Some(Action::Unlock));
    assert!(page.rows[0].faint);
}

#[test]
fn the_list_says_who_answers_first() {
    let rows = tasks(&registry(), Keyring::Unlocked);
    assert_eq!(rows[0].summary, "aka, then This phone (CPU)");
    let providers = providers(
        &registry(),
        &[
            ("aka".into(), "aka".into(), Reach::Devices, true),
            (
                "openai".into(),
                "OpenAI (personal)".into(),
                Reach::Cloud,
                true,
            ),
        ],
        &live(Keyring::Unlocked),
    );
    let lines: Vec<(&str, &str, Option<&str>)> = providers
        .iter()
        .map(|p| (p.name.as_str(), p.line.as_str(), p.status.as_deref()))
        .collect();
    assert_eq!(
        lines[2],
        ("aka", "Your devices", Some("Unreachable since 10:41"))
    );
    assert_eq!(
        lines[3],
        ("OpenAI (personal)", "Cloud service, 2 tasks", None)
    );
}

#[test]
fn places_and_ordinals() {
    assert_eq!(ordinal(1), "1st");
    assert_eq!(ordinal(12), "12th");
    assert_eq!(ordinal(23), "23rd");
    let places = places(&registry(), "aka");
    assert_eq!(
        places[0],
        (
            Capability::Speech,
            "whisper-large-v3-turbo".into(),
            "1st of 4".into()
        )
    );
}
