//! Expedition rotası: Tab haritasında fareyle istenmeyen yerler çıkarılır; kalan remnant'lar için patlayıcıların sırasını haritanın üstüne çizer.
//! Yalnızca ekrana bakar; oyuna tuş göndermez, oyunun belleğini okumaz.

use crate::{
    game,
    league::{self, Shot},
    mapicons::{self, Kind, Survey},
    rewards,
    route::Input,
    runes::{self, Inspected},
    settings::Settings,
    walls::{self, Walls},
    App,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    sync::{atomic::Ordering, mpsc::{Receiver, RecvTimeoutError}},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};

/// Harita eğik çizilir: yukarı-aşağı mesafeler, sağa-sola olanların bu kadarı görünür.
const TILT: f64 = 0.8;
/// İki patlayıcı arasındaki en uzun mesafe ve patlama yarıçapı, artış yokken haritadaki piksel olarak (1440 yüksekliğindeki ekranda).
/// Oyunda ölçüldü: en uzağa konan patlayıcı 149, yerdeki yeşil çember 48,5 (47,5–48,9).
const REACH: f64 = 149.0;
const RADIUS: f64 = 48.0;
/// Haritadaki işaretler bu yükseklikteki ekranın pikselleriyle ölçülür.
const SCREEN: f32 = 1440.0;
/// Patlayıcı sayısının yazdığı kutunun içi, geri alma okuna göre (sol, üst, sağ, alt).
const COUNTER: [f32; 4] = [-78.0, -16.0, -29.0, 17.0];
/// Bundan dar yazı tek rakamdır.
const DIGIT: f32 = 13.0;
/// Tab haritası kapalıyken sağ üstte küçük harita durur. Uzaktaki işaretler onun kenarına yapışıp kayar; bu köşeye bakılmaz.
const MINIMAP: f32 = 384.0;
/// Karakterin haritadaki yeri: ekranın ortası, üstten bu kadar aşağıda.
const PLAYER: f32 = 700.0;
/// Paneli açılan taş, karaktere en çok bu kadar uzaktadır (harita pikseli).
const BESIDE: f32 = 45.0;
/// Panel açılmadan önceki bu süre içinde görülen yerlere bakılır; olmadıysa kapandıktan sonraki bu süre içinde.
const BEFORE: Duration = Duration::from_secs(3);
const AFTER: Duration = Duration::from_secs(10);
/// Harita bu kadar süre görülmezse seçimler unutulur.
const FORGET: Duration = Duration::from_secs(30 * 60);
/// Bütün ekran bu aralıkla, izlemeyi bekletmeden arka planda taranır.
const FULL: Duration = Duration::from_millis(1200);
/// Harita tamamen okunduktan sonraki aralık.
const FULL_READ: Duration = Duration::from_secs(8);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// Haritayı okumaya baştan başlar.
    Start,
    Stop,
    Mark,
    Route,
    /// Detonatörün yerini fareyle değiştirir.
    Detonator,
    /// Seçimleri, detonatörü ve rotayı siler; okunan harita kalır.
    Reset,
}

/// Ana penceredeki Expedition sekmesinin gösterdiği durum.
#[derive(Clone, Default, Serialize, PartialEq)]
pub struct Status {
    active: bool,
    /// Harita şu an ekranda ve tanınıyor.
    visible: bool,
    percent: u32,
    remnants: usize,
    flags: usize,
    chests: usize,
    /// Kullanıcının istemedikleri.
    skipped: usize,
    /// Rünleri okunan taşlar.
    stones: usize,
    /// Rotadaki patlayıcı sayısı; rota yoksa 0.
    route: usize,
    /// Ekranda okunan patlayıcı sayısı; henüz okunmadıysa 0.
    count: usize,
}

#[derive(Clone, Serialize, PartialEq)]
struct Mark {
    x: f32,
    y: f32,
    /// Patlayıcı yetmediği için rotanın dışında kaldı.
    out: bool,
    /// Kullanıcı istemiyor.
    skipped: bool,
    /// Rünleri okundu.
    read: bool,
    /// Seçilecek ödül ve sonrakilere geçireceği rün.
    pick: Option<(String, Option<String>)>,
}

/// Haritanın üstündeki çizim. Yerlere `offset` eklenince pencerenin pikseli çıkar; harita kayınca yalnızca o değişir.
#[derive(Clone, Default, Serialize, PartialEq)]
struct Drawing {
    scale: f32,
    offset: (f32, f32),
    marks: Vec<Mark>,
    start: Option<(f32, f32)>,
    route: Vec<(f32, f32)>,
    path: Vec<(f32, f32)>,
    risky: Vec<usize>,
    note: Option<Note>,
}

#[derive(Clone, Serialize, PartialEq)]
struct Note {
    id: u32,
    key: &'static str,
    vars: Value,
}

/// Arka planda yapılan taramanın sonucu.
struct Scan {
    /// Hangi harita için başlatıldığı; bu arada baştan başlandıysa atılır.
    map: u32,
    icons: Vec<mapicons::Icon>,
    lines: Vec<(f32, f32)>,
    count: Option<usize>,
}

/// Hesaplanmış rota; yerler `Survey`'in ilk görüntüsüne göredir.
struct Planned {
    points: Vec<(f32, f32)>,
    /// Duvarların etrafından dolaşan yol.
    path: Vec<(f32, f32)>,
    risky: Vec<usize>,
    out: Vec<(f32, f32)>,
    /// Rünleri okunan taşların yeri ve seçilecek ödülü.
    picks: Vec<((f32, f32), (String, Option<String>))>,
}

#[derive(Default)]
struct Plan {
    survey: Survey,
    walls: Walls,
    route: Option<Planned>,
    /// Detonatörün yeri; bu haritada bir kez gösterilir.
    start: Option<(f32, f32)>,
    /// Bu haritada görülen en büyük patlayıcı sayısı; patlayıcılar konuldukça ekrandaki sayı düşer.
    total: usize,
    /// Son rotanın hesaplandığı ayarlar.
    used: Option<[u32; 4]>,
    /// Ekranda son okunan sayı.
    last: Option<usize>,
    /// Harita eskisiyle eşleşmedi; hemen ardından ikinci basış yeni haritayı başlatır.
    unmatched: Option<Instant>,
    /// "Harita okundu" yazıldı.
    read: bool,
    /// Karakterin son saniyelerde haritada bulunduğu yerler.
    trail: Vec<(Instant, (f32, f32))>,
    /// Son açılan panel ve ait olduğu taş; taş bulunamadıysa ve bu söylendiyse `lost`.
    panel: Option<Instant>,
    beside: Option<usize>,
    lost: bool,
}

impl Plan {
    /// Paneli açılan taşı haritada bulur ve rünlerini ona yazar. Bildirim ve rotanın yenilenmesi gerekip gerekmediği döner.
    fn inspect(&mut self, seen: &Inspected, here: Option<(f32, f32)>) -> (Option<&'static str>, bool) {
        if seen.stone.choices.is_empty() {
            return (None, false);
        }
        if self.panel != Some(seen.since) {
            (self.panel, self.beside, self.lost) = (Some(seen.since), None, false);
        }
        let first = self.beside.is_none();
        if first {
            let recent = self.trail.iter().filter(|(at, _)| *at <= seen.since && seen.since.duration_since(*at) <= BEFORE).map(|(_, p)| *p);
            let after = here.filter(|_| seen.closed.is_some_and(|c| c.elapsed() <= AFTER));
            let near = |places: &mut dyn Iterator<Item = (f32, f32)>| {
                let mut all: Vec<_> = places.flat_map(|p| self.survey.remnants_near(p, BESIDE)).collect();
                all.sort_by(|a, b| a.1.total_cmp(&b.1));
                // Yan yana iki taşta en yakını başka ödüllerle okunmuşsa panel ötekinindir.
                let fits = |n: &&(usize, f32)| self.survey.places[n.0].stone.as_ref().is_none_or(|s| s.fits(&seen.stone));
                all.iter().find(fits).or(all.first()).map(|n| n.0)
            };
            let found = near(&mut recent.into_iter()).or_else(|| near(&mut after.into_iter()));
            self.beside = found;
        }
        let Some(place) = self.beside.and_then(|i| self.survey.places.get_mut(i)) else {
            let late = seen.closed.is_some_and(|c| c.elapsed() > AFTER) && !self.lost;
            self.lost |= late;
            return (late.then_some("routeStoneLost"), false);
        };
        if place.stone.as_ref() == Some(&seen.stone) {
            return (None, false);
        }
        let before = place.stone.replace(seen.stone.clone());
        // Fiyatlar tek tek geldikçe rota boşuna yeniden hesaplanmasın.
        let same = before.is_some_and(|b| b.worth() == seen.stone.worth() && b.pick(|_| true) == seen.stone.pick(|_| true) && b.pick(|_| false) == seen.stone.pick(|_| false));
        (first.then_some("routeStone"), !same && self.route.is_some())
    }

    fn stones(&self) -> usize {
        self.survey.places.iter().filter(|p| p.stone.is_some()).count()
    }

    fn drawing(&self, scale: f32, note: Option<Note>) -> Drawing {
        let on_screen = |(x, y): (f32, f32)| (x * scale, y * scale);
        let out = |at: (f32, f32)| self.route.as_ref().is_some_and(|r| r.out.contains(&at));
        Drawing {
            scale,
            offset: on_screen(self.survey.offset),
            marks: self.survey.wanted(true).chain(self.survey.skipped()).map(|p| {
                let (x, y) = on_screen((p.icon.x, p.icon.y));
                let at = (p.icon.x, p.icon.y);
                let pick = self.route.as_ref().and_then(|r| r.picks.iter().find(|(place, _)| *place == at)).map(|(_, pick)| pick.clone());
                Mark { x, y, out: out(at), skipped: p.skipped, read: p.stone.is_some(), pick }
            }).collect(),
            start: self.start.map(on_screen),
            route: self.route.iter().flat_map(|r| &r.points).map(|p| on_screen(*p)).collect(),
            path: self.route.iter().flat_map(|r| &r.path).map(|p| on_screen(*p)).collect(),
            risky: self.route.as_ref().map(|r| r.risky.clone()).unwrap_or_default(),
            note,
        }
    }

    /// Rotayı ayarlardaki değerlerle hesaplar; ekrana yazılacak bildirimi döndürür.
    fn draw_route(&mut self, start: (f32, f32), settings: &Settings) -> (&'static str, Value) {
        self.used = Some(numbers(settings));
        match self.count(settings.route_count as usize) {
            Ok(count) => {
                let more = |percent: u32| 1.0 + percent as f64 / 100.0;
                self.solve(start, REACH * settings.route_reach as f64 / 100.0 * more(settings.route_bonus), RADIUS * more(settings.route_radius_bonus), count)
            }
            Err(why) => (why, Value::Null),
        }
    }

    fn reset(&mut self) {
        self.survey.keep_all();
        (self.route, self.start, self.total, self.last) = (None, None, 0, None);
    }

    /// Bir sayıya ancak art arda iki kez okununca güvenilir.
    fn saw_count(&mut self, seen: Option<usize>) {
        if seen.is_some() {
            if seen == self.last {
                self.total = self.total.max(seen.unwrap_or(0));
            }
            self.last = seen;
        }
    }

    /// Rotada kullanılacak patlayıcı sayısı ya da neden bilinmediği. `fallback`: ayarlardaki sayı, yoksa 0.
    fn count(&self, fallback: usize) -> Result<usize, &'static str> {
        match (self.total.max(self.last.unwrap_or(0)), self.last) {
            (0, Some(_)) => Err("routeNoneLeft"),
            (0, None) if fallback == 0 => Err("routeNoCount"),
            (0, None) => Ok(fallback),
            (count, _) => Ok(count),
        }
    }

    fn solve(&mut self, start: (f32, f32), range: f64, radius: f64, count: usize) -> (&'static str, Value) {
        let flat = |(x, y): (f32, f32)| (x as f64, y as f64 / TILT);
        let at = |p: &mapicons::Place| (p.icon.x, p.icon.y);
        let wanted: Vec<_> = self.survey.wanted(true).map(at).collect();
        let stones: Vec<_> = self.survey.wanted(true).map(|p| p.stone.clone()).collect();
        let known: Vec<_> = self.survey.places.iter().map(|p| flat(at(p))).chain([flat(start)]).collect();
        let found = Input {
            start: flat(start),
            range,
            radius,
            count,
            targets: wanted.iter().map(|p| (flat(*p), true)).collect(),
            worth: if stones.iter().any(Option::is_some) { stones.iter().map(|s| s.as_ref().map_or(UNREAD, |s| s.worth())).collect() } else { vec![] },
            bonus: self.survey.wanted(false).map(|p| flat(at(p))).collect(),
            avoid: self.survey.skipped().filter(|p| p.icon.kind == Kind::Remnant).map(|p| flat(at(p))).collect(),
            walls: self.walls.grid(&known),
        }
        .solve();
        let vars = json!({ "n": found.points.len(), "c": count, "out": found.left_out.len(), "risky": found.risky.len() });
        let key = match (found.left_out.is_empty(), found.risky.is_empty()) {
            (false, _) => "routeLeftOut",
            (_, false) => "routeRisky",
            _ => "routeReady",
        };
        let on_map = |p: &(f64, f64)| (p.0 as f32, (p.1 * TILT) as f32);
        self.route = Some(Planned {
            points: found.points.iter().map(on_map).collect(),
            path: found.path.iter().map(on_map).collect(),
            risky: found.risky,
            out: found.left_out.iter().map(|i| wanted[*i]).collect(),
            picks: picks(&stones, &found.hits).into_iter().map(|(i, pick)| (wanted[i], pick)).collect(),
        });
        (key, vars)
    }
}

/// Paneli açılmamış taşın dalgaları bilinmez; ortalama sayılır.
const UNREAD: runes::Worth = runes::Worth { waves: 3.0, gives: None };

/// Rotadaki taşlarda seçilecek ödüller: iyi bir rün, sonrasında taş kaldıysa ve daha önce geçirilmediyse geçirilir.
fn picks(stones: &[Option<runes::Stone>], hits: &[Option<usize>]) -> Vec<(usize, (String, Option<String>))> {
    let mut order: Vec<usize> = (0..stones.len()).filter(|i| hits[*i].is_some()).collect();
    order.sort_by_key(|i| hits[*i]);
    let last = order.last().and_then(|i| hits[*i]);
    let mut passed = Vec::new();
    let mut all = Vec::new();
    for i in order {
        let more = hits[i] < last;
        let Some(choice) = stones[i].as_ref().and_then(|s| s.pick(|good| more && !passed.contains(&good))) else { continue };
        let gives = choice.good().filter(|good| more && !passed.contains(good));
        passed.extend(gives);
        let name = if choice.amount > 1 { format!("{}x {}", choice.amount, choice.name) } else { choice.name.clone() };
        all.push((i, (name, gives.and(choice.gives.clone()))));
    }
    all
}

/// Rotayı etkileyen ayarlar.
fn numbers(s: &Settings) -> [u32; 4] {
    [s.route_reach, s.route_bonus, s.route_radius_bonus, s.route_count]
}

/// Tab haritasının işaretleri: küçük haritadakiler atılır. `width`: ekranın genişliği, işaretlerin ölçüsüyle.
fn on_map(mut icons: Vec<mapicons::Icon>, width: f32) -> Vec<mapicons::Icon> {
    icons.retain(|i| i.x < width - MINIMAP || i.y > MINIMAP);
    icons
}

/// Ekranda haritanın göründüğü yerler (sol, üst, sağ, alt): küçük harita ve alttaki göstergeler dışarıda kalır.
fn map_areas(width: f32) -> [[f32; 4]; 2] {
    [[20.0, 40.0, width - MINIMAP, MINIMAP], [20.0, MINIMAP, width - 20.0, SCREEN - 170.0]]
}

/// Haritanın altındaki kutuda yazan patlayıcı sayısı. Kutu, sağındaki geri alma okuyla bulunur.
fn explosives(shot: &Shot, scale: f32) -> Option<usize> {
    let (x, y) = mapicons::undo_arrow(shot, scale)?;
    let [left, top, right, bottom] = COUNTER.map(|v| (v * scale).round() as i32);
    let area = game::Rect { x: x + left, y: y + top, w: right - left, h: bottom - top };
    if area.x < 0 || area.y < 0 || area.x + area.w > shot.w || area.y + area.h > shot.h {
        return None;
    }
    digits(&rewards::crop(shot, area), scale)
}

/// Siyah kutudaki sayı. Windows tek başına duran rakamı okuyamaz; tek rakam yan yana iki kez yazılıp okutulur.
fn digits(area: &Shot, scale: f32) -> Option<usize> {
    let (w, h) = (area.w as usize, area.h as usize);
    let light: Vec<u32> = area.bgra.chunks_exact(4).map(|p| (p[0] as u32 * 29 + p[1] as u32 * 150 + p[2] as u32 * 77) >> 8).collect();
    // Sayı 0 olunca gri yazılır.
    let most = light.iter().copied().max().filter(|m| *m >= 60)?;
    let ink = |x: usize| (0..h).any(|y| light[y * w + x] * 2 > most);
    let (left, right) = ((0..w).find(|x| ink(*x))?, (0..w).rfind(|x| ink(*x))? + 1);
    let (single, gap) = (((right - left) as f32) < DIGIT * scale, (2.0 * scale).round() as usize);
    let columns: Vec<Option<usize>> = {
        let word = || (left.saturating_sub(1)..(right + 1).min(w)).map(Some);
        let space = |n: usize| (0..n).map(|_| None);
        let again = single.then(|| space(gap.saturating_sub(1)).chain(word())).into_iter().flatten();
        space(16).chain(word()).chain(again).chain(space(16)).collect()
    };
    let (wide, high, edge) = (columns.len(), h + 14, 7);
    let mut bgra = vec![255u8; wide * high * 4];
    for y in 0..h {
        for (x, from) in columns.iter().enumerate() {
            let Some(from) = from else { continue };
            let dark = 255 - (light[y * w + from].saturating_sub(20) * 255 / (most - 20)) as u8;
            bgra[((y + edge) * wide + x) * 4..][..3].fill(dark);
        }
    }
    let lines = league::read_large(&Shot { w: wide as i32, h: high as i32, bgra }).ok()?;
    let text: String = lines.iter().map(|l| l.text.as_str()).collect();
    number(&text, single).or((single && most < 190).then_some(0))
}

/// "22"; `doubled`: tek rakamın iki kez yazılmışı, "77" 7'dir.
fn number(text: &str, doubled: bool) -> Option<usize> {
    let text: String = text.chars().filter(|c| !c.is_whitespace()).map(|c| if matches!(c, 'o' | 'O') { '0' } else { c }).collect();
    let n: usize = text.parse().ok().filter(|_| text.len() == 2)?;
    if doubled { (n % 11 == 0).then_some(n / 11) } else { (n >= 10).then_some(n) }
}

pub fn watch(handle: AppHandle, actions: Receiver<Action>) {
    let Some(window) = handle.get_webview_window("route") else { return };
    let _ = window.set_ignore_cursor_events(true);
    let Ok(hwnd) = window.hwnd().map(|h| h.0 as usize) else { return };
    let mut plan = Plan::default();
    let mut shown: Option<(game::Rect, Drawing)> = None;
    let (mut note, mut noted) = (None::<Note>, Instant::now());
    let (mut alive, mut full, mut matched) = (Instant::now(), Instant::now(), false);
    // Haritanın son kaydığı an: kayarken sık, dururken seyrek bakılır.
    let mut moved = Instant::now();
    let (send, scans) = std::sync::mpsc::channel::<Scan>();
    let (mut scanning, mut map) = (false, 0);
    loop {
        let running = handle.state::<App>().surveying.load(Ordering::SeqCst);
        let wait = if !running { 60_000 } else if !matched { 700 } else if moved.elapsed() < Duration::from_millis(600) { 1 } else { 50 };
        let action = match actions.recv_timeout(Duration::from_millis(wait)) {
            Ok(action) => Some(action),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let action = match action {
            Some(Action::Reset) => {
                plan.reset();
                let id = note.as_ref().map_or(1, |n| n.id + 1);
                let settings = handle.state::<App>().settings.lock().unwrap().clone();
                note = Some(Note { id, key: "routeReset", vars: json!({ "m": settings.mark_hotkey, "k": settings.route_hotkey }) });
                noted = Instant::now();
                None
            }
            Some(start @ (Action::Start | Action::Stop)) => {
                (plan, note, matched, alive) = (Plan::default(), None, false, Instant::now());
                map += 1;
                handle.state::<App>().surveying.store(start == Action::Start, Ordering::SeqCst);
                None
            }
            action => action,
        };
        if alive.elapsed() > FORGET {
            handle.state::<App>().surveying.store(false, Ordering::SeqCst);
        }
        let running = handle.state::<App>().surveying.load(Ordering::SeqCst);
        report(&handle, &plan, running, matched);
        if !running {
            plan = Plan::default();
            if shown.take().is_some() {
                game::hide(hwnd as _);
            }
            continue;
        }
        if noted.elapsed() > Duration::from_secs(7) {
            note = None;
        }
        let settings = handle.state::<App>().settings.lock().unwrap().clone();
        // Rota ayarları değişince çizilmiş rota kendiliğinden yenilenir.
        if let Some(start) = plan.start.filter(|_| plan.route.is_some() && plan.used != Some(numbers(&settings))) {
            let (key, vars) = plan.draw_route(start, &settings);
            note = Some(Note { id: note.as_ref().map_or(1, |n| n.id + 1), key, vars });
            noted = Instant::now();
        }
        let Some(view) = game::view() else {
            matched = false;
            if shown.take().is_some() {
                game::hide(hwnd as _);
            }
            continue;
        };
        let scale = view.rect.h as f32 / SCREEN;

        while let Ok(scan) = scans.try_recv() {
            scanning = false;
            if scan.map == map && matched {
                if let Some(offset) = plan.survey.add(&scan.icons) {
                    plan.walls.add(&scan.lines, &map_areas(view.rect.w as f32 / scale), offset, TILT);
                }
                plan.saw_count(scan.count);
            }
        }
        // Harita eşleştiyse bilinen işaretleri izlemek yeter; tuşa basılınca ya da izlenemeyince hepsine bakılır.
        let before = plan.survey.offset;
        let followed = if matched && action.is_none() { follow(&mut plan.survey, view.rect, scale) } else { None };
        matched = followed.is_some();
        let mut taken = followed.unwrap_or_default();
        if matched && !scanning && full.elapsed() >= if plan.read && plan.total > 0 { FULL_READ } else { FULL } {
            (scanning, full) = (true, Instant::now());
            let (send, rect) = (send.clone(), view.rect);
            std::thread::spawn(move || {
                let shot = league::capture(rect);
                let icons = shot.as_ref().map(|s| on_map(mapicons::find(s, scale, None), s.w as f32 / scale)).unwrap_or_default();
                let _ = send.send(Scan { map, icons, lines: shot.as_ref().map(|s| walls::lines(s, scale)).unwrap_or_default(), count: shot.as_ref().and_then(|s| explosives(s, scale)) });
            });
        }
        let (mut icons, mut shot) = (0, None);
        if !matched {
            full = Instant::now();
            shot = league::capture(view.rect);
            taken = clock();
            let found = shot.as_ref().map(|s| on_map(mapicons::find(s, scale, None), s.w as f32 / scale)).unwrap_or_default();
            icons = found.len();
            let again = plan.unmatched.is_some_and(|at| at.elapsed() < Duration::from_secs(10));
            matched = plan.survey.update(&found);
            if !matched && action == Some(Action::Mark) && icons >= 3 && again {
                plan = Plan::default();
                map += 1;
                matched = plan.survey.update(&found);
            }
        }
        if matched {
            alive = Instant::now();
            plan.unmatched = None;
            if (plan.survey.offset.0 - before.0).hypot(plan.survey.offset.1 - before.1) > 0.7 {
                moved = Instant::now();
            }
            if let Some(shot) = shot.as_ref().filter(|_| action.is_none()) {
                plan.saw_count(explosives(shot, scale));
            }
            // Alttaki göstergelerin ve ekran kenarının altında kalan yer görülmüş sayılmaz.
            let areas = map_areas(view.rect.w as f32 / scale);
            areas.iter().for_each(|a| plan.survey.saw(*a));
            if let Some(shot) = &shot {
                plan.walls.add(&walls::lines(shot, scale), &areas, plan.survey.offset, TILT);
            }
            let percent = plan.survey.percent();
            if percent == 100 && !plan.read && action.is_none() {
                plan.read = true;
                let [remnants, flags, chests] = plan.survey.counts();
                let id = note.as_ref().map_or(1, |n| n.id + 1);
                note = Some(Note { id, key: "routeRead", vars: json!({ "r": remnants, "c": chests + flags, "k": settings.mark_hotkey }) });
                noted = Instant::now();
            } else if percent < 90 {
                plan.read = false;
            }
            let here = plan.survey.local(view.rect.w as f32 / scale / 2.0, PLAYER);
            plan.trail.retain(|(at, _)| at.elapsed() < Duration::from_secs(20));
            plan.trail.push((Instant::now(), here));
        }
        let inspected = handle.state::<App>().stone.lock().unwrap().clone();
        if let Some(seen) = inspected.filter(|_| action.is_none()) {
            let here = plan.trail.last().filter(|(at, _)| matched && seen.closed.is_some_and(|c| *at > c)).map(|(_, p)| *p);
            let (told, redraw) = plan.inspect(&seen, here);
            let id = note.as_ref().map_or(1, |n| n.id + 1);
            if let Some(key) = told {
                note = Some(Note { id, key, vars: json!({ "n": plan.stones(), "r": plan.survey.counts()[0], "k": settings.route_hotkey }) });
                noted = Instant::now();
            }
            if let Some(start) = plan.start.filter(|_| redraw) {
                let (key, vars) = plan.draw_route(start, &settings);
                note = Some(Note { id: id + 1, key, vars });
                noted = Instant::now();
            }
        }

        if let Some(action) = action {
            let cursor = ((view.cursor.0 - view.rect.x) as f32 / scale, (view.cursor.1 - view.rect.y) as f32 / scale);
            let at = plan.survey.local(cursor.0, cursor.1);
            let id = note.as_ref().map_or(1, |n| n.id + 1);
            let mut tell = |key, vars| {
                note = Some(Note { id, key, vars });
                noted = Instant::now();
            };
            if !matched {
                if icons >= 3 {
                    plan.unmatched = Some(Instant::now());
                }
                tell(if icons >= 3 { "routeOtherMap" } else { "routeNoMap" }, json!({ "k": settings.mark_hotkey }));
            } else {
                match action {
                    Action::Start | Action::Stop | Action::Reset => {}
                    Action::Mark if !plan.survey.toggle(cursor.0, cursor.1) => tell("routeNoIcon", json!({ "k": settings.mark_hotkey })),
                    Action::Mark if plan.start.is_none() => {
                        tell("routeMarked", json!({ "n": plan.survey.skipped().count(), "k": settings.route_hotkey }));
                    }
                    // Detonatör biliniyorsa istenmeyen işaretlenince rota kendiliğinden yenilenir.
                    Action::Mark | Action::Detonator | Action::Route => {
                        plan.route = None;
                        if action == Action::Detonator || plan.start.is_none() {
                            plan.start = Some(at);
                        }
                        let start = plan.start.unwrap_or(at);
                        if plan.survey.wanted(true).next().is_none() {
                            tell("routeNoMarks", Value::Null);
                        } else {
                            tell("routeWorking", Value::Null);
                            draw(&window, hwnd, view.rect, &mut shown, plan.drawing(scale, note.clone()), None);
                            plan.saw_count(shot.as_ref().and_then(|s| explosives(s, scale)));
                            let (key, vars) = plan.draw_route(start, &settings);
                            note = Some(Note { id: id + 1, key, vars });
                            noted = Instant::now();
                        }
                    }
                }
            }
        }

        if matched || note.is_some() {
            let note = note.clone().or_else(|| (!plan.read && plan.route.is_none()).then(|| {
                let [remnants, flags, chests] = plan.survey.counts();
                Note { id: 0, key: "routeReading", vars: json!({ "p": plan.survey.percent(), "r": remnants, "c": chests + flags }) }
            }));
            let drawing = if matched { plan.drawing(scale, note.clone()) } else { Drawing { scale, note: note.clone(), ..Default::default() } };
            draw(&window, hwnd, view.rect, &mut shown, drawing, (moved.elapsed() < Duration::from_millis(400)).then_some(taken));
        } else if shown.take().is_some() {
            game::hide(hwnd as _);
        }
    }
}

/// Arayüzün saatiyle karşılaştırılabilen zaman (ms).
fn clock() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

/// Haritanın kaymasını, ekranın en çok işaret olan parçasına bakarak izler; bütün ekranı almaktan çok daha hızlıdır.
/// Görüntünün alındığı anı döndürür; harita bulunamazsa boş.
fn follow(survey: &mut Survey, rect: game::Rect, scale: f32) -> Option<f64> {
    let width = rect.w as f32 / scale;
    let known = on_map(survey.expected(), width);
    let part = mapicons::busiest(&known, (rect.w, rect.h), scale).unwrap_or(game::Rect { x: 0, y: 0, ..rect });
    let shot = league::capture(game::Rect { x: rect.x + part.x, y: rect.y + part.y, ..part })?;
    let taken = clock();
    let (dx, dy) = (part.x as f32 / scale, part.y as f32 / scale);
    let near: Vec<_> = known.iter().map(|i| mapicons::Icon { x: i.x - dx, y: i.y - dy, ..*i }).collect();
    let found: Vec<_> = mapicons::find(&shot, scale, Some(&near)).iter().map(|i| mapicons::Icon { x: i.x + dx, y: i.y + dy, ..*i }).collect();
    survey.update(&on_map(found, width)).then_some(taken)
}

fn report(handle: &AppHandle, plan: &Plan, active: bool, visible: bool) {
    let [remnants, flags, chests] = plan.survey.counts();
    let status = if active {
        let (percent, skipped) = (if plan.read { 100 } else { plan.survey.percent() }, plan.survey.skipped().count());
        Status { active, visible, percent, remnants, flags, chests, skipped, stones: plan.stones(), route: plan.route.as_ref().map_or(0, |r| r.points.len()), count: plan.count(0).unwrap_or(0) }
    } else {
        Status::default()
    };
    let app = handle.state::<App>();
    let mut last = app.survey_status.lock().unwrap();
    if *last != status {
        *last = status.clone();
        let _ = handle.emit_to("main", "route-status", status);
    }
}

/// `moving`: harita kayıyorsa görüntünün alındığı an. Arayüz, o andan beri geçen süre kadar ileriyi çizer.
fn draw(window: &tauri::WebviewWindow, hwnd: usize, rect: game::Rect, shown: &mut Option<(game::Rect, Drawing)>, drawing: Drawing, moving: Option<f64>) {
    if moving.is_none() && shown.as_ref().is_some_and(|(r, d)| *r == rect && *d == drawing) {
        return;
    }
    if shown.as_ref().is_none_or(|(r, _)| *r != rect) {
        let _ = window.set_position(PhysicalPosition::new(rect.x, rect.y));
        let _ = window.set_size(PhysicalSize::new(rect.w as u32, rect.h as u32));
    }
    // Harita yalnızca kaydıysa çizim yeniden kurulmaz.
    let same = shown.as_ref().is_some_and(|(r, d)| *r == rect && Drawing { offset: drawing.offset, ..d.clone() } == drawing);
    if !same {
        let _ = window.emit("route", drawing.clone());
    }
    let _ = window.emit("route-move", (drawing.offset.0, drawing.offset.1, moving.unwrap_or(0.0)));
    if shown.is_none() {
        game::show_quietly(hwnd as _);
    }
    *shown = Some((rect, drawing));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_counter() {
        assert_eq!(["22", "10", "7", "x4", "222", ""].map(|t| number(t, false)), [Some(22), Some(10), None, None, None, None]);
        assert_eq!(["77", "7 7", "oo", "OO", "71", ""].map(|t| number(t, true)), [Some(7), Some(7), Some(0), Some(0), None, None]);
    }

    #[test]
    fn remembers_the_total_while_explosives_are_placed() {
        let mut plan = Plan::default();
        assert_eq!((plan.count(0), plan.count(5)), (Err("routeNoCount"), Ok(5)));
        plan.saw_count(Some(0));
        assert_eq!(plan.count(5), Err("routeNoneLeft"));
        // Bir kez görülen 72 yanlış okumadır, unutulur.
        for seen in [Some(72), Some(22), Some(22), None, Some(3), Some(0), Some(0)] {
            plan.saw_count(seen);
        }
        assert_eq!(plan.count(5), Ok(22));
        plan.start = Some((1.0, 1.0));
        plan.reset();
        assert_eq!((plan.count(0), plan.start), (Err("routeNoCount"), None));
    }

    #[test]
    fn a_longer_range_needs_fewer_explosives() {
        let icon = |x| mapicons::Icon { kind: Kind::Remnant, x, y: 100.0 };
        let mut plan = Plan::default();
        for _ in 0..2 {
            assert!(plan.survey.update(&[icon(300.0), icon(600.0), icon(1100.0)]));
        }
        let mut settings = Settings { route_count: 30, ..Default::default() };
        plan.draw_route((0.0, 100.0), &settings);
        let before = plan.route.as_ref().unwrap().points.len();
        // Uzaklık kısılınca daha çok patlayıcı gerekir.
        settings.route_reach = 60;
        assert_ne!(plan.used, Some(numbers(&settings)));
        plan.draw_route((0.0, 100.0), &settings);
        assert!(plan.route.as_ref().unwrap().points.len() > before);
        settings.route_reach = 92;
        settings.route_bonus = 60;
        assert_ne!(plan.used, Some(numbers(&settings)));
        plan.draw_route((0.0, 100.0), &settings);
        assert!(plan.route.as_ref().unwrap().points.len() < before);
    }

    #[test]
    fn gives_the_runes_to_the_stone_beside_the_player() {
        let icon = |x| mapicons::Icon { kind: Kind::Remnant, x, y: 100.0 };
        let mut plan = Plan::default();
        for _ in 0..2 {
            assert!(plan.survey.update(&[icon(300.0), icon(600.0), icon(1100.0)]));
        }
        let choice = |name: &str, gives: &str| runes::Choice { name: name.into(), amount: 1, size: 4, gives: Some(gives.into()), divine: Some(0.1) };
        let now = Instant::now();
        plan.trail = vec![(now - Duration::from_secs(9), (300.0, 100.0)), (now - Duration::from_secs(1), (1080.0, 110.0))];
        let mut seen = Inspected { since: now, closed: None, stone: runes::Stone { choices: vec![choice("Ödül", "Opulent")] } };
        assert_eq!(plan.inspect(&seen, None), (Some("routeStone"), false));
        assert!(plan.survey.places[2].stone.is_some() && plan.stones() == 1);
        assert_eq!(plan.inspect(&seen, None), (None, false));
        // Harita görünmeden açılan panel, kapanınca karakterin durduğu taşa yazılır.
        seen = Inspected { since: now + Duration::from_secs(30), closed: Some(Instant::now()), stone: runes::Stone { choices: vec![choice("Öteki", "Cold")] } };
        assert_eq!(plan.inspect(&seen, None), (None, false));
        assert_eq!(plan.inspect(&seen, Some((610.0, 90.0))), (Some("routeStone"), false));
        // Dibindeki okunmuş taşın ödülleri tutmuyorsa panel yanındaki okunmamış taşındır; aynı panel yeniden açılınca yeri değişmez.
        let mut twins = Plan::default();
        for _ in 0..2 {
            assert!(twins.survey.update(&[icon(300.0), icon(340.0), icon(900.0)]));
        }
        for (n, (name, at)) in [("Bir", 305.0), ("İki", 315.0), ("Bir", 335.0)].into_iter().enumerate() {
            let since = now + Duration::from_secs(n as u64 * 10);
            twins.trail = vec![(since, (at, 100.0))];
            twins.inspect(&Inspected { since, closed: None, stone: runes::Stone { choices: vec![choice(name, "Cold")] } }, None);
        }
        let names: Vec<_> = twins.survey.places.iter().map(|p| p.stone.as_ref().map(|s| s.choices[0].name.clone())).collect();
        assert_eq!(names, [Some("Bir".into()), Some("İki".into()), None]);
        let settings = Settings { route_count: 30, ..Default::default() };
        plan.draw_route((0.0, 100.0), &settings);
        // Opulent geçiren taş en uzakta olsa da önce patlar; yolun üstündekiler sonra alınır.
        let route = plan.route.as_ref().unwrap();
        assert_eq!(route.picks.iter().find(|p| p.0 .0 == 1100.0).unwrap().1, ("Ödül".into(), Some("Opulent".into())));
        assert_eq!(route.picks.iter().find(|p| p.0 .0 == 600.0).unwrap().1, ("Öteki".into(), None));
    }

    #[test]
    fn leaves_the_minimap_out() {
        let icon = |x, y| mapicons::Icon { kind: Kind::Remnant, x, y };
        let kept = on_map(vec![icon(2300.0, 340.0), icon(2300.0, 500.0), icon(1400.0, 200.0)], 2560.0);
        assert_eq!(kept, [icon(2300.0, 500.0), icon(1400.0, 200.0)]);
    }

    /// Oyunda art arda alınmış kareler: FRAMES=klasör (2560x1440 ham BGRA). Küçük harita görünürken harita eşleşmemeli.
    #[test]
    #[ignore]
    fn follows_saved_frames() {
        let mut files: Vec<_> = std::fs::read_dir(std::env::var("FRAMES").unwrap()).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "bgra")).collect();
        files.sort();
        let mut plan = Plan::default();
        for file in files {
            let shot = Shot { w: 2560, h: 1440, bgra: std::fs::read(&file).unwrap() };
            let all = mapicons::find(&shot, 1.0, None);
            let icons = on_map(all.clone(), 2560.0);
            let matched = plan.survey.update(&icons);
            println!("{:?} hepsi {} haritada {} eşleşti {matched} yer {:?} {:?}", file.file_name().unwrap(), all.len(), icons.len(), plan.survey.counts(), plan.survey.offset);
            if matched {
                let start = Instant::now();
                plan.walls.add(&walls::lines(&shot, 1.0), &map_areas(2560.0), plan.survey.offset, TILT);
                println!("duvar {} ms", start.elapsed().as_millis());
            }
        }
        println!("toplam {}", plan.survey.places.len());
        // Duvarlar ve rota: OUT.pgm ile OUT (JSON), START=1282x657
        let (Ok(out), Ok(start)) = (std::env::var("WALLS"), std::env::var("BEGIN")) else { return };
        let (x, y) = start.split_once('x').unwrap();
        let begin = (x.parse().unwrap(), y.parse().unwrap());
        for count in [8, 15, 25] {
            let start = Instant::now();
            let note = plan.solve(begin, REACH, RADIUS, count);
            println!("rota {} ms {note:?}", start.elapsed().as_millis());
            let known: Vec<_> = plan.survey.places.iter().map(|p| (p.icon.x as f64, p.icon.y as f64 / TILT)).chain([(begin.0 as f64, begin.1 as f64 / TILT)]).collect();
            let grid = plan.walls.grid(&known).unwrap();
            let mut image = format!("P5 {} {} 255\n", grid.w, grid.h).into_bytes();
            image.extend(grid.wall.iter().map(|w| *w as u8 * 255));
            std::fs::write(format!("{out}.pgm"), image).unwrap();
            let drawing = json!({ "from": grid.from, "d": Drawing { offset: (0.0, 0.0), ..plan.drawing(1.0, None) } });
            std::fs::write(format!("{out}{count}.json"), drawing.to_string()).unwrap();
        }
    }

    /// Kaydedilmiş görüntülerdeki sayılar: COUNTERS=dosya|genişlikxyükseklik|sayı,...
    #[test]
    #[ignore]
    fn reads_counters_in_shots() {
        for shot in std::env::var("COUNTERS").unwrap().split(',') {
            let [file, size, expected] = shot.split('|').collect::<Vec<_>>()[..] else { panic!("{shot}") };
            let (w, h) = size.split_once('x').unwrap();
            let shot = Shot { w: w.parse().unwrap(), h: h.parse().unwrap(), bgra: std::fs::read(file).unwrap() };
            let start = Instant::now();
            let read = explosives(&shot, 1.0);
            println!("{file} {read:?} {} ms", start.elapsed().as_millis());
            assert_eq!(read, expected.parse().ok());
        }
    }

    /// Kaydedilmiş görüntüde rota hesaplar: SHOT (ham BGRA), SHOT_SIZE, START=407x762, OUT (JSON)
    #[test]
    #[ignore]
    fn plans_on_a_shot() {
        let var = |name: &str| std::env::var(name).unwrap();
        let pair = |name: &str| var(name).split_once('x').map(|(a, b)| (a.parse::<f32>().unwrap(), b.parse::<f32>().unwrap())).unwrap();
        let (w, h) = pair("SHOT_SIZE");
        let shot = Shot { w: w as i32, h: h as i32, bgra: std::fs::read(var("SHOT")).unwrap() };
        let icons = mapicons::find(&shot, 1.0, None);
        let mut plan = Plan::default();
        assert!(plan.survey.update(&icons) && plan.survey.update(&icons));
        for mark in var("SKIP").split(',').filter(|m| !m.is_empty()) {
            let (x, y) = mark.split_once('x').unwrap();
            assert!(plan.survey.toggle(x.parse().unwrap(), y.parse().unwrap()));
        }
        let count = explosives(&shot, 1.0);
        println!("patlayıcı {count:?}");
        let start = Instant::now();
        plan.start = Some(pair("START"));
        let note = plan.solve(pair("START"), REACH, RADIUS, count.unwrap_or(22));
        println!("{} ms {note:?}", start.elapsed().as_millis());
        std::fs::write(var("OUT"), serde_json::to_vec(&plan.drawing(1.0, Some(Note { id: 1, key: note.0, vars: note.1 }))).unwrap()).unwrap();
    }
}
