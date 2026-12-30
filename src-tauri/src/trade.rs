//! pathofexile.com/trade2 istemcisi. İstekler arayüzdeki butonlardan, skill ödülü göründüğünde de `rewards.rs`den gelir.

use crate::limiter::{Limiter, Saved};
use reqwest::{header::HeaderMap, Client, RequestBuilder, StatusCode};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const API: &str = "https://www.pathofexile.com/api/trade2";
const CACHE_TIME: Duration = Duration::from_secs(360);
/// Site ya da bağlantı takılırsa istek bu kadar sonra bir kez daha denenir.
const AGAIN: Duration = Duration::from_millis(1500);
/// Hata kaydı bundan büyürse baştan başlar (bayt).
const LOG_SIZE: u64 = 200_000;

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
    /// İstek sayımının ve son hataların durduğu klasör; hatalar yalnızca bu bilgisayarda kalır.
    folder: Option<PathBuf>,
}

impl Trade {
    pub fn new(folder: Option<&Path>) -> Self {
        let trade = Self {
            client: Client::builder()
                .user_agent(concat!("poe2-asistan/", env!("CARGO_PKG_VERSION")))
                .timeout(Duration::from_secs(20))
                .build()
                .expect("http istemcisi"),
            search: Mutex::new(Limiter::new(&[(5, 11), (15, 61), (30, 301), (300, 21601)])),
            exchange: Mutex::new(Limiter::new(&[(3, 11), (10, 61)])),
            fetch: Mutex::new(Limiter::new(&[(6, 5), (12, 13), (50, 301), (1000, 21601)])),
            cache: Mutex::new(HashMap::new()),
            folder: folder.map(Path::to_path_buf),
        };
        let saved: Option<[Saved; 3]> = trade.limits_file().and_then(|path| serde_json::from_slice(&fs::read(path).ok()?).ok());
        for (limiter, saved) in trade.limiters().into_iter().zip(saved.iter().flatten()) {
            limiter.lock().unwrap().restore(saved, Instant::now(), clock());
        }
        trade
    }

    fn limiters(&self) -> [&Mutex<Limiter>; 3] {
        [&self.search, &self.exchange, &self.fetch]
    }

    fn block_all(&self, wait: Duration) {
        for limiter in self.limiters() {
            limiter.lock().unwrap().block(wait, Instant::now());
        }
    }

    fn limits_file(&self) -> Option<PathBuf> {
        self.folder.as_ref().map(|folder| folder.join("trade-limits.json"))
    }

    fn save_limits(&self) {
        let Some(path) = self.limits_file() else { return };
        let saved = self.limiters().map(|limiter| limiter.lock().unwrap().save(Instant::now(), clock()));
        let _ = serde_json::to_vec(&saved).map(|bytes| fs::write(path, bytes));
    }

    fn log(&self, key: &str, error: &TradeError) {
        let Some(path) = self.folder.as_ref().map(|folder| folder.join("trade-errors.log")) else { return };
        let full = fs::metadata(&path).is_ok_and(|m| m.len() > LOG_SIZE);
        let file = fs::OpenOptions::new().create(true).write(true).append(!full).truncate(full).open(path);
        let _ = file.and_then(|mut file| writeln!(file, "{} {error:?} {key}", clock()));
    }

    /// Sıradaki arama kullanıcının anlık aramalarına yer bırakıyor mu? `background`: kullanıcının başlatmadığı arama
    pub fn has_spare(&self, background: bool) -> bool {
        let now = Instant::now();
        [&self.search, &self.fetch].iter().all(|limiter| limiter.lock().unwrap().has_spare(now, background))
    }

    pub async fn leagues(&self) -> Result<Value, TradeError> {
        let response = self
            .client
            .get(format!("{API}/data/leagues"))
            .send()
            .await
            .map_err(network)?;
        if response.status() == StatusCode::TOO_MANY_REQUESTS {
            let wait = retry_after(response.headers());
            self.block_all(wait);
            return Err(rate_limit(wait));
        }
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
        let again = request.try_clone();
        let mut result = self.attempt(limiter, request).await;
        if let (Err((error, true)), Some(request)) = (&result, again) {
            self.log(&key, error);
            tokio::time::sleep(AGAIN).await;
            result = self.attempt(limiter, request).await;
        }
        match result {
            Ok(value) => {
                self.cache.lock().unwrap().insert(key, (Instant::now(), value.clone()));
                Ok(value)
            }
            Err((error, _)) => {
                self.log(&key, &error);
                Err(error)
            }
        }
    }

    /// Hatanın yanındaki işaret: geçici olabilir, bir kez daha denemeye değer.
    async fn attempt(&self, limiter: &Mutex<Limiter>, request: RequestBuilder) -> Result<Value, (TradeError, bool)> {
        limiter.lock().unwrap().try_acquire(Instant::now()).map_err(|wait| (rate_limit(wait), false))?;
        let response = request.send().await;
        let wait = response.as_ref().ok().and_then(|r| apply_headers(limiter, r.headers(), r.status()));
        // Kuralını yazmayan 429 bütün siteyi kapsar; öteki istekler de cezayı uzatmasın diye durur.
        if let (Some(wait), Ok(response)) = (wait, &response) {
            if !response.headers().contains_key("x-rate-limit-rules") {
                self.block_all(wait);
            }
        }
        self.save_limits();
        let response = response.map_err(|e| (network(e), true))?;
        if let Some(wait) = wait {
            return Err((rate_limit(wait), false));
        }
        let status = response.status();
        let bytes = response.bytes().await.map_err(|e| (network(e), true))?;
        read_json(status, &bytes).map_err(|e| (e, status.is_server_error()))
    }
}

fn clock() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

fn retry_after(headers: &HeaderMap) -> Duration {
    Duration::from_secs(headers.get("retry-after").and_then(|v| v.to_str().ok()?.parse().ok()).unwrap_or(60))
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
    limiter.block(retry_after(headers), now);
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

    #[test]
    fn a_site_wide_block_stops_every_kind_of_request() {
        let trade = Trade::new(None);
        assert!(trade.has_spare(true));
        trade.block_all(Duration::from_secs(600));
        for limiter in trade.limiters() {
            assert!(limiter.lock().unwrap().try_acquire(Instant::now()).unwrap_err() > Duration::from_secs(590));
        }
    }

    /// Gerçek siteye tek istek atar: cargo test --lib live -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_leagues() {
        let value = tauri::async_runtime::block_on(Trade::new(None).leagues()).unwrap();
        assert!(value["result"].as_array().is_some_and(|l| l.iter().any(|x| x["realm"] == "poe2")), "{value}");
    }
}
