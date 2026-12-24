use super::*;
use crate::{Engine, Line, Page, Word};
use std::sync::{Arc, Mutex};

const CONFIG: &str = r#"version=1
[[provider]]
id='aka'
kind='openai-compatible'
base_url='http://test.example.ts.net/v1'
[capability.ocr]
routes=[{provider='aka',model='boxes'},{provider='phone-cpu',model='ppocrv6-small'},{provider='phone-npu',model='ppocrv6-small'}]
"#;
struct Reader {
    name: &'static str,
    calls: Arc<Mutex<Vec<&'static str>>>,
    boxes: bool,
}
impl Engine for Reader {
    fn name(&self) -> &str {
        self.name
    }
    fn boxes(&self) -> bool {
        self.boxes
    }
    fn recognise(&mut self, img: &RgbaImage, _deadline: Instant) -> Result<Page, EngineError> {
        self.calls.lock().unwrap().push(self.name);
        assert_eq!(img[(0, 0)][0], 17);
        if self.name == "cpu" {
            return Err(EngineError::Timeout("private failure detail".into()));
        }
        let quad = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
        Ok(Page {
            timing: None,
            lines: vec![Line {
                text: "private".into(),
                score: 1.,
                quad,
                words: vec![Word {
                    text: "private".into(),
                    quad,
                }],
            }],
        })
    }
}
#[test]
fn cached_engines_follow_each_policy_and_preserve_word_quads() {
    let dir = std::env::temp_dir().join(format!("denial-ocr-policy-{}", std::process::id()));
    let calls = Arc::new(Mutex::new(vec![]));
    let entry = |route: &str, name, reach| Entry {
        route: route.into(),
        display: route.into(),
        reach,
        budget: Duration::from_secs(1),
        engine: Box::new(Reader {
            name,
            calls: calls.clone(),
            boxes: true,
        }),
    };
    let mut chain = Chain::new(vec![
        entry(crate::source::ROUTE_NPU, "npu", Reach::Phone),
        entry(crate::source::ROUTE_CPU, "cpu", Reach::Phone),
        entry("aka/boxes", "remote", Reach::Devices),
    ]);
    let image = RgbaImage::from_pixel(2, 2, image::Rgba([17; 4]));
    let policy = Registry::parse(CONFIG, dir.clone()).unwrap();
    let result = chain
        .read_policy(&policy, &image, true, &mut |_| {})
        .unwrap();
    assert_eq!(*calls.lock().unwrap(), ["cpu", "npu"]);
    assert_eq!(result.page.lines[0].words[0].quad[2], [1., 1.]);
    let h = policy.history(Capability::Ocr).unwrap();
    assert_eq!(h.recent.len(), 1);
    assert_eq!(
        h.recent[0].skipped[0].1,
        denial_ai_providers::Skip::NotAllowed
    );
    assert_eq!(
        h.recent[0].skipped[1].1,
        denial_ai_providers::Skip::Failed(Failure::Timeout)
    );
    assert!(!serde_json::to_string(&h).unwrap().contains("private"));
    let wider = Registry::parse(
        &format!("{CONFIG}contexts={{markup-redact='devices'}}"),
        dir.clone(),
    )
    .unwrap();
    assert_eq!(
        chain
            .read_policy(&wider, &image, true, &mut |_| {})
            .unwrap()
            .served_by,
        "aka/boxes"
    );
    chain.entries[2].engine = Box::new(Reader {
        name: "text",
        calls: calls.clone(),
        boxes: false,
    });
    assert_eq!(
        chain
            .read_policy(&wider, &image, true, &mut |_| {})
            .unwrap()
            .served_by,
        crate::source::ROUTE_NPU
    );
    assert_eq!(
        *calls.lock().unwrap(),
        ["cpu", "npu", "remote", "cpu", "npu"]
    );
    std::fs::remove_dir_all(dir).unwrap();
}
