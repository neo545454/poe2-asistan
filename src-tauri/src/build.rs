//! Kullanıcının PoB2 karakteri: kod veya bağlantıdan alınır, diske yazılır, hesaplar motora sorulur.
use crate::engine::Engine;
use serde_json::{json, Value};
use std::{fs, path::PathBuf, sync::Mutex, time::Duration};

const MAX_DOWNLOAD: usize = 5 * 1024 * 1024;

pub struct Build {
    path: PathBuf,
    /// Motora gönderilen "load" isteği: {cmd, code, skill}. Önerilerle kurulan build'de `original`, kullanıcının kendi karakteridir.
    character: Mutex<Option<Value>>,
    engine: Engine,
}

fn error(code: &str) -> Value {
    json!({ "code": code })
}

/// PoB2'nin desteklediği paylaşım sitelerinde kodun ham hâlinin adresi.
fn raw_url(link: &str) -> Option<String> {
    let url = reqwest::Url::parse(link).ok()?;
    let path: Vec<&str> = url.path_segments()?.filter(|s| !s.is_empty()).collect();
    let id = path.last().filter(|id| id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))?;
    Some(match (url.host_str()?.trim_start_matches("www."), path.as_slice()) {
        ("pobb.in", [_]) => format!("https://pobb.in/pob/{id}"),
        ("maxroll.gg", ["poe2", "pob", _]) => format!("https://maxroll.gg/poe2/api/pob/{id}"),
        ("poe.ninja", ["poe2", "pob", _]) => format!("https://poe.ninja/poe2/pob/raw/{id}"),
        ("poe2db.tw", ["pob", _]) => format!("https://poe2db.tw/pob/{id}/raw"),
        ("pob.codes", ["b", _]) => format!("https://api.pob.codes/{id}/raw"),
        _ => return None,
    })
}

async fn download(link: &str) -> Result<String, Value> {
    let url = raw_url(link).ok_or_else(|| error("bad_link"))?;
    let fetch = async {
        let client = reqwest::Client::builder().timeout(Duration::from_secs(15)).user_agent("Mozilla/5.0").build()?;
        let mut response = client.get(url).send().await?.error_for_status()?;
        let mut body = Vec::new();
        while let Some(part) = response.chunk().await? {
            body.extend_from_slice(&part);
            if body.len() > MAX_DOWNLOAD {
                break;
            }
        }
        Ok::<_, reqwest::Error>(body)
    };
    let body = fetch.await.map_err(|_| error("network"))?;
    String::from_utf8(body).map_err(|_| error("bad_code"))
}

impl Build {
    pub fn new(path: PathBuf) -> Self {
        let character = fs::read(&path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Self { path, character: Mutex::new(character), engine: Engine::default() }
    }

    pub fn close_when_idle(&self) {
        self.engine.close_when_idle();
    }

    fn character(&self) -> Option<Value> {
        self.character.lock().unwrap().clone()
    }

    async fn ask(&self, mut character: Value, request: Option<Value>) -> Result<Value, Value> {
        let engine = self.engine.clone();
        let planned = take_original(&mut character).is_some() && request.is_none();
        let mut reply = tauri::async_runtime::spawn_blocking(move || engine.ask(&character, request))
            .await
            .map_err(|e| json!({ "code": "engine", "message": e.to_string() }))??;
        if planned {
            reply["planned"] = true.into();
        }
        Ok(reply)
    }

    fn save(&self, character: Option<Value>) -> Result<(), Value> {
        let result = match &character {
            Some(value) => fs::write(&self.path, value.to_string()),
            None if self.path.exists() => fs::remove_file(&self.path),
            None => Ok(()),
        };
        *self.character.lock().unwrap() = character;
        result.map_err(|e| json!({ "code": "save", "message": e.to_string() }))
    }

    /// Yeni kod çalışmazsa eski karakter kalır.
    pub async fn load(&self, input: &str) -> Result<Value, Value> {
        let input = input.trim();
        let code = if input.starts_with("http") { download(input).await? } else { input.to_owned() };
        self.replace(json!({ "cmd": "load", "code": code.trim() })).await
    }

    pub async fn skill(&self, skill: u32) -> Result<Value, Value> {
        let mut character = self.character().ok_or_else(|| error("no_build"))?;
        character["skill"] = skill.into();
        self.replace(character).await
    }

    /// Önerilerle kurulan build'i karakter yapar; kullanıcının kendi karakteri geri dönülebilsin diye saklanır.
    pub async fn adopt(&self, code: &str) -> Result<Value, Value> {
        let current = self.character().ok_or_else(|| error("no_build"))?;
        self.replace(planned(current, code)).await
    }

    /// Kullanıcının kendi karakterine döner.
    pub async fn revert(&self) -> Result<Value, Value> {
        let mut character = self.character().ok_or_else(|| error("no_build"))?;
        let original = take_original(&mut character).unwrap_or(character);
        self.replace(original).await
    }

    async fn replace(&self, character: Value) -> Result<Value, Value> {
        let info = self.ask(character.clone(), None).await?;
        self.save(Some(character))?;
        Ok(info)
    }

    pub async fn info(&self) -> Result<Option<Value>, Value> {
        match self.character() {
            Some(character) => self.ask(character, None).await.map(Some),
            None => Ok(None),
        }
    }

    pub fn remove(&self) -> Result<(), Value> {
        self.save(None)
    }

    /// Karakter eklenmemişse boş döner.
    pub async fn compare(&self, item: String) -> Result<Option<Value>, Value> {
        match self.character() {
            Some(character) => self.ask(character, Some(json!({ "cmd": "compare", "item": item }))).await.map(Some),
            None => Ok(None),
        }
    }

    /// "En çok ne kazandırır?" listesinin bir bölümü. Bölümler ayrı istenir ki arada Ctrl+D beklemesin.
    pub async fn improve(&self, part: &str, goal: &str) -> Result<Value, Value> {
        let character = self.character().ok_or_else(|| error("no_build"))?;
        self.ask(character, Some(json!({ "cmd": "improve", "part": part, "goal": goal }))).await
    }

    /// Seçilen önerilerin birlikte sonucu ve çıkan build'in kodu. Kayıtlı karakter değişmez.
    pub async fn apply(&self, changes: Value, goal: &str) -> Result<Value, Value> {
        let character = self.character().ok_or_else(|| error("no_build"))?;
        self.ask(character, Some(json!({ "cmd": "apply", "changes": changes, "goal": goal }))).await
    }
}

fn take_original(character: &mut Value) -> Option<Value> {
    character.as_object_mut()?.remove("original")
}

/// Üst üste kaç kez devam edilirse edilsin `original` ilk karakterdir.
fn planned(mut current: Value, code: &str) -> Value {
    let original = take_original(&mut current).unwrap_or(current);
    json!({ "cmd": "load", "code": code, "original": original })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuing_twice_keeps_the_first_character() {
        let own = json!({ "cmd": "load", "code": "a", "skill": 2 });
        let mut twice = planned(planned(own.clone(), "b"), "c");
        assert_eq!(twice["code"], "c");
        assert_eq!(take_original(&mut twice), Some(own));
    }

    #[test]
    fn only_known_sites_are_downloaded() {
        assert_eq!(raw_url("https://pobb.in/aB-1_x").unwrap(), "https://pobb.in/pob/aB-1_x");
        assert_eq!(raw_url("https://poe.ninja/poe2/pob/1a2b").unwrap(), "https://poe.ninja/poe2/pob/raw/1a2b");
        assert_eq!(raw_url("https://maxroll.gg/poe2/pob/x1").unwrap(), "https://maxroll.gg/poe2/api/pob/x1");
        for bad in ["https://example.com/pob/x", "https://pobb.in/", "http://localhost/poe2/pob/x", "https://pobb.in/a%2Fb", "abc"] {
            assert_eq!(raw_url(bad), None, "{bad}");
        }
    }
}
