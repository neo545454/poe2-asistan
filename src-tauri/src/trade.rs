//! pathofexile.com/trade2 istemcisi. İstekler arayüzdeki butonlardan, skill ödülü göründüğünde de `rewards.rs`den gelir.

use crate::limiter::Limiter;
use reqwest::{header::HeaderMap, Client, RequestBuilder, StatusCode};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

const API: &str = "https://www.pathofexile.com/api/trade2";
const CACHE_TIME: Duration = Duration::from_secs(120);

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TradeError {
    RateLimit { seconds: u64 },
    Network { message: String },
    Site { message: String },
}

pub struct Trade {
    client: Client,
    search: Mutex<Limiter>,
    exchange: Mutex<Limiter>,
    fetch: Mutex<Limiter>,
    cache: Mutex<HashMap<String, (Instant, Value)>>,
}

impl Trade {
    pub fn new() -> Self {
        Self {
            client: Client::builder()
                .user_agent(concat!("poe2-asistan/", env!("CARGO_PKG_VERSION")))
                .timeout(Duration::from_secs(20))
                .build()
                .expect("http istemcisi"),
            search: Mutex::new(Limiter::new(&[(5, 11), (15, 61)])),
            exchange: Mutex::new(Limiter::new(&[(3, 11), (10, 61)])),
            fetch: Mutex::new(Limiter::new(&[(6, 5), (12, 13)])),
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// Kendiliğinden arama yapılabilir mi? İstek hakkının en az beşte biri kullanıcıya kalır.
    pub fn has_spare(&self) -> bool {
        let now = Instant::now();
        [&self.search, &self.fetch].iter().all(|limiter| limiter.lock().unwrap().has_spare(now))
    }

    pub async fn leagues(&self) -> Result<Value, TradeError> {
        let response = self
            .client
            .get(format!("{API}/data/leagues"))
            .send()
            .await
            .map_err(network)?;
        read_json(response.status(), response.bytes().await.map_err(network)?.as_ref())
    }

    pub async fn search(&self, league: &str, body: &Value) -> Result<Value, TradeError> {
        let request = self.client.post(league_url("search", league)).json(body);
        self.send(&self.search, format!("s|{league}|{body}"), request).await
    }

    pub async fn exchange(&self, league: &str, body: &Value) -> Result<Value, TradeError> {
        let request = self.client.post(league_url("exchange", league)).json(body);
        self.send(&self.exchange, format!("e|{league}|{body}"), request).await
    }

    pub async fn fetch(&self, ids: &[String], query: &str) -> Result<Value, TradeError> {
        let valid = |s: &str| s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_=".contains(&b));
        if ids.is_empty() || ids.len() > 10 || !ids.iter().all(|id| valid(id)) || !valid(query) {
            return Err(TradeError::Site { message: "Geçersiz ilan kimliği".into() });
        }
        let ids = ids.join(",");
        let request = self.client.get(format!("{API}/fetch/{ids}?query={query}"));
        self.send(&self.fetch, format!("f|{ids}"), request).await
    }

    async fn send(
        &self,
        limiter: &Mutex<Limiter>,
        key: String,
        request: RequestBuilder,
    ) -> Result<Value, TradeError> {
        {
            let mut cache = self.cache.lock().unwrap();
            cache.retain(|_, (at, _)| at.elapsed() < CACHE_TIME);
            if let Some((_, value)) = cache.get(&key) {
                return Ok(value.clone());
            }
        }
        limiter
            .lock()
            .unwrap()
            .try_acquire(Instant::now())
            .map_err(rate_limit)?;

        let response = request.send().await.map_err(network)?;
        let status = response.status();
        let wait = apply_headers(limiter, response.headers(), status);
        let bytes = response.bytes().await.map_err(network)?;
        if let Some(wait) = wait {
            return Err(rate_limit(wait));
        }
        let value = read_json(status, &bytes)?;
        self.cache.lock().unwrap().insert(key, (Instant::now(), value.clone()));
        Ok(value)
    }
}

fn league_url(kind: &str, league: &str) -> String {
    let mut url = reqwest::Url::parse(API).expect("sabit adres");
    url.path_segments_mut().expect("sabit adres").extend([kind, "poe2", league]);
    url.into()
}

fn apply_headers(limiter: &Mutex<Limiter>, headers: &HeaderMap, status: StatusCode) -> Option<Duration> {
    let get = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    let mut limiter = limiter.lock().unwrap();
    let now = Instant::now();
    if let Some(rules) = get("x-rate-limit-rules") {
        let join = |suffix: &str| {
            rules
                .split(',')
                .filter_map(|rule| get(&format!("x-rate-limit-{}{suffix}", rule.trim().to_lowercase())))
                .collect::<Vec<_>>()
                .join(",")
        };
        limiter.update(&join(""), &join("-state"), now);
    }
    if status != StatusCode::TOO_MANY_REQUESTS {
        return None;
    }
    let seconds = get("retry-after").and_then(|v| v.parse().ok()).unwrap_or(60);
    limiter.block(Duration::from_secs(seconds), now);
    Some(limiter.wait_time(now))
}

fn read_json(status: StatusCode, bytes: &[u8]) -> Result<Value, TradeError> {
    let value: Option<Value> = serde_json::from_slice(bytes).ok();
    let site_message = value
        .as_ref()
        .and_then(|v| v.pointer("/error/message"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    match (value, site_message) {
        (_, Some(message)) => Err(TradeError::Site { message }),
        (Some(value), None) if status.is_success() => Ok(value),
        _ => Err(TradeError::Site { message: format!("HTTP {}", status.as_u16()) }),
    }
}

fn network(error: reqwest::Error) -> TradeError {
    TradeError::Network { message: error.without_url().to_string() }
}

fn rate_limit(wait: Duration) -> TradeError {
    TradeError::RateLimit { seconds: wait.as_secs_f64().ceil() as u64 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn league_names_are_escaped() {
        assert_eq!(
            league_url("search", "HC Rise/of?X"),
            "https://www.pathofexile.com/api/trade2/search/poe2/HC%20Rise%2Fof%3FX"
        );
    }

    #[test]
    fn site_errors_are_reported() {
        let body = br#"{"error":{"code":2,"message":"Invalid query"}}"#;
        match read_json(StatusCode::BAD_REQUEST, body) {
            Err(TradeError::Site { message }) => assert_eq!(message, "Invalid query"),
            other => panic!("{other:?}"),
        }
        assert!(read_json(StatusCode::SERVICE_UNAVAILABLE, b"<html>").is_err());
    }

    /// Gerçek siteye tek istek atar: cargo test --lib live -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_leagues() {
        let value = tauri::async_runtime::block_on(Trade::new().leagues()).unwrap();
        assert!(value["result"].as_array().is_some_and(|l| l.iter().any(|x| x["realm"] == "poe2")), "{value}");
    }
}
