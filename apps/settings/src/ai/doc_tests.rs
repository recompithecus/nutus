//! The providers file round-trips through the crate, and every edit keeps
//! a file the crate accepts.

use super::*;

pub(crate) const STORY: &str = r#"
version = 1

[[provider]]
id = "aka"
name = "aka"
kind = "openai-compatible"
base_url = "http://aka.hummingbird-lake.ts.net:8000/v1"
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

fn runtime() -> std::path::PathBuf {
    std::env::temp_dir()
}

fn story() -> Doc {
    toml::from_str(STORY).unwrap()
}

#[test]
fn the_story_round_trips_through_the_crate() {
    let doc = story();
    let registry = doc.registry(runtime()).unwrap();
    let speech: Vec<String> = registry
        .order(Capability::Speech)
        .iter()
        .map(|r| r.id())
        .collect();
    assert_eq!(speech[0], "aka/whisper-large-v3-turbo");
    let again: Doc = toml::from_str(&doc.text().unwrap()).unwrap();
    assert_eq!(again, doc);
}

#[test]
fn a_dragged_order_keeps_each_route_timeout() {
    let mut doc = story();
    let registry = doc.registry(runtime()).unwrap();
    let mut order: Vec<(String, String)> = registry
        .order(Capability::Speech)
        .iter()
        .map(|r| (r.provider.clone(), r.model.clone()))
        .collect();
    order.swap(0, 1);
    doc.set_order(Capability::Speech, &order, &registry);
    let registry = doc.registry(runtime()).unwrap();
    let first = &registry.order(Capability::Speech)[0];
    assert_eq!(first.provider, "phone-cpu");
    let aka = &registry.order(Capability::Speech)[1];
    assert_eq!(aka.timeout_ms, Some(8000));
}

#[test]
fn widening_a_context_writes_a_line_and_narrowing_removes_it() {
    let mut doc = story();
    doc.set_context(Capability::Speech, Context::PasswordField, Reach::Devices);
    let registry = doc.registry(runtime()).unwrap();
    assert_eq!(
        registry
            .limit(Capability::Speech, Some(Context::PasswordField))
            .unwrap(),
        Reach::Devices
    );
    doc.set_context(Capability::Speech, Context::PasswordField, Reach::Phone);
    assert!(doc.capability["speech"].contexts.is_empty());
    let registry = doc.registry(runtime()).unwrap();
    assert_eq!(
        registry
            .limit(Capability::Speech, Some(Context::PasswordField))
            .unwrap(),
        Reach::Phone
    );
}

#[test]
fn adding_a_cloud_provider_raises_only_the_ticked_tasks() {
    let mut doc = story();
    let registry = doc.registry(runtime()).unwrap();
    let provider = Provider {
        id: "work".into(),
        name: Some("OpenAI (work)".into()),
        kind: "openai-compatible".into(),
        base_url: Some("https://api.openai.com/v1".into()),
        key: Some("secret-service:denial-ai/work".into()),
        ..Provider::default()
    };
    doc.add(
        provider,
        Reach::Cloud,
        &[(Capability::Assistant, "gpt-5-mini".into())],
        &registry,
    );
    let registry = doc.registry(runtime()).unwrap();
    assert_eq!(
        registry.limit(Capability::Assistant, None).unwrap(),
        Reach::Cloud
    );
    assert_eq!(
        registry.limit(Capability::Speech, None).unwrap(),
        Reach::Devices
    );
    assert_eq!(
        registry
            .order(Capability::Assistant)
            .last()
            .unwrap()
            .provider,
        "work"
    );
}

#[test]
fn removing_a_provider_takes_its_routes_and_keeps_the_phone() {
    let mut doc = story();
    doc.remove("aka");
    doc.remove("phone-cpu");
    let registry = doc.registry(runtime()).unwrap();
    assert!(
        registry
            .order(Capability::Speech)
            .iter()
            .all(|r| r.provider != "aka")
    );
    assert!(
        registry
            .order(Capability::Speech)
            .iter()
            .any(|r| r.provider == "phone-cpu")
    );
}

#[test]
fn a_save_the_crate_refuses_never_reaches_the_file() {
    let folder = std::env::temp_dir().join(format!("ai-doc-{}", std::process::id()));
    let path = folder.join("denial/ai-providers.toml");
    let mut doc = story();
    doc.save(&path, runtime()).unwrap();
    let saved = fs::read_to_string(&path).unwrap();
    doc.provider[0].reach = Some("phone".into()); // below what its address allows
    assert!(doc.save(&path, runtime()).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), saved);
    assert!(!saved.contains("sk-"));
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    fs::remove_dir_all(folder).unwrap();
}
