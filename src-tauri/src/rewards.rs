//! Kalguuran Expedition etkinliğinin "Runeshape Combinations" paneli: ödül satırlarını ekrandan bulur
//! ve poe.ninja'daki fiyatlarıyla eşleştirir. Görüntü bu bilgisayarda okunur; kaydedilmez ve gönderilmez.

use crate::{
    game::Rect,
    league::{self, Line, Shot},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::HashMap,
    fs,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const API: &str = "https://poe.ninja/poe2/api/economy/exchange/current/overview";
const TYPES: [&str; 13] = [
    "Runes", "Currency", "Expedition", "Verisium", "UncutGems", "Essences", "Fragments", "Breach", "Delirium", "Ritual", "Abyss", "SoulCores", "Idols",
];
/// Fiyatların yenilenme aralığı ve başarısız denemeden sonraki bekleme (saniye).
const REFRESH: u64 = 30 * 60;
const RETRY: u64 = 60;
/// Bundan eski fiyat gösterilmez.
const TOO_OLD: u64 = 24 * 60 * 60;
/// Bundan az divine'lık işlem gören item'ın fiyatı kesin sayılmaz.
const THIN: f64 = 1.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Price {
    divine: f64,
    thin: bool,
    at: u64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Prices {
    league: String,
    /// 1 divine kaç exalted eder.
    exalted: f64,
    /// Son deneme ve son başarılı indirme.
    #[serde(skip)]
    tried: u64,
    updated: u64,
    items: HashMap<String, Price>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Row {
    /// Satırın ortasının ekrandaki yeri (piksel).
    pub y: i32,
    /// Okunamadıysa boştur; o zaman değer tek tanesinindir.
    amount: Option<u32>,
    /// Satırın toplam değeri; fiyatı bilinmiyorsa boş.
    exalted: Option<f64>,
    divine: Option<f64>,
    thin: bool,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Prices {
    pub fn load(path: &Path) -> Self {
        fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    /// Yeni indirme gerekiyorsa denemeyi kaydeder ve true döner.
    pub fn start_refresh(&mut self, league: &str, now: u64) -> bool {
        if self.league != league {
            *self = Self { league: league.into(), ..Default::default() };
        }
        let due = now.saturating_sub(self.updated) >= REFRESH && now.saturating_sub(self.tried) >= RETRY;
        if due {
            self.tried = now;
        }
        due
    }

    /// İndirilemeyen türlerin önceki fiyatları kalır.
    pub fn merge(&mut self, new: Prices, path: &Path) {
        if self.league != new.league {
            return;
        }
        self.items.extend(new.items);
        (self.exalted, self.updated) = (new.exalted, new.updated);
        let _ = serde_json::to_vec(self).map(|bytes| fs::write(path, bytes));
    }

    fn add(&mut self, data: &Value, now: u64) -> Option<()> {
        // Değerler divine cinsinden değilse yanlış fiyat göstermek yerine atlanır.
        if data["core"]["primary"] != "divine" {
            return None;
        }
        self.exalted = data["core"]["rates"]["exalted"].as_f64().filter(|rate| *rate > 0.0)?;
        let lines: HashMap<&str, &Value> = data["lines"].as_array()?.iter().filter_map(|l| Some((l["id"].as_str()?, l))).collect();
        for item in data["items"].as_array()? {
            let (Some(id), Some(name)) = (item["id"].as_str(), item["name"].as_str()) else { continue };
            let Some(line) = lines.get(id) else { continue };
            let Some(divine) = line["primaryValue"].as_f64().filter(|v| *v > 0.0) else { continue };
            let thin = line["volumePrimaryValue"].as_f64().unwrap_or(0.0) < THIN;
            self.items.insert(name.into(), Price { divine, thin, at: now });
        }
        Some(())
    }

    fn find(&self, name: &str, now: u64) -> Option<&Price> {
        let (name, level) = key(name);
        let mut best: Option<(usize, &Price)> = None;
        let mut tie = false;
        for (known, price) in &self.items {
            let (known, known_level) = key(known);
            // Yanlış okunan seviye başka bir item'ın fiyatını getirmesin.
            if level != known_level || known.len().abs_diff(name.len()) > known.len() / 6 {
                continue;
            }
            let errors = distance(&known, &name);
            if errors > known.len() / 6 {
                continue;
            }
            match best {
                Some((least, _)) if errors > least => {}
                Some((least, _)) if errors == least => tie = true,
                _ => (best, tie) = (Some((errors, price)), false),
            }
        }
        best.filter(|_| !tie).map(|(_, price)| price).filter(|price| now.saturating_sub(price.at) < TOO_OLD)
    }

    /// Hiç fiyat yoksa (henüz indirilemediyse) boş döner.
    pub fn price(&self, found: &[Found], now: u64) -> Option<Vec<Row>> {
        if self.items.is_empty() {
            return None;
        }
        let rows = found
            .iter()
            .map(|row| {
                let price = self.find(&row.name, now);
                let divine = price.map(|p| p.divine * row.amount.unwrap_or(1) as f64);
                Row { y: row.y, amount: row.amount, exalted: divine.map(|d| d * self.exalted), divine, thin: price.is_some_and(|p| p.thin) }
            })
            .collect();
        Some(rows)
    }
}

/// Bir ligin fiyatları. Hiçbiri indirilemezse boş döner.
pub async fn download(league: String) -> Option<Prices> {
    let client = reqwest::Client::builder().user_agent("poe2-asistan").timeout(Duration::from_secs(20)).build().ok()?;
    let at = now();
    let mut prices = Prices { league, updated: at, ..Default::default() };
    for kind in TYPES {
        let request = client.get(API).query(&[("league", prices.league.as_str()), ("type", kind)]);
        let Ok(response) = request.send().await.and_then(|r| r.error_for_status()) else { continue };
        if let Ok(data) = response.json::<Value>().await {
            prices.add(&data, at);
        }
    }
    (!prices.items.is_empty()).then_some(prices)
}

/// Ekrandan okunan ödül satırı.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    y: i32,
    amount: Option<u32>,
    name: String,
}

/// Parşömen satırları arar: aynı sağ kenarda biten uzun, açık bej çizgiler. Ucuz ön elemedir, kesin kararı OCR verir.
/// `game`: oyunun yüksekliği. Dönen alan satırların yazı tarafını kaplar; sağ kenarı panelin sağ kenarıdır.
pub fn find_panel(shot: &Shot, game: i32) -> Option<Rect> {
    let paper = |x: i32, y: i32| {
        let at = ((y * shot.w + x) * 4) as usize;
        let [b, g, r] = [0, 1, 2].map(|i| shot.bgra[at + i] as i32);
        g >= 120 && r >= g - 3 && g >= b - 3 && (5..=80).contains(&(r - b))
    };
    let part = |share: f32| ((game as f32 * share) as i32).max(1);
    let (step_x, step_y, shortest, near) = (part(0.0028), part(0.0021), part(0.22), part(0.008));
    let mut ends: Vec<(i32, i32)> = Vec::new();
    for y in (0..shot.h).step_by(step_y as usize) {
        let mut run: Option<(i32, i32)> = None;
        let mut end_run = |run: Option<(i32, i32)>| {
            if let Some((_, last)) = run.filter(|(first, last)| last - first >= shortest) {
                ends.push((last, y));
            }
        };
        for x in (0..shot.w).step_by(step_x as usize) {
            if paper(x, y) {
                run = Some((run.map_or(x, |(first, _)| first), x));
            } else if run.is_some_and(|(_, last)| x - last > 2 * step_x) {
                end_run(run.take());
            }
        }
        end_run(run);
    }
    ends.sort_unstable();
    // Ortak sağ kenar: en çok çizginin bittiği dar aralık.
    let mut best: &[(i32, i32)] = &[];
    let mut from = 0;
    for to in 0..ends.len() {
        while ends[to].0 - ends[from].0 > near {
            from += 1;
        }
        if to + 1 - from > best.len() {
            best = &ends[from..=to];
        }
    }
    if best.len() < 5 {
        return None;
    }
    let right = best.last()?.0 + step_x;
    let (top, bottom) = (best.iter().map(|e| e.1).min()?, best.iter().map(|e| e.1).max()?);
    let (x, y) = ((right - part(0.33)).max(0), (top - part(0.05)).max(0));
    Some(Rect { x, y, w: right.min(shot.w) - x, h: (bottom + part(0.04)).min(shot.h) - y })
}

pub fn crop(shot: &Shot, area: Rect) -> Shot {
    let bgra = (area.y..area.y + area.h)
        .flat_map(|y| {
            let from = ((y * shot.w + area.x) * 4) as usize;
            &shot.bgra[from..from + area.w as usize * 4]
        })
        .copied()
        .collect();
    Shot { w: area.w, h: area.h, bgra }
}

/// Paneldeki ödüller; panel değilse boş. `y`, verilen görüntünün üstünden pikseldir.
pub fn read(shot: &Shot) -> Vec<Found> {
    league::read(shot).map(|lines| rows(&lines, shot.h)).unwrap_or_default()
}

fn rows(lines: &[Line], height: i32) -> Vec<Found> {
    // El yazısı başlık çoğu zaman bozuk ya da iki parça okunur; bir sözcüğünün sağlam kalması yeter.
    let title = lines.iter().any(|line| {
        let text = key(&line.text).0;
        ["neshape", "combi"].iter().any(|part| text.contains(part)) || distance("runeshapecombinations", &text) <= 8
    });
    let mut found: Vec<Found> = lines
        .iter()
        // Ödül yazıları panelin sağ kenarına yaslıdır.
        .filter(|line| 2.0 * line.x - line.left > 0.9)
        .filter_map(|line| {
            let (amount, name) = parse(&line.text)?;
            Some(Found { y: (line.y * height as f32) as i32, amount, name })
        })
        .collect();
    found.sort_by_key(|row| row.y);
    if title || found.len() >= 2 { found } else { Vec::new() }
}

/// "3x Regal Orb" → (3, "Regal Orb"). Sayı okunamadıysa boş, satır ödül değilse None.
/// "Skill Level 20: Hollow Shell" gibi yetenekler tek tanedir; poe.ninja'da fiyatları yoktur.
fn parse(text: &str) -> Option<(Option<u32>, String)> {
    if let Some((head, name)) = text.split_once(':') {
        let (skill, level) = key(head);
        if level.is_some() && skill.len() <= 8 && skill.ends_with("ill") && has_name(name) {
            return Some((Some(1), text.trim().into()));
        }
    }
    // Rune simgeleri de yazı sanılıp satırın başına eklenebilir: "(9) 1x Saqawal's Rune of Memory".
    text.char_indices().filter(|(_, c)| matches!(c, 'x' | 'X' | '×')).find_map(|(at, x)| {
        let head = text[..at].trim_end();
        let count: String = head.rsplit(char::is_whitespace).next()?.chars().map(digit).collect();
        let name = text[at + x.len_utf8()..].trim();
        if count.is_empty() || count.len() > 3 || count.chars().any(char::is_alphabetic) || !has_name(name) {
            return None;
        }
        Some((count.parse().ok().filter(|n| *n > 0), name.into()))
    })
}

fn has_name(text: &str) -> bool {
    text.chars().filter(|c| c.is_alphabetic()).count() >= 5
}

/// OCR'ın rakam yerine okuduğu harfler.
fn digit(c: char) -> char {
    match c {
        'l' | 'I' | 'i' | '|' => '1',
        'O' | 'o' => '0',
        c => c,
    }
}

/// Karşılaştırma için sade ad ve "(Level N)" içindeki seviye.
fn key(name: &str) -> (String, Option<String>) {
    let lower = name.to_lowercase();
    let (name, level) = match lower.rsplit_once("level") {
        Some((name, level)) => (name, Some(level.chars().map(digit).filter(char::is_ascii_digit).collect())),
        None => (lower.as_str(), None),
    };
    (name.chars().filter(char::is_ascii_alphanumeric).collect(), level)
}

/// İki yazının tamamı arasındaki harf hatası sayısı.
fn distance(a: &str, b: &str) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.bytes().enumerate() {
        let mut diagonal = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.bytes().enumerate() {
            let cost = (diagonal + (x != y) as usize).min(row[j] + 1).min(row[j + 1] + 1);
            diagonal = std::mem::replace(&mut row[j + 1], cost);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn prices() -> Prices {
        let names = [
            ("rune-of-acrobatics", "Rune of Liberation", 0.06, 9.0), ("hunt", "Rune of the Hunt", 0.05, 8.0),
            ("farrul", "Farrul's Rune of the Hunt", 2.0, 8.0), ("flux17", "Thaumaturgic Flux (Level 17)", 0.003, 0.01),
            ("flux18", "Thaumaturgic Flux (Level 18)", 0.004, 5.0), ("regal", "Regal Orb", 0.01, 100.0),
            ("bat", "Bat Idol", 0.1, 5.0), ("cat", "Cat Idol", 0.2, 5.0),
        ];
        let data = json!({
            "core": { "primary": "divine", "rates": { "exalted": 300.0 } },
            "items": names.map(|(id, name, ..)| json!({ "id": id, "name": name })),
            "lines": names.map(|(id, _, value, volume)| json!({ "id": id, "primaryValue": value, "volumePrimaryValue": volume })),
        });
        let mut prices = Prices::default();
        prices.add(&data, 1000).unwrap();
        prices
    }
    fn value(name: &str) -> Option<f64> {
        prices().find(name, 1000).map(|p| p.divine)
    }

    #[test]
    fn parses_reward_rows() {
        assert_eq!(parse("3x Regal Orb"), Some((Some(3), "Regal Orb".into())));
        assert_eq!(parse("Ix Rune of the Hunt"), Some((Some(1), "Rune of the Hunt".into())));
        assert_eq!(parse("10 x Regal Orb"), Some((Some(10), "Regal Orb".into())));
        assert_eq!(parse("?x Regal Orb"), Some((None, "Regal Orb".into())));
        assert_eq!(parse("Runeshape Combinations"), None);
        assert_eq!(parse("Exalted Orb"), None);
        assert_eq!(parse("1x 25"), None);
        assert_eq!(parse("(9) IX Saqawal's Rune of Memory"), Some((Some(1), "Saqawal's Rune of Memory".into())));
        assert_eq!(parse("Skill Level 20: Hollow Shell"), Some((Some(1), "Skill Level 20: Hollow Shell".into())));
        assert_eq!(parse("Monster Level: 65"), None);
        assert_eq!(parse("Required Level 20: Strength"), None);
    }

    #[test]
    fn matches_names_without_guessing() {
        assert_eq!(value("Rune of Liberation"), Some(0.06));
        assert_eq!(value("Rune of Uberation"), Some(0.06));
        assert_eq!(value("Rune of the Hunt"), Some(0.05));
        assert_eq!(value("Farrul's Rune of the Hunt"), Some(2.0));
        assert_eq!(value("Thaumaturgic Flux (Level I7)"), Some(0.003));
        assert_eq!(value("Thaumaturgic Flux (Level 19)"), None);
        assert_eq!(value("Thaumaturgic Flux"), None);
        assert_eq!(value("Cat Idol"), Some(0.2));
        assert_eq!(value("Dat Idol"), None);
        assert_eq!(value("Greater Regal Orb"), None);
        assert_eq!(value("Skill Level 20: Regal Orb"), None);
        assert!(prices().find("Regal Orb", 1000 + TOO_OLD).is_none());
    }

    #[test]
    fn prices_the_whole_row() {
        let found = [Found { y: 5, amount: Some(3), name: "Regal Orb".into() }, Found { y: 9, amount: Some(1), name: "Unknown Thing".into() }];
        let rows = prices().price(&found, 1000).unwrap();
        assert!((rows[0].exalted.unwrap() - 9.0).abs() < 1e-9);
        assert!(!rows[0].thin && rows[1].exalted.is_none());
    }

    #[test]
    fn refreshes_when_due() {
        let mut p = Prices { league: "A".into(), updated: 10_000, ..prices() };
        assert!(!p.start_refresh("A", 10_000 + REFRESH - 1));
        assert!(p.start_refresh("A", 10_000 + REFRESH));
        assert!(!p.start_refresh("A", 10_000 + REFRESH + RETRY - 1));
        assert!(p.start_refresh("B", 10_000 + REFRESH + 1));
        assert!(p.items.is_empty());
    }

    #[test]
    fn needs_the_panel() {
        let line = |text: &str, x: f32, y: f32| Line { text: text.into(), x, y, left: 2.0 * x - 0.98, height: 0.03 };
        let title = Line { text: "Runeshape Combinations".into(), x: 0.3, y: 0.05, left: 0.1, height: 0.03 };
        assert!(rows(&[line("3x Regal Orb", 0.8, 0.5)], 100).is_empty());
        for broken in ["Zuneshape Combimt10M", "ZuneshapeCombih.at10h6", "Combinati0i'v6"] {
            let title = Line { text: broken.into(), ..title.clone() };
            assert_eq!(rows(&[title, line("3x Regal Orb", 0.8, 0.5)], 100).len(), 1, "{broken}");
        }
        assert_eq!(rows(&[title.clone(), line("3x Regal Orb", 0.8, 0.5)], 100).len(), 1);
        assert_eq!(rows(&[line("3x Regal Orb", 0.8, 0.5), line("1x Bat Idol", 0.8, 0.2)], 100)[0].name, "Bat Idol");
        assert!(rows(&[title], 100).is_empty());
    }

    /// Koyu ekranda aynı sağ kenarda biten iki açık şerit paneldir.
    #[test]
    fn finds_the_strips() {
        let screen = |strips: bool| {
            let pixel = |i: i32| {
                let (x, y) = (i % 640, i / 640);
                let paper = strips && (200..360).contains(&x) && (100..113).contains(&(if y >= 116 { y - 16 } else { y }));
                if paper { [150, 170, 180, 255] } else { [20, 22, 25, 255] }
            };
            Shot { w: 640, h: 360, bgra: (0..640 * 360).flat_map(pixel).collect() }
        };
        assert!(find_panel(&screen(false), 360).is_none());
        let panel = find_panel(&screen(true), 360).unwrap();
        assert!((358..=362).contains(&(panel.x + panel.w)) && panel.y < 100 && panel.y + panel.h > 128, "{panel:?}");
        assert_eq!(crop(&screen(true), panel).bgra.len() as i32, panel.w * panel.h * 4);
    }

    /// Ekranı almanın süresi: cargo test --release capture_time -- --ignored --nocapture
    #[test]
    #[ignore]
    fn capture_time() {
        for _ in 0..5 {
            let start = std::time::Instant::now();
            let shot = league::capture(Rect { x: 0, y: 0, w: 2560, h: 1440 }).unwrap();
            let captured = start.elapsed();
            println!("{captured:?} {:?} {:?}", find_panel(&shot, 1440), start.elapsed() - captured);
        }
    }

    /// Kaydedilmiş ham BGRA görüntü: SHOT=dosya SHOT_SIZE=2560x1440 GAME=1440 cargo test --release reads_a_shot -- --ignored --nocapture
    #[test]
    #[ignore]
    fn reads_a_shot() {
        let (w, h) = std::env::var("SHOT_SIZE").unwrap().split_once('x').map(|(w, h)| (w.parse().unwrap(), h.parse().unwrap())).unwrap();
        let shot = Shot { w, h, bgra: fs::read(std::env::var("SHOT").unwrap()).unwrap() };
        let start = std::time::Instant::now();
        let panel = find_panel(&shot, std::env::var("GAME").unwrap().parse().unwrap()).expect("panel yok");
        println!("{panel:?} {:?}", start.elapsed());
        let start = std::time::Instant::now();
        let cut = crop(&shot, panel);
        println!("{:?}", league::read(&cut).unwrap().iter().map(|l| (l.text.clone(), l.y)).collect::<Vec<_>>());
        let found = read(&cut);
        println!("{:?}", start.elapsed());
        let prices = tauri::async_runtime::block_on(download("Conquerors of Wraeclast".into())).unwrap();
        for (row, price) in found.iter().zip(prices.price(&found, now()).unwrap()) {
            println!("{row:?} {price:?}");
        }
        assert_eq!(found.len(), 7);
        // Panel açıkken yalnızca kendi şeridi alınır; alan her turda daralıp kaymamalı.
        let (mut x, mut w) = (panel.x, panel.w);
        for _ in 0..10 {
            let strip = crop(&shot, Rect { x, y: 0, w, h });
            let at = find_panel(&strip, std::env::var("GAME").unwrap().parse().unwrap()).unwrap();
            assert_eq!(read(&crop(&strip, at)).len(), 7);
            (x, w) = (x + at.x, at.w);
        }
        println!("şerit: {x} {w}");
        assert!((x + w - panel.x - panel.w).abs() <= 8);
    }
}
