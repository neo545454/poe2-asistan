//! Expedition: oyuncunun panelini açtığı taşları (remnant) Tab haritasında tanır, bitince patlatılma sıralarını yanlarına yazar.
//! Yalnızca ekrana bakar; oyuna tuş göndermez, oyunun belleğini okumaz.

use crate::{
    game,
    league,
    mapicons::{self, Survey},
    runes::{self, Inspected},
    App,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    sync::{atomic::Ordering, mpsc::{Receiver, RecvTimeoutError}},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};

/// Haritadaki işaretler bu yükseklikteki ekranın pikselleriyle ölçülür.
const SCREEN: f32 = 1440.0;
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
/// Harita durmuşken ya da sıra çıktıktan sonraki aralık.
const REST: Duration = Duration::from_secs(8);
/// Harita tanınamayınca çizim bu kadar süre yerinde kalır; tek kaçan görüntü çizimi yakıp söndürmez.
const HOLD: Duration = Duration::from_millis(450);
/// Harita kaybolduktan sonra bu süre boyunca sık aranır.
const SEEK: Duration = Duration::from_secs(4);
/// Okunmuş haritayı silip baştan başlamak için kısayola bu süre içinde yeniden basılır.
const AGAIN: Duration = Duration::from_secs(7);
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
    /// Seçim bitti: paneli açılmış taşları sıralar.
    Finish,
}

/// Ana penceredeki Expedition sekmesinin gösterdiği durum.
#[derive(Clone, Default, Serialize, PartialEq)]
pub struct Status {
    active: bool,
    /// Harita şu an ekranda ve tanınıyor.
    visible: bool,
    /// Paneli açılmış, yani seçilmiş taşlar.
    stones: usize,
    /// Sıralanan taşlar; sıra çıkarılmadıysa 0.
    route: usize,
}

#[derive(Clone, Serialize, PartialEq)]
struct Mark {
    x: f32,
    y: f32,
    /// Patlatma sırası, 1'den; seçim bitmediyse boş.
    order: Option<usize>,
    /// Seçilecek ödül ve sonrakilere geçireceği iyi rün.
    pick: Option<(String, Option<String>)>,
}

/// Haritanın üstündeki çizim. Yerlere `offset` eklenince pencerenin pikseli çıkar; harita kayınca yalnızca o değişir.
#[derive(Clone, Default, Serialize, PartialEq)]
struct Drawing {
    scale: f32,
    offset: (f32, f32),
    marks: Vec<Mark>,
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
}

#[derive(Default)]
struct Plan {
    survey: Survey,
    /// Seçim bitince taşların `survey.places` içindeki yerleri, patlatma sırasıyla.
    order: Vec<usize>,
    /// Karakterin son saniyelerde haritada bulunduğu yerler.
    trail: Vec<(Instant, (f32, f32))>,
    /// Son açılan panel ve ait olduğu taş; taş bulunamadıysa ve bu söylendiyse `lost`.
    panel: Option<Instant>,
    beside: Option<usize>,
    lost: bool,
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
        place.stone = Some(seen.stone.clone());
        first.then_some("routeChoosing")
    }

    fn stones(&self) -> usize {
        self.survey.places.iter().filter(|p| p.stone.is_some()).count()
    }

    /// Seçilen taşları sıralar; ekrana yazılacak bildirim döner. Sonradan başka taş açılırsa yeniden çağrılır.
    fn finish(&mut self) -> &'static str {
        let (chosen, worth): (Vec<usize>, Vec<_>) = self.survey.places.iter().enumerate().filter_map(|(i, p)| Some((i, p.stone.as_ref()?.worth()))).unzip();
        self.order = runes::order(&worth).into_iter().map(|i| chosen[i]).collect();
        if chosen.is_empty() { "routeNone" } else { "routeReady" }
    }

    fn drawing(&self, scale: f32, note: Option<Note>) -> Drawing {
        // Geçirdiği iyi rün, ardından taş geliyorsa ve daha önce geçirilmediyse yazılır.
        let gives = |i: usize, choice: &runes::Choice| {
            let at = self.order.iter().position(|o| *o == i).filter(|at| at + 1 < self.order.len())?;
            let earlier = |rune: &str| self.order[..at].iter().filter_map(|o| self.survey.places[*o].stone.as_ref()?.alone()).any(|c| c.good().any(|g| g == rune));
            Some(choice.good().filter(|g| !earlier(g)).collect::<Vec<_>>().join(" + ")).filter(|text| !text.is_empty())
        };
        let marks = self.survey.places.iter().enumerate().filter_map(|(i, p)| {
            let pick = p.stone.as_ref()?.alone().map(|c| (if c.amount > 1 { format!("{}x {}", c.amount, c.name) } else { c.name.clone() }, gives(i, c)));
            Some(Mark { x: p.icon.x * scale, y: p.icon.y * scale, order: self.order.iter().position(|o| *o == i).map(|at| at + 1), pick })
        });
        Drawing { scale, offset: (self.survey.offset.0 * scale, self.survey.offset.1 * scale), marks: marks.collect(), note }
    }
}

/// Tab haritasının işaretleri: küçük haritadakiler atılır. `width`: ekranın genişliği, işaretlerin ölçüsüyle.
fn on_map(mut icons: Vec<mapicons::Icon>, width: f32) -> Vec<mapicons::Icon> {
    icons.retain(|i| i.x < width - MINIMAP || i.y > MINIMAP);
    icons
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
    let mut asked = None::<Instant>;
    loop {
        let running = handle.state::<App>().surveying.load(Ordering::SeqCst);
        let wait = if running { pause(matched, alive.elapsed(), moved.elapsed()) } else { 60_000 };
        let action = match actions.recv_timeout(Duration::from_millis(wait)) {
            Ok(action) => Some(action),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        match action {
            // Yanlışlıkla basılınca seçilen taşlar silinmesin.
            Some(Action::Read) if running && plan.stones() > 0 && asked.is_none_or(|at| at.elapsed() > AGAIN) => {
                asked = Some(Instant::now());
                let key = handle.state::<App>().settings.lock().unwrap().survey_hotkey.clone();
                note = Some(Note { id: note.as_ref().map_or(1, |n| n.id + 1), key: "routeAgain", vars: json!({ "k": key }) });
                noted = Instant::now();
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
            }
            Some(Action::Finish) if running => {
                let key = plan.finish();
                note = Some(Note { id: note.as_ref().map_or(1, |n| n.id + 1), key, vars: json!({ "n": plan.order.len() }) });
                noted = Instant::now();
            }
            Some(Action::Finish) | None => {}
        }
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
                plan.survey.add(&scan.icons);
            }
        }
        // Harita eşleştiyse bilinen işaretleri izlemek yeter; izlenemeyince hepsine bakılır.
        let before = plan.survey.offset;
        let followed = if matched { follow(&mut plan.survey, view.rect, scale) } else { None };
        matched = followed.is_some();
        let mut taken = followed.unwrap_or_default();
        if matched && !scanning && full.elapsed() >= if plan.order.is_empty() && moved > full { FULL } else { REST } {
            (scanning, full) = (true, Instant::now());
            let (send, rect) = (send.clone(), view.rect);
            std::thread::spawn(move || {
                let shot = league::capture(rect);
                let icons = shot.as_ref().map(|s| on_map(mapicons::find(s, scale, None), s.w as f32 / scale)).unwrap_or_default();
                let _ = send.send(Scan { map, icons });
            });
        }
        if !matched {
            full = Instant::now();
            let shot = league::capture(view.rect);
            taken = clock();
            let found = shot.as_ref().map(|s| on_map(mapicons::find(s, scale, None), s.w as f32 / scale)).unwrap_or_default();
            matched = plan.survey.update(&found);
            if !matched && found.len() >= 6 && alive.elapsed() > SEEK && note.is_none() {
                note = Some(Note { id: 1, key: "routeOtherMap", vars: json!({ "k": settings.survey_hotkey }) });
                noted = Instant::now();
            }
        }
        if matched {
            alive = Instant::now();
            if (plan.survey.offset.0 - before.0).hypot(plan.survey.offset.1 - before.1) > 0.7 {
                moved = Instant::now();
            }
            let here = plan.survey.local(view.rect.w as f32 / scale / 2.0, PLAYER);
            plan.trail.retain(|(at, _)| at.elapsed() < Duration::from_secs(20));
            plan.trail.push((Instant::now(), here));
        }
        let inspected = handle.state::<App>().stone.lock().unwrap().clone();
        if let Some(seen) = inspected {
            let here = plan.trail.last().filter(|(at, _)| matched && seen.closed.is_some_and(|c| *at > c)).map(|(_, p)| *p);
            if let Some(key) = plan.inspect(&seen, here) {
                note = Some(Note { id: note.as_ref().map_or(1, |n| n.id + 1), key, vars: json!({ "n": plan.stones(), "k": settings.finish_hotkey }) });
                noted = Instant::now();
            }
            *handle.state::<App>().advice.lock().unwrap() = seen.stone.alone().map(|c| (c.name.clone(), c.amount));
        }

        // Harita bir an tanınmadıysa çizim olduğu gibi kalır.
        let held = !matched && alive.elapsed() < HOLD && shown.as_ref().is_some_and(|(r, _)| *r == view.rect);
        if held {
            continue;
        }
        if matched || note.is_some() {
            // Seçim sürerken ne yapılacağı hep yazar.
            let note = note.clone().or_else(|| plan.order.is_empty().then(|| {
                let n = plan.stones();
                Note { id: 0, key: if n > 0 { "routeChoosing" } else { "routeOpen" }, vars: json!({ "n": n, "k": settings.finish_hotkey }) }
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
    let status = if active {
        Status { active, visible, stones: plan.stones(), route: plan.order.len() }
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
        assert_eq!(plan.inspect(&seen, None), Some("routeChoosing"));
        assert!(plan.survey.places[2].stone.is_some() && plan.stones() == 1);
        assert_eq!(plan.inspect(&seen, None), None);
        // Harita görünmeden açılan panel, kapanınca karakterin durduğu taşa yazılır.
        seen = Inspected { since: now + Duration::from_secs(30), closed: Some(Instant::now()), stone: runes::Stone { choices: vec![choice("Öteki", "Cold")] } };
        assert_eq!(plan.inspect(&seen, None), None);
        assert_eq!(plan.inspect(&seen, Some((610.0, 90.0))), Some("routeChoosing"));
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
        // Bitince yalnızca paneli açılan iki taş sıralanır: Opulent geçiren önce.
        let orders = |plan: &Plan| plan.drawing(1.0, None).marks.iter().map(|m| (m.x, m.order, m.pick.clone().unwrap().1)).collect::<Vec<_>>();
        assert_eq!(orders(&plan), [(600.0, None, None), (1100.0, None, None)]);
        assert_eq!(plan.finish(), "routeReady");
        assert_eq!(orders(&plan), [(600.0, Some(2), None), (1100.0, Some(1), Some("Opulent".into()))]);
        assert_eq!(Plan::default().finish(), "routeNone");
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
}
