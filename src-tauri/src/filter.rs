//! NeverSink'in item filtresini kurar ve filtrelerde seçilen item'lar düşünce çalan sesi değiştirir. Sesler kullanıcının `sounds` klasöründeki dosyalardır.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

/// Eklenen kuralların başı ve sonu. Eskiden yalnızca Divine vardı: "# >>> OZEL DIVINE SESI".
const START: &str = "# >>> OZEL ";
const END: &str = "# <<< OZEL ";
/// Oyun klasörüne kopyalanan seslerin ön adı
const OURS: &str = "asistan-";
/// Adıyla değil türüyle seçilen item'lar
const CLASSES: [&str; 1] = ["Waystones"];

/// Item adı → `sounds` klasöründeki dosya
pub type Chosen = BTreeMap<String, String>;
/// Oyunun çalabildiği türler.
const TYPES: [&str; 3] = ["wav", "mp3", "ogg"];
const LARGEST: u64 = 20 << 20;

fn kind(path: &Path) -> Option<&'static str> {
    let own = path.extension()?.to_str()?.to_ascii_lowercase();
    TYPES.into_iter().find(|t| *t == own)
}

/// Klasördeki ses dosyalarının adları.
pub fn sounds(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.is_file() && kind(p).is_some());
    let mut names: Vec<String> = files.filter_map(|p| Some(p.file_name()?.to_str()?.to_owned())).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names
}

/// Listedeki bir sesin içeriği. Klasörün dışındaki dosyalar okunmaz.
pub fn read(folder: &Path, name: &str) -> Option<Vec<u8>> {
    let file = sounds(folder).into_iter().find(|n| n == name).map(|n| folder.join(n))?;
    (fs::metadata(&file).ok()?.len() <= LARGEST).then(|| fs::read(file).ok())?
}

fn word(line: &str) -> &str {
    line.split_whitespace().next().unwrap_or("")
}

/// Kural bu item'ı gösteriyor mu? Adının ya da türünün yazdığı satırın ilk kelimesi.
fn shows(rule: &[&str], item: &str) -> Option<&'static str> {
    let key = if CLASSES.contains(&item) { "Class" } else { "BaseType" };
    let quoted = format!("\"{item}\"");
    let fits = word(rule[0]) == "Show" && rule.iter().any(|l| word(l) == key && l.contains(&quoted)) && rule.iter().all(|l| word(l) != "Continue");
    fits.then_some(key)
}

/// Eklediğimiz kurallar çıkarılmış satırlar. Bitişi silinmiş bir kural varsa boş: sonrası kaybolmasın.
fn own_lines(text: &str) -> Option<Vec<&str>> {
    let mut lines: Vec<&str> = Vec::new();
    let (mut inside, mut blank) = (false, false);
    for line in text.split_inclusive('\n') {
        if line.starts_with(START) {
            inside = true;
        } else if inside {
            if line.starts_with(END) {
                (inside, blank) = (false, true);
            }
        } else if !(std::mem::take(&mut blank) && line.trim().is_empty()) {
            lines.push(line);
        }
    }
    (!inside).then_some(lines)
}

fn rules<'a, 'b>(lines: &'b [&'a str]) -> Vec<&'b [&'a str]> {
    let starts = (1..lines.len()).filter(|i| ["Show", "Hide"].contains(&word(lines[*i])));
    let edges: Vec<usize> = [0].into_iter().chain(starts).chain([lines.len()]).collect();
    edges.windows(2).filter(|e| e[0] < e[1]).map(|e| &lines[e[0]..e[1]]).collect()
}

/// Filtrenin, seçilen item'larda verilen dosyaları çalan hâli; liste boşsa eski sesler. Yanında gerçekten değişen item'lar.
fn with_sounds(text: &str, sounds: &[(&str, &str)]) -> Option<(String, BTreeSet<String>)> {
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let lines = own_lines(text)?;
    let mut out = String::with_capacity(text.len() + 1000);
    let mut changed = BTreeSet::new();
    for rule in rules(&lines) {
        for (item, sound) in sounds {
            let Some(key) = shows(rule, item) else { continue };
            changed.insert((*item).to_owned());
            // Görünüşü ve koşulları aynı, yalnızca bu item için bir kural; oyun ilk uyanı kullanır.
            out += &format!("{START}SES: bu blok silinirse eski ses geri gelir{end}Show{end}");
            for line in &rule[1..] {
                match word(line) {
                    "" => {}
                    w if w.starts_with('#') || w.contains("AlertSound") => {}
                    w if w == key => out += &format!("\t{key} == \"{item}\"{end}"),
                    _ => out += &format!("\t{}{end}", line.trim()),
                }
            }
            out += &format!("\tCustomAlertSound \"{sound}\" 300{end}{END}SES{end}{end}");
        }
        rule.iter().for_each(|l| out += l);
    }
    Some((out, changed))
}

fn filters(game: &Path) -> Vec<PathBuf> {
    let files = fs::read_dir(game).into_iter().flatten().flatten().map(|f| f.path());
    files.filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("filter"))).collect()
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if fs::read(path).is_ok_and(|old| old == bytes) {
        return Ok(());
    }
    // Yarım kalan yazma filtreyi bozmasın.
    let temp = path.with_extension("asistan-tmp");
    fs::write(&temp, bytes).and_then(|_| fs::rename(&temp, path)).map_err(|e| e.to_string())
}

/// Sesin oyun klasöründeki adı. Filtreye yalnızca sade harfler yazılır; ad kısaldıysa karışmasın diye sonuna sayı eklenir.
fn game_name(name: &str) -> Option<String> {
    let path = Path::new(name);
    let stem = path.file_stem()?.to_str()?;
    let plain: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect();
    let sum = stem.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32);
    let mark = if plain == stem { String::new() } else { format!("-{sum:08x}") };
    Some(format!("{OURS}{plain}{mark}.{}", kind(path)?))
}

/// Seçilen sesleri oyun klasöründeki bütün filtrelere koyar; seçilmeyenler filtrenin kendi sesine döner.
/// Hiçbir filtrede gösterilmediği ya da ses dosyası olmadığı için değişmeyen item'ları verir.
pub fn apply(game: &Path, folder: &Path, chosen: &Chosen) -> Result<Vec<String>, String> {
    let texts: Vec<(PathBuf, String)> = filters(game).into_iter().filter_map(|p| Some((fs::read_to_string(&p).ok()?, p))).map(|(t, p)| (p, t)).collect();
    if texts.is_empty() {
        return Err("no_filter".into());
    }
    let mut sounds: Vec<(&str, String)> = Vec::new();
    for (item, name) in chosen {
        // Ses filtreden önce yazılır: olmayan dosyayı gösteren filtreyi oyun yüklemez.
        if let Some((file, bytes)) = game_name(name).zip(read(folder, name)) {
            write(&game.join(&file), &bytes)?;
            sounds.push((item, file));
        }
    }
    let sounds: Vec<(&str, &str)> = sounds.iter().map(|(item, file)| (*item, file.as_str())).collect();
    let mut changed = BTreeSet::new();
    for (path, text) in texts {
        if let Some((text, found)) = with_sounds(&text, &sounds) {
            write(&path, text.as_bytes())?;
            changed.extend(found);
        }
    }
    // Artık kullanılmayan kopyalar
    for file in fs::read_dir(game).into_iter().flatten().flatten() {
        let name = file.file_name().to_string_lossy().into_owned();
        if name.starts_with(OURS) && kind(Path::new(&name)).is_some() && sounds.iter().all(|s| s.1 != name) {
            let _ = fs::remove_file(file.path());
        }
    }
    Ok(chosen.keys().filter(|item| !changed.contains(*item)).cloned().collect())
}

/// Filtrelerin gösterdiği, sesi değiştirilebilecek bütün item'lar.
pub fn items(game: &Path) -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    for text in filters(game).into_iter().filter_map(|p| fs::read_to_string(p).ok()) {
        let Some(lines) = own_lines(&text) else { continue };
        for rule in rules(&lines).into_iter().filter(|r| word(r[0]) == "Show") {
            for line in rule.iter().filter(|l| word(l) == "BaseType") {
                all.extend(line.split('"').skip(1).step_by(2).map(str::to_owned));
            }
            all.extend(CLASSES.iter().filter(|c| shows(rule, c).is_some()).map(|c| (*c).to_owned()));
        }
    }
    all
}

/// Kullanıcının seçtiği ses dosyasını listeye ekler; listedeki adını verir.
pub fn add(folder: &Path, name: &str, bytes: &[u8]) -> Result<String, String> {
    let path = Path::new(name);
    let kind = kind(path).ok_or("sound_type")?;
    let right = match kind {
        "wav" => bytes.starts_with(b"RIFF"),
        "ogg" => bytes.starts_with(b"OggS"),
        _ => bytes.starts_with(b"ID3") || bytes.len() > 1 && bytes[0] == 0xff && bytes[1] & 0xe0 == 0xe0,
    };
    if !right || bytes.len() as u64 > LARGEST {
        return Err("sound_type".into());
    }
    let stem: String = path.file_stem().and_then(|s| s.to_str()).unwrap_or("ses").chars().filter(|c| !c.is_control() && !"\\/:*?\"<>|".contains(*c)).take(80).collect();
    let stem = if stem.trim().is_empty() { "ses" } else { stem.trim() };
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let free = (1..).map(|n| if n == 1 { format!("{stem}.{kind}") } else { format!("{stem} ({n}).{kind}") }).find(|n| {
        let file = folder.join(n);
        !file.exists() || fs::read(file).is_ok_and(|old| old == bytes)
    });
    let free = free.unwrap_or_default();
    write(&folder.join(&free), bytes)?;
    Ok(free)
}

/// NeverSink'in filtreleri (MIT lisanslı), gevşekten sıkıya.
const NEVERSINK: [&str; 7] = ["0-SOFT", "1-REGULAR", "2-SEMI-STRICT", "3-STRICT", "4-VERY-STRICT", "5-UBER-STRICT", "6-UBER-PLUS-STRICT"];
const SOURCE: &str = "https://raw.githubusercontent.com/NeverSinkDev/NeverSink-Filter-for-PoE2/main/";

/// Fubgun'ın filtreleri yalnızca oyunun sitesinden "Follow" ile alınabilir. Bu sayfa hepsini resmi bağlantılarıyla listeler.
pub const FUBGUN: &str = "https://poe-filters.org/streamers/fubgun/";

/// Bütün sıkılıkların son sürümünü indirir: dosya adı ve içeriği.
pub async fn download() -> Result<Vec<(String, String)>, String> {
    let client = reqwest::Client::builder().user_agent("poe2-asistan").timeout(Duration::from_secs(30)).build().map_err(|_| "network")?;
    let mut files = Vec::new();
    for strictness in NEVERSINK {
        let file = format!("NeverSink's filter 2 - {strictness}.filter");
        let response = client.get(format!("{SOURCE}{}", file.replace(' ', "%20"))).send().await.and_then(|r| r.error_for_status()).map_err(|_| "network")?;
        let text = response.text().await.map_err(|_| "network")?;
        // Yarım inmiş ya da başka bir sayfa filtrenin yerine yazılmasın.
        if text.len() < 50_000 || !text.contains("NeverSink") || !text.contains("\nShow") {
            return Err("network".into());
        }
        files.push((file, text));
    }
    Ok(files)
}

/// İndirilen filtreleri oyun klasörüne koyar ve sürümünü verir. Aynı adlı eski dosyalar `backup` klasöründe saklanır.
pub fn install(game: &Path, folder: &Path, backup: &Path, files: &[(String, String)], chosen: &Chosen) -> Result<String, String> {
    let fail = |e: std::io::Error| e.to_string();
    if !game.is_dir() {
        return Err("no_game".into());
    }
    for (file, text) in files {
        let path = game.join(file);
        if path.exists() {
            fs::create_dir_all(backup).map_err(fail)?;
            fs::copy(&path, backup.join(file)).map_err(fail)?;
        }
        write(&path, text.as_bytes())?;
    }
    if !chosen.is_empty() {
        apply(game, folder, chosen)?;
    }
    let version = files.iter().flat_map(|f| f.1.lines().take(20)).find_map(|l| l.strip_prefix("# VERSION:")).unwrap_or("");
    Ok(version.trim().to_owned())
}

/// Ayarlarda ses seçimi yokken elle konmuş Divine sesi, listedekilerden biriyse.
pub fn old_divine(game: &Path, folder: &Path) -> Option<String> {
    filters(game).into_iter().filter_map(|p| fs::read_to_string(p).ok()).find(|t| t.contains("CustomAlertSound \"divine.wav\""))?;
    let playing = fs::read(game.join("divine.wav")).ok()?;
    sounds(folder).into_iter().find(|name| read(folder, name).as_ref() == Some(&playing))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILTER: &str = "# Filtre\n\nHide\n\tBaseType == \"Divine Orb\"\n\tAreaLevel < 2\n\nShow # $tier->s\n\tClass == \"Stackable Currency\"\n\tBaseType == \"Divine Orb\" \"Mirror of Kalandra\"\n\tSetFontSize 45\n\tPlayAlertSound 6 300\n\tPlayEffect Red\n\n# Bölüm\n\nShow\n\tBaseType == \"Exalted Orb\"\n\tPlayAlertSound 1 300\n";

    fn chosen(list: &[(&str, &str)]) -> Chosen {
        list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn changes_only_the_chosen_sounds() {
        for filter in [FILTER.to_owned(), FILTER.replace('\n', "\r\n")] {
            let (one, found) = with_sounds(&filter, &[("Divine Orb", "a.wav"), ("Exalted Orb", "b.mp3"), ("Yok", "a.wav")]).unwrap();
            assert_eq!(found.into_iter().collect::<Vec<_>>(), ["Divine Orb", "Exalted Orb"]);
            let plain = one.replace("\r\n", "\n");
            let rule = "Show\n\tClass == \"Stackable Currency\"\n\tBaseType == \"Divine Orb\"\n\tSetFontSize 45\n\tPlayEffect Red\n\tCustomAlertSound \"a.wav\" 300\n";
            assert_eq!(plain.matches(rule).count(), 1);
            assert!(plain.contains("Show\n\tBaseType == \"Exalted Orb\"\n\tCustomAlertSound \"b.mp3\" 300\n"));
            assert!(one.find(rule.lines().nth(2).unwrap()) < one.find("Mirror of Kalandra"));
            // Yeniden uygulamak birikmez, kaldırınca eski hâline harfi harfine döner.
            assert_eq!(with_sounds(&one, &[("Divine Orb", "a.wav"), ("Exalted Orb", "b.mp3")]).unwrap().0, one);
            assert_eq!(with_sounds(&one, &[]).unwrap().0, filter);
        }
        // Eski işaretli blok da tanınır; yarım blokta dosyaya dokunulmaz.
        let old = format!("# >>> OZEL DIVINE SESI: x\nShow\n# <<< OZEL DIVINE SESI\n\n{FILTER}");
        assert_eq!(with_sounds(&old, &[]).unwrap().0, FILTER);
        assert_eq!(with_sounds(&format!("{START}\n{FILTER}"), &[]), None);
        let maps = "Show\n\tClass == \"Waystones\"\n\tWaystoneTier >= 5\n\tPlayAlertSound 4 300\n";
        assert!(with_sounds(maps, &[("Waystones", "a.wav")]).unwrap().0.contains("\tClass == \"Waystones\"\n\tWaystoneTier >= 5\n\tCustomAlertSound"));
    }

    #[test]
    fn applies_to_every_filter() {
        let root = std::env::temp_dir().join(format!("poe2-asistan-filtre-{}", std::process::id()));
        let (game, folder) = (root.join("oyun"), root.join("sounds"));
        fs::create_dir_all(&game).unwrap();
        assert_eq!(add(&folder, "şarkı.mp3", b"ID3 bir").as_deref(), Ok("şarkı.mp3"));
        assert_eq!(add(&folder, "şarkı.mp3", b"ID3 iki").as_deref(), Ok("şarkı (2).mp3"));
        assert_eq!(add(&folder, "şarkı.mp3", b"ID3 iki").as_deref(), Ok("şarkı (2).mp3"));
        assert_eq!(add(&folder, "..\\1 - Ahh.wav", b"RIFF"), Ok("1 - Ahh.wav".into()));
        assert_eq!(add(&folder, "x.wav", b"<html>"), Err("sound_type".into()));
        assert_eq!(add(&folder, "x.exe", b"MZ"), Err("sound_type".into()));
        fs::write(folder.join("not.txt"), "x").unwrap();
        assert_eq!(sounds(&folder).len(), 3);
        let both = chosen(&[("Divine Orb", "1 - Ahh.wav"), ("Exalted Orb", "şarkı.mp3")]);
        assert_eq!(apply(&game, &folder, &both), Err("no_filter".into()));
        for name in ["a.filter", "b.filter"] {
            fs::write(game.join(name), FILTER).unwrap();
        }
        assert_eq!(items(&game).into_iter().collect::<Vec<_>>(), ["Divine Orb", "Exalted Orb", "Mirror of Kalandra"]);
        let copies = || sounds(&game);
        assert_eq!(apply(&game, &folder, &both), Ok(vec![]));
        assert_eq!(copies().len(), 2);
        let text = fs::read_to_string(game.join("b.filter")).unwrap();
        assert!(copies().iter().all(|c| c.is_ascii() && text.contains(c.as_str())));
        // Dosyası olmayan ya da klasörün dışını gösteren ses konmaz.
        let bad = chosen(&[("Divine Orb", "../oyun/a.filter"), ("Exalted Orb", "silindi.wav"), ("Mirror of Kalandra", "1 - Ahh.wav")]);
        assert_eq!(apply(&game, &folder, &bad), Ok(vec!["Divine Orb".into(), "Exalted Orb".into()]));
        assert_eq!(copies(), ["asistan-1 - Ahh.wav"]);
        assert_eq!(apply(&game, &folder, &Chosen::new()), Ok(vec![]));
        assert_eq!(fs::read_to_string(game.join("b.filter")).unwrap(), FILTER);
        assert!(copies().is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn installs_every_strictness() {
        let root = std::env::temp_dir().join(format!("poe2-asistan-kur-{}", std::process::id()));
        let (game, folder, backup) = (root.join("oyun"), root.join("sounds"), root.join("yedek"));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("a.wav"), "RIFF").unwrap();
        let files = ["x.filter", "y.filter"].map(|name| (name.to_owned(), format!("# VERSION:  1.0.3a\n{FILTER}")));
        let chosen = chosen(&[("Divine Orb", "a.wav")]);
        assert_eq!(install(&game, &folder, &backup, &files, &chosen), Err("no_game".into()));
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join("x.filter"), "benim").unwrap();
        assert_eq!(install(&game, &folder, &backup, &files, &chosen).as_deref(), Ok("1.0.3a"));
        assert_eq!(fs::read_to_string(backup.join("x.filter")).unwrap(), "benim");
        for (name, _) in &files {
            assert!(fs::read_to_string(game.join(name)).unwrap().contains("asistan-a.wav"));
        }
        fs::remove_dir_all(root).unwrap();
    }

    /// Filtreleri gerçekten indirir (bir yere yazmaz): cargo test downloads_filters -- --ignored --nocapture
    #[test]
    #[ignore]
    fn downloads_filters() {
        for (file, text) in tauri::async_runtime::block_on(download()).unwrap() {
            println!("{file}: {} bayt, {:?}", text.len(), with_sounds(&text, &COMMON.map(|i| (i, "a.wav"))).unwrap().1.len());
        }
    }

    const COMMON: [&str; 14] = [
        "Divine Orb", "Mirror of Kalandra", "Hinekora's Lock", "Perfect Exalted Orb", "Greater Exalted Orb", "Exalted Orb", "Perfect Chaos Orb", "Greater Chaos Orb", "Chaos Orb",
        "Orb of Annulment", "Fracturing Orb", "Perfect Jeweller's Orb", "Vaal Orb", "Waystones",
    ];

    /// Kullanıcının gerçek filtreleri (değiştirmeden): GAME=<klasör> cargo test reads_real_filters -- --ignored --nocapture
    #[test]
    #[ignore]
    fn reads_real_filters() {
        let game = PathBuf::from(std::env::var("GAME").unwrap());
        println!("{} item", items(&game).len());
        for path in filters(&game) {
            let text = fs::read_to_string(&path).unwrap();
            let own = with_sounds(&text, &[]).unwrap().0;
            let (new, found) = with_sounds(&own, &COMMON.map(|i| (i, "a.wav"))).unwrap();
            assert_eq!(with_sounds(&new, &[]).unwrap().0, own);
            println!("{:?}: {} kural, olmayan {:?}", path.file_name().unwrap(), new.matches(START).count(), COMMON.iter().filter(|c| !found.contains(**c)).collect::<Vec<_>>());
        }
    }
}
