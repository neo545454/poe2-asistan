//! Expedition'da Tab haritasındaki işaretleri ekran görüntüsünden bulur ve harita kaydıkça yerlerini izler.
//! Ölçüler, 1440 piksel yüksekliğindeki ekrana göredir.

use crate::{game::Rect, league::Shot, runes::Stone};
use std::{collections::HashSet, sync::LazyLock};

const SIZE: usize = 27;
const HALF: i32 = SIZE as i32 / 2;
/// İki işaret bundan yakınsa aynı işarettir.
const SAME: f32 = 5.0;
/// Farenin işareti seçmesi için en fazla uzaklığı.
const NEAR: f32 = 22.0;
/// Harita iki bakış arasında bu kadardan az kaydıysa yalnızca bilinen işaretlerin çevresine bakmak yeter.
const AROUND: f32 = 26.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Remnant,
    Flag,
    Chest,
}

/// İşaretlerin yumuşatılmış görüntüsü (BGRA, saydam yerler karşılaştırılmaz) ve en fazla fark.
const KINDS: [(Kind, f32); 5] = [(Kind::Remnant, 25.0), (Kind::Flag, 23.0), (Kind::Chest, 15.0), (Kind::Chest, 15.5), (Kind::Chest, 15.5)];
/// Dosyada harita işaretlerinden sonra geri alma okunun görüntüsü gelir.
const ARROW: usize = KINDS.len();
static ICONS: LazyLock<Vec<[u8; SIZE * SIZE * 4]>> =
    LazyLock::new(|| include_bytes!("map-icons.bin").chunks_exact(SIZE * SIZE * 4).map(|c| c.try_into().unwrap()).collect());

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Icon {
    pub kind: Kind,
    pub x: f32,
    pub y: f32,
}

type Pixel = (i32, i32, [i32; 3]);

/// İşaretin karşılaştırılacak pikselleri, ekranın boyuna göre büyütülmüş ve karıştırılmış sırada:
/// ilk birkaçı işaretin her yanından gelir, uymayan yer hemen elenir.
fn pixels(icon: &[u8], scale: f32) -> Vec<Pixel> {
    let half = (HALF as f32 * scale).round() as i32;
    let mut all: Vec<Pixel> = Vec::new();
    for y in -half..=half {
        for x in -half..=half {
            let at = |v: i32| ((v as f32 / scale).round() as i32 + HALF).clamp(0, SIZE as i32 - 1) as usize;
            let i = (at(y) * SIZE + at(x)) * 4;
            if icon[i + 3] > 0 {
                all.push((x, y, [icon[i] as i32, icon[i + 1] as i32, icon[i + 2] as i32]));
            }
        }
    }
    let n = all.len();
    let step = (n * 5 / 13..).find(|s| gcd(*s, n) == 1).unwrap_or(1);
    (0..n).map(|i| all[i * step % n]).collect()
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Her pikselin 3x3 komşularıyla ortalaması. İşaretler yarım piksel kayık çizilebildiği için gerekir.
fn soften(shot: &Shot) -> Vec<u8> {
    let (w, h) = (shot.w as usize, shot.h as usize);
    let mut rows = vec![0u16; w * h * 4];
    for y in 0..h {
        for x in 1..w.saturating_sub(1) {
            let i = (y * w + x) * 4;
            for c in 0..3 {
                rows[i + c] = shot.bgra[i - 4 + c] as u16 + shot.bgra[i + c] as u16 + shot.bgra[i + 4 + c] as u16;
            }
        }
    }
    let mut soft = vec![0u8; w * h * 4];
    for i in w * 4..(w * h * 4).saturating_sub(w * 4) {
        soft[i] = ((rows[i - w * 4] + rows[i] + rows[i + w * 4]) / 9) as u8;
    }
    soft
}

/// İşarete `most`tan az farkla benzeyen yerler; fark ve konum. `areas` aranacak dikdörtgenlerdir (sol, üst, sağ, alt).
fn search(soft: &[u8], shot: &Shot, scale: f32, icon: &[u8], most: f32, areas: &[(i32, i32, i32, i32)]) -> Vec<(f32, i32, i32)> {
    let half = (HALF as f32 * scale).round() as i32 + 1;
    let pixels = pixels(icon, scale);
    // Uymayan yer ilk piksellerde elenir; az pikselde şans payı daha geniştir.
    let checks: Vec<(usize, i32)> = [(8, 2.0), (20, 1.7), (44, 1.45), (100, 1.25)].into_iter()
        .map(|(n, slack)| (n.min(pixels.len()), (most * slack * 3.0 * n.min(pixels.len()) as f32) as i32)).collect();
    let error = |x: i32, y: i32, quick: bool| -> Option<i32> {
        let (mut sum, mut from) = (0, 0);
        let stages = checks.iter().copied().take(if quick { checks.len() } else { 0 }).chain((!quick).then_some((pixels.len(), i32::MAX)));
        for (to, limit) in stages {
            for (dx, dy, color) in &pixels[from..to] {
                let i = (((y + dy) * shot.w + x + dx) * 4) as usize;
                let seen = &soft[i..i + 3];
                sum += ((seen[0] as i32 - color[0]).abs() + (seen[1] as i32 - color[1]).abs() + (seen[2] as i32 - color[2]).abs()).min(240);
            }
            if sum > limit {
                return None;
            }
            from = to;
        }
        Some(sum)
    };
    let mut found = Vec::new();
    for &(left, top, right, bottom) in areas {
        let (left, top, right, bottom) = (left.max(half), top.max(half), right.min(shot.w - half), bottom.min(shot.h - half));
        for y in (top..bottom).step_by(2) {
            for x in (left..right).step_by(2) {
                if error(x, y, true).is_none() {
                    continue;
                }
                let steps = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy)));
                let Some((least, (x, y))) = steps.filter_map(|(x, y)| Some((error(x, y, false)?, (x, y)))).min() else { continue };
                let least = least as f32 / (3 * pixels.len()) as f32;
                if least <= most {
                    found.push((least, x, y));
                }
            }
        }
    }
    found
}

/// Patlayıcı sayısının sağındaki geri alma okunun yeri (görüntünün pikseli).
pub fn undo_arrow(shot: &Shot, scale: f32) -> Option<(i32, i32)> {
    let soft = soften(shot);
    let area = (shot.w / 4, shot.h * 3 / 4, shot.w * 3 / 4, shot.h);
    search(&soft, shot, scale, &ICONS[ARROW], 9.0, &[area]).into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, x, y)| (x, y))
}

/// Haritayı izlemek için ekranın bakılacak parçası: en çok bilinen işareti içeren yer. Yeterli işaret yoksa boş.
pub fn busiest(icons: &[Icon], (w, h): (i32, i32), scale: f32) -> Option<Rect> {
    let (cw, ch) = (w * 2 / 5, h / 2);
    let edge = (AROUND + HALF as f32 + 2.0) * scale;
    let inside = |r: &Rect| {
        let within = |v: f32, from: i32, size: i32| v * scale > from as f32 + edge && v * scale < (from + size) as f32 - edge;
        icons.iter().filter(|i| within(i.x, r.x, r.w) && within(i.y, r.y, r.h)).count()
    };
    let around = |i: &Icon| Rect { x: ((i.x * scale) as i32 - cw / 2).clamp(0, w - cw), y: ((i.y * scale) as i32 - ch / 2).clamp(0, h - ch), w: cw, h: ch };
    icons.iter().map(around).map(|r| (inside(&r), r)).max_by_key(|(n, _)| *n).filter(|(n, _)| *n >= 6).map(|(_, r)| r)
}

/// Görüntüdeki harita işaretleri. `near` verilirse yalnızca o işaretlerin çevresine bakılır; çok daha hızlıdır.
pub fn find(shot: &Shot, scale: f32, near: Option<&[Icon]>) -> Vec<Icon> {
    let soft = soften(shot);
    let around = (AROUND * scale) as i32;
    let search = |kind: Kind, most: f32, icon: &[u8]| -> Vec<(f32, Icon)> {
        let areas = match near {
            None => vec![(0, 0, shot.w, shot.h)],
            Some(icons) => icons.iter().filter(|i| i.kind == kind).map(|i| {
                let (x, y) = ((i.x * scale) as i32, (i.y * scale) as i32);
                (x - around, y - around, x + around, y + around)
            }).collect(),
        };
        // Farklı türler sınırlarına oranla karşılaştırılır.
        search(&soft, shot, scale, icon, most, &areas).into_iter().map(|(least, x, y)| (least / most, Icon { kind, x: x as f32, y: y as f32 })).collect()
    };
    let mut found: Vec<(f32, Icon)> = std::thread::scope(|scope| {
        let jobs: Vec<_> = KINDS.iter().zip(ICONS.iter()).map(|((kind, most), icon)| scope.spawn(|| search(*kind, *most, icon))).collect();
        jobs.into_iter().flat_map(|job| job.join().unwrap_or_default()).collect()
    });
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut icons: Vec<Icon> = Vec::new();
    for (_, icon) in found {
        if icons.iter().all(|i| (i.x - icon.x).hypot(i.y - icon.y) > 9.0 * scale) {
            icons.push(icon);
        }
    }
    icons.iter().map(|i| Icon { x: i.x / scale, y: i.y / scale, ..*i }).collect()
}

#[derive(Clone, Debug)]
pub struct Place {
    pub icon: Icon,
    /// Kullanıcı bunu istemiyor.
    pub skipped: bool,
    /// Paneli açıldıysa ödülleri ve rünleri.
    pub stone: Option<Stone>,
    /// Kaç görüntüde görüldüğü; bir kez görülen yanlış okuma olabilir.
    seen: u32,
}

/// Görülen alan bu boyda karelerle tutulur.
const CELL: f32 = 40.0;
/// Bulunan her işaretin çevresi bu kadar uzağa dek görülünce harita okunmuş sayılır; sonraki işaret bundan uzakta olmaz.
const AROUND_ICON: f32 = 240.0;
/// Haritanın kenarında duvarın arkası hiç görünmez; çevrenin yüzde bu kadarı görülünce okuma biter.
const ENOUGH: usize = 90;

/// Şimdiye kadar görülen işaretler. Yerler ilk görüntüye göredir; `offset` haritanın o zamandan beri ne kadar kaydığıdır.
#[derive(Default)]
pub struct Survey {
    pub places: Vec<Place>,
    pub offset: (f32, f32),
    cells: HashSet<(i32, i32)>,
}

impl Survey {
    /// Ekranda haritanın göründüğü alanı görülmüş sayar.
    pub fn saw(&mut self, [left, top, right, bottom]: [f32; 4]) {
        let first = |v: f32| (v / CELL).ceil() as i32;
        let last = |v: f32| (v / CELL).floor() as i32;
        for y in first(top - self.offset.1)..last(bottom - self.offset.1) {
            self.cells.extend((first(left - self.offset.0)..last(right - self.offset.0)).map(|x| (x, y)));
        }
    }

    /// Haritanın yüzde kaçı okundu: bulunan işaretlerin çevresindeki karelerin görülenleri.
    pub fn percent(&self) -> u32 {
        let reach = (AROUND_ICON / CELL) as i32;
        let mut wanted = HashSet::new();
        for place in self.places.iter().filter(|p| p.seen > 1) {
            let (cx, cy) = ((place.icon.x / CELL).floor() as i32, (place.icon.y / CELL).floor() as i32);
            for dy in -reach..=reach {
                wanted.extend((-reach..=reach).filter(|dx| dx * dx + dy * dy <= reach * reach).map(|dx| (cx + dx, cy + dy)));
            }
        }
        if wanted.is_empty() {
            return 0;
        }
        let seen = wanted.iter().filter(|c| self.cells.contains(c)).count();
        (seen * 100 * 100 / (wanted.len() * ENOUGH)).min(100) as u32
    }

    /// Görülen remnant, işaret bayrağı ve sandıkların sayısı.
    pub fn counts(&self) -> [usize; 3] {
        [Kind::Remnant, Kind::Flag, Kind::Chest].map(|kind| self.places.iter().filter(|p| p.icon.kind == kind && p.seen > 1).count())
    }

    /// Yeni görüntüyü eskisiyle eşleştirir. Harita açık değilse ya da başka bir haritaysa false.
    pub fn update(&mut self, icons: &[Icon]) -> bool {
        if icons.len() < 3 {
            return false;
        }
        if self.places.is_empty() {
            self.offset = (0.0, 0.0);
        } else {
            let Some(offset) = self.shift(icons) else { return false };
            self.offset = offset;
        }
        for icon in icons {
            let at = Icon { x: icon.x - self.offset.0, y: icon.y - self.offset.1, ..*icon };
            match self.places.iter_mut().find(|p| (p.icon.x - at.x).hypot(p.icon.y - at.y) <= SAME) {
                Some(place) => place.seen += 1,
                None => self.places.push(Place { icon: at, skipped: false, stone: None, seen: 1 }),
            }
        }
        true
    }

    /// Arka planda yapılan taramanın işaretlerini ekler. Tarama biraz eskidir; haritanın şimdiki yeri değişmez.
    /// Haritanın tarama sırasındaki yerini döndürür; eşleşmediyse boş.
    pub fn add(&mut self, icons: &[Icon]) -> Option<(f32, f32)> {
        let now = self.offset;
        let then = self.update(icons).then_some(self.offset);
        self.offset = now;
        then
    }

    /// En çok işareti üst üste getiren kayma.
    fn shift(&self, icons: &[Icon]) -> Option<(f32, f32)> {
        let pairs: Vec<(f32, f32)> = icons
            .iter()
            .flat_map(|i| self.places.iter().filter(|p| p.icon.kind == i.kind).map(|p| (i.x - p.icon.x, i.y - p.icon.y)))
            .collect();
        let close = |a: &(f32, f32), b: &(f32, f32)| (a.0 - b.0).abs() <= 3.0 && (a.1 - b.1).abs() <= 3.0;
        let far = |a: &(f32, f32)| (a.0 - self.offset.0).hypot(a.1 - self.offset.1);
        let (count, best) = pairs
            .iter()
            .map(|a| (pairs.iter().filter(|b| close(a, b)).count(), *a))
            // Eşitlikte önceki yere en yakını.
            .max_by(|a, b| a.0.cmp(&b.0).then(far(&b.1).total_cmp(&far(&a.1))))?;
        if count < 3 || count < 6 && count * 5 < icons.len().min(self.places.len()) * 2 {
            return None;
        }
        let agreeing: Vec<_> = pairs.iter().filter(|b| close(&best, b)).collect();
        let mean = |f: fn(&(f32, f32)) -> f32| agreeing.iter().map(|p| f(p)).sum::<f32>() / agreeing.len() as f32;
        Some((mean(|p| p.0), mean(|p| p.1)))
    }

    /// Verilen yerden (ilk görüntünün ölçüsüyle) en çok `far` uzaktaki remnantlar ve uzaklıkları.
    pub fn remnants_near(&self, (x, y): (f32, f32), far: f32) -> Vec<(usize, f32)> {
        let known = self.places.iter().enumerate().filter(|(_, p)| p.icon.kind == Kind::Remnant && p.seen > 1);
        known.map(|(i, p)| (i, (p.icon.x - x).hypot(p.icon.y - y))).filter(|n| n.1 <= far).collect()
    }

    pub fn keep_all(&mut self) {
        self.places.iter_mut().for_each(|p| p.skipped = false);
    }

    /// Bilinen işaretlerin son görüntüdeki yerleri.
    pub fn expected(&self) -> Vec<Icon> {
        self.places.iter().map(|p| Icon { x: p.icon.x + self.offset.0, y: p.icon.y + self.offset.1, ..p.icon }).collect()
    }

    /// Ekrandaki noktayı ilk görüntünün ölçüsüne çevirir.
    pub fn local(&self, x: f32, y: f32) -> (f32, f32) {
        (x - self.offset.0, y - self.offset.1)
    }

    /// Farenin altındaki işareti rotadan çıkarır ya da geri alır; orada işaret yoksa false.
    pub fn toggle(&mut self, x: f32, y: f32) -> bool {
        let (x, y) = self.local(x, y);
        let away = |p: &Place| (p.icon.x - x).hypot(p.icon.y - y);
        let near = (0..self.places.len()).filter(|i| away(&self.places[*i]) <= NEAR).min_by(|a, b| away(&self.places[*a]).total_cmp(&away(&self.places[*b])));
        if let Some(i) = near {
            self.places[i].skipped ^= true;
        }
        near.is_some()
    }

    /// Kullanıcının istemedikleri.
    pub fn skipped(&self) -> impl Iterator<Item = &Place> {
        self.places.iter().filter(|p| p.skipped)
    }

    /// Rotaya girecek, birden çok kez görülmüş işaretler: remnant'lar ya da geri kalanlar.
    pub fn wanted(&self, remnants: bool) -> impl Iterator<Item = &Place> {
        self.places.iter().filter(move |p| !p.skipped && p.seen > 1 && (p.icon.kind == Kind::Remnant) == remnants)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gri, desenli zemine işaretleri çizer.
    fn draw(w: i32, h: i32, icons: &[(usize, i32, i32)]) -> Shot {
        let mut bgra: Vec<u8> = (0..w * h).flat_map(|i| [(60 + i * 7 % 23) as u8, (62 + i * 5 % 19) as u8, (66 + i * 3 % 29) as u8, 255]).collect();
        for (icon, cx, cy) in icons {
            for (dx, dy, color) in pixels(&ICONS[*icon], 1.0) {
                let i = (((cy + dy) * w + cx + dx) * 4) as usize;
                for c in 0..3 {
                    bgra[i + c] = color[c] as u8;
                }
            }
        }
        Shot { w, h, bgra }
    }

    #[test]
    fn finds_icons_and_follows_the_map() {
        let places = [(0, 60, 60), (0, 200, 90), (1, 120, 150), (2, 260, 200), (3, 300, 60), (4, 80, 220)];
        let first = find(&draw(400, 300, &places), 1.0, None);
        assert_eq!(first.len(), 6, "{first:?}");
        assert_eq!(first.iter().filter(|i| i.kind == Kind::Remnant).count(), 2);
        let mut survey = Survey::default();
        assert!(survey.update(&first));
        assert!(survey.toggle(205.0, 92.0));
        // Harita kaydı, yeni bir işaret göründü.
        let moved: Vec<_> = places.iter().map(|(k, x, y)| (*k, x + 31, y - 17)).chain([(0, 350, 250)]).collect();
        assert!(survey.update(&find(&draw(400, 300, &moved), 1.0, None)));
        assert!((survey.offset.0 - 31.0).abs() < 1.5 && (survey.offset.1 + 17.0).abs() < 1.5, "{:?}", survey.offset);
        assert_eq!((survey.places.len(), survey.skipped().count(), survey.wanted(true).count() + survey.wanted(false).count()), (7, 1, 5));
        // Aynı yere ikinci basış geri alır; boş yere basmak bir şey değiştirmez.
        assert!(survey.toggle(231.0, 73.0));
        assert!(!survey.toggle(20.0, 280.0));
        assert_eq!((survey.places.len(), survey.skipped().count()), (7, 0));
        // Geç gelen eski bir tarama yeni işareti ekler ama haritayı geri kaydırmaz.
        let old: Vec<_> = first.iter().copied().chain([Icon { kind: Kind::Remnant, x: 20.0, y: 280.0 }]).collect();
        let at = survey.offset;
        survey.add(&old);
        assert_eq!((survey.offset, survey.places.len()), (at, 8));
        // Harita kapalı ve başka harita.
        assert!(!survey.update(&find(&draw(400, 300, &[]), 1.0, None)));
        assert!(!survey.update(&find(&draw(400, 300, &[(0, 60, 60), (0, 90, 200), (0, 350, 40), (0, 300, 260), (0, 180, 130)]), 1.0, None)));
    }

    #[test]
    fn follows_the_part_with_most_icons() {
        let icon = |x, y| Icon { kind: Kind::Chest, x, y };
        let mut icons: Vec<_> = (0..6).map(|i| icon(700.0 + i as f32 * 40.0, 500.0)).collect();
        let part = busiest(&icons, (1000, 1000), 1.0).unwrap();
        assert!(part.x + part.w <= 1000 && part.y < 460 && part.y + part.h > 540);
        icons.pop();
        assert_eq!(busiest(&icons, (1000, 1000), 1.0), None);
    }

    #[test]
    fn knows_when_the_whole_map_was_seen() {
        let icon = |x, y| Icon { kind: Kind::Remnant, x, y };
        let icons = [icon(300.0, 300.0), icon(500.0, 300.0), icon(700.0, 400.0)];
        let mut survey = Survey::default();
        assert_eq!(survey.percent(), 0);
        for _ in 0..2 {
            assert!(survey.update(&icons));
        }
        survey.saw([0.0, 0.0, 800.0, 700.0]);
        assert!((60..100).contains(&survey.percent()), "{}", survey.percent());
        // Oyuncu sağa yürüdü: harita sola kaydı.
        assert!(survey.update(&icons.map(|i| Icon { x: i.x - 260.0, ..i })));
        survey.saw([0.0, 0.0, 800.0, 700.0]);
        assert_eq!((survey.percent(), survey.counts()), (100, [3, 0, 0]));
        // Duvarın arkasında kalan ince bir şerit okumayı bitmemiş göstermez.
        survey.cells.retain(|(x, _)| *x > 2);
        assert_eq!(survey.percent(), 100);
        // Kenarda yeni bir işaret çıkarsa okunacak yer yeniden artar.
        for _ in 0..2 {
            assert!(survey.update(&[icon(240.0, 300.0), icon(440.0, 400.0), icon(790.0, 650.0), icon(40.0, 300.0)]));
        }
        assert!(survey.percent() < 100);
    }

    /// Kaydedilmiş görüntünün üstünde küçük bir ekranı gezdirir: SHOT (ham BGRA), SHOT_SIZE=1657x1256
    #[test]
    #[ignore]
    fn joins_the_map_while_walking() {
        let size = std::env::var("SHOT_SIZE").unwrap();
        let (w, h) = size.split_once('x').unwrap();
        let shot = Shot { w: w.parse().unwrap(), h: h.parse().unwrap(), bgra: std::fs::read(std::env::var("SHOT").unwrap()).unwrap() };
        let all = find(&shot, 1.0, None);
        let (vw, vh) = (900, 760);
        let mut survey = Survey::default();
        let mut worst = 0f32;
        let path = (0..=50).map(|i| (i * 15, 0)).chain((0..=33).map(|i| (750, i * 15))).chain((0..=50).map(|i| (750 - i * 15, 495)));
        for (step, (x, y)) in path.enumerate() {
            let view = crate::rewards::crop(&shot, crate::game::Rect { x, y, w: vw, h: vh });
            let icons = if step % 8 > 1 { find(&view, 1.0, Some(&survey.expected())) } else { find(&view, 1.0, None) };
            assert!(survey.update(&icons), "adım {step}");
            survey.saw([0.0, 0.0, vw as f32, vh as f32]);
            worst = worst.max((survey.offset.0 + x as f32).abs()).max((survey.offset.1 + y as f32).abs());
            if step % 20 == 0 {
                println!("adım {step}: %{} {:?}", survey.percent(), survey.counts());
            }
        }
        println!("en büyük kayma hatası {worst:.1} piksel; toplam {:?}, tek görüntüde {}", survey.counts(), all.len());
        assert!(worst < 3.0);
    }

    /// Kaydedilmiş bir görüntüyü okur: SHOT (ham BGRA), SHOT_SIZE=1657x1256
    #[test]
    #[ignore]
    fn reads_a_shot() {
        let size = std::env::var("SHOT_SIZE").unwrap();
        let (w, h) = size.split_once('x').unwrap();
        let shot = Shot { w: w.parse().unwrap(), h: h.parse().unwrap(), bgra: std::fs::read(std::env::var("SHOT").unwrap()).unwrap() };
        let start = std::time::Instant::now();
        let icons = find(&shot, 1.0, None);
        println!("{} ms", start.elapsed().as_millis());
        let start = std::time::Instant::now();
        assert_eq!(find(&shot, 1.0, Some(&icons)).len(), icons.len());
        println!("izleme {} ms", start.elapsed().as_millis());
        for i in &icons {
            println!("{:?} {} {}", i.kind, i.x, i.y);
        }
        for line in crate::league::read_large(&shot).unwrap().iter().chain(&crate::league::read(&shot).unwrap()).filter(|l| l.text.chars().any(|c| c.is_ascii_digit())) {
            println!("{:?} {:.3} {:.3}", line.text, line.x, line.y);
        }
    }
}
