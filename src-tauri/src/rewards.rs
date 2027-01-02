//! Kalguuran Expedition etkinliğinin "Runeshape Combinations" paneli: ödül satırlarını ekrandan bulur
//! ve poe.ninja'daki fiyatlarıyla eşleştirir. Görüntü bu bilgisayarda okunur; kaydedilmez ve gönderilmez.

use crate::{
    game::Rect,
    league::{self, Line, Shot},
    names,
    runes::{Choice, RECIPES},
    trade::{Trade, TradeError},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs,
    path::Path,
    sync::LazyLock,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub const API: &str = "https://poe.ninja/poe2/api/economy/exchange/current/overview";
pub const TYPES: [&str; 13] = [
    "Runes", "Currency", "Expedition", "Verisium", "UncutGems", "Essences", "Fragments", "Breach", "Delirium", "Ritual", "Abyss", "SoulCores", "Idols",
];
/// Fiyatların yenilenme aralığı ve başarısız denemeden sonraki bekleme (saniye).
const REFRESH: u64 = 30 * 60;
const RETRY: u64 = 60;
/// Bundan eski fiyat gösterilmez.
const TOO_OLD: u64 = 24 * 60 * 60;
/// Trade sitesinde aranan skill fiyatlarının yenilenme aralığı (saniye).
const SKILL_REFRESH: u64 = 3 * 60 * 60;
/// Bundan ucuz (divine) skill'in fiyatı `TOO_OLD` olana kadar yenilenmez; aramalar kullanıcının istek hakkından gider.
const CHEAP: f64 = 0.1;
/// Bu kadar ilan yoksa skill fiyatı kesin sayılmaz.
const FEW_OFFERS: usize = 5;
/// Sitenin hata verdiği skill bu kadar saniye yeniden aranmaz; sıradakileri bekletmesin.
const SKILL_RETRY: u64 = 10 * 60;
/// Trade sitesi bu adları yalnızca kendi yazımıyla tanır.
const TRADE_NAMES: [&str; 2] = ["Fragments Of The Past", "Cull The Weak"];

/// Bütün gem adları; ekrandan hatalı okunan ad aramadan önce bunlarla düzeltilir.
static GEMS: LazyLock<Vec<String>> = LazyLock::new(|| {
    let names: Vec<(String, i32, u32)> = serde_json::from_str(include_str!("../../public/data/gem-names.json")).expect("gem adları");
    names.into_iter().map(|(name, ..)| name).collect()
});

/// Bundan az divine'lık işlem gören item'ın fiyatı kesin sayılmaz.
pub const THIN: f64 = 1.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Price {
    divine: f64,
    thin: bool,
    at: u64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Prices {
    league: String,
    /// 1 divine kaç exalted eder.
    exalted: f64,
    chaos: f64,
    /// Son deneme ve son başarılı indirme.
    #[serde(skip)]
    tried: u64,
    updated: u64,
    items: HashMap<String, Price>,
    /// Gem'lerin trade sitesindeki fiyatı ("Hollow Shell 20"; support ve seviyesi yazmayanlarda yalnızca ad). İlan yoksa değer 0'dır.
    skills: HashMap<String, Price>,
    /// Sitenin hata verdiği skill'ler ve denendikleri an.
    #[serde(skip)]
    failed: HashMap<String, u64>,
    /// Panelde görülüp fiyatı henüz bilinmeyenler; panel kapansa da aranırlar.
    #[serde(skip)]
    waiting: Vec<Skill>,
    /// Şu an aranan skill.
    #[serde(skip)]
    searching: Option<Skill>,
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
    /// Fiyatı bekleniyorsa sırası; 0 şu an aranıyor.
    pending: Option<usize>,
    /// Expedition'da bu taş için önerilen ödül.
    pub pick: bool,
}

/// Trade sitesine sorulmadan bilinen fiyat
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Known {
    pub divine: f64,
    pub exalted: f64,
    pub thin: bool,
    /// Aynı item'ın başka hâli daha pahalı
    pub more: bool,
    /// Alındığı an (Unix saniyesi)
    pub at: u64,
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
        (self.exalted, self.chaos, self.updated) = (new.exalted, new.chaos, new.updated);
        self.save(path);
    }

    fn save(&self, path: &Path) {
        let _ = serde_json::to_vec(self).map(|bytes| fs::write(path, bytes));
    }

    /// Paneldeki, fiyatı hiç bilinmeyen skill'leri sıraya koyar; panelde olanlar öne geçer.
    pub fn queue(&mut self, found: &[Found]) {
        let mut waiting: Vec<Skill> = Vec::new();
        for skill in found.iter().filter_map(Found::skill).chain(std::mem::take(&mut self.waiting)) {
            if !waiting.contains(&skill) {
                waiting.push(skill);
            }
        }
        waiting.truncate(60);
        self.waiting = waiting;
    }

    fn is_unknown(&self, skill: &Skill, now: u64) -> bool {
        let key = skill.key();
        !self.has_failed(&key, now) && self.skills.get(&key).is_none_or(|p| now.saturating_sub(p.at) >= TOO_OLD)
    }

    /// Sıradaki arama: önce fiyatı hiç bilinmeyenler, sonra ekranda olup fiyatı eskiyenler.
    pub fn next_skill(&self, found: &[Found], now: u64) -> Option<Skill> {
        if self.exalted <= 0.0 {
            return None;
        }
        let stale = |skill: &Skill| {
            let key = skill.key();
            !self.has_failed(&key, now) && self.skills.get(&key).is_none_or(|p| now.saturating_sub(p.at) >= if p.divine < CHEAP { TOO_OLD } else { SKILL_REFRESH })
        };
        let visible = || found.iter().filter_map(Found::skill);
        visible().chain(self.waiting.iter().cloned()).find(|s| self.is_unknown(s, now)).or_else(|| visible().find(stale))
    }

    pub fn is_for(&self, league: &str) -> bool {
        self.league == league
    }

    pub fn search(&mut self, skill: Option<&Skill>) {
        self.searching = skill.cloned();
    }

    pub fn fail_skill(&mut self, skill: &Skill, now: u64) {
        self.failed.insert(skill.key(), now);
    }

    fn has_failed(&self, key: &str, now: u64) -> bool {
        self.failed.get(key).is_some_and(|at| now.saturating_sub(*at) < SKILL_RETRY)
    }

    /// Bulunan ilanların ortancası saklanır.
    pub fn add_skill(&mut self, league: &str, skill: &Skill, offers: &[(f64, String)], now: u64, path: &Path) {
        if self.league != league {
            return;
        }
        let mut values: Vec<f64> = offers
            .iter()
            .filter_map(|(amount, currency)| match currency.as_str() {
                "divine" => Some(*amount),
                "exalted" if self.exalted > 0.0 => Some(amount / self.exalted),
                "chaos" if self.chaos > 0.0 => Some(amount / self.chaos),
                _ => None,
            })
            .collect();
        values.sort_by(f64::total_cmp);
        let divine = values.get(values.len().saturating_sub(1) / 2).copied().unwrap_or(0.0);
        self.skills.insert(skill.key(), Price { divine, thin: values.len() < FEW_OFFERS, at: now });
        self.save(path);
    }

    fn add(&mut self, data: &Value, now: u64) -> Option<()> {
        // Değerler divine cinsinden değilse yanlış fiyat göstermek yerine atlanır.
        if data["core"]["primary"] != "divine" {
            return None;
        }
        self.exalted = data["core"]["rates"]["exalted"].as_f64().filter(|rate| *rate > 0.0)?;
        self.chaos = data["core"]["rates"]["chaos"].as_f64().unwrap_or(0.0);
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

    /// Para birimi, omen, rune gibi item'ların poe.ninja fiyatı; gem'lerde (`level`) daha önce aranmış fiyat. Siteye istek gitmez.
    pub fn lookup(&self, league: &str, name: &str, level: Option<u32>, now: u64) -> Option<Known> {
        if self.league != league || self.exalted <= 0.0 {
            return None;
        }
        let gem = || self.skills.get(&Skill { name: name.into(), level }.key()).or_else(|| self.skills.get(name).filter(|_| level.is_none()));
        let price = self.items.get(name).or_else(gem).filter(|p| p.divine > 0.0 && now.saturating_sub(p.at) < TOO_OLD)?;
        Some(Known { divine: price.divine, exalted: price.divine * self.exalted, thin: price.thin, more: false, at: price.at })
    }

    fn find(&self, name: &str, now: u64) -> Option<&Price> {
        self.items.get(closest(name, self.items.keys())?).filter(|price| now.saturating_sub(price.at) < TOO_OLD)
    }

    /// Hiç fiyat yoksa (henüz indirilemediyse) boş döner.
    pub fn price(&self, found: &[Found], now: u64) -> Option<Vec<Row>> {
        if self.items.is_empty() {
            return None;
        }
        // Aranan 0, ondan sonrakiler sırasıyla 1, 2, 3…
        let mut line: Vec<Skill> = self.searching.iter().cloned().collect();
        for skill in found.iter().filter_map(Found::skill) {
            if self.is_unknown(&skill, now) && !line.contains(&skill) {
                line.push(skill);
            }
        }
        let first = self.searching.is_none() as usize;
        let rows = found
            .iter()
            .filter_map(|row| {
                let skill = row.skill();
                let price = match &skill {
                    Some(skill) => self.skills.get(&skill.key()).filter(|p| now.saturating_sub(p.at) < TOO_OLD),
                    None if !matches!(row.kind, Kind::Item | Kind::Bare) => None,
                    None => self.find(&row.name, now),
                };
                let pending = skill.filter(|_| price.is_none()).and_then(|skill| line.iter().position(|s| *s == skill)).map(|i| i + first);
                let price = price.filter(|p| p.divine > 0.0);
                if row.kind == Kind::Bare && price.is_none() {
                    return None;
                }
                let divine = price.map(|p| p.divine * row.amount.unwrap_or(1) as f64);
                Some(Row { y: row.y, amount: row.amount, exalted: divine.map(|d| d * self.exalted), divine, thin: price.is_some_and(|p| p.thin || row.kind == Kind::AnySkill), pending, pick: false })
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

/// Para birimlerinin divine cinsinden değeri. Anahtarlar trade sitesindeki adlardır ("exalted", "regal").
pub async fn rates(league: &str) -> Option<HashMap<String, f64>> {
    let client = reqwest::Client::builder().user_agent("poe2-asistan").timeout(Duration::from_secs(20)).build().ok()?;
    let response = client.get(API).query(&[("league", league), ("type", "Currency")]).send().await.ok()?.error_for_status().ok()?;
    read_rates(&response.json().await.ok()?)
}

fn read_rates(data: &Value) -> Option<HashMap<String, f64>> {
    if data["core"]["primary"] != "divine" {
        return None;
    }
    let mut rates: HashMap<String, f64> = data["lines"]
        .as_array()?
        .iter()
        .filter_map(|line| Some((line["id"].as_str()?.to_owned(), line["primaryValue"].as_f64().filter(|v| *v > 0.0)?)))
        .collect();
    for (id, per_divine) in data["core"]["rates"].as_object()? {
        if let Some(rate) = per_divine.as_f64().filter(|rate| *rate > 0.0) {
            rates.insert(id.clone(), 1.0 / rate);
        }
    }
    rates.insert("divine".into(), 1.0);
    rates.contains_key("exalted").then_some(rates)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Skill {
    name: String,
    /// Support'larda ve seviyesi yazmayan skill'lerde boştur.
    level: Option<u32>,
}

impl Skill {
    fn key(&self) -> String {
        self.level.map_or_else(|| self.name.clone(), |level| format!("{} {level}", self.name))
    }
}

fn trade_name(name: &str) -> &str {
    TRADE_NAMES.into_iter().find(|known| known.eq_ignore_ascii_case(name)).unwrap_or(name)
}

/// Gem'in (seviyesi biliniyorsa o seviyedeki) en ucuz ilanlarının fiyatları. Bir arama ve bir ilan isteği gönderir.
pub async fn offers(trade: &Trade, league: &str, skill: &Skill) -> Result<Vec<(f64, String)>, TradeError> {
    let mut body = json!({
        "query": {
            "status": { "option": "securable" },
            "type": trade_name(&skill.name),
            "stats": [{ "type": "and", "filters": [] }],
        },
        "sort": { "price": "asc" },
    });
    if let Some(level) = skill.level {
        body["query"]["filters"] = json!({ "misc_filters": { "filters": { "gem_level": { "min": level, "max": level } } } });
    }
    let found = trade.search(league, &body).await?;
    let ids: Vec<String> = found["result"].as_array().into_iter().flatten().filter_map(|id| id.as_str().map(str::to_owned)).take(10).collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let listings = trade.fetch(&ids, found["id"].as_str().unwrap_or_default()).await?;
    let prices = listings["result"].as_array().into_iter().flatten().filter_map(|listing| {
        let price = &listing["listing"]["price"];
        Some((price["amount"].as_f64()?, price["currency"].as_str()?.to_owned()))
    });
    Ok(prices.collect())
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// "3x Regal Orb"
    Item,
    /// "Skill Level 20: …"; seviye okunamadıysa 0.
    Skill(u32),
    /// "Skill: …". Ödülün seviyesi yazmaz; fiyat her seviyedeki ilanlardan gelir ve kesin sayılmaz.
    AnySkill,
    /// "Support: …"
    Support,
    /// Başındaki sayı hiç okunamayan satır. Yalnızca adı bilinen bir item'sa gösterilir.
    Bare,
}

/// Ekrandan okunan ödül satırı.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    y: i32,
    amount: Option<u32>,
    name: String,
    kind: Kind,
}

impl Found {
    fn skill(&self) -> Option<Skill> {
        let level = match self.kind {
            Kind::Skill(level) if (1..=40).contains(&level) => Some(level),
            Kind::AnySkill | Kind::Support => None,
            _ => return None,
        };
        Some(Skill { name: closest(&self.name, GEMS.iter())?.clone(), level })
    }
}

/// Satırdaki ödülün listedeki adı, sayısı ve rünleri. Emin olunamazsa boş.
fn recipe(row: &Found) -> Option<&'static (String, u32, Vec<String>)> {
    let name = match row.kind {
        Kind::Skill(level) => format!("{} (Level {level})", row.name),
        _ => row.name.clone(),
    };
    let same = RECIPES.iter().filter(|r| row.amount.is_none_or(|n| n == r.1)).map(|r| &r.0);
    let name = closest(&name, same.collect::<std::collections::BTreeSet<_>>().into_iter())?;
    let mut recipes = RECIPES.iter().filter(|r| r.0 == *name && row.amount.is_none_or(|n| n == r.1));
    let first = recipes.next()?;
    // Sayısı okunamayan ödülün hangisi olduğu belli değilse tahmin edilmez.
    recipes.next().is_none().then_some(first)
}

/// Önerilen ödülün satırının yeri.
pub fn row_of(found: &[Found], name: &str, amount: u32) -> Option<i32> {
    found.iter().find(|row| recipe(row).is_some_and(|r| r.0 == name && r.1 == amount)).map(|row| row.y)
}

/// Paneldeki ödüllerin rünleri. `slots`: sarı çerçeveli yuvalar. Listede olmayan ödül atlanır.
pub fn choices(found: &[Found], prices: &Prices, slots: &[usize], now: u64) -> Vec<Choice> {
    let rows = prices.price(found, now).unwrap_or_default();
    let choice = |row: &Found| {
        let (name, amount, runes) = recipe(row)?;
        let divine = rows.iter().find(|r| r.y == row.y).and_then(|r| r.divine);
        Some(Choice { name: name.clone(), amount: *amount, size: runes.len(), runes: runes.clone(), gives: slots.iter().filter_map(|s| runes.get(*s).cloned()).collect(), divine })
    };
    found.iter().filter_map(choice).collect()
}

/// Okunan yazıya en yakın bilinen ad. Uzaksa veya iki ad aynı yakınlıktaysa boş; tahmin edilmez.
pub fn closest<'a>(name: &str, names: impl Iterator<Item = &'a String>) -> Option<&'a String> {
    let (name, level) = key(name);
    let mut best: Option<(usize, &String)> = None;
    let mut tie = false;
    for original in names {
        let (known, known_level) = key(original);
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
            _ => (best, tie) = (Some((errors, original)), false),
        }
    }
    best.filter(|_| !tie).map(|(_, name)| name)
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
        ["neshape", "combi", "runsekli", "kombinas"].iter().any(|part| text.contains(part)) || distance("runeshapecombinations", &text) <= 8
    });
    let mut found: Vec<Found> = lines
        .iter()
        // Ödül yazıları panelin sağ kenarına yaslıdır.
        .filter(|line| 2.0 * line.x - line.left > 0.9)
        .filter_map(|line| {
            let bare = || has_name(&line.text).then(|| (None, line.text.trim().to_owned(), Kind::Bare));
            let (amount, name, kind) = parse(&line.text).or_else(bare)?;
            let table = if matches!(kind, Kind::Item | Kind::Bare) { &names::TURKISH.items } else { &names::TURKISH.skills };
            let name = names::english(&name, table).unwrap_or(name);
            Some(Found { y: (line.y * height as f32) as i32, amount, name, kind })
        })
        .collect();
    found.sort_by_key(|row| row.y);
    if title || found.iter().filter(|row| row.kind != Kind::Bare).count() >= 2 { found } else { Vec::new() }
}

/// "3x Regal Orb" → (3, "Regal Orb"). Sayı okunamadıysa boş, satır ödül değilse None.
/// "Skill Level 20: Hollow Shell", "Skill: Grim Pillars" ve "Support: Scouring Flame" satırlarında sayı 1'dir.
fn parse(text: &str) -> Option<(Option<u32>, String, Kind)> {
    if let Some((head, name)) = text.split_once(':').filter(|(_, name)| has_name(name)) {
        // Türkçe oyunda "Yetenek", "Seviye 20 Yetenek" ya da "Yetenek Seviyesi 20"; satırın tam yazılışı görülmedi.
        let turkish = names::fold(head);
        if turkish.contains("destek") {
            return Some((Some(1), name.trim().into(), Kind::Support));
        }
        if turkish.contains("yetenek") {
            let level: String = head.chars().filter(char::is_ascii_digit).collect();
            return Some((Some(1), name.trim().into(), level.parse().map_or(Kind::AnySkill, Kind::Skill)));
        }
        let (word, level) = key(head);
        let skill = word.len() <= 8 && word.ends_with("ill");
        let kind = match level {
            Some(level) if skill => Some(Kind::Skill(level.parse().unwrap_or(0))),
            None if skill => Some(Kind::AnySkill),
            None if distance("support", &word) <= 2 => Some(Kind::Support),
            _ => None,
        };
        if let Some(kind) = kind {
            return Some((Some(1), name.trim().into(), kind));
        }
    }
    // Rune simgeleri de yazı sanılıp satırın başına eklenebilir: "(9) 1x Saqawal's Rune of Memory".
    text.char_indices().filter(|(_, c)| matches!(c, 'x' | 'X' | '×')).find_map(|(at, x)| {
        let head = text[..at].trim_end();
        let count: String = head.rsplit(char::is_whitespace).next()?.chars().map(digit).collect();
        let name = text[at + x.len_utf8()..].trim();
        // "1x" bazen "nx" okunur: sayı bilinmez ama satır yine ödüldür. "Exalted" gibi sözcükler sayı sanılmaz.
        let unread = count.chars().any(char::is_alphabetic) && (count.chars().count() > 2 || !text[at + x.len_utf8()..].starts_with(' '));
        if count.is_empty() || count.len() > 3 || unread || !has_name(name) {
            return None;
        }
        Some((count.parse().ok().filter(|n| *n > 0), name.into(), Kind::Item))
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
pub fn key(name: &str) -> (String, Option<String>) {
    let lower = names::fold(name);
    let (name, level) = match lower.rsplit_once("level").or_else(|| lower.rsplit_once("seviye")) {
        Some((name, level)) => (name, Some(level.chars().map(digit).filter(char::is_ascii_digit).collect())),
        None => (lower.as_str(), None),
    };
    (name.chars().filter(char::is_ascii_alphanumeric).collect(), level)
}

/// İki yazının tamamı arasındaki harf hatası sayısı.
pub fn distance(a: &str, b: &str) -> usize {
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
        assert_eq!(parse("3x Regal Orb"), Some((Some(3), "Regal Orb".into(), Kind::Item)));
        assert_eq!(parse("Ix Rune of the Hunt"), Some((Some(1), "Rune of the Hunt".into(), Kind::Item)));
        assert_eq!(parse("10 x Regal Orb"), Some((Some(10), "Regal Orb".into(), Kind::Item)));
        assert_eq!(parse("?x Regal Orb"), Some((None, "Regal Orb".into(), Kind::Item)));
        assert_eq!(parse("nx Perfect Orb of Augmentation"), Some((None, "Perfect Orb of Augmentation".into(), Kind::Item)));
        assert_eq!(parse("Thaumaturgic Flux (Level 17)"), None);
        assert_eq!(parse("Runeshape Combinations"), None);
        assert_eq!(parse("Exalted Orb"), None);
        assert_eq!(parse("1x 25"), None);
        assert_eq!(parse("(9) IX Saqawal's Rune of Memory"), Some((Some(1), "Saqawal's Rune of Memory".into(), Kind::Item)));
        assert_eq!(parse("Skill Level 20: Hollow Shell"), Some((Some(1), "Hollow Shell".into(), Kind::Skill(20))));
        assert_eq!(parse("Skill: Grim Pillars"), Some((Some(1), "Grim Pillars".into(), Kind::AnySkill)));
        assert_eq!(parse("(9) Support: Scouring Flame"), Some((Some(1), "Scouring Flame".into(), Kind::Support)));
        assert_eq!(parse("Trade: Scouring Flame"), None);
        assert_eq!(parse("Monster Level: 65"), None);
        assert_eq!(parse("Required Level 20: Strength"), None);
    }

    #[test]
    fn reads_the_turkish_panel() {
        assert_eq!(parse("Yetenek Seviyesi 20: Boş Kabuk"), Some((Some(1), "Boş Kabuk".into(), Kind::Skill(20))));
        assert_eq!(parse("Seviye 20 Yetenek: Boş Kabuk"), Some((Some(1), "Boş Kabuk".into(), Kind::Skill(20))));
        assert_eq!(parse("Yetenek: Boş Kabuk"), Some((Some(1), "Boş Kabuk".into(), Kind::AnySkill)));
        assert_eq!(parse("Destek: Boş Kabuk"), Some((Some(1), "Boş Kabuk".into(), Kind::Support)));
        let line = |text: &str, y: f32| Line { text: text.into(), x: 0.8, y, left: 0.62, height: 0.03 };
        // İkinci ve üçüncü satır İngilizce OCR'ın Türkçe harfleri okuduğu gibi.
        let found = rows(&[Line { x: 0.4, left: 0.2, ..line("Rün Şekli Kombinasyonları", 0.1) }, line("3x Asil Küre", 0.2), line("lx Av Runu", 0.4), line("1x Sihirsel Akis (Seviye 17)", 0.6), line("1x Regal Orb", 0.8)], 100);
        assert_eq!(found.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Regal Orb", "Rune of the Hunt", "Thaumaturgic Flux (Level 17)", "Regal Orb"]);
        let rows = prices().price(&found, 1000).unwrap();
        assert!(rows.iter().all(|r| r.divine.is_some()));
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
        let found = [Found { y: 5, amount: Some(3), name: "Regal Orb".into(), kind: Kind::Item }, Found { y: 9, amount: Some(1), name: "Unknown Thing".into(), kind: Kind::Item }];
        let rows = prices().price(&found, 1000).unwrap();
        assert!((rows[0].exalted.unwrap() - 9.0).abs() < 1e-9);
        assert!(!rows[0].thin && rows[1].exalted.is_none());
    }

    #[test]
    fn shows_rows_without_a_count_only_when_known() {
        let line = |text: &str, y: f32| Line { text: text.into(), x: 0.8, y, left: 0.62, height: 0.03 };
        // Sayısız satırlar tek başına panel sayılmaz.
        assert!(rows(&[line("Regal Orb", 0.2), line("Bat Idol", 0.4)], 100).is_empty());
        let found = rows(&[line("Regal Orb", 0.2), line("Verisium Pile", 0.4), line("3x Regal Orb", 0.6), line("1x Bat Idol", 0.8)], 100);
        let rows = prices().price(&found, 1000).unwrap();
        assert_eq!(rows.iter().map(|r| (r.y, r.amount)).collect::<Vec<_>>(), [(20, None), (60, Some(3)), (80, Some(1))]);
    }

    #[test]
    fn prices_skills_from_offers() {
        let path = std::env::temp_dir().join(format!("poe2-asistan-odul-{}.json", std::process::id()));
        let row = |name: &str, level| Found { y: 5, amount: Some(1), name: name.into(), kind: Kind::Skill(level) };
        let found = [row("Hollow Shel1", 20), row("Not A Gem Name", 20), row("Rain of Blades", 0)];
        let mut p = Prices { chaos: 25.0, ..prices() };
        assert_eq!(p.price(&found, 1000).unwrap().iter().map(|r| r.pending.is_some()).collect::<Vec<_>>(), [true, false, false]);
        let skill = p.next_skill(&found, 1000).unwrap();
        assert_eq!(skill, Skill { name: "Hollow Shell".into(), level: Some(20) });
        let offers = [(3.0, "exalted"), (1.0, "chaos"), (0.02, "divine"), (1.0, "mirror")].map(|(n, c)| (n, c.to_string()));
        p.add_skill("Other", &skill, &offers, 1000, &path);
        assert!(p.skills.is_empty());
        p.add_skill("", &skill, &offers, 1000, &path);
        let priced = &p.price(&found, 1000).unwrap()[0];
        assert!((priced.divine.unwrap() - 0.02).abs() < 1e-9 && priced.thin && priced.pending.is_none());
        assert!(p.next_skill(&found, 1000).is_none());
        // Ucuz skill günde bir, değerli skill üç saatte bir aranır.
        assert!(p.next_skill(&found, 1000 + SKILL_REFRESH).is_none());
        assert!(p.next_skill(&found, 1000 + TOO_OLD).is_some());
        p.skills.get_mut(&skill.key()).unwrap().divine = 0.5;
        assert!(p.next_skill(&found, 1000 + SKILL_REFRESH).is_some());
        p.skills.get_mut(&skill.key()).unwrap().divine = 0.02;
        assert_eq!(Prices::load(&path).skills, p.skills);
        // İlan yoksa fiyat uydurulmaz, hemen yeniden de aranmaz.
        p.add_skill("", &skill, &[], 2000, &path);
        let priced = &p.price(&found, 2000).unwrap()[0];
        assert!(priced.divine.is_none() && priced.pending.is_none() && p.next_skill(&found, 2000).is_none());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn known_prices_need_no_request() {
        let p = prices();
        let (name, price) = p.items.iter().next().unwrap();
        let known = p.lookup("", name, None, 1000).unwrap();
        assert_eq!((known.divine, known.exalted), (price.divine, price.divine * p.exalted));
        assert!(p.lookup("Other", name, None, 1000).is_none());
        assert!(p.lookup("", name, None, 1000 + TOO_OLD).is_none());
        assert!(p.lookup("", "Yok Böyle Bir Item", None, 1000).is_none());
    }

    #[test]
    fn a_failed_skill_does_not_hold_up_the_rest() {
        let row = |name: &str| Found { y: 5, amount: Some(1), name: name.into(), kind: Kind::Skill(20) };
        let found = [row("Fragments Of The Past"), row("Eternal March")];
        let mut p = prices();
        let first = p.next_skill(&found, 1000).unwrap();
        assert_eq!(trade_name(&first.name), "Fragments Of The Past");
        p.fail_skill(&first, 1000);
        assert_eq!(p.next_skill(&found, 1000).unwrap().name, "Eternal March");
        assert_eq!(p.price(&found, 1000).unwrap().iter().map(|r| r.pending).collect::<Vec<_>>(), [None, Some(1)]);
        assert_eq!(p.next_skill(&found, 1000 + SKILL_RETRY).unwrap(), first);
    }

    #[test]
    fn unknown_prices_come_first_and_survive_closing_the_panel() {
        let path = std::env::temp_dir().join(format!("poe2-asistan-sira-{}.json", std::process::id()));
        let row = |name: &str| Found { y: 5, amount: Some(1), name: name.into(), kind: Kind::Skill(20) };
        let found = [row("Grim Pillars"), row("Eternal March"), row("Hollow Shell")];
        let mut p = prices();
        let old = p.next_skill(&found, 1000).unwrap();
        p.add_skill("", &old, &[(3.0, "exalted".into())], 1000, &path);
        // İlkinin fiyatı eskidi ama duruyor; hiç bilinmeyen ikisi ondan önce aranır.
        let now = 1000 + SKILL_REFRESH;
        p.queue(&found);
        let next = p.next_skill(&found, now).unwrap();
        assert_eq!(next.name, "Eternal March");
        p.search(Some(&next));
        assert_eq!(p.price(&found, now).unwrap().iter().map(|r| r.pending).collect::<Vec<_>>(), [None, Some(0), Some(1)]);
        p.add_skill("", &next, &[], now, &path);
        p.search(None);
        assert_eq!(p.next_skill(&[], now).unwrap().name, "Hollow Shell");
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn prices_supports_and_skills_without_a_level() {
        let path = std::env::temp_dir().join(format!("poe2-asistan-support-{}.json", std::process::id()));
        let row = |name: &str, kind| Found { y: 5, amount: Some(1), name: name.into(), kind };
        let found = [row("Grim Pillars", Kind::Skill(20)), row("Scouring Flame", Kind::Support), row("Grim Pillars", Kind::AnySkill)];
        let mut p = prices();
        let offers = vec![(3.0, "exalted".to_string()); FEW_OFFERS];
        // Her satır sırayla aranır; aynı gem'in seviyeli ve seviyesiz fiyatı ayrıdır.
        for key in ["Grim Pillars 20", "Scouring Flame", "Grim Pillars"] {
            let skill = p.next_skill(&found, 1000).unwrap();
            assert_eq!(skill.key(), key);
            p.add_skill("", &skill, &offers, 1000, &path);
        }
        assert!(p.next_skill(&found, 1000).is_none());
        assert_eq!(p.price(&found, 1000).unwrap().iter().map(|r| (r.pending.is_some(), r.thin)).collect::<Vec<_>>(), [(false, false), (false, false), (false, true)]);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn reads_currency_rates() {
        let data = json!({ "core": { "primary": "divine", "rates": { "exalted": 200.0 } }, "lines": [{ "id": "regal", "primaryValue": 0.001 }, { "id": "x", "primaryValue": 0.0 }] });
        let rates = read_rates(&data).unwrap();
        assert_eq!((rates["exalted"], rates["regal"], rates["divine"], rates.len()), (0.005, 0.001, 1.0, 3));
        assert!(read_rates(&json!({ "core": { "primary": "exalted" } })).is_none());
    }

    /// Trade sitesine iki istek atar: cargo test --lib live_skill -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_skill() {
        let trade = Trade::new(None);
        assert!(trade.has_spare(true));
        let skill = Skill { name: "Fragments of the Past".into(), level: Some(20) };
        let offers = tauri::async_runtime::block_on(offers(&trade, "Conquerors of Wraeclast", &skill)).unwrap();
        println!("{offers:?} {}", trade.has_spare(true));
        assert!(!offers.is_empty());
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

    /// Kaydedilmiş ham BGRA görüntü: SHOT=dosya SHOT_SIZE=2560x1440 GAME=1440 ROWS=7 cargo test --release reads_a_shot -- --ignored --nocapture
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
        let rows: usize = std::env::var("ROWS").unwrap().parse().unwrap();
        assert_eq!(found.iter().filter(|row| row.kind != Kind::Bare).count(), rows);
        // Panel açıkken yalnızca kendi şeridi alınır; alan her turda daralıp kaymamalı.
        let (mut x, mut w) = (panel.x, panel.w);
        for _ in 0..10 {
            let strip = crop(&shot, Rect { x, y: 0, w, h });
            let at = find_panel(&strip, std::env::var("GAME").unwrap().parse().unwrap()).unwrap();
            assert_eq!(read(&crop(&strip, at)).iter().filter(|row| row.kind != Kind::Bare).count(), rows);
            (x, w) = (x + at.x, at.w);
        }
        println!("şerit: {x} {w}");
        assert!((x + w - panel.x - panel.w).abs() <= 8);
    }

    /// Kaydedilmiş panelin ödüllerini rünleriyle okur: SHOT (ham BGRA, 1440 yüksekliğindeki ekrandan), SHOT_SIZE
    #[test]
    #[ignore]
    fn reads_the_runes_of_a_shot() {
        let (w, h) = std::env::var("SHOT_SIZE").unwrap().split_once('x').map(|(w, h)| (w.parse().unwrap(), h.parse().unwrap())).unwrap();
        let shot = Shot { w, h, bgra: fs::read(std::env::var("SHOT").unwrap()).unwrap() };
        let at = find_panel(&shot, 1440).unwrap();
        let area = crate::runes::panel_area(at, Rect { x: 0, y: 0, w, h: 1440 });
        let slots = crate::runes::gold_slots(&crop(&shot, area), 1.0);
        println!("sarı yuvalar {slots:?} alan {area:?} {at:?}");
        for c in choices(&read(&crop(&shot, at)), &Prices::default(), &slots, now()) {
            println!("{c:?}");
        }
    }
}
