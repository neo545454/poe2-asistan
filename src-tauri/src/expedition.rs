//! Expedition: Tab haritasını okur ve remnant'ların patlatılma sırasını yanlarına yazar.
//! Yalnızca ekrana bakar; oyuna tuş göndermez, oyunun belleğini okumaz.

use crate::{
    game,
    league::{self, Shot},
    mapicons::{self, Survey},
    rewards,
    route::{Input, Route},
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
/// Harita tanınamayınca çizim bu kadar süre yerinde kalır; tek kaçan görüntü rotayı yakıp söndürmez.
const HOLD: Duration = Duration::from_millis(450);
/// Harita kaybolduktan sonra bu süre boyunca sık aranır.
const SEEK: Duration = Duration::from_secs(4);
/// Okunmuş haritayı silip baştan başlamak için kısayola bu süre içinde yeniden basılır.
const AGAIN: Duration = Duration::from_secs(7);
/// Patlayıcı sayısı okunamadıysa bütün taşlara yeter sayılır.
const PLENTY: usize = 40;
/// Detonatör bilinmezken başlangıç denemelerinin süresi.
const TRY: Duration = Duration::from_secs(3);

/// Bir sonraki bakışa kadar beklenecek süre (ms). `seen`: haritanın son tanındığı andan, `moved`: son kaydığı andan beri geçen süre.
fn pause(matched: bool, seen: Duration, moved: Duration) -> u64 {
    match matched {
        true if moved < Duration::from_millis(600) => 1,
        true => 50,
        false if seen < HOLD => 20,
        false if seen < SEEK => 200,
        false => 700,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// Haritayı okumaya baştan başlar.
    Start,
    Stop,
    /// Kısayoldan başlatma; okunmuş harita varsa ikinci basışı bekler.
    Read,
    /// Fareyle detonatörün yerini gösterir.
    Detonator,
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
    /// Rünleri okunan taşlar.
    stones: usize,
    /// Sırası belli olan taşlar; sıra çıkarılmadıysa 0.
    route: usize,
    /// Ekranda okunan patlayıcı sayısı; henüz okunmadıysa 0.
    count: usize,
}

#[derive(Clone, Serialize, PartialEq)]
struct Mark {
    x: f32,
    y: f32,
    /// Patlatma sırası, 1'den.
    order: Option<usize>,
    /// Patlayıcı yetmediği için sıranın dışında kaldı.
    out: bool,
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
    lines: walls::Lines,
    count: Option<usize>,
}

/// Taşta seçilecek ödül ve sonrakilere geçireceği iyi rünler.
#[derive(Clone, Debug, PartialEq)]
struct Pick {
    name: String,
    amount: u32,
    gives: Vec<String>,
}

/// Taşların patlatılma sırası; yerler `Survey`'in ilk görüntüsüne göredir. Sıra, patlayıcıların yetişeceği bir rotadan
/// çıkarılır ama rota çizilmez: proje sahibi patlayıcıları kendisi diziyor.
struct Planned {
    out: Vec<(f32, f32)>,
    /// Taşların yeri ve onları patlatan patlayıcının sırası; önce patlayan başta.
    hits: Vec<((f32, f32), usize)>,
    /// Rünleri okunan taşların yeri ve seçilecek ödülü.
    picks: Vec<((f32, f32), Pick)>,
}

#[derive(Default)]
struct Plan {
    survey: Survey,
    walls: Walls,
    route: Option<Planned>,
    /// Detonatörün yeri; gösterilmediyse sıra en iyi taştan başlar.
    start: Option<(f32, f32)>,
    /// Bu haritada görülen en büyük patlayıcı sayısı; patlayıcılar konuldukça ekrandaki sayı düşer.
    total: usize,
    /// Son sıranın neye göre hesaplandığı.
    used: Option<Basis>,
    /// Ekranda son okunan sayı.
    last: Option<usize>,
    /// "Harita okundu" yazıldı.
    read: bool,
    /// Karakterin son saniyelerde haritada bulunduğu yerler.
    trail: Vec<(Instant, (f32, f32))>,
    /// Son açılan panel ve ait olduğu taş; taş bulunamadıysa ve bu söylendiyse `lost`.
    panel: Option<Instant>,
    beside: Option<usize>,
    lost: bool,
}

/// Sırayı etkileyen her şey; değişince sıra yeniden hesaplanır.
#[derive(Clone, Debug, PartialEq)]
struct Basis {
    numbers: [u32; 3],
    start: Option<(f32, f32)>,
    count: usize,
    read: bool,
    worth: Vec<runes::Worth>,
}

/// Arka planda hesaplanacak sıra.
struct Task {
    basis: Basis,
    input: Input,
    /// Taşların haritadaki yerleri, `input.targets` sırasıyla.
    stones: Vec<(f32, f32)>,
}

impl Task {
    fn run(mut self) -> (Basis, Planned, Route) {
        let found = if self.basis.start.is_some() { self.input.solve() } else { self.from_any_stone() };
        let mut hits: Vec<_> = found.hits.iter().enumerate().filter_map(|(i, hit)| Some((self.stones[i], (*hit)?))).collect();
        hits.sort_by_key(|(_, hit)| *hit);
        let out = found.left_out.iter().map(|i| self.stones[*i]).collect();
        (self.basis, Planned { hits, out, picks: vec![] }, found)
    }

    /// Detonatörün yeri bilinmezken: her taştan başlamayı dener, en çok kazandıranı alır.
    fn from_any_stone(&mut self) -> Route {
        let begun = Instant::now();
        let mut starts: Vec<_> = self.input.targets.iter().map(|t| t.0).collect();
        let n = starts.len().max(1) as f64;
        let middle = (starts.iter().map(|p| p.0).sum::<f64>() / n, starts.iter().map(|p| p.1).sum::<f64>() / n);
        // Süre yetmezse kenardaki taşlar denenmiş olsun.
        starts.sort_by(|a, b| (b.0 - middle.0).hypot(b.1 - middle.1).total_cmp(&(a.0 - middle.0).hypot(a.1 - middle.1)));
        let mut best: Option<(f64, Route)> = None;
        for start in starts {
            if best.is_some() && begun.elapsed() > TRY {
                break;
            }
            self.input.start = start;
            let route = self.input.solve();
            let gain = self.input.gain(&route.hits);
            let better = best.as_ref().is_none_or(|(most, old)| {
                let left = route.left_out.len().cmp(&old.left_out.len());
                left.then(most.total_cmp(&gain)).then(route.points.len().cmp(&old.points.len())).is_lt()
            });
            if better {
                best = Some((gain, route));
            }
        }
        best.map(|b| b.1).unwrap_or_default()
    }
}

impl Plan {
    /// Paneli açılan taşı haritada bulur ve rünlerini ona yazar. Ekrana yazılacak bildirim döner.
    fn inspect(&mut self, seen: &Inspected, here: Option<(f32, f32)>) -> Option<&'static str> {
        if seen.stone.choices.is_empty() {
            return None;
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
            return late.then_some("routeStoneLost");
        };
        if place.stone.as_ref() == Some(&seen.stone) {
            return None;
        }
        let before = place.stone.replace(seen.stone.clone());
        // Fiyatlar tek tek geldikçe rota boşuna yeniden hesaplanmasın.
        let same = before.is_some_and(|b| b.worth() == seen.stone.worth());
        if same {
            self.repick();
        }
        first.then_some("routeStone")
    }

    /// Rota değişmeden, yeni bilinen fiyatlarla ödül önerilerini yeniler.
    fn repick(&mut self) {
        let stone = |at: &(f32, f32)| self.survey.places.iter().find(|p| (p.icon.x, p.icon.y) == *at).and_then(|p| p.stone.as_ref());
        let Some(route) = &self.route else { return };
        let new = picks(&route.hits.iter().map(|(at, hit)| (*at, *hit, stone(at))).collect::<Vec<_>>());
        if let Some(route) = &mut self.route {
            route.picks = new;
        }
    }

    /// Paneli açık olan taşta önerilen ödül. Rota çizilmediyse ya da taş rotada değilse yalnızca kendisine bakılır.
    fn advice(&self, seen: &runes::Stone) -> Option<(String, u32)> {
        let place = self.beside.and_then(|i| self.survey.places.get(i)).map(|p| (p.icon.x, p.icon.y));
        let planned = self.route.as_ref().and_then(|r| r.picks.iter().find(|(at, _)| Some(*at) == place)).map(|(_, p)| (p.name.clone(), p.amount));
        planned.or_else(|| seen.alone().map(|c| (c.name.clone(), c.amount)))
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
            marks: self.survey.wanted(true).map(|p| {
                let (x, y) = on_screen((p.icon.x, p.icon.y));
                let at = (p.icon.x, p.icon.y);
                let pick = self.route.as_ref().and_then(|r| r.picks.iter().find(|(place, _)| *place == at)).map(|(_, pick)| {
                    let name = if pick.amount > 1 { format!("{}x {}", pick.amount, pick.name) } else { pick.name.clone() };
                    (name, (!pick.gives.is_empty()).then(|| pick.gives.join(" + ")))
                });
                let order = self.route.as_ref().and_then(|r| r.hits.iter().position(|(place, _)| *place == at)).map(|i| i + 1);
                Mark { x, y, order, out: out(at), read: p.stone.is_some(), pick }
            }).collect(),
            start: self.start.map(on_screen),
            note,
        }
    }

    /// Bir şey değiştiyse hesaplanacak yeni sıra. Harita ve bütün taşların rünleri okunmadan sıralanmaz (proje sahibinin
    /// kararı: eksik bilgiyle çıkan sıra yanıltıyordu); detonatör gösterildiyse okunanlarla yetinilir.
    fn task(&self, settings: &Settings) -> Option<Task> {
        let whole = (self.read || self.route.is_some()) && self.survey.wanted(true).all(|p| p.stone.is_some());
        if !whole && self.start.is_none() {
            return None;
        }
        let flat = |(x, y): (f32, f32)| (x as f64, y as f64 / TILT);
        let at = |p: &mapicons::Place| (p.icon.x, p.icon.y);
        let worth: Vec<_> = self.survey.wanted(true).map(|p| p.stone.as_ref().map_or(runes::UNREAD, |s| s.worth())).collect();
        let basis = Basis { numbers: numbers(settings), start: self.start, count: self.count().unwrap_or(PLENTY), read: self.read, worth };
        if basis.worth.is_empty() || self.used.as_ref() == Some(&basis) {
            return None;
        }
        let stones: Vec<_> = self.survey.wanted(true).map(at).collect();
        let known: Vec<_> = self.survey.places.iter().map(at).chain(self.start).map(flat).collect();
        let more = |percent: u32| 1.0 + percent as f64 / 100.0;
        let input = Input {
            start: self.start.map_or((0.0, 0.0), flat),
            range: REACH * settings.route_reach as f64 / 100.0 * more(settings.route_bonus),
            radius: RADIUS * more(settings.route_radius_bonus),
            count: basis.count,
            targets: stones.iter().map(|p| (flat(*p), true)).collect(),
            worth: if self.stones() > 0 { basis.worth.clone() } else { vec![] },
            bonus: self.survey.wanted(false).map(|p| flat(at(p))).collect(),
            avoid: vec![],
            walls: self.walls.grid(&known),
        };
        Some(Task { basis, input, stones })
    }

    /// Hesaplanan sırayı alır; ekrana yazılacak bildirimi döndürür. Kendiliğinden yenilenen sıra için bildirim yazılmaz.
    fn take(&mut self, basis: Basis, route: Planned) -> Option<(&'static str, Value)> {
        let told = self.route.is_none() || self.used.as_ref().is_some_and(|u| u.start != basis.start);
        let vars = json!({ "n": route.hits.len(), "out": route.out.len() });
        let key = match (route.out.is_empty(), basis.start) {
            (false, _) => "routeLeftOut",
            (_, None) => "routeReadyFree",
            _ => "routeReady",
        };
        (self.used, self.route) = (Some(basis), Some(route));
        self.repick();
        told.then_some((key, vars))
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

    /// Haritadaki patlayıcı sayısı; okunmadıysa boş.
    fn count(&self) -> Option<usize> {
        Some(self.total.max(self.last.unwrap_or(0))).filter(|n| *n > 0)
    }
}

/// Rotadaki okunmuş taşlarda seçilecek ödüller; geçirdiği iyi rün, sonrasında taş kaldıysa ve daha önce geçirilmediyse yazılır.
fn picks(line: &[((f32, f32), usize, Option<&runes::Stone>)]) -> Vec<((f32, f32), Pick)> {
    let chosen = runes::choose(&line.iter().map(|(_, hit, stone)| (*hit, *stone)).collect::<Vec<_>>());
    let mut order: Vec<usize> = (0..line.len()).collect();
    order.sort_by_key(|i| line[*i].1);
    let last = order.last().map(|i| line[*i].1);
    let mut passed: Vec<&str> = Vec::new();
    let mut all = Vec::new();
    for i in order {
        let Some(choice) = chosen[i] else { continue };
        let gives: Vec<&str> = choice.good().filter(|good| Some(line[i].1) < last && !passed.contains(good)).collect();
        passed.extend(&gives);
        all.push((line[i].0, Pick { name: choice.name.clone(), amount: choice.amount, gives: gives.iter().map(|g| g.to_string()).collect() }));
    }
    all
}

/// Sırayı etkileyen ayarlar.
fn numbers(s: &Settings) -> [u32; 3] {
    [s.route_reach, s.route_bonus, s.route_radius_bonus]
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
    let Ok(hwnd) = window.hwnd().map(|h| h.0 as usize) else { return };
    // Çizdiğimiz numaralar taşların üstünü kapatır; ekran görüntüsüne girerlerse harita tanınmaz olur.
    game::hide_from_capture(hwnd as _);
    let _ = window.set_ignore_cursor_events(true);
    let mut plan = Plan::default();
    let mut shown: Option<(game::Rect, Drawing)> = None;
    let (mut note, mut noted) = (None::<Note>, Instant::now());
    let (mut alive, mut full, mut matched) = (Instant::now(), Instant::now(), false);
    // Haritanın son kaydığı an: kayarken sık, dururken seyrek bakılır.
    let mut moved = Instant::now();
    let (send, scans) = std::sync::mpsc::channel::<Scan>();
    let (mut scanning, mut map) = (false, 0);
    let (finish, sorted) = std::sync::mpsc::channel::<(u32, Basis, Planned)>();
    let (mut sorting, mut checked, mut asked) = (false, Instant::now(), None::<Instant>);
    loop {
        let running = handle.state::<App>().surveying.load(Ordering::SeqCst);
        let wait = if running { pause(matched, alive.elapsed(), moved.elapsed()) } else { 60_000 };
        let action = match actions.recv_timeout(Duration::from_millis(wait)) {
            Ok(action) => Some(action),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let action = match action {
            // Yanlışlıkla basılınca okunmuş harita silinmesin.
            Some(Action::Read) if running && !plan.survey.places.is_empty() && asked.is_none_or(|at| at.elapsed() > AGAIN) => {
                asked = Some(Instant::now());
                let key = handle.state::<App>().settings.lock().unwrap().survey_hotkey.clone();
                note = Some(Note { id: note.as_ref().map_or(1, |n| n.id + 1), key: "routeAgain", vars: json!({ "k": key }) });
                noted = Instant::now();
                None
            }
            Some(start @ (Action::Start | Action::Stop | Action::Read)) => {
                let id = note.as_ref().map_or(1, |n| n.id + 1);
                (plan, note, matched, alive, asked) = (Plan::default(), None, false, Instant::now(), None);
                if start == Action::Read {
                    note = Some(Note { id, key: "routeStart", vars: Value::Null });
                    noted = Instant::now();
                }
                map += 1;
                handle.state::<App>().surveying.store(start != Action::Stop, Ordering::SeqCst);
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
        while let Ok((of, basis, route)) = sorted.try_recv() {
            sorting = false;
            if let Some((key, mut vars)) = (of == map).then(|| plan.take(basis, route)).flatten() {
                vars["k"] = json!(settings.detonator_hotkey);
                note = Some(Note { id: note.as_ref().map_or(1, |n| n.id + 1), key, vars });
                noted = Instant::now();
            }
        }
        if !sorting && checked.elapsed() > Duration::from_millis(500) {
            checked = Instant::now();
            if let Some(task) = plan.task(&settings) {
                sorting = true;
                let finish = finish.clone();
                std::thread::spawn(move || {
                    let (basis, route, _) = task.run();
                    let _ = finish.send((map, basis, route));
                });
            }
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
            matched = plan.survey.update(&found);
        }
        if matched {
            alive = Instant::now();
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
                note = Some(Note { id, key: "routeRead", vars: json!({ "r": remnants, "c": chests + flags }) });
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
            if let Some(key) = plan.inspect(&seen, here) {
                note = Some(Note { id: note.as_ref().map_or(1, |n| n.id + 1), key, vars: json!({ "n": plan.stones(), "r": plan.survey.counts()[0] }) });
                noted = Instant::now();
            }
            *handle.state::<App>().advice.lock().unwrap() = plan.advice(&seen.stone);
        }

        // Buraya yalnızca detonatör tuşu gelir.
        if action.is_some() {
            let cursor = ((view.cursor.0 - view.rect.x) as f32 / scale, (view.cursor.1 - view.rect.y) as f32 / scale);
            let (key, vars) = if matched {
                plan.start = Some(plan.survey.local(cursor.0, cursor.1));
                plan.saw_count(shot.as_ref().and_then(|s| explosives(s, scale)));
                ("routeWorking", Value::Null)
            } else {
                (if icons >= 3 { "routeOtherMap" } else { "routeNoMap" }, json!({ "k": settings.survey_hotkey }))
            };
            note = Some(Note { id: note.as_ref().map_or(1, |n| n.id + 1), key, vars });
            noted = Instant::now();
        }

        // Rota çizilmişken harita bir an tanınmadıysa çizim olduğu gibi kalır.
        let held = !matched && action.is_none() && alive.elapsed() < HOLD && shown.as_ref().is_some_and(|(r, d)| *r == view.rect && !d.marks.is_empty());
        if held {
            continue;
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
        let percent = if plan.read { 100 } else { plan.survey.percent() };
        Status { active, visible, percent, remnants, flags, chests, stones: plan.stones(), route: plan.route.as_ref().map_or(0, |r| r.hits.len()), count: plan.count().unwrap_or(0) }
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
    use crate::mapicons::Kind;

    #[test]
    fn reads_the_counter() {
        assert_eq!(["22", "10", "7", "x4", "222", ""].map(|t| number(t, false)), [Some(22), Some(10), None, None, None, None]);
        assert_eq!(["77", "7 7", "oo", "OO", "71", ""].map(|t| number(t, true)), [Some(7), Some(7), Some(0), Some(0), None, None]);
    }

    #[test]
    fn remembers_the_total_while_explosives_are_placed() {
        let mut plan = Plan::default();
        assert_eq!(plan.count(), None);
        plan.saw_count(Some(0));
        assert_eq!(plan.count(), None);
        // Bir kez görülen 72 yanlış okumadır, unutulur.
        for seen in [Some(72), Some(22), Some(22), None, Some(3), Some(0), Some(0)] {
            plan.saw_count(seen);
        }
        assert_eq!(plan.count(), Some(22));
    }

    #[test]
    fn a_longer_range_needs_fewer_explosives() {
        let icon = |x| mapicons::Icon { kind: Kind::Remnant, x, y: 100.0 };
        let mut plan = Plan::default();
        for _ in 0..2 {
            assert!(plan.survey.update(&[icon(600.0), icon(300.0), icon(1100.0)]));
        }
        let mut settings = Settings::default();
        // Harita ve bütün taşlar okunmadan sıralanmaz.
        plan.read = true;
        let stone = runes::Stone { choices: vec![runes::Choice { name: "Ödül".into(), amount: 1, size: 1, runes: vec![], gives: vec![], divine: None }] };
        plan.survey.places[..2].iter_mut().for_each(|p| p.stone = Some(stone.clone()));
        assert!(plan.task(&settings).is_none());
        plan.survey.places[2].stone = Some(stone);
        plan.read = false;
        assert!(plan.task(&settings).is_none());
        plan.read = true;
        let sort = |plan: &mut Plan, settings: &Settings| {
            let (basis, route, found) = plan.task(settings).unwrap().run();
            (plan.take(basis, route).map(|t| t.0), found.points.len())
        };
        let orders = |plan: &Plan| plan.drawing(1.0, None).marks.iter().map(|m| m.order.unwrap()).collect::<Vec<_>>();
        // Detonatör bilinmezken bir uçtan ötekine; aynı bilgiyle yeniden hesaplanmaz.
        assert_eq!(sort(&mut plan, &settings).0, Some("routeReadyFree"));
        assert!([[2, 1, 3], [2, 3, 1]].iter().any(|o| *o == orders(&plan)[..]), "{:?}", orders(&plan));
        assert!(plan.task(&settings).is_none());
        // Detonatör gösterilince oradan başlar.
        plan.start = Some((1300.0, 100.0));
        let (told, before) = sort(&mut plan, &settings);
        assert_eq!((told, orders(&plan)), (Some("routeReady"), vec![2, 3, 1]));
        // Uzaklık kısılınca daha çok patlayıcı gerekir; kendiliğinden yenilenince bildirim çıkmaz.
        settings.route_reach = 60;
        let (told, more) = sort(&mut plan, &settings);
        assert!(told.is_none() && more > before);
        settings.route_reach = 92;
        settings.route_bonus = 60;
        assert!(sort(&mut plan, &settings).1 < before);
    }

    /// Oyundan bir harita: 7 rünlü, Power geçiren taş ikinci sıraya konmuştu. Güçlendireceği rün yokken sonlarda kalmalı.
    #[test]
    fn keeps_the_big_stone_for_the_end() {
        let icon = |(x, y)| mapicons::Icon { kind: Kind::Remnant, x, y };
        let places = [(765.0, 521.0), (1025.0, 277.0), (1277.0, 315.0), (1120.0, 525.0), (756.0, 549.0), (870.0, 564.0), (880.0, 632.0), (907.0, 697.0)];
        let mut plan = Plan { read: true, ..Default::default() };
        for _ in 0..2 {
            assert!(plan.survey.update(&places.map(icon)));
        }
        let stone = |name: &str, slot: usize| {
            let runes = runes::RECIPES.iter().find(|r| r.0 == name).unwrap().2.clone();
            Some(runes::Stone { choices: vec![runes::Choice { name: name.into(), amount: 1, size: runes.len(), gives: vec![runes[slot].clone()], runes, divine: Some(0.1) }] })
        };
        plan.survey.places.iter_mut().for_each(|p| p.stone = stone("Cyclonic Alloy", 0));
        plan.survey.places[0].stone = stone("Breath of Aldur", 4);
        assert_eq!(plan.survey.places[0].stone.as_ref().unwrap().choices[0].gives, ["Power"]);
        let (basis, route, _) = plan.task(&Settings::default()).unwrap().run();
        plan.take(basis, route);
        let order = plan.drawing(1.0, None).marks[0].order;
        assert!(order >= Some(7), "{order:?}");
    }

    #[test]
    fn gives_the_runes_to_the_stone_beside_the_player() {
        let icon = |x| mapicons::Icon { kind: Kind::Remnant, x, y: 100.0 };
        let mut plan = Plan::default();
        for _ in 0..2 {
            assert!(plan.survey.update(&[icon(300.0), icon(600.0), icon(1100.0)]));
        }
        let choice = |name: &str, gives: &str| runes::Choice { name: name.into(), amount: 1, size: 4, runes: vec![], gives: vec![gives.into()], divine: Some(0.1) };
        let now = Instant::now();
        plan.trail = vec![(now - Duration::from_secs(9), (300.0, 100.0)), (now - Duration::from_secs(1), (1080.0, 110.0))];
        let mut seen = Inspected { since: now, closed: None, stone: runes::Stone { choices: vec![choice("Ödül", "Opulent")] } };
        assert_eq!(plan.inspect(&seen, None), Some("routeStone"));
        assert!(plan.survey.places[2].stone.is_some() && plan.stones() == 1);
        assert_eq!(plan.inspect(&seen, None), None);
        // Harita görünmeden açılan panel, kapanınca karakterin durduğu taşa yazılır.
        seen = Inspected { since: now + Duration::from_secs(30), closed: Some(Instant::now()), stone: runes::Stone { choices: vec![choice("Öteki", "Cold")] } };
        assert_eq!(plan.inspect(&seen, None), None);
        assert_eq!(plan.inspect(&seen, Some((610.0, 90.0))), Some("routeStone"));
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
        plan.start = Some((0.0, 100.0));
        let (basis, route, _) = plan.task(&Settings::default()).unwrap().run();
        plan.take(basis, route);
        // Opulent geçiren taş en uzakta olsa da önce patlar; yolun üstündekiler sonra alınır.
        let route = plan.route.as_ref().unwrap();
        assert_eq!(route.picks.iter().find(|p| p.0 .0 == 1100.0).unwrap().1, Pick { name: "Ödül".into(), amount: 1, gives: vec!["Opulent".into()] });
        assert_eq!(route.picks.iter().find(|p| p.0 .0 == 600.0).unwrap().1, Pick { name: "Öteki".into(), amount: 1, gives: vec![] });
    }

    #[test]
    fn looks_again_quickly_when_the_map_is_missed() {
        let ms = Duration::from_millis;
        assert_eq!([pause(true, ms(0), ms(100)), pause(true, ms(0), ms(5000))], [1, 50]);
        // Çizim silinmeden önce birkaç kez daha bakmaya vakit kalır.
        assert!(pause(false, ms(0), ms(0)) * 5 < HOLD.as_millis() as u64);
        assert_eq!([pause(false, ms(1000), ms(0)), pause(false, ms(9000), ms(0))], [200, 700]);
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
            (plan.start, plan.total) = (Some(begin), count);
            let (basis, route, _) = plan.task(&Settings::default()).unwrap().run();
            let note = plan.take(basis, route);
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

    /// Duvarları kaydedilmiş görüntüden okur, taşları elle verilen rotayı çizer: SHOT, SHOT_SIZE, BEGIN=1021x301,
    /// STONES=955x257x4,... (x, y, dalga), REACH=141, COUNT=15, OUT
    #[test]
    #[ignore]
    fn walks_around_the_walls_of_a_shot() {
        let var = |name: &str| std::env::var(name).unwrap();
        let numbers = |text: &str| text.split('x').map(|v| v.parse::<f64>().unwrap()).collect::<Vec<_>>();
        let size = numbers(&var("SHOT_SIZE"));
        let shot = Shot { w: size[0] as i32, h: size[1] as i32, bgra: std::fs::read(var("SHOT")).unwrap() };
        let flat = |p: &[f64]| (p[0], p[1] / TILT);
        let stones: Vec<_> = var("STONES").split(',').map(numbers).collect();
        let start = flat(&numbers(&var("BEGIN")));
        let mut all = Walls::default();
        all.add(&walls::lines(&shot, 1.0), &[[0.0, 0.0, shot.w as f32, shot.h as f32]], (0.0, 0.0), TILT);
        let targets: Vec<_> = stones.iter().map(|s| (flat(s), true)).collect();
        let known: Vec<_> = targets.iter().map(|t| t.0).chain([start]).collect();
        let worth = stones.iter().map(|s| runes::Worth { waves: s[2], read: true, ..Default::default() }).collect();
        let input = Input { start, range: var("REACH").parse().unwrap(), radius: RADIUS, count: var("COUNT").parse().unwrap(), targets, worth, bonus: vec![], avoid: vec![], walls: all.grid(&known) };
        let begun = Instant::now();
        let route = input.solve();
        let grid = input.walls.as_ref().unwrap();
        let crossed = route.path.windows(2).filter(|p| !grid.clear(p[0], p[1])).count();
        println!("{} ms, {} patlayıcı, dışarıda {:?}, duvardan geçen parça {crossed}/{}", begun.elapsed().as_millis(), route.points.len(), route.left_out, route.path.len() - 1);
        let back = |all: &[(f64, f64)]| all.iter().map(|p| (p.0, p.1 * TILT)).collect::<Vec<_>>();
        let wall: Vec<_> = (0..grid.wall.len()).filter(|i| grid.wall[*i]).map(|i| (grid.from.0 + (i % grid.w) as f64 * 4.0, (grid.from.1 + (i / grid.w) as f64 * 4.0) * TILT)).collect();
        std::fs::write(var("OUT"), json!({ "points": back(&route.points), "path": back(&route.path), "wall": wall }).to_string()).unwrap();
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
        let count = explosives(&shot, 1.0);
        println!("patlayıcı {count:?}");
        let start = Instant::now();
        plan.start = Some(pair("START"));
        plan.total = count.unwrap_or(22);
        let (basis, route, _) = plan.task(&Settings::default()).unwrap().run();
        let note = plan.take(basis, route).unwrap();
        println!("{} ms {note:?}", start.elapsed().as_millis());
        std::fs::write(var("OUT"), serde_json::to_vec(&plan.drawing(1.0, Some(Note { id: 1, key: note.0, vars: note.1 }))).unwrap()).unwrap();
    }
}
