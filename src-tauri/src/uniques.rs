//! Ekranda görünen değerli unique item'ları işaretler ve fiyatını yanına yazar. Yerdekiler etiketinden (`labels.rs`),
//! envanterde ya da tribute'ta duranlar simgesinden (`icons.rs`) tanınır. Görüntü kaydedilmez ve gönderilmez.
//! Fiyatlar ve simgeler poe.ninja'nın listesinden gelir.

use crate::{
    coins::{Coins, Store},
    game::{self, Rect},
    icons::{Finder, Icon},
    labels,
    league::{self, Line, Shot},
    names,
    rewards::{closest, crop, now},
    App,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};

const API: &str = "https://poe.ninja/poe2/api/economy/stash/current/item/overview";
const TYPES: [&str; 8] = ["UniqueWeapons", "UniqueArmours", "UniqueAccessories", "UniqueFlasks", "UniqueJewels", "UniqueCharms", "UniqueSanctumRelics", "UniqueTablets"];
/// Fiyatların yenilenme aralığı, başarısız denemeden sonraki bekleme ve en eski fiyat (saniye).
const REFRESH: u64 = 60 * 60;
const RETRY: u64 = 5 * 60;
const TOO_OLD: u64 = 2 * 24 * 60 * 60;
/// Bu kadar ilan yoksa fiyat kesin sayılmaz.
const FEW: u64 = 5;
/// Bir bakışta okunacak en çok etiket.
const READS: usize = 5;
/// Okunan etiket yerinde duruyorsa bu süre boyunca yeniden okunmaz.
const REMEMBER: Duration = Duration::from_secs(4);

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Unique {
    name: String,
    base: String,
    icon: String,
    divine: f64,
    listings: u64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Prices {
    league: String,
    /// 1 divine kaç exalted eder.
    exalted: f64,
    updated: u64,
    items: Vec<Unique>,
}

impl Prices {
    fn add(&mut self, data: &Value) -> Option<()> {
        if data["core"]["primary"] != "divine" {
            return None;
        }
        self.exalted = data["core"]["rates"]["exalted"].as_f64().filter(|rate| *rate > 0.0)?;
        for line in data["lines"].as_array()? {
            let text = |key: &str| line[key].as_str().filter(|s| !s.is_empty()).map(str::to_owned);
            let (Some(name), Some(base), Some(icon)) = (text("name"), text("baseType"), text("icon")) else { continue };
            let Some(divine) = line["primaryValue"].as_f64().filter(|v| *v > 0.0) else { continue };
            let new = Unique { name, base, icon, divine, listings: line["listingCount"].as_u64().unwrap_or(0) };
            // Aynı item'ın corrupted ya da rünlü hâli ayrı satırdır; ucuz olanı kalır.
            match self.items.iter_mut().find(|u| u.name == new.name && u.base == new.base) {
                Some(old) if old.divine <= new.divine => {}
                Some(old) => *old = new,
                None => self.items.push(new),
            }
        }
        Some(())
    }
}

/// Unique'in poe.ninja fiyatı; siteye istek gitmez.
pub fn lookup(path: &Path, league: &str, name: &str, base: &str) -> Option<crate::rewards::Known> {
    let prices: Prices = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    if prices.league != league || now().saturating_sub(prices.updated) >= TOO_OLD {
        return None;
    }
    let mut same: Vec<&Unique> = prices.items.iter().filter(|u| u.name == name).collect();
    if same.iter().any(|u| u.base == base) {
        same.retain(|u| u.base == base);
    }
    same.sort_by(|a, b| a.divine.total_cmp(&b.divine));
    let (low, high) = (same.first()?, same.last()?);
    Some(crate::rewards::Known { divine: low.divine, exalted: low.divine * prices.exalted, thin: low.listings < FEW, more: high.divine > low.divine * 1.5, at: prices.updated })
}

async fn download(league: String) -> Option<Prices> {
    let client = client()?;
    let mut prices = Prices { league, updated: now(), ..Default::default() };
    for kind in TYPES {
        let request = client.get(API).query(&[("league", prices.league.as_str()), ("type", kind)]);
        // Eksik türle "değersiz" denmesin; biri bile gelmezse eski liste kalır.
        let response = request.send().await.ok()?.error_for_status().ok()?;
        prices.add(&response.json::<Value>().await.ok()?)?;
    }
    (!prices.items.is_empty()).then_some(prices)
}

fn client() -> Option<reqwest::Client> {
    reqwest::Client::builder().user_agent("poe2-asistan").timeout(Duration::from_secs(20)).build().ok()
}

/// Simgenin diskteki adı. Yalnızca oyunun simge sunucusu kabul edilir.
fn icon_file(url: &str) -> Option<String> {
    let path = url.strip_prefix("https://web.poecdn.com/")?;
    let mut parts = path.rsplit('/');
    let name = format!("{1}-{0}", parts.next()?, parts.next()?);
    (name.ends_with(".png") && name.len() < 120 && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))).then_some(name)
}

/// Diskte olmayan simgeleri sırayla indirir; her simge bir kez iner.
async fn download_icons(prices: &Prices, folder: &Path) -> bool {
    let Some(client) = client() else { return false };
    let _ = fs::create_dir_all(folder);
    let (mut added, mut failed) = (false, 0);
    let mut done = HashSet::new();
    for url in prices.items.iter().map(|u| &u.icon) {
        let Some(file) = icon_file(url).map(|name| folder.join(name)).filter(|file| !file.exists()) else { continue };
        if !done.insert(url) {
            continue;
        }
        let bytes = match client.get(url).send().await.and_then(|r| r.error_for_status()) {
            Ok(response) => response.bytes().await.ok(),
            Err(_) => None,
        };
        // Bozuk simge ötekileri durdurmaz; bağlantı yoksa kalanı sonraki yenilemede denenir.
        let Some(bytes) = bytes else {
            failed += 1;
            if failed > 5 {
                break;
            }
            continue;
        };
        if bytes.len() < 1 << 20 && bytes.starts_with(b"\x89PNG") {
            added |= fs::write(file, bytes).is_ok();
        }
    }
    added
}

/// Fiyatlar ve onlara bağlı simgeler.
#[derive(Default)]
struct Book {
    prices: Prices,
    names: Vec<String>,
    bases: Vec<String>,
    icons: Vec<Icon>,
    /// Her simgenin item'ları.
    owners: Vec<Vec<usize>>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tag {
    pub name: String,
    /// En düşük değer; `maybe` ise en yükseği.
    pub divine: f64,
    pub exalted: f64,
    /// Aynı simgeli ya da adlı başka hâli daha pahalı.
    pub more: bool,
    pub thin: bool,
    /// Tanımlanmamış item bu kadar unique'ten biri olabilir; belliyse 1.
    pub choices: usize,
}

impl Book {
    fn new(prices: Prices, folder: &Path) -> Self {
        let unique = |of: fn(&Unique) -> &String| {
            let mut all: Vec<String> = prices.items.iter().map(of).cloned().collect();
            all.sort_unstable();
            all.dedup();
            all
        };
        let mut files: HashMap<String, usize> = HashMap::new();
        let (mut icons, mut owners): (Vec<Icon>, Vec<Vec<usize>>) = Default::default();
        for (i, item) in prices.items.iter().enumerate() {
            let Some(file) = icon_file(&item.icon) else { continue };
            if let Some(at) = files.get(&file) {
                owners[*at].push(i);
                continue;
            }
            let Some(icon) = fs::read(folder.join(&file)).ok().and_then(|bytes| Icon::decode(&bytes)) else { continue };
            // Başka adla duran aynı çizim ayırt edilemez; birlikte fiyatlanırlar.
            let at = icons.iter().position(|o| o.same(&icon)).unwrap_or_else(|| {
                icons.push(icon);
                owners.push(Vec::new());
                icons.len() - 1
            });
            owners[at].push(i);
            files.insert(file, at);
        }
        let bases = unique(|u| &u.base);
        Self { names: unique(|u| &u.name), bases, icons, owners, prices }
    }

    fn known<'a>(&self, items: impl Iterator<Item = &'a Unique>) -> Option<Tag> {
        let mut items: Vec<&Unique> = items.collect();
        items.sort_by(|a, b| a.divine.total_cmp(&b.divine));
        let (low, high) = (items.first()?, items.last()?);
        Some(Tag { name: low.name.clone(), divine: low.divine, exalted: low.divine * self.prices.exalted, more: high.divine > low.divine * 1.5, thin: low.listings < FEW, choices: 1 })
    }

    fn icon(&self, icon: usize) -> Option<Tag> {
        self.known(self.owners[icon].iter().map(|i| &self.prices.items[*i]))
    }

    /// Yazı bir unique'in adıysa kendisi; değilse ve unique'leri olan bir temel adsa olabilecekler.
    fn text(&self, line: &str) -> Option<Tag> {
        // OCR'ın kenardaki süslerden okuduğu işaretler
        let line = line.trim_matches(|c: char| !c.is_alphanumeric());
        let english = names::english(line, &names::TURKISH.uniques).unwrap_or_else(|| line.into());
        if let Some(name) = closest(&english, self.names.iter()) {
            return self.known(self.prices.items.iter().filter(|u| u.name == *name));
        }
        let folded = names::fold(line);
        let rest = ["superior ", "exceptional ", "ustun ", "olaganustu "].iter().find(|p| folded.starts_with(**p)).map_or(line, |p| line.char_indices().nth(p.chars().count()).map_or("", |(at, _)| &line[at..]));
        let english = names::english(rest, &names::TURKISH.items).unwrap_or_else(|| rest.into());
        let base = closest(&english, self.bases.iter())?;
        let options: Vec<&Unique> = self.prices.items.iter().filter(|u| u.base == *base).collect();
        if options.len() == 1 {
            return self.known(options.into_iter());
        }
        let best = options.iter().max_by(|a, b| a.divine.total_cmp(&b.divine))?;
        Some(Tag { name: best.name.clone(), divine: best.divine, exalted: best.divine * self.prices.exalted, more: false, thin: best.listings < FEW, choices: options.len() })
    }

    /// Etiketin satırlarındaki item'lar ve satırın üst üste kaçıncı olduğu. Adın altındaki temel ad ayrı item değildir.
    fn label(&self, lines: &[Line]) -> Vec<(usize, Tag)> {
        let mut lines: Vec<(usize, &Line)> = lines.iter().enumerate().collect();
        lines.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
        let mut found: Vec<(usize, Tag, bool)> = Vec::new();
        let mut previous: Option<usize> = None;
        for (at, (index, line)) in lines.iter().enumerate() {
            let Some(tag) = self.text(&line.text) else { continue };
            let base_line = previous == Some(at.wrapping_sub(1)) && found.last().is_some_and(|(_, last, named)| *named && self.prices.items.iter().any(|u| u.name == last.name && self.is_base(&line.text, &u.base)));
            if !base_line {
                let named = self.names.iter().any(|n| closest(&line.text, [n.clone()].iter()).is_some()) || names::english(&line.text, &names::TURKISH.uniques).is_some();
                found.push((*index, tag, named));
                previous = Some(at);
            }
        }
        found.into_iter().map(|(index, tag, _)| (index, tag)).collect()
    }

    fn is_base(&self, line: &str, base: &String) -> bool {
        let english = names::english(line, &names::TURKISH.items).unwrap_or_else(|| line.into());
        closest(&english, [base].into_iter()).is_some()
    }
}

/// Ekrandaki bir işaret; yer pencereye göredir.
#[derive(Clone, Debug, PartialEq, Serialize)]
struct Mark {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    /// Yerdeki etiket mi, yoksa simge mi?
    ground: bool,
    /// Para birimi gibi yığınlanan item; fiyatı karenin köşesine yazılır.
    coin: bool,
    #[serde(flatten)]
    tag: Tag,
}

#[derive(Clone, Serialize)]
struct Marks {
    marks: Vec<Mark>,
    font: f64,
}

/// Okunmuş bir etiket.
struct Label {
    /// Oyun ekranındaki yeri.
    area: Rect,
    read: Instant,
    /// İçindeki değerli item'lar; yerleri etiketin köşesine göredir.
    items: Vec<(Rect, Tag)>,
    misses: u32,
}

fn read_label(shot: &Shot, area: Rect, scale: f32, book: &Book) -> Vec<(Rect, Tag)> {
    let pad = (10.0 * scale) as i32;
    let (x, y) = ((area.x - pad).max(0), (area.y - pad).max(0));
    let part = crop(shot, Rect { x, y, w: (area.x + area.w + pad).min(shot.w) - x, h: (area.y + area.h + pad).min(shot.h) - y });
    for lines in [league::read(&part), league::read_large(&part)].into_iter().flatten() {
        let found = book.label(&lines);
        if found.is_empty() {
            continue;
        }
        let one = found.len() == 1;
        let place = |line: &Line| {
            let h = (line.height * part.h as f32 * 1.4) as i32;
            Rect { x: 0, y: y + (line.y * part.h as f32) as i32 - h / 2 - area.y, w: area.w, h }
        };
        return found.into_iter().map(|(at, tag)| (if one { Rect { x: 0, y: 0, ..area } } else { place(&lines[at]) }, tag)).collect();
    }
    Vec::new()
}

/// İkisini de kaplayan alan.
fn around(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect { x, y, w: (a.x + a.w).max(b.x + b.w) - x, h: (a.y + a.h).max(b.y + b.h) - y }
}

fn near(a: Rect, b: Rect) -> bool {
    [(a.x, b.x), (a.y, b.y), (a.w, b.w), (a.h, b.h)].iter().all(|(a, b)| (a - b).abs() <= 2)
}

/// Karakterin üstündeki item mi: envanter paneli sağ kenardadır, takılanlar kutuların üstünde durur. Bunlar işaretlenmez.
/// Oranlar ekran yüksekliğine göredir; kutular 0,544'te başlar.
fn worn(at: Rect, (w, h): (i32, i32)) -> bool {
    let (x, y, h) = (at.x as f32 + at.w as f32 / 2.0, at.y as f32 + at.h as f32 / 2.0, h as f32);
    x > w as f32 - 0.685 * h && y < 0.555 * h
}

/// İki görüntü aynı şeyi mi gösteriyor? Üstüne gelinen item'ın zemini hafifçe renk değiştirir; bu sayılmaz.
fn same_picture(a: &Shot, b: &Shot) -> bool {
    if (a.w, a.h) != (b.w, b.h) {
        return false;
    }
    let differs = |(a, b): (&[u8], &[u8])| a.iter().zip(b).take(3).any(|(a, b)| a.abs_diff(*b) > 45);
    let pixels = a.bgra.len() / 4;
    a.bgra.chunks_exact(4).zip(b.bgra.chunks_exact(4)).filter(|p| differs(*p)).count() * 3 <= pixels
}

#[derive(Default)]
struct Watcher {
    /// Simgesinden tanınan değerli item'ların yeri ve o andaki görüntüsü. Görüntü değişince işaret hemen kalkar.
    icons: Vec<(Rect, usize, Shot)>,
    screen: (i32, i32),
    finder: Finder,
    labels: Vec<Label>,
    wanted: Vec<bool>,
    /// Fiyatı bilinen para birimleri; `icons` gibi.
    coins: Vec<(Rect, Tag, Shot)>,
    coin_finder: Finder,
}

impl Watcher {
    /// Ekranın tamamına bakar. `least`: gösterilecek en düşük değer (divine).
    fn look(&mut self, shot: &Shot, book: &Book, least: f64) {
        self.screen = (shot.w, shot.h);
        let scale = shot.h as f32 / 1440.0;
        let wanted: Vec<bool> = (0..book.icons.len()).map(|i| book.icon(i).is_some_and(|tag| tag.divine >= least)).collect();
        if wanted != self.wanted {
            self.wanted = wanted;
            self.finder.reset();
            self.labels.clear();
        }
        self.finder.scan(shot, &book.icons, &self.wanted);
        self.icons = self.finder.seen().iter().filter(|s| !worn(s.area, self.screen)).map(|s| (s.area, s.icon, crop(shot, s.area))).collect();
        let mut old = std::mem::take(&mut self.labels);
        let mut reads = 0;
        for area in labels::boxes(shot, scale) {
            if let Some(at) = old.iter().position(|l| near(l.area, area) && l.read.elapsed() < REMEMBER) {
                self.labels.push(Label { misses: 0, ..old.swap_remove(at) });
            } else if reads < READS {
                reads += 1;
                let items = read_label(shot, area, scale, book).into_iter().filter(|(_, tag)| tag.divine >= least).collect();
                self.labels.push(Label { area, read: Instant::now(), items, misses: 0 });
            }
        }
    }

    fn look_coins(&mut self, shot: &Shot, coins: &Coins) {
        let seen = self.coin_finder.scan_all(shot, &coins.icons);
        self.coins = seen.iter().filter_map(|s| Some((s.area, coins.tag(s.icon, shot, s.area)?, crop(shot, s.area)))).collect();
    }

    fn moving(&self) -> bool {
        self.labels.iter().any(|l| !l.items.is_empty())
    }

    /// Yürürken kayan etiketlerin yeni yerini, yazıyı yeniden okumadan bulur. `take` ekranın bir parçasını alır.
    fn follow(&mut self, screen: Rect, take: impl Fn(Rect) -> Option<Shot>) {
        let scale = screen.h as f32 / 1440.0;
        let reach = (130.0 * scale) as i32;
        for label in self.labels.iter_mut().filter(|l| !l.items.is_empty()) {
            let (x, y) = ((label.area.x - reach).max(0), (label.area.y - reach).max(0));
            let part = Rect { x, y, w: (label.area.x + label.area.w + reach).min(screen.w) - x, h: (label.area.y + label.area.h + reach).min(screen.h) - y };
            let Some(shot) = take(part) else { continue };
            let own = Rect { x: label.area.x - x, y: label.area.y - y, ..label.area };
            match labels::follow(own, &labels::boxes(&shot, scale), scale) {
                Some(at) => (label.area, label.misses) = (Rect { x: at.x + x, y: at.y + y, ..label.area }, 0),
                None => label.misses += 1,
            }
        }
        self.labels.retain(|l| l.misses < 2);
    }

    /// Envanter kapanınca ya da item yerinden alınınca işaretini kaldırır; ekranın tamamına yeniden bakılması beklenmez.
    fn check(&mut self, take: impl Fn(Rect) -> Option<Shot>) {
        self.icons.retain(|(area, _, old)| take(*area).is_some_and(|new| same_picture(old, &new)));
        // Stash'te yüzlerce olabilir; hepsini kaplayan yer bir kez alınır.
        let Some(all) = self.coins.iter().map(|c| c.0).reduce(around) else { return };
        let now = take(all);
        self.coins.retain(|(area, _, old)| now.as_ref().is_some_and(|now| same_picture(old, &crop(now, Rect { x: area.x - all.x, y: area.y - all.y, ..*area }))));
    }

    fn marks(&self, book: &Book) -> Vec<Mark> {
        let icons = self.icons.iter().filter_map(|(at, icon, _)| Some(Mark { x: at.x, y: at.y, w: at.w, h: at.h, ground: false, coin: false, tag: book.icon(*icon)? }));
        let labels = self.labels.iter().flat_map(|l| l.items.iter().map(|(at, tag)| Mark { x: l.area.x + at.x, y: l.area.y + at.y, w: at.w, h: at.h, ground: true, coin: false, tag: tag.clone() }));
        let coins = self.coins.iter().map(|(at, tag, _)| Mark { x: at.x, y: at.y, w: at.w, h: at.h, ground: false, coin: true, tag: tag.clone() });
        icons.chain(labels).chain(coins).collect()
    }
}

/// Oyun öndeyken değerli unique'leri arar ve üstlerine saydam bir pencerede işaret koyar.
pub fn watch(handle: AppHandle) {
    let Some(window) = handle.get_webview_window("uniques") else { return };
    let Ok(hwnd) = window.hwnd().map(|h| h.0 as usize) else { return };
    game::hide_from_capture(hwnd as _);
    let _ = window.set_ignore_cursor_events(true);
    game::lower_priority();
    let folder: PathBuf = handle.state::<App>().settings_path.with_file_name("unique-icons");
    let cache = folder.with_file_name("unique-prices.json");
    let saved: Prices = fs::read(&cache).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
    let book = Arc::new(Mutex::new(Arc::new(Book::new(saved, &folder))));
    let busy = Arc::new(AtomicBool::new(false));
    let mut tried: Option<(String, u64)> = None;
    let mut store = Store::new(&handle.state::<App>().settings_path);
    let mut used_coins: Option<Arc<Coins>> = None;
    let mut watcher = Watcher::default();
    let mut used: Option<Arc<Book>> = None;
    let mut last: Option<Arc<Shot>> = None;
    let mut shown: Option<(Rect, Vec<Mark>)> = None;
    loop {
        std::thread::sleep(Duration::from_millis(if watcher.moving() { 90 } else { 200 }));
        let (enabled, coins_on, league, least) = {
            let app = handle.state::<App>();
            let settings = app.settings.lock().unwrap();
            (settings.unique_prices, settings.coin_prices, settings.league.clone(), settings.unique_least)
        };
        let view = if enabled || coins_on { game::view() } else { None };
        let Some(view) = view else {
            if shown.take().is_some() {
                game::hide(hwnd as _);
            }
            (watcher, last) = (Watcher::default(), None);
            continue;
        };
        let current = book.lock().unwrap().clone();
        let time = now();
        let fresh = current.prices.league == league && time.saturating_sub(current.prices.updated) < REFRESH;
        let waits = tried.as_ref().is_some_and(|(l, at)| *l == league && time.saturating_sub(*at) < RETRY);
        if enabled && !fresh && !waits && !busy.swap(true, Ordering::SeqCst) {
            tried = Some((league.clone(), time));
            let (book, busy, folder, cache, league) = (book.clone(), busy.clone(), folder.clone(), cache.clone(), league.clone());
            tauri::async_runtime::spawn(async move {
                if let Some(prices) = download(league).await {
                    let _ = serde_json::to_vec(&prices).map(|bytes| fs::write(&cache, bytes));
                    // Yerdekiler simgeler inmeden de işaretlenir.
                    *book.lock().unwrap() = Arc::new(Book::new(prices.clone(), &folder));
                    if download_icons(&prices, &folder).await {
                        *book.lock().unwrap() = Arc::new(Book::new(prices, &folder));
                    }
                }
                busy.store(false, Ordering::SeqCst);
            });
        }
        // Başka ligin ya da çok eski fiyat gösterilmez.
        let usable = enabled && current.prices.league == league && time.saturating_sub(current.prices.updated) < TOO_OLD;
        if !usable || used.as_ref().is_none_or(|u| !Arc::ptr_eq(u, &current)) {
            watcher = Watcher { coins: watcher.coins, coin_finder: watcher.coin_finder, ..Default::default() };
            used = Some(current.clone());
        }
        let coins = if coins_on { store.current(&league) } else { None };
        if coins.as_ref().map(Arc::as_ptr) != used_coins.as_ref().map(Arc::as_ptr) {
            (watcher.coins, watcher.coin_finder) = Default::default();
            used_coins = coins.clone();
        }
        let shot = handle.state::<App>().screen.lock().unwrap().clone();
        let take = |part: Rect| league::capture(Rect { x: view.rect.x + part.x, y: view.rect.y + part.y, ..part });
        match shot.filter(|s| last.as_ref().is_none_or(|l| !Arc::ptr_eq(l, s)) && (s.w, s.h) == (view.rect.w, view.rect.h)) {
            Some(shot) => {
                if usable {
                    watcher.look(&shot, &current, least as f64 / current.prices.exalted.max(1.0));
                }
                if let Some(coins) = &coins {
                    watcher.look_coins(&shot, coins);
                }
                last = Some(shot);
            }
            None if watcher.moving() => watcher.follow(view.rect, take),
            None => {}
        }
        watcher.check(take);
        let marks = watcher.marks(&current);
        if marks.is_empty() {
            if shown.take().is_some() {
                game::hide(hwnd as _);
            }
            continue;
        }
        if shown.as_ref().is_some_and(|(rect, old)| *rect == view.rect && *old == marks) {
            continue;
        }
        // Pencere yalnızca işaretlerin olduğu yeri kaplar; yazılar kutunun dışına taşabilir.
        let (side, above) = ((view.rect.h as f32 * 0.2) as i32, (view.rect.h as f32 * 0.03) as i32);
        let left = (marks.iter().map(|m| m.x).min().unwrap_or(0) - above).max(0);
        let top = (marks.iter().map(|m| m.y).min().unwrap_or(0) - above).max(0);
        let right = (marks.iter().map(|m| m.x + m.w).max().unwrap_or(0) + side).min(view.rect.w);
        let bottom = (marks.iter().map(|m| m.y + m.h).max().unwrap_or(0) + above).min(view.rect.h);
        let _ = window.set_size(PhysicalSize::new((right - left).max(1) as u32, (bottom - top).max(1) as u32));
        let _ = window.set_position(PhysicalPosition::new(view.rect.x + left, view.rect.y + top));
        let placed = marks.iter().map(|m| Mark { x: m.x - left, y: m.y - top, ..m.clone() }).collect();
        let _ = window.emit("uniques", Marks { marks: placed, font: view.rect.h as f64 * 0.0145 });
        if shown.is_none() {
            game::show_quietly(hwnd as _);
        }
        shown = Some((view.rect, marks));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{icons, labels::tests::{draw, STYLES}};
    use serde_json::json;

    fn book() -> Book {
        let items = [
            ("Headhunter", "Heavy Belt", 297.0), ("Bijouborne", "Heavy Belt", 0.01), ("Mageblood", "Utility Belt", 465.0),
            ("Temporalis", "Silk Robe", 2627.0), ("Kalandra's Touch", "Ring", 49.0), ("Grand Spectrum", "Ruby", 38.0), ("Grand Spectrum", "Sapphire", 13.0),
        ];
        let lines = items.map(|(name, base, value)| json!({ "name": name, "baseType": base, "icon": "x", "primaryValue": value, "listingCount": 40 }));
        let mut prices = Prices::default();
        prices.add(&json!({ "core": { "primary": "divine", "rates": { "exalted": 300.0 } }, "lines": lines })).unwrap();
        Book::new(prices, Path::new("yok"))
    }

    #[test]
    fn leaves_worn_items_out() {
        let at = |x, y, w, h| worn(Rect { x, y, w, h }, (2560, 1440));
        // Takılı göğüs zırhı ve kemer; envanterin en üst sırası, stash ve tribute (solda).
        assert!(at(2050, 400, 140, 210) && at(2050, 680, 140, 70));
        assert!(!at(1700, 784, 70, 70) && !at(2300, 784, 140, 210) && !at(300, 400, 140, 210));
    }

    #[test]
    fn drops_the_mark_when_the_item_is_gone() {
        let at = Rect { x: 100, y: 100, w: 70, h: 140 };
        let (shot, other) = (icons::tests::empty(400, 400, 5), crop(&icons::tests::empty(400, 400, 5), Rect { x: 0, y: 0, ..at }));
        let watcher = || Watcher { icons: vec![(at, 0, crop(&shot, at))], ..Default::default() };
        let left = |take: &dyn Fn(Rect) -> Option<Shot>| {
            let mut watcher = watcher();
            watcher.check(take);
            watcher.icons.len()
        };
        let tinted = |add: u8| move |mut s: Shot| {
            s.bgra.iter_mut().for_each(|v| *v = v.saturating_add(add));
            s
        };
        assert_eq!(left(&|part| Some(crop(&shot, part))), 1);
        // İmleç item'ın üstünde
        assert_eq!(left(&|part| Some(tinted(25)(crop(&shot, part)))), 1);
        // Envanter kapandı
        assert_eq!(left(&|_| Some(tinted(90)(crop(&other, Rect { x: 0, y: 0, ..at })))), 0);
        assert_eq!(left(&|_| None), 0);
    }

    #[test]
    fn knows_names_and_bases() {
        let book = book();
        let tag = |text: &str| book.text(text).map(|t| (t.name, t.divine, t.choices, t.more));
        assert_eq!(tag("Headhunter"), Some(("Headhunter".into(), 297.0, 1, false)));
        assert_eq!(tag("Heavy Belt"), Some(("Headhunter".into(), 297.0, 2, false)));
        assert_eq!(tag("Superior Silk Robe"), Some(("Temporalis".into(), 2627.0, 1, false)));
        assert_eq!(tag("Grand Spectrum"), Some(("Grand Spectrum".into(), 13.0, 1, true)));
        assert_eq!(tag("Ağır Kemer"), Some(("Headhunter".into(), 297.0, 2, false)));
        assert_eq!(tag("Üstün Ağır Kemer"), Some(("Headhunter".into(), 297.0, 2, false)));
        assert_eq!(tag("Ring"), Some(("Kalandra's Touch".into(), 49.0, 1, false)));
        assert_eq!(tag("Gold Ring"), None);
        assert_eq!(tag(""), None);
    }

    #[test]
    fn name_and_base_are_one_item() {
        let line = |text: &str, y: f32| Line { text: text.into(), y, ..Default::default() };
        let names = |lines: &[Line]| book().label(lines).into_iter().map(|(at, tag)| (at, tag.choices)).collect::<Vec<_>>();
        assert_eq!(names(&[line("Headhunter", 0.2), line("Heavy Belt", 0.6)]), [(0, 1)]);
        // Üst üste duran iki ayrı item
        assert_eq!(names(&[line("Heavy Belt", 0.2), line("Utility Belt", 0.6)]), [(0, 2), (1, 1)]);
    }

    #[test]
    fn accepts_only_game_icons() {
        assert_eq!(icon_file("https://web.poecdn.com/gen/image/Wz/79ac3ce7d3/Mageblood.png").as_deref(), Some("79ac3ce7d3-Mageblood.png"));
        assert_eq!(icon_file("https://example.com/gen/79ac3ce7d3/Mageblood.png"), None);
        assert_eq!(icon_file("https://web.poecdn.com/gen/..%5C/a.png"), None);
    }

    #[test]
    fn marks_ground_labels_in_every_style() {
        let book = book();
        let mut shot = icons::tests::empty(2560, 1440, 5);
        let texts: [&[&str]; 5] = [&["Silk Robe"], &["Heavy Belt"], &["Utility Belt"], &["Headhunter", "Heavy Belt"], &["Heavy Belt"]];
        let labels: Vec<_> = STYLES.iter().enumerate().map(|(i, s)| (texts[i], (200 + 350 * i as i32, 200 + 180 * i as i32), *s)).collect();
        let places = draw(&mut shot, &labels);
        let mut watcher = Watcher::default();
        let start = Instant::now();
        watcher.look(&shot, &book, 1.0);
        println!("etiketler {:?}", start.elapsed());
        let marks = watcher.marks(&book);
        let at = |i: usize| marks.iter().find(|m| (m.x - places[i].x).abs() < 30 && (m.y - places[i].y).abs() < 30).map(|m| (m.tag.name.as_str(), m.tag.choices));
        assert_eq!([0, 1, 2, 3, 4].map(at), [Some(("Temporalis", 1)), Some(("Headhunter", 2)), Some(("Mageblood", 1)), Some(("Headhunter", 1)), Some(("Headhunter", 2))], "{marks:?}");
        // Yürüyünce etiket kayar; yazı yeniden okunmadan izlenir.
        let mut next = icons::tests::empty(2560, 1440, 5);
        let moved: Vec<_> = labels.iter().map(|(t, (x, y), s)| (*t, (x + 48, y - 32), *s)).collect();
        draw(&mut next, &moved);
        watcher.follow(Rect { x: 0, y: 0, w: 2560, h: 1440 }, |part| Some(crop(&next, part)));
        let after = watcher.marks(&book);
        assert_eq!(after.len(), 5);
        assert!(marks.iter().zip(&after).all(|(a, b)| (b.x - a.x - 48).abs() <= 12 && (b.y - a.y + 32).abs() <= 12));
    }

    /// Gerçek simgelerle envanter: ICONS=<unique-icons klasörü> PRICES=<unique-prices.json> cargo test --release real_icons -- --ignored --nocapture
    #[test]
    #[ignore]
    fn finds_real_icons() {
        let folder = PathBuf::from(std::env::var("ICONS").unwrap());
        let prices: Prices = serde_json::from_slice(&fs::read(std::env::var("PRICES").unwrap()).unwrap()).unwrap();
        let start = Instant::now();
        let book = Book::new(prices, &folder);
        println!("{} simge, {:?}", book.icons.len(), start.elapsed());
        let valuable: Vec<usize> = (0..book.icons.len()).filter(|i| book.icon(*i).unwrap().divine >= 0.13).collect();
        println!("{} değerli simge", valuable.len());
        let cell = 70.2;
        let (mut right, mut wrong, mut missed) = (0, Vec::new(), Vec::new());
        let mut queue: Vec<usize> = (0..book.icons.len()).collect();
        while !queue.is_empty() {
            let mut shot = icons::tests::empty(2560, 1440, queue.len() as u32);
            let (mut x, mut y, mut row) = (103, 57, 0);
            let mut placed = Vec::new();
            while let Some(&i) = queue.last() {
                let (w, h) = ((book.icons[i].w as f32 * cell) as i32, (book.icons[i].h as f32 * cell) as i32);
                if x + w > 2500 {
                    (x, y, row) = (103, y + row + 11, 0);
                }
                if y + h > 1400 {
                    break;
                }
                queue.pop();
                let file = fs::read(folder.join(icon_file(&book.prices.items[book.owners[i][0]].icon).unwrap())).unwrap();
                let mut reader = png::Decoder::new(std::io::Cursor::new(file)).read_info().unwrap();
                let mut data = vec![0; reader.output_buffer_size().unwrap()];
                let info = reader.next_frame(&mut data).unwrap();
                data.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
                icons::tests::paste(&mut shot, &data, (info.width as usize, info.height as usize), (x, y), cell);
                placed.push((i, x, y));
                (x, row) = (x + w + 7, row.max(h));
            }
            let mut watcher = Watcher::default();
            watcher.look(&shot, &book, 0.13);
            let start = Instant::now();
            watcher.look(&shot, &book, 0.13);
            let full = start.elapsed();
            let start = Instant::now();
            watcher.look(&shot, &book, 0.13);
            println!("{} item: ilk bakış {full:?}, duran ekran {:?}", placed.len(), start.elapsed());
            let seen = watcher.finder.seen();
            for s in seen {
                match placed.iter().find(|p| (p.1 - s.area.x).abs() < 8 && (p.2 - s.area.y).abs() < 8) {
                    Some(p) if p.0 == s.icon => right += 1,
                    p => wrong.push((p.map(|p| book.icon(p.0).unwrap().name), book.icon(s.icon).unwrap().name, s.score)),
                }
            }
            for p in placed.iter().filter(|p| valuable.contains(&p.0)) {
                if !seen.iter().any(|s| s.icon == p.0 && (p.1 - s.area.x).abs() < 8) {
                    missed.push(book.icon(p.0).unwrap().name);
                }
            }
        }
        println!("doğru {right}, yanlış {wrong:?}, kaçan {missed:?}");
        assert!(wrong.is_empty() && missed.len() * 20 <= valuable.len());
    }

    /// Fiyatları ve simgeleri gerçekten indirir: OUT=<klasör> cargo test --release downloads_uniques -- --ignored --nocapture
    #[test]
    #[ignore]
    fn downloads_uniques() {
        let out = PathBuf::from(std::env::var("OUT").unwrap());
        tauri::async_runtime::block_on(async {
            let prices = download("Conquerors of Wraeclast".into()).await.unwrap();
            fs::write(out.join("unique-prices.json"), serde_json::to_vec(&prices).unwrap()).unwrap();
            download_icons(&prices, &out.join("unique-icons")).await;
            println!("{} item, {} simge", prices.items.len(), fs::read_dir(out.join("unique-icons")).unwrap().count());
        });
    }
}
