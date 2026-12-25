use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Floor {
    pub tid: u32,
    #[serde(deserialize_with = "util_min")]
    pub util_min: u32,
}
fn util_min<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    match u32::deserialize(d)? {
        v @ 0..=1024 => Ok(v),
        _ => Err(serde::de::Error::custom("invalid thread utilization floor")),
    }
}

#[test]
fn floors_are_thread_clamps() {
    use serde_json::json;
    for bad in [
        json!({"cpu":6,"min_khz":2400000}),
        json!({"tid":902991,"util_min":1025}),
    ] {
        assert!(serde_json::from_value::<Floor>(bad).is_err());
    }
}
