//! Test connection: asks an OpenAI-compatible address for its models, with
//! the key typed, and says what came back. The key goes only to that
//! address, over its own transport; redirects are not followed. Blocks:
//! run it off the main thread.

use std::time::{Duration, Instant};

use denial_ai_providers::Reach;

/// How long a test waits, as speechd's routes do.
const WAIT: Duration = Duration::from_secs(8);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Probe {
    /// Reached, in `ms`; the key accepted (or none asked), `models` offered.
    Reached {
        host: String,
        ms: u64,
        models: Vec<String>,
    },
    /// 401 or 403.
    Refused { host: String, status: u16 },
    /// No answer, or no route.
    Unreachable { host: String, seconds: u64 },
    /// Something answered that is not an OpenAI-compatible list.
    Odd { host: String, why: String },
}

/// The host of `base`, for the words.
pub fn host(base: &str) -> String {
    url::Url::parse(base)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_else(|| base.to_owned())
}

/// Where an address sends data, as the crate classifies it: a Tailscale
/// IPv4 address or a `.ts.net` name is your devices, anything else the
/// cloud. The configured URL only; no DNS.
pub fn reach(base: &str) -> Option<Reach> {
    let url = url::Url::parse(base).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let device = match url.host()? {
        url::Host::Domain(name) => name.trim_end_matches('.').ends_with(".ts.net"),
        url::Host::Ipv4(ip) => matches!(ip.octets(), [100, 64..=127, _, _]),
        url::Host::Ipv6(_) => false,
    };
    Some(if device { Reach::Devices } else { Reach::Cloud })
}

/// Asks `base`/models with `key`.
pub fn run(base: &str, key: Option<&str>) -> Probe {
    let host = host(base);
    let url = format!("{}/models", base.trim_end_matches('/'));
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(WAIT))
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .into();
    let mut request = agent.get(&url);
    if let Some(key) = key.filter(|k| !k.trim().is_empty()) {
        request = request.header("Authorization", &format!("Bearer {}", key.trim()));
    }
    let started = Instant::now();
    let response = match request.call() {
        Ok(response) => response,
        Err(_) => {
            return Probe::Unreachable {
                host,
                seconds: started.elapsed().as_secs().max(1),
            };
        }
    };
    let ms = started.elapsed().as_millis() as u64;
    let status = response.status().as_u16();
    if matches!(status, 401 | 403) {
        return Probe::Refused { host, status };
    }
    if status != 200 {
        return Probe::Odd {
            host,
            why: format!("It answered {status}"),
        };
    }
    let text = response.into_body().read_to_string().unwrap_or_default();
    let body: serde_json::Value = match serde_json::from_str(&text) {
        Ok(body) => body,
        Err(_) => {
            return Probe::Odd {
                host,
                why: "Its answer is not a list of models".into(),
            };
        }
    };
    models(&body).map_or_else(
        || Probe::Odd {
            host: host.clone(),
            why: "Its answer is not a list of models".into(),
        },
        |models| Probe::Reached {
            host: host.clone(),
            ms,
            models,
        },
    )
}

/// The ids of an OpenAI `/models` answer.
pub fn models(body: &serde_json::Value) -> Option<Vec<String>> {
    let list = body.get("data")?.as_array()?;
    Some(
        list.iter()
            .filter_map(|m| m.get("id")?.as_str().map(str::to_owned))
            .collect(),
    )
}

impl Probe {
    /// The result row: its title and line, and whether it is good.
    pub fn words(&self, keyed: bool) -> (String, String, bool) {
        match self {
            Probe::Reached { host, ms, models } => (
                format!("Reached {host} in {ms} ms"),
                format!(
                    "{}{} {}",
                    if keyed { "Key accepted, " } else { "" },
                    models.len(),
                    if models.len() == 1 { "model" } else { "models" }
                ),
                true,
            ),
            Probe::Refused { host, status } => (
                format!("{host} refused the key ({status})"),
                "Check the key, or make a new one in your account".into(),
                false,
            ),
            Probe::Unreachable { host, seconds } => (
                format!("No answer from {host} in {seconds} s"),
                "Check that the server runs and that Tailscale is on".into(),
                false,
            ),
            Probe::Odd { host, why } => (format!("{host} answered oddly"), why.clone(), false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reach_follows_the_address() {
        assert_eq!(
            reach("http://desk.example-tailnet.ts.net:8000/v1"),
            Some(Reach::Devices)
        );
        assert_eq!(reach("http://100.101.2.3:8000/v1"), Some(Reach::Devices));
        assert_eq!(reach("https://api.openai.com/v1"), Some(Reach::Cloud));
        assert_eq!(reach("http://192.168.1.5/v1"), Some(Reach::Cloud));
        assert_eq!(reach("ftp://x"), None);
    }

    #[test]
    fn models_are_read_from_data() {
        let body = serde_json::json!({"data": [{"id": "gpt-5-mini"}, {"id": "whisper-1"}]});
        assert_eq!(models(&body).unwrap(), ["gpt-5-mini", "whisper-1"]);
        assert!(models(&serde_json::json!({"error": "x"})).is_none());
    }

    #[test]
    fn words_say_what_happened() {
        let ok = Probe::Reached {
            host: "api.openai.com".into(),
            ms: 310,
            models: vec!["a".into(); 61],
        };
        assert_eq!(ok.words(true).0, "Reached api.openai.com in 310 ms");
        assert_eq!(ok.words(true).1, "Key accepted, 61 models");
        let refused = Probe::Refused {
            host: "api.openai.com".into(),
            status: 401,
        };
        assert_eq!(
            refused.words(true).0,
            "api.openai.com refused the key (401)"
        );
    }
}
