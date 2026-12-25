//! PoB2 hesap motoru. Motor yaklaşık 250 MB bellek tuttuğu için ayrı bir süreçte çalışır:
//! ilk istekte açılır, bir süre kullanılmayınca kapanır, çökerse program etkilenmez.
use base64::{prelude::{BASE64_STANDARD as STANDARD, BASE64_STANDARD_NO_PAD as STANDARD_NO_PAD}, Engine as _};
use mlua::{Function, Lua, LuaOptions, LuaString, StdLib};
use serde_json::{json, Value};
use std::{
    cell::RefCell,
    io::{BufRead, BufReader, Cursor, Read, Write},
    os::windows::process::CommandExt,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{mpsc, Arc, Mutex},
    time::{Duration, Instant},
};

/// Program bu argümanla açılırsa pencere yerine motor çalışır.
pub const ARGUMENT: &str = "--engine";
const PACKAGE: &[u8] = include_bytes!("../engine/pob.zip");
const SCRIPT: &str = include_str!("../engine/engine.lua");
const IDLE: Duration = Duration::from_secs(10 * 60);
/// Birkaç yetenekle support araması, oyun açıkken yavaş bilgisayarda uzun sürebilir.
const TIMEOUT: Duration = Duration::from_secs(180);
/// Yapıştırılan bozuk veya kötü niyetli kod belleği doldurmasın.
const MAX_CODE: u64 = 20 * 1024 * 1024;

fn start() -> mlua::Result<(Lua, Function)> {
    let archive = zip::ZipArchive::new(Cursor::new(PACKAGE)).map_err(mlua::Error::external)?;
    let archive = RefCell::new(archive);
    let lua = Lua::new_with(StdLib::ALL_SAFE, LuaOptions::default())?;
    let read = lua.create_function(move |lua, name: String| {
        let mut archive = archive.borrow_mut();
        let Ok(mut file) = archive.by_name(&name) else { return Ok(None) };
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        lua.create_string(&bytes).map(Some)
    })?;
    let inflate = lua.create_function(|lua, data: LuaString| {
        let mut bytes = Vec::new();
        match flate2::read::ZlibDecoder::new(&data.as_bytes()[..]).take(MAX_CODE).read_to_end(&mut bytes) {
            Ok(_) => lua.create_string(&bytes).map(Some),
            Err(_) => Ok(None),
        }
    })?;
    let deflate = lua.create_function(|lua, data: LuaString| {
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(&data.as_bytes())?;
        lua.create_string(encoder.finish()?)
    })?;
    let encode = lua.create_function(|_, data: LuaString| Ok(STANDARD.encode(data.as_bytes())))?;
    let decode = lua.create_function(|lua, data: LuaString| {
        // Kopyalanan kodun sonundaki "=" eksik olabilir, içine satır sonu karışabilir.
        let text: Vec<u8> = data.as_bytes().iter().copied().filter(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/')).collect();
        STANDARD_NO_PAD.decode(text).ok().map(|bytes| lua.create_string(bytes)).transpose()
    })?;
    let handle = lua.load(SCRIPT).set_name("@engine.lua").call((read, inflate, deflate, encode, decode))?;
    Ok((lua, handle))
}

/// Motor süreci: her satırda bir istek okur, bir yanıt yazar. Ana program kapanınca girdi biter ve süreç kapanır.
pub fn serve() {
    let engine = start();
    let mut out = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { return };
        let reply = match &engine {
            Ok((_, handle)) => handle.call::<String>(line).map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        }
        .unwrap_or_else(|message| json!({ "error": { "code": "engine", "message": message } }).to_string());
        if writeln!(out, "{reply}").and_then(|_| out.flush()).is_err() {
            return;
        }
    }
}

struct Process {
    child: Child,
    input: ChildStdin,
    replies: mpsc::Receiver<String>,
    used: Instant,
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Process {
    fn open() -> std::io::Result<Self> {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        // Hesap sırasında oyunun kareleri düşmesin.
        const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x4000;
        // Test programının kendisi motor olarak açılamaz.
        let program = std::env::var_os("ENGINE_EXE").filter(|_| cfg!(test)).map_or_else(std::env::current_exe, |path| Ok(path.into()))?;
        let mut child = Command::new(program)
            .arg(ARGUMENT)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS)
            .spawn()?;
        let (input, output) = (child.stdin.take().expect("stdin"), child.stdout.take().expect("stdout"));
        let (send, replies) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self { child, input, replies, used: Instant::now() })
    }

    /// Yanıt gelmezse hata döner; süreç artık kullanılmaz.
    fn ask(&mut self, request: &Value) -> Result<Result<Value, Value>, String> {
        writeln!(self.input, "{request}").and_then(|_| self.input.flush()).map_err(|e| e.to_string())?;
        let reply = self.replies.recv_timeout(TIMEOUT).map_err(|e| e.to_string())?;
        self.used = Instant::now();
        let mut reply: Value = serde_json::from_str(&reply).map_err(|e| e.to_string())?;
        Ok(match reply.get_mut("error") {
            Some(error) => Err(error.take()),
            None => Ok(reply["ok"].take()),
        })
    }
}

#[derive(Default)]
struct State {
    process: Option<Process>,
    /// Açık süreçte yüklü olan karakter isteği.
    loaded: Option<Value>,
}

#[derive(Clone, Default)]
pub struct Engine(Arc<Mutex<State>>);

impl Engine {
    /// Karakter yüklü değilse önce onu yükler. `request` boşsa yalnızca karakterin kendisi döner.
    pub fn ask(&self, character: &Value, request: Option<Value>) -> Result<Value, Value> {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let result = state.ask(character, request.as_ref());
        let broken = |message| json!({ "code": "engine", "message": message });
        result.unwrap_or_else(|message| {
            *state = State::default();
            Err(broken(message))
        })
    }

    pub fn close_when_idle(&self) {
        if let Ok(mut state) = self.0.try_lock() {
            if state.process.as_ref().is_some_and(|p| p.used.elapsed() > IDLE) {
                *state = State::default();
            }
        }
    }
}

impl State {
    fn ask(&mut self, character: &Value, request: Option<&Value>) -> Result<Result<Value, Value>, String> {
        if self.process.is_none() {
            self.loaded = None;
            self.process = Some(Process::open().map_err(|e| e.to_string())?);
        }
        let process = self.process.as_mut().expect("süreç");
        if request.is_none() || self.loaded.as_ref() != Some(character) {
            self.loaded = None;
            match process.ask(character)? {
                Ok(info) => {
                    self.loaded = Some(character.clone());
                    if request.is_none() {
                        return Ok(Ok(info));
                    }
                }
                Err(error) => return Ok(Err(error)),
            }
        }
        process.ask(request.expect("istek"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(handle: &Function, request: Value) -> Value {
        serde_json::from_str(&handle.call::<String>(request.to_string()).unwrap()).unwrap()
    }

    const BUILD: &str = r#"<PathOfBuilding2><Build level="50" className="Warrior" ascendClassName="None" targetVersion="0_1" mainSocketGroup="1"></Build>
<Tree activeSpec="1"><Spec title="" treeVersion="1_0" classId="6" ascendClassId="0" nodes=""></Spec></Tree></PathOfBuilding2>"#;

    #[test]
    fn compares_items_and_rejects_bad_input() {
        let (_lua, handle) = start().unwrap();
        assert_eq!(call(&handle, json!({ "cmd": "compare", "item": "x" }))["error"]["code"], "no_build");
        assert_eq!(call(&handle, json!({ "cmd": "load", "code": "abc" }))["error"]["code"], "bad_code");
        assert_eq!(call(&handle, json!({ "cmd": "load", "code": BUILD.replace("1_0", "0_1") }))["error"]["code"], "old_tree");
        let info = call(&handle, json!({ "cmd": "load", "code": BUILD }));
        assert_eq!(info["ok"]["level"], 50, "{info}");
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(BUILD.as_bytes()).unwrap();
        let code = STANDARD.encode(encoder.finish().unwrap()).replace('+', "-").replace('/', "_");
        assert_eq!(call(&handle, json!({ "cmd": "load", "code": code }))["ok"]["level"], 50);
        assert_eq!(call(&handle, json!({ "cmd": "compare", "item": "merhaba" }))["error"]["code"], "bad_item");
        let found = call(&handle, json!({ "cmd": "compare", "item": "Item Class: Rings\nRarity: Rare\nX Y\nRuby Ring\n--------\n+100 to maximum Life\n+20% to Cold Resistance" }));
        let slots = found["ok"]["slots"].as_array().unwrap();
        assert!(slots.len() >= 2, "{found}");
        let get = |when: &str, stat: &str| slots[0][when][stat].as_f64().unwrap();
        assert_eq!(get("after", "Life") - get("before", "Life"), 100.0);
        assert_eq!(get("after", "ColdResist") - get("before", "ColdResist"), 20.0);
    }

    #[test]
    fn suggests_improvements_without_changing_the_character() {
        let (_lua, handle) = start().unwrap();
        assert_eq!(call(&handle, json!({ "cmd": "improve", "part": "passives" }))["error"]["code"], "no_build");
        call(&handle, json!({ "cmd": "load", "code": BUILD }));
        let before = call(&handle, json!({ "cmd": "stats" }));
        let found = call(&handle, json!({ "cmd": "improve", "part": "passives", "goal": "ehp" }));
        let points = found["ok"]["points"].as_array().unwrap();
        assert!(!points.is_empty(), "{found}");
        for entry in points {
            assert!(entry["after"]["TotalEHP"].as_f64() >= entry["before"]["TotalEHP"].as_f64(), "{entry}");
            assert!(entry["points"].as_u64().unwrap() <= 6 && entry["target"]["notable"] == true, "{entry}");
        }
        // Boş karakterde sökülecek pasif, support ve item yoktur; listeler boş dizi olarak gelmelidir.
        assert_eq!(found["ok"]["swaps"], json!([]));
        for part in ["supports", "items"] {
            assert_eq!(call(&handle, json!({ "cmd": "improve", "part": part, "goal": "dps" }))["ok"][part], json!([]));
        }
        assert_eq!(call(&handle, json!({ "cmd": "improve", "part": "x" }))["error"]["code"], "engine");
        assert_eq!(call(&handle, json!({ "cmd": "stats" })), before);
    }

    #[test]
    fn picks_passives_on_the_tree() {
        let (_lua, handle) = start().unwrap();
        assert_eq!(call(&handle, json!({ "cmd": "tree" }))["error"]["code"], "no_build");
        call(&handle, json!({ "cmd": "load", "code": BUILD }));
        let before = call(&handle, json!({ "cmd": "stats" }));
        let tree = call(&handle, json!({ "cmd": "tree" }));
        let nodes = tree["ok"]["nodes"].as_array().unwrap();
        let ids: std::collections::HashSet<u64> = nodes.iter().map(|n| n["id"].as_u64().unwrap()).collect();
        let edges = tree["ok"]["edges"].as_array().unwrap();
        println!("{} pasif, {} çizgi, {} bayt", nodes.len(), edges.len(), tree.to_string().len());
        assert!(nodes.len() > 1000 && edges.len() > 1000);
        assert!(edges.iter().all(|e| ids.contains(&e[0].as_u64().unwrap()) && ids.contains(&e[1].as_u64().unwrap()) && matches!(e.as_array().unwrap().len(), 2 | 4)));
        // Öneriyle aynı pasif haritadan seçilince aynı sonuç çıkar.
        let found = call(&handle, json!({ "cmd": "improve", "part": "passives", "goal": "ehp" }));
        let offered = &found["ok"]["points"][0];
        assert!(ids.contains(&offered["target"]["id"].as_u64().unwrap()));
        let picked = call(&handle, json!({ "cmd": "node", "id": offered["target"]["id"] }));
        assert_eq!((&picked["ok"]["points"], &picked["ok"]["after"]), (&offered["points"], &offered["after"]), "{picked}");
        // Uzaktaki bir pasif de seçilip uygulanabilir.
        let far = nodes.iter().filter(|n| n["kind"] == "notable")
            .map(|n| call(&handle, json!({ "cmd": "node", "id": n["id"] })))
            .find(|n| n["ok"]["points"].as_u64() > Some(12)).unwrap();
        let result = check_apply(&handle, &[far["ok"]["apply"].clone()]);
        assert_eq!((&result["skipped"], &result["points"]), (&json!([]), &far["ok"]["points"]), "{result}");
        assert_eq!(call(&handle, json!({ "cmd": "node", "id": 1 }))["error"]["code"], "no_path");
        assert_eq!(call(&handle, json!({ "cmd": "stats" })), before);
    }

    /// Önerilen değişiklikleri birlikte uygular; karakter değişmemeli, verilen kod aynı sonucu vermelidir.
    fn check_apply(handle: &Function, changes: &[Value]) -> Value {
        let before = call(handle, json!({ "cmd": "stats" }));
        let found = call(handle, json!({ "cmd": "apply", "changes": changes, "goal": "balanced" }));
        assert!(found["error"].is_null(), "{found}");
        assert_eq!(call(handle, json!({ "cmd": "stats" })), before);
        found["ok"].clone()
    }

    fn close(a: &Value, b: &Value) -> bool {
        let (a, b) = (a.as_f64().unwrap_or(0.0), b.as_f64().unwrap_or(0.0));
        (a - b).abs() <= 1e-6 * a.abs().max(1.0)
    }

    #[test]
    fn applies_selected_changes_together() {
        let (_lua, handle) = start().unwrap();
        assert_eq!(call(&handle, json!({ "cmd": "apply", "changes": [] }))["error"]["code"], "no_build");
        call(&handle, json!({ "cmd": "load", "code": BUILD }));
        let none = check_apply(&handle, &[]);
        assert_eq!((&none["stats"], &none["points"], &none["skipped"]), (&json!([]), &json!(0), &json!([])), "{none}");
        let found = call(&handle, json!({ "cmd": "improve", "part": "passives", "goal": "ehp" }));
        let changes: Vec<Value> = found["ok"]["points"].as_array().unwrap().iter().take(3).map(|p| p["apply"].clone()).collect();
        let result = check_apply(&handle, &changes);
        assert_eq!(result["skipped"], json!([]), "{result}");
        assert!(result["points"].as_u64().unwrap() >= 3, "{result}");
        assert!(result["after"]["TotalEHP"].as_f64() > result["before"]["TotalEHP"].as_f64(), "{result}");
        let loaded = call(&handle, json!({ "cmd": "load", "code": result["code"] }));
        assert!(close(&loaded["ok"]["stats"]["TotalEHP"], &result["after"]["TotalEHP"]), "{loaded}");
    }

    #[test]
    fn calculates_several_skills_together() {
        let (_lua, handle) = start().unwrap();
        let group = |name: &str| format!(r#"<Skill enabled="true" mainActiveSkill="1"><Gem nameSpec="{name}" level="10" quality="0" enabled="true" count="1"/></Skill>"#);
        let xml = BUILD.replace("<Tree ", &format!(r#"<Skills activeSkillSet="1"><SkillSet id="1">{}{}{}</SkillSet></Skills><Tree "#, group("Fireball"), group("Spark"), group("Frostbolt")));
        let load = |skill: Value| call(&handle, json!({ "cmd": "load", "code": xml, "skill": skill }))["ok"].clone();
        let one = load(json!([2]));
        assert_eq!((&one["chosen"], &one["skillName"], &one["stats"]["skills"]), (&json!([2]), &json!("Spark"), &Value::Null), "{one}");
        assert_eq!(load(json!(2)), one, "eski kayıt");
        let both = load(json!([1, 2]));
        assert_eq!(both["chosen"], json!([1, 2]));
        let skills = both["stats"]["skills"].as_array().unwrap();
        assert_eq!((skills.len(), &skills[0]["name"], &skills[1]["name"]), (2, &json!("Fireball"), &json!("Spark")), "{both}");
        assert!(skills.iter().all(|s| s["dps"].as_f64() > Some(0.0)) && both["stats"]["FullDPS"].as_f64() > skills[0]["dps"].as_f64());
        let found = call(&handle, json!({ "cmd": "improve", "part": "supports", "goal": "dps" }));
        let supports = found["ok"]["supports"].as_array().unwrap();
        for name in ["Fireball", "Spark"] {
            assert!(supports.iter().any(|s| s["skill"] == name), "{name}");
        }
        // Her yeteneğin en iyi support'u kendi yeteneğine takılır; sonuçta seçim korunur.
        let picked: Vec<Value> = ["Fireball", "Spark"].iter().map(|name| supports.iter().find(|s| s["skill"] == *name).unwrap()["apply"].clone()).collect();
        let result = check_apply(&handle, &picked);
        assert_eq!(result["skipped"], json!([]), "{result}");
        for i in 0..2 {
            assert!(result["after"]["skills"][i]["dps"].as_f64() > result["before"]["skills"][i]["dps"].as_f64(), "{result}");
        }
        assert_eq!(call(&handle, json!({ "cmd": "load", "code": result["code"] }))["ok"]["chosen"], json!([1, 2]));
    }

    /// Gerçek karakterde dener: POB_CHARACTER=character.json cargo test --release real_character -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_character_changes_together() {
        let saved = std::fs::read_to_string(std::env::var("POB_CHARACTER").expect("POB_CHARACTER")).unwrap();
        let (_lua, handle) = start().unwrap();
        assert!(call(&handle, serde_json::from_str(&saved).unwrap())["error"].is_null());
        let none = check_apply(&handle, &[]);
        assert_eq!(none["stats"], json!([]), "değişiklik yokken sonuç değişti");
        let mut picked = Vec::new();
        for (part, list) in [("passives", "points"), ("passives", "swaps"), ("supports", "supports"), ("items", "items")] {
            let found = call(&handle, json!({ "cmd": "improve", "part": part, "goal": "balanced" }));
            for (i, entry) in found["ok"][list].as_array().unwrap().iter().enumerate() {
                let begin = Instant::now();
                let one = check_apply(&handle, &[entry["apply"].clone()]);
                let same = ["FullDPS", "CombinedDPS", "TotalEHP"].iter().all(|s| close(&one["after"][s], &entry["after"][s]));
                println!("{list} {i}: aynı {same}, puan {}, nitelik {}, atlanan {}, sorun {}, {:?}; DPS {} / {}, EHP {} / {}", one["points"], one["attributes"], one["skipped"], one["problems"], begin.elapsed(),
                    entry["after"]["CombinedDPS"], one["after"]["CombinedDPS"], entry["after"]["TotalEHP"], one["after"]["TotalEHP"]);
                assert_eq!(one["skipped"], json!([]));
                if list == "swaps" {
                    assert_eq!(one["points"].as_i64().unwrap(), entry["points"].as_i64().unwrap() - entry["freed"].as_i64().unwrap(), "sökülünce başka pasif koptu");
                }
                assert!(close(&one["after"]["CombinedDPS"], &entry["after"]["CombinedDPS"]) || !one["attributes"].is_null(), "{list} {i}");
                if i < 3 { picked.push(entry["apply"].clone()); }
            }
        }
        let all = check_apply(&handle, &picked);
        println!("hepsi: {} seçildi, atlanan {}, puan {}, sorun {}, nitelik {}\n{}\n{}", picked.len(), all["skipped"], all["points"], all["problems"], all["attributes"], all["before"], all["after"]);
        let loaded = call(&handle, json!({ "cmd": "load", "code": all["code"] }));
        assert!(close(&loaded["ok"]["stats"]["TotalEHP"], &all["after"]["TotalEHP"]) && close(&loaded["ok"]["stats"]["CombinedDPS"], &all["after"]["CombinedDPS"]), "{loaded}");
    }

    /// Gerçek PoB2 kodlarında kayıtlı değerlerle motorun sonuçlarını karşılaştırır.
    /// POB_CODES klasöründeki her .xml için: cargo test --release pob2_results -- --ignored --nocapture
    #[test]
    #[ignore]
    fn pob2_results_match_saved_values() {
        let dir = std::env::var("POB_CODES").expect("POB_CODES");
        let (_lua, handle) = start().unwrap();
        let (mut same, mut different) = (0, 0);
        for path in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "xml")) {
            let xml = std::fs::read_to_string(&path).unwrap();
            let begin = Instant::now();
            let info = call(&handle, json!({ "cmd": "load", "code": xml }));
            println!("{} {} {:?} {}", path.file_stem().unwrap().to_string_lossy(), info["ok"]["ascendancy"], begin.elapsed(), info["error"]);
            assert!(info["error"].is_null(), "{info}");
            let stats = call(&handle, json!({ "cmd": "stats" }));
            for part in xml.split("<PlayerStat ").skip(1) {
                let attribute = |name: &str| part.split(&format!("{name}=\"")).nth(1).and_then(|s| s.split('"').next()).unwrap_or("");
                let (name, Ok(saved)) = (attribute("stat"), attribute("value").parse::<f64>()) else { continue };
                let Some(ours) = stats["ok"][name].as_f64() else {
                    if saved.is_finite() && saved != 0.0 { println!("   {name}: PoB2 {saved}, bizde yok"); }
                    continue;
                };
                if (ours - saved).abs() <= 1e-6 * saved.abs().max(1.0) { same += 1 } else {
                    different += 1;
                    println!("   {name}: PoB2 {saved}, biz {ours}");
                }
            }
        }
        println!("aynı {same}, farklı {different}");
        assert!(same > 0 && different * 100 < same, "sonuçlar PoB2 ile uyuşmuyor");
    }
}
