//! Kullanıcının PoB2 karakteri: kod veya bağlantıdan alınır, diske yazılır, hesaplar motora sorulur.
use crate::{engine::Engine, pob};
use serde_json::{json, Value};
use std::{fs, path::{Path, PathBuf}, sync::Mutex, time::Duration};

const MAX_DOWNLOAD: usize = 5 * 1024 * 1024;

pub struct Build {
    path: PathBuf,
    /// Motora gönderilen "load" isteği: {cmd, code, skill}. Önerilerle kurulan build'de `original`, kullanıcının kendi karakteridir.
    /// PoB2 kaydı izleniyorsa `file` (yol), `time` (okunan kaydın zamanı) ve elle seçilen yeteneklerin adları (`label`; eski sürümlerde tek ad) da vardır.
    character: Mutex<Option<Value>>,
    /// Açılamayan kaydın zamanı; aynı kayıt tekrar tekrar denenmez.
    failed: Mutex<u64>,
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
        Self { path, character: Mutex::new(character), failed: Mutex::new(0), engine: Engine::default() }
    }

    pub fn close_when_idle(&self) {
        self.engine.close_when_idle();
    }

    fn character(&self) -> Option<Value> {
        self.character.lock().unwrap().clone()
    }

    async fn ask(&self, mut character: Value, request: Option<Value>) -> Result<Value, Value> {
        let engine = self.engine.clone();
        let follow = followed(&character).map(|(path, time)| json!({ "name": path.file_stem().unwrap_or_default().to_string_lossy(), "time": time }));
        let planned = take_original(&mut character).is_some();
        if let Some(fields) = character.as_object_mut() {
            fields.retain(|key, _| matches!(key.as_str(), "cmd" | "code" | "skill"));
        }
        let about = request.is_none();
        let mut reply = tauri::async_runtime::spawn_blocking(move || engine.ask(&character, request))
            .await
            .map_err(|e| json!({ "code": "engine", "message": e.to_string() }))??;
        if about && planned {
            reply["planned"] = true.into();
        }
        if let Some(follow) = follow.filter(|_| about) {
            reply["follow"] = follow;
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

    /// Hesaplanacak yetenekler; birden fazlaysa birlikte hesaplanır.
    pub async fn skills(&self, skills: Vec<u32>) -> Result<Value, Value> {
        let mut character = self.character().ok_or_else(|| error("no_build"))?;
        character["skill"] = skills.clone().into();
        let info = self.ask(character.clone(), None).await?;
        // Kayıt yenilenince yeteneklerin sırası değişebilir; seçim adıyla hatırlanır.
        character["label"] = labels(&info, &skills).into();
        self.save(Some(character))?;
        Ok(info)
    }

    /// PoB2'de kayıtlı build'i yükler ve bundan sonra dosyasını izler.
    pub async fn follow(&self, path: &Path) -> Result<Value, Value> {
        let time = pob::modified(path).ok_or_else(|| error("no_file"))?;
        let info = self.open(path, time, None).await?;
        self.save(Some(info.0))?;
        Ok(info.1)
    }

    async fn open(&self, path: &Path, time: u64, chosen: Option<&Value>) -> Result<(Value, Value), Value> {
        let code = pob::read(path).ok_or_else(|| error("no_file"))?;
        let mut character = json!({ "cmd": "load", "code": code, "file": path, "time": time });
        let mut info = self.ask(character.clone(), None).await?;
        if let Some(chosen) = chosen {
            character["label"] = chosen.clone();
            let same = find_skills(&info, chosen);
            if !same.is_empty() && json!(same) != info["chosen"] {
                character["skill"] = same.into();
                info = self.ask(character.clone(), None).await?;
            }
        }
        Ok((character, info))
    }

    /// İzlenen kayıt değiştiyse karakteri yeniler. Değişmediyse boş döner. Yeni kayıt açılamazsa eski karakter kalır.
    pub async fn refresh(&self) -> Option<Result<Value, Value>> {
        let character = self.character()?;
        let (path, read) = followed(&character)?;
        let time = pob::modified(&path)?;
        // PoB2 dosyayı yazmayı bitirmiş olsun.
        let age = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
        if time == read || time == *self.failed.lock().unwrap() || age.saturating_sub(time) < 1000 {
            return None;
        }
        let chosen = character.get("label");
        match self.open(&path, time, chosen).await {
            Ok((new, info)) => {
                // Hesap sürerken kullanıcı başka karakter açtıysa onunki kalır.
                if self.character().as_ref() != Some(&character) {
                    return None;
                }
                Some(self.save(Some(new)).map(|_| info))
            }
            Err(e) => {
                *self.failed.lock().unwrap() = time;
                Some(Err(e))
            }
        }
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

    /// Pasif ağacının haritası
    pub async fn tree(&self) -> Result<Value, Value> {
        let character = self.character().ok_or_else(|| error("no_build"))?;
        self.ask(character, Some(json!({ "cmd": "tree" }))).await
    }

    /// Haritada seçilen pasifin yolu ve kazancı
    pub async fn node(&self, id: u32) -> Result<Value, Value> {
        let character = self.character().ok_or_else(|| error("no_build"))?;
        self.ask(character, Some(json!({ "cmd": "node", "id": id }))).await
    }

    /// Seçilen önerilerin birlikte sonucu ve çıkan build'in kodu. Kayıtlı karakter değişmez.
    pub async fn apply(&self, changes: Value, goal: &str) -> Result<Value, Value> {
        let character = self.character().ok_or_else(|| error("no_build"))?;
        self.ask(character, Some(json!({ "cmd": "apply", "changes": changes, "goal": goal }))).await
    }
}

/// İzlenen PoB2 kaydı ve okunduğu andaki zamanı. Önerilerle kurulan build açıkken de kullanıcının kendi kaydı izlenir.
fn followed(character: &Value) -> Option<(PathBuf, u64)> {
    let own = character.get("original").unwrap_or(character);
    Some((own["file"].as_str()?.into(), own["time"].as_u64()?))
}

fn labels(info: &Value, chosen: &[u32]) -> Vec<String> {
    let skills = info["skills"].as_array().into_iter().flatten();
    skills.filter(|s| chosen.iter().any(|index| s["index"] == *index)).filter_map(|s| s["label"].as_str().map(str::to_owned)).collect()
}

/// Adı verilen yeteneklerin yeni kayıttaki sıraları. Artık olmayanlar atlanır.
fn find_skills(info: &Value, labels: &Value) -> Vec<u64> {
    let wanted = labels.as_array().map_or(std::slice::from_ref(labels), Vec::as_slice);
    let mut found: Vec<u64> = Vec::new();
    for label in wanted {
        let skills = info["skills"].as_array().into_iter().flatten().filter(|s| s["label"] == *label);
        // Aynı adlı iki yetenek seçiliyse ikisi de bulunur.
        found.extend(skills.filter_map(|s| s["index"].as_u64()).find(|index| !found.contains(index)));
    }
    found.sort_unstable();
    found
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
        let file = json!({ "cmd": "load", "code": "a", "file": "C:/B/x.xml", "time": 5 });
        assert_eq!(followed(&planned(file.clone(), "b")), Some(("C:/B/x.xml".into(), 5)));
        assert_eq!(followed(&planned(json!({ "code": "a" }), "b")), None);
        let info = json!({ "skills": [{ "index": 1, "label": "A" }, { "index": 3, "label": "B" }, { "index": 4, "label": "B" }] });
        assert_eq!(labels(&info, &[3, 1]), ["A", "B"]);
        assert_eq!(find_skills(&info, &json!(["B", "yok", "B"])), [3, 4]);
        assert_eq!(find_skills(&info, &json!("A")), [1]);
    }

    /// Derlenmiş programın motoruyla: ENGINE_EXE=…/poe2-asistan.exe cargo test --release follows_the_saved -- --ignored
    #[test]
    #[ignore]
    fn follows_the_saved_build() {
        let wait = |build: &Build| tauri::async_runtime::block_on(build.refresh());
        let xml = |level: u32, groups: &str| format!(r#"<PathOfBuilding2><Build level="{level}" className="Warrior" ascendClassName="None" targetVersion="0_1" mainSocketGroup="1"></Build><Skills activeSkillSet="1"><SkillSet id="1">{groups}</SkillSet></Skills><Tree activeSpec="1"><Spec title="" treeVersion="1_0" classId="6" ascendClassId="0" nodes=""></Spec></Tree></PathOfBuilding2>"#);
        let group = |name: &str| format!(r#"<Skill enabled="true" mainActiveSkill="1"><Gem nameSpec="{name}" level="5" quality="0" enabled="true" count="1"/></Skill>"#);
        let (a, b) = (group("Fireball"), group("Spark"));
        let dir = std::env::temp_dir().join(format!("poe2-asistan-follow-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Deneme.xml");
        let write = |text: String| {
            fs::write(&file, text).unwrap();
            std::thread::sleep(Duration::from_millis(1200));
        };
        write(xml(50, &format!("{a}{b}")));
        let build = Build::new(dir.join("character.json"));
        let info = tauri::async_runtime::block_on(build.follow(&file)).unwrap();
        assert_eq!((&info["level"], &info["follow"]["name"]), (&json!(50), &json!("Deneme")), "{info}");
        assert!(wait(&build).is_none());
        let chosen = tauri::async_runtime::block_on(build.skills(vec![2])).unwrap();
        assert_eq!((&chosen["chosen"], &chosen["skillName"]), (&json!([2]), &json!("Spark")), "{chosen}");

        // Yeni kayıtta yeteneklerin sırası değişti; önerilerle kurulan build açıktı.
        tauri::async_runtime::block_on(build.adopt(&xml(55, &a))).unwrap();
        write(xml(60, &format!("{b}{a}")));
        let info = wait(&build).unwrap().unwrap();
        assert_eq!((&info["level"], &info["skillName"], &info["planned"]), (&json!(60), &json!("Spark"), &Value::Null), "{info}");
        assert!(wait(&build).is_none());

        write("bozuk".into());
        assert!(wait(&build).unwrap().is_err());
        assert!(wait(&build).is_none());
        let info = tauri::async_runtime::block_on(build.info()).unwrap().unwrap();
        assert_eq!(info["level"], 60);
        fs::remove_dir_all(&dir).unwrap();
        assert!(wait(&build).is_none());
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
