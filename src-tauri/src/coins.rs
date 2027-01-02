//! Para birimi, rün, essence, omen gibi item'ları simgesinden tanıyıp fiyatını verir. Fiyatlar ve simgeler poe.ninja'dan gelir.

use crate::{
    game::{self, Rect},
    icons::{Finder, Icon},
    league::{self, Shot},
    rewards::{crop, now, API, THIN, TYPES},
    uniques::{same_picture, Mark, Overlay, Tag},
    App,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};

/// Fiyatların yenilenme aralığı, başarısız denemeden sonraki bekleme ve en eski fiyat (saniye).
const REFRESH: u64 = 60 * 60;
const RETRY: u64 = 5 * 60;
const TOO_OLD: u64 = 24 * 60 * 60;
const ICONS: &str = "https://assets.poe.ninja/poe2/items/";

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Coin {
    name: String,
    icon: String,
    divine: f64,
    thin: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Prices {
    league: String,
    /// 1 divine kaç exalted eder.
    exalted: f64,
    updated: u64,
    items: Vec<Coin>,
}

impl Prices {
    fn add(&mut self, data: &Value) -> Option<()> {
        if data["core"]["primary"] != "divine" {
            return None;
        }
        self.exalted = data["core"]["rates"]["exalted"].as_f64().filter(|rate| *rate > 0.0)?;
        let lines: HashMap<&str, &Value> = data["lines"].as_array()?.iter().filter_map(|l| Some((l["id"].as_str()?, l))).collect();
        for item in data["items"].as_array()? {
            let (Some(id), Some(name), Some(icon)) = (item["id"].as_str(), item["name"].as_str(), item["image"].as_str()) else { continue };
            let Some(line) = lines.get(id) else { continue };
            let Some(divine) = line["primaryValue"].as_f64().filter(|v| *v > 0.0) else { continue };
            if self.items.iter().all(|c| c.name != name) {
                self.items.push(Coin { name: name.into(), icon: icon.into(), divine, thin: line["volumePrimaryValue"].as_f64().unwrap_or(0.0) < THIN });
            }
        }
        Some(())
    }
}

/// Simgenin diskteki adı. Yalnızca poe.ninja'nın simgeleri kabul edilir.
fn icon_file(url: &str) -> Option<String> {
    let name = url.strip_prefix(ICONS)?.replace('/', "-");
    (name.ends_with(".webp") && name.len() < 120 && !name.contains("..") && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))).then_some(name)
}

fn client() -> Option<reqwest::Client> {
    reqwest::Client::builder().user_agent("poe2-asistan").timeout(Duration::from_secs(20)).build().ok()
}

async fn download(league: String) -> Option<Prices> {
    let client = client()?;
    let mut prices = Prices { league, updated: now(), ..Default::default() };
    for kind in TYPES {
        let request = client.get(API).query(&[("league", prices.league.as_str()), ("type", kind)]);
        // Bir tür eksik kalırsa onun item'ları başka simgeye benzetilebilir; eski liste kalır.
        let response = request.send().await.ok()?.error_for_status().ok()?;
        prices.add(&response.json::<Value>().await.ok()?)?;
    }
    (!prices.items.is_empty()).then_some(prices)
}

/// Diskte olmayan simgeleri sırayla indirir; her simge bir kez iner.
async fn download_icons(prices: &Prices, folder: &Path) {
    let Some(client) = client() else { return };
    let _ = fs::create_dir_all(folder);
    let mut failed = 0;
    for coin in &prices.items {
        let Some(file) = icon_file(&coin.icon).map(|name| folder.join(name)).filter(|file| !file.exists()) else { continue };
        let bytes = match client.get(&coin.icon).send().await.and_then(|r| r.error_for_status()) {
            Ok(response) => response.bytes().await.ok(),
            Err(_) => None,
        };
        match bytes.filter(|b| b.len() < 1 << 20 && b.starts_with(b"RIFF")) {
            Some(bytes) => _ = fs::write(file, bytes),
            None => failed += 1,
        }
        // Bağlantı yoksa kalanı sonraki yenilemede denenir.
        if failed > 5 {
            return;
        }
    }
}

/// Fiyatlar ve onlara bağlı simgeler.
#[derive(Default)]
pub struct Coins {
    prices: Prices,
    pub icons: Vec<Icon>,
    /// Her simgenin item'ları.
    owners: Vec<Vec<usize>>,
}

impl Coins {
    fn new(prices: Prices, folder: &Path) -> Self {
        let mut files: HashMap<String, usize> = HashMap::new();
        let (mut icons, mut owners): (Vec<Icon>, Vec<Vec<usize>>) = Default::default();
        for (i, item) in prices.items.iter().enumerate() {
            let Some(file) = icon_file(&item.icon) else { continue };
            if let Some(at) = files.get(&file) {
                owners[*at].push(i);
                continue;
            }
            let Some(icon) = fs::read(folder.join(&file)).ok().and_then(|bytes| Icon::coin(&bytes)) else { continue };
            let at = icons.iter().position(|o| o.same(&icon)).unwrap_or_else(|| {
                icons.push(icon);
                owners.push(Vec::new());
                icons.len() - 1
            });
            owners[at].push(i);
            files.insert(file, at);
        }
        Self { icons, owners, prices }
    }

    /// Ekranda bulunan simgenin fiyatı (tek tanesinin). Aynı resimli item'lardan hangisi olduğu belli değilse boş.
    pub fn tag(&self, icon: usize, shot: &Shot, area: Rect) -> Option<Tag> {
        self.priced(icon, || numeral(shot, area))
    }

    fn priced(&self, icon: usize, numeral: impl Fn() -> usize) -> Option<Tag> {
        let items: Vec<&Coin> = self.owners[icon].iter().map(|i| &self.prices.items[*i]).collect();
        let base = items.iter().map(|c| c.name.trim_start_matches("Greater ").trim_start_matches("Perfect ")).next()?;
        let named = |prefix: &str| items.iter().find(|c| c.name.strip_prefix(prefix) == Some(base)).copied();
        let coin = if items.len() == 1 {
            items[0]
        } else if items.iter().all(|c| c.name.ends_with(base)) {
            // Greater ve Perfect'in resmi aynıdır; oyun köşesine II ve III yazar.
            match numeral() {
                0 | 1 => named("")?,
                2 => named("Greater ")?,
                3 => named("Perfect ")?,
                _ => return None,
            }
        } else {
            let (low, high) = (items.iter().min_by(|a, b| a.divine.total_cmp(&b.divine))?, items.iter().max_by(|a, b| a.divine.total_cmp(&b.divine))?);
            if high.divine > low.divine * 1.5 {
                return None;
            }
            low
        };
        Some(Tag { name: coin.name.clone(), divine: coin.divine, exalted: coin.divine * self.prices.exalted, more: false, thin: coin.thin, choices: 1 })
    }
}

/// Karenin sağ altındaki Roma rakamının çizgi sayısı; yazı yoksa 0.
fn numeral(shot: &Shot, area: Rect) -> usize {
    let cell = area.w as f32;
    let at = |from: i32, part: f32| (from as f32 + cell * part).round() as i32;
    let (ys, height) = (at(area.y, 0.655)..at(area.y, 0.90), cell * 0.13);
    let white = |x: i32, y: i32| {
        let inside = (0..shot.w).contains(&x) && (0..shot.h).contains(&y);
        inside && shot.bgra[((y * shot.w + x) * 4) as usize..][..3].iter().all(|c| *c >= 175)
    };
    let bars: Vec<bool> = (at(area.x, 0.62)..at(area.x, 0.96)).map(|x| ys.clone().filter(|y| white(x, *y)).count() as f32 >= height).collect();
    bars.iter().enumerate().filter(|(i, bar)| **bar && (*i == 0 || !bars[i - 1])).count()
}

/// Fiyat listesini arka planda yenileyip hazır tutar.
pub struct Store {
    book: Arc<Mutex<Arc<Coins>>>,
    busy: Arc<AtomicBool>,
    tried: Option<(String, u64)>,
    folder: PathBuf,
    cache: PathBuf,
}

impl Store {
    /// `settings`: ayar dosyası; liste ve simgeler onun yanında durur.
    pub fn new(settings: &Path) -> Self {
        let (folder, cache) = (settings.with_file_name("coin-icons"), settings.with_file_name("coin-prices.json"));
        let saved = fs::read(&cache).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        Self { book: Arc::new(Mutex::new(Arc::new(Coins::new(saved, &folder)))), busy: Default::default(), tried: None, folder, cache }
    }

    /// Ligin kullanılabilir listesi; eskidiyse yenilemeyi başlatır.
    pub fn current(&mut self, league: &str) -> Option<Arc<Coins>> {
        let book = self.book.lock().unwrap().clone();
        let (time, same) = (now(), book.prices.league == league);
        let age = time.saturating_sub(book.prices.updated);
        let waits = self.tried.as_ref().is_some_and(|(l, at)| l == league && time.saturating_sub(*at) < RETRY);
        if !(same && age < REFRESH) && !waits && !self.busy.swap(true, Ordering::SeqCst) {
            self.tried = Some((league.into(), time));
            let (book, busy, folder, cache, league) = (self.book.clone(), self.busy.clone(), self.folder.clone(), self.cache.clone(), league.to_owned());
            tauri::async_runtime::spawn(async move {
                if let Some(prices) = download(league).await {
                    let _ = serde_json::to_vec(&prices).map(|bytes| fs::write(&cache, bytes));
                    download_icons(&prices, &folder).await;
                    *book.lock().unwrap() = Arc::new(Coins::new(prices, &folder));
                }
                busy.store(false, Ordering::SeqCst);
            });
        }
        (same && age < TOO_OLD && !book.icons.is_empty()).then_some(book)
    }
}

/// İkisini de kaplayan alan.
fn around(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect { x, y, w: (a.x + a.w).max(b.x + b.w) - x, h: (a.y + a.h).max(b.y + b.h) - y }
}

/// Envanter, stash ve takas ızgaralarının hepsinden geçen ince şeridin yeri (oyun yüksekliğine oranı) ve kalınlığı (piksel).
const STRIP: f32 = 0.66;
const THICK: i32 = 4;
/// Yan yana bu kadar kare birden değişip durduysa panel açılmıştır.
const OPENED: usize = 5;
/// İki tam bakış arasındaki en kısa süre.
const REST: Duration = Duration::from_millis(400);

/// Ekrandan geçen ince şeride bakarak bir panelin açıldığını, ekranın tamamı alınmadan anlar.
#[derive(Default)]
struct Strip {
    /// Son tam bakıştaki ve bir önceki şerit; her karenin piksel parlaklıkları.
    base: Vec<Vec<u8>>,
    last: Vec<Vec<u8>>,
}

impl Strip {
    fn changed(&mut self, shot: &Shot, screen: i32) -> bool {
        let block = (screen as f32 * 0.04875) as usize;
        let pixels: Vec<u8> = shot.bgra.chunks_exact(4).map(|p| ((p[0] as u16 + 2 * p[1] as u16 + p[2] as u16) / 4) as u8).collect();
        let now: Vec<Vec<u8>> = (0..shot.w as usize / block.max(1))
            .map(|b| (0..shot.h as usize).flat_map(|y| pixels[y * shot.w as usize + b * block..][..block].iter().copied()).collect())
            .collect();
        if self.base.len() != now.len() {
            (self.base, self.last) = (now.clone(), now);
            return true;
        }
        let differs = |a: &[u8], b: &[u8], most: f32| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b) as f32).sum::<f32>() > most * a.len() as f32;
        let (mut row, mut longest) = (0, 0);
        for (i, now) in now.iter().enumerate() {
            row = if !differs(now, &self.last[i], 2.0) && differs(now, &self.base[i], 5.0) { row + 1 } else { 0 };
            longest = longest.max(row);
        }
        self.last = now;
        longest >= OPENED
    }

    fn done(&mut self) {
        self.base.clone_from(&self.last);
    }
}

/// Ekranda fiyatı yazılan item'lar: yeri, fiyatı ve o andaki görüntüsü.
type Shown = Vec<(Rect, Tag, Shot)>;

fn priced(finder: &Finder, shot: &Shot, coins: &Coins) -> Shown {
    finder.seen().iter().filter_map(|s| Some((s.area, coins.tag(s.icon, shot, s.area)?, crop(shot, s.area)))).collect()
}

/// Şu anda yerinde duran item'ların fiyatları. Panel kapanınca ya da üstüne pencere gelince kalkar, açılınca geri gelir.
fn marks(shown: &Shown, take: impl Fn(Rect) -> Option<Shot>) -> Vec<Mark> {
    // Stash'te yüzlerce olabilir; hepsini kaplayan yer bir kez alınır.
    let Some(all) = shown.iter().map(|c| c.0).reduce(around) else { return Vec::new() };
    let Some(now) = take(all) else { return Vec::new() };
    let here = shown.iter().filter(|(area, _, old)| same_picture(old, &crop(&now, Rect { x: area.x - all.x, y: area.y - all.y, ..*area })));
    here.map(|(at, tag, _)| Mark { x: at.x, y: at.y, w: at.w, h: at.h, ground: false, coin: true, tag: tag.clone() }).collect()
}

/// Oyun öndeyken para birimlerini arar. Panel açılır açılmaz bakar; ortak ekran görüntüsü yalnızca arada kaçanlar içindir.
pub fn watch(handle: AppHandle, overlay: Arc<Mutex<Overlay>>) {
    game::lower_priority();
    let mut store = Store::new(&handle.state::<App>().settings_path);
    let mut used: Option<Arc<Coins>> = None;
    let (mut finder, mut strip, mut shown) = (Finder::default(), Strip::default(), Shown::new());
    let mut last: Option<Arc<Shot>> = None;
    let mut looked = Instant::now();
    let mut screen = Rect { x: 0, y: 0, w: 0, h: 0 };
    let mut turn = 0u32;
    loop {
        std::thread::sleep(Duration::from_millis(if used.is_some() { 100 } else { 400 }));
        let (enabled, league) = {
            let app = handle.state::<App>();
            let settings = app.settings.lock().unwrap();
            (settings.coin_prices, settings.league.clone())
        };
        let view = if enabled { game::view() } else { None };
        let coins = if view.is_some() { store.current(&league) } else { None };
        let (Some(view), Some(coins)) = (view, coins) else {
            if used.take().is_some() {
                overlay.lock().unwrap().set_coins(screen, Vec::new());
                (strip, shown, last) = Default::default();
                // Hatırlananlar oyundan çıkıp dönünce de geçerlidir.
                finder.forget_screen();
            }
            continue;
        };
        screen = view.rect;
        if !used.as_ref().is_some_and(|u| Arc::ptr_eq(u, &coins)) {
            finder.forget_screen();
            if used.is_some() {
                // Liste yenilendi; simgelerin sırası değişmiş olabilir.
                finder.reset();
            }
            shown.clear();
            used = Some(coins.clone());
        }
        let take = |part: Rect| league::capture(Rect { x: screen.x + part.x, y: screen.y + part.y, ..part });
        let whole = Rect { x: 0, y: 0, ..screen };
        let opened = take(Rect { y: (screen.h as f32 * STRIP) as i32, h: THICK, ..whole }).is_some_and(|s| strip.changed(&s, screen.h));
        let current = || handle.state::<App>().screen.lock().unwrap().clone();
        if opened && looked.elapsed() > REST {
            if let Some(first) = take(whole) {
                finder.settle(&first, &coins.icons);
                shown = priced(&finder, &first, &coins);
                // Daha önce görülenlerin fiyatı aramayı beklemez.
                overlay.lock().unwrap().set_coins(screen, marks(&shown, take));
                std::thread::sleep(Duration::from_millis(40));
                if let Some(second) = take(whole) {
                    finder.scan_all(&second, &coins.icons);
                    shown = priced(&finder, &second, &coins);
                }
            }
            strip.done();
            // Arama sürerken alınmış ortak görüntü eskidir.
            (last, looked) = (current(), Instant::now());
        } else if let Some(shot) = current().filter(|s| last.as_ref().is_none_or(|l| !Arc::ptr_eq(l, s)) && (s.w, s.h) == (screen.w, screen.h)) {
            finder.scan_all(&shot, &coins.icons);
            shown = priced(&finder, &shot, &coins);
            (last, looked) = (Some(shot), Instant::now());
        } else {
            turn = turn.wrapping_add(1);
            if turn % 2 == 1 {
                continue;
            }
        }
        overlay.lock().unwrap().set_coins(screen, marks(&shown, take));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::{tests as draw, webp};
    use serde_json::json;

    fn book(items: &[(&str, f64)]) -> Coins {
        let mut prices = Prices::default();
        let list: Vec<_> = items.iter().map(|(name, _)| json!({ "id": name, "name": name, "image": "x" })).collect();
        let lines: Vec<_> = items.iter().map(|(name, value)| json!({ "id": name, "primaryValue": value, "volumePrimaryValue": 9.0 })).collect();
        prices.add(&json!({ "core": { "primary": "divine", "rates": { "exalted": 300.0 } }, "items": list, "lines": lines })).unwrap();
        Coins { owners: vec![(0..items.len()).collect()], prices, icons: Vec::new() }
    }

    #[test]
    fn tells_same_pictures_apart() {
        let orbs = book(&[("Greater Exalted Orb", 0.02), ("Exalted Orb", 0.003), ("Perfect Exalted Orb", 2.9)]);
        let name = |n: usize| orbs.priced(0, || n).map(|t| t.name);
        assert_eq!([0, 1, 2, 3].map(name), ["Exalted Orb", "Exalted Orb", "Greater Exalted Orb", "Perfect Exalted Orb"].map(|n| Some(n.into())));
        assert_eq!(name(4), None);
        // Seviyesi resminden anlaşılmayan gem'lerde yanlış fiyat yazılmaz; fiyatlar yakınsa ucuzu yazılır.
        assert_eq!(book(&[("Uncut Skill Gem (Level 12)", 0.01), ("Uncut Skill Gem (Level 19)", 0.5)]).priced(0, || 0), None);
        assert_eq!(book(&[("A", 0.012), ("B", 0.01)]).priced(0, || 0).map(|t| t.name), Some("B".into()));
    }

    /// Ekrana bakmanın süresi: cargo test --release times_captures -- --ignored --nocapture
    #[test]
    #[ignore]
    fn times_captures() {
        for (name, area) in [("şerit", Rect { x: 0, y: 950, w: 2560, h: THICK }), ("envanter", Rect { x: 1690, y: 780, w: 850, h: 360 }), ("tam", Rect { x: 0, y: 0, w: 2560, h: 1440 })] {
            let mut times: Vec<Duration> = (0..15).map(|_| {
                std::thread::sleep(Duration::from_millis(60));
                let start = Instant::now();
                let _ = league::capture(area);
                start.elapsed()
            }).collect();
            times.sort();
            println!("{name}: orta {:?}, en çok {:?}", times[7], times[14]);
        }
    }

    #[test]
    fn notices_an_opened_panel() {
        let world = |seed: u32| crop(&draw::empty(2560, 200, seed), Rect { x: 0, y: 0, w: 2560, h: THICK });
        let with_panel = |mut s: Shot| {
            for y in 0..THICK {
                for x in 1700..2540 {
                    s.bgra[((y * 2560 + x) * 4) as usize..][..3].fill(if x % 70 < 3 { 90 } else { 8 });
                }
            }
            s
        };
        let mut strip = Strip::default();
        assert!(strip.changed(&world(1), 1440));
        strip.done();
        assert!(!strip.changed(&world(1), 1440));
        // Açılırken değil, durunca bakılır; bakıldıktan sonra yinelenmez.
        assert!(!strip.changed(&with_panel(world(1)), 1440));
        assert!(strip.changed(&with_panel(world(1)), 1440));
        strip.done();
        assert!(!strip.changed(&with_panel(world(1)), 1440));
    }

    #[test]
    fn accepts_only_known_icons() {
        assert_eq!(icon_file("https://assets.poe.ninja/poe2/items/stackablecurrency/a.webp").as_deref(), Some("stackablecurrency-a.webp"));
        assert_eq!(icon_file("https://example.com/a.webp"), None);
        assert_eq!(icon_file("https://assets.poe.ninja/poe2/items/..%5Ca.webp"), None);
    }

    fn load() -> (Coins, PathBuf) {
        let folder = PathBuf::from(std::env::var("COINS").unwrap());
        let mut prices = Prices::default();
        for kind in TYPES {
            prices.add(&serde_json::from_slice(&fs::read(folder.join(format!("{kind}.json"))).unwrap()).unwrap()).unwrap();
        }
        (Coins::new(prices, &folder.join("ic")), folder.join("ic"))
    }

    /// Gerçek ekran görüntüsü: COINS=<klasör> SHOT=<png> cargo test --release reads_a_real_shot -- --ignored --nocapture
    #[test]
    #[ignore]
    fn reads_a_real_shot() {
        let (coins, _) = load();
        let mut reader = png::Decoder::new(std::io::Cursor::new(fs::read(std::env::var("SHOT").unwrap()).unwrap())).read_info().unwrap();
        let mut data = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut data).unwrap();
        let bytes = info.color_type.samples();
        let mut shot = draw::empty(2560, 1440, 3);
        let (left, top) = if info.width < 1000 { (1500, 300) } else { (0, 0) };
        for y in 0..info.height as usize {
            for x in 0..info.width as usize {
                let p = &data[(y * info.width as usize + x) * bytes..][..3];
                shot.bgra[((y + top) * 2560 + x + left) * 4..][..3].copy_from_slice(&[p[2], p[1], p[0]]);
            }
        }
        let mut finder = Finder::default();
        finder.scan_all(&shot, &coins.icons);
        let start = Instant::now();
        finder.scan_all(&shot, &coins.icons);
        println!("bakış {:?}", start.elapsed());
        // Panel kapanıp yeniden açılınca aramadan bilinir.
        let before = finder.seen().len();
        finder.settle(&draw::empty(2560, 1440, 9), &coins.icons);
        assert_eq!(finder.seen().len(), 0);
        let start = Instant::now();
        assert_eq!(finder.settle(&shot, &coins.icons).len(), before);
        println!("hatırlama {:?}", start.elapsed());
        let start = Instant::now();
        assert_eq!(finder.scan_all(&shot, &coins.icons).len(), before);
        println!("yeniden bakış {:?}", start.elapsed());
        for s in finder.seen() {
            println!("{:?} {:.3} rakam {} -> {:?}", (s.area.x - left as i32, s.area.y - top as i32, s.area.w), s.score, numeral(&shot, s.area), coins.tag(s.icon, &shot, s.area).map(|t| (t.name, t.exalted)));
        }
    }

    /// Bütün gerçek simgeler, sayı ve rakam yazısıyla: COINS=<klasör> cargo test --release finds_real_coins -- --ignored --nocapture
    #[test]
    #[ignore]
    fn finds_real_coins() {
        let (coins, folder) = load();
        let (sw, sh) = if std::env::var("SMALL").is_ok() { (1920, 1080) } else { (2560, 1440) };
        let cell = sh as f32 * 70.2 / 1440.0;
        let (mut right, mut wrong, mut missed) = (0, Vec::new(), Vec::new());
        let mut queue: Vec<usize> = (0..coins.icons.len()).collect();
        println!("{} simge", queue.len());
        while !queue.is_empty() {
            let mut shot = draw::empty(sw, sh, queue.len() as u32);
            let mut placed = Vec::new();
            let (mut x, mut y, mut row) = (103, 57, 0);
            while let Some(&i) = queue.last() {
                let (w, h) = ((coins.icons[i].w as f32 * cell) as i32, (coins.icons[i].h as f32 * cell) as i32);
                if x + w > 1300 {
                    (x, y, row) = (103, y + row, 0);
                }
                if y + h > sh - 140 {
                    break;
                }
                queue.pop();
                let file = fs::read(folder.join(icon_file(&coins.prices.items[coins.owners[i][0]].icon).unwrap())).unwrap();
                let (data, iw, ih) = webp(&file).unwrap();
                // Karenin koyu zemini, simge, üst köşede sayı.
                for py in y..y + h {
                    for px in x..x + w {
                        shot.bgra[((py * sw + px) * 4) as usize..][..3].copy_from_slice(&[24, 4, 4]);
                    }
                }
                draw::paste_scaled(&mut shot, &data, (iw, ih), (x, y), cell * coins.icons[i].w as f32 / iw as f32);
                for (from, to) in [(0.10, 0.15), (0.20, 0.25), (0.30, 0.35)] {
                    for py in y + (cell * 0.1) as i32..y + (cell * 0.29) as i32 {
                        for px in x + (cell * from) as i32..x + (cell * to) as i32 {
                            shot.bgra[((py * sw + px) * 4) as usize..][..3].fill(255);
                        }
                    }
                }
                placed.push((i, x, y));
                (x, row) = (x + w, row.max(h));
            }
            let mut finder = Finder::default();
            finder.scan_all(&shot, &coins.icons);
            let start = Instant::now();
            finder.scan_all(&shot, &coins.icons);
            let full = start.elapsed();
            let start = Instant::now();
            finder.scan_all(&shot, &coins.icons);
            println!("{} item: ilk bakış {full:?}, duran ekran {:?}", placed.len(), start.elapsed());
            let name = |i: usize| coins.prices.items[coins.owners[i][0]].name.clone();
            let near = |p: &(usize, i32, i32), a: &Rect| (p.1 - a.x).abs() < 8 && (p.2 - a.y).abs() < 8;
            for s in finder.seen() {
                match placed.iter().find(|p| near(p, &s.area)) {
                    Some(p) if p.0 == s.icon => right += 1,
                    p => wrong.push((p.map(|p| name(p.0)), name(s.icon), s.score)),
                }
            }
            missed.extend(placed.iter().filter(|p| !finder.seen().iter().any(|s| near(p, &s.area))).map(|p| name(p.0)));
        }
        println!("doğru {right}, yanlış {wrong:?}, kaçan {missed:?}");
        assert!(wrong.len() * 100 <= coins.icons.len() && missed.len() * 20 <= coins.icons.len());
    }

    /// Fiyatları ve simgeleri gerçekten indirir: OUT=<klasör> cargo test --release downloads_coins -- --ignored --nocapture
    #[test]
    #[ignore]
    fn downloads_coins() {
        let out = PathBuf::from(std::env::var("OUT").unwrap());
        tauri::async_runtime::block_on(async {
            let prices = download("Conquerors of Wraeclast".into()).await.unwrap();
            download_icons(&prices, &out).await;
            let coins = Coins::new(prices, &out);
            println!("{} item, {} simge", coins.prices.items.len(), coins.icons.len());
        });
    }
}
