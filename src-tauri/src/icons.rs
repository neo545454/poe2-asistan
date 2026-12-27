//! Envanterde, karakterin üstünde, tribute ya da stash penceresinde duran item'ı simgesinden tanır.
//! Ekranın yalnızca yeni durulan yerlerine bakılır; oynayan yerler (dövüş) ve daha önce bakılmış yerler atlanır.

use crate::{game::Rect, league::Shot};

/// Bir envanter karesinin oyun yüksekliğine oranı (1440'ta 70 piksel).
const CELL: f32 = 70.2 / 1440.0;
/// poecdn simgelerinde bir karenin pikseli.
const SOURCE: f32 = 47.0;
/// Kabaca aramada ve kesin karşılaştırmada bir karenin pikseli.
const COARSE: usize = 8;
const FINE: usize = 24;
const PAD: usize = 4;
/// Kabaca aramada simge başına bakılan nokta sayısı.
const POINTS: usize = 48;
const MAYBE: f32 = 0.5;
const SURE: f32 = 0.86;
const SCALES: [f32; 3] = [0.97, 1.0, 1.03];
/// Az noktayla renk elemesinin nokta sayısı ve geçme puanı.
const QUICK: usize = 120;
const LIKELY: f32 = 0.72;
/// Bir bakışta kesin karşılaştırılacak en çok yer.
const MOST: usize = 120;

pub struct Icon {
    /// Kaç kare kapladığı.
    pub w: usize,
    pub h: usize,
    /// Kabaca aramanın noktaları; değerlerin ortalaması 0, boyu 1.
    coarse: Vec<(usize, usize, f32)>,
    /// Saydam olmayan noktalar; her rengin ortalaması 0, tamamının boyu 1.
    fine: Points,
    /// `fine`dan seyrek seçilmiş noktalar.
    quick: Points,
}

type Points = Vec<(usize, usize, [f32; 3])>;

/// Her rengin ortalamasını 0, tamamının boyunu 1 yapar; önceki boyunu döndürür.
fn normalize(points: &mut Points) -> f32 {
    for c in 0..3 {
        let mean = points.iter().map(|p| p.2[c]).sum::<f32>() / points.len() as f32;
        points.iter_mut().for_each(|p| p.2[c] -= mean);
    }
    let size = points.iter().flat_map(|p| p.2).map(|v| v * v).sum::<f32>().sqrt();
    points.iter_mut().for_each(|p| p.2.iter_mut().for_each(|v| *v /= size.max(1e-6)));
    size
}

#[derive(Clone, Debug)]
pub struct Seen {
    pub icon: usize,
    pub area: Rect,
    pub score: f32,
}

/// Her hedef piksel için kaynak pikseller ve payları.
fn shares(from: f32, length: f32, out: usize, limit: usize) -> Vec<Vec<(usize, f32)>> {
    let step = length / out as f32;
    let share = |i: usize| {
        let (a, b) = (from + i as f32 * step, from + (i + 1) as f32 * step);
        (a.floor().max(0.0) as usize..(b.ceil().max(0.0) as usize).min(limit)).map(|p| (p, (b.min(p as f32 + 1.0) - a.max(p as f32)).max(0.0))).collect()
    };
    (0..out).map(share).collect()
}

/// Alanın küçültülmüşü: renkler (kaynaktaki sırayla) ve saydamlık. `alpha` yoksa bütün pikseller tam sayılır.
fn shrink(data: &[u8], (w, h): (usize, usize), [x, y, aw, ah]: [f32; 4], (ow, oh): (usize, usize), alpha: bool) -> Vec<[f32; 4]> {
    let (columns, rows) = (shares(x, aw, ow, w), shares(y, ah, oh, h));
    let mut out = Vec::with_capacity(ow * oh);
    for row in &rows {
        for column in &columns {
            let (mut sum, mut all) = ([0f32; 4], 0f32);
            for &(py, sy) in row {
                for &(px, sx) in column {
                    let p = &data[(py * w + px) * 4..][..4];
                    let part = sx * sy;
                    let weight = if alpha { part * p[3] as f32 / 255.0 } else { part };
                    (0..3).for_each(|c| sum[c] += p[c] as f32 * weight);
                    sum[3] += weight;
                    all += part;
                }
            }
            let weight = sum[3].max(1e-6);
            out.push([sum[0] / weight, sum[1] / weight, sum[2] / weight, sum[3] / all.max(1e-6)]);
        }
    }
    out
}

fn light(p: &[f32; 4]) -> f32 {
    // Renk sırası (RGB ya da BGR) sonucu değiştirmesin.
    (p[0] + p[1] * 2.0 + p[2]) / 4.0
}

impl Icon {
    pub fn decode(file: &[u8]) -> Option<Self> {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(file));
        decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        let mut reader = decoder.read_info().ok()?;
        let mut data = vec![0; reader.output_buffer_size()?];
        let info = reader.next_frame(&mut data).ok()?;
        if info.color_type != png::ColorType::Rgba {
            return None;
        }
        data.truncate(info.buffer_size());
        // Ekran görüntüsündeki gibi mavi başa gelir.
        data.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        Self::new(&data, info.width as usize, info.height as usize)
    }

    fn new(bgra: &[u8], width: usize, height: usize) -> Option<Self> {
        let cells = |length: usize| (length as f32 / SOURCE).round() as usize;
        let (w, h) = (cells(width), cells(height));
        if !(1..=4).contains(&w) || !(1..=5).contains(&h) {
            return None;
        }
        // İnce item'ların (mızrak, asa) küçük ölçekte tam dolu noktası azdır.
        let points = |cell: usize, solid: f32| {
            let (ow, oh) = (w * cell, h * cell);
            let all = shrink(bgra, (width, height), [0.0, 0.0, width as f32, height as f32], (ow, oh), true);
            all.into_iter().enumerate().filter(|(_, p)| p[3] > solid).map(|(i, p)| (i % ow, i / ow, p)).collect::<Vec<_>>()
        };
        let solid = points(COARSE, 0.6);
        if solid.len() < 6 {
            return None;
        }
        // Noktalar simgenin her yanından gelsin.
        let count = solid.len().min(POINTS);
        let mut coarse: Vec<_> = (0..count).map(|i| &solid[i * solid.len() / count]).map(|(x, y, p)| (*x, *y, light(p))).collect();
        let mean = coarse.iter().map(|p| p.2).sum::<f32>() / count as f32;
        coarse.iter_mut().for_each(|p| p.2 -= mean);
        let size = coarse.iter().map(|p| p.2 * p.2).sum::<f32>().sqrt();
        coarse.iter_mut().for_each(|p| p.2 /= size.max(1e-6));

        let mut fine: Points = points(FINE, 0.9).into_iter().map(|(x, y, p)| (x, y, [p[0], p[1], p[2]])).collect();
        let count = fine.len().min(QUICK);
        let mut quick: Points = (0..count).map(|i| fine[i * fine.len() / count]).collect();
        let size = normalize(&mut fine).min(normalize(&mut quick));
        (size > 1.0 && fine.len() > 60).then_some(Self { w, h, coarse, fine, quick })
    }

    /// İki simgenin çizimi aynı mı (Runemastered hâli gibi)?
    pub fn same(&self, other: &Icon) -> bool {
        if (self.w, self.h) != (other.w, other.h) || self.fine.len().abs_diff(other.fine.len()) * 20 > self.fine.len() {
            return false;
        }
        let mut colors = vec![[0f32; 3]; self.w * self.h * FINE * FINE];
        other.fine.iter().for_each(|(x, y, c)| colors[y * self.w * FINE + x] = *c);
        self.fine.iter().map(|(x, y, c)| (0..3).map(|i| c[i] * colors[y * self.w * FINE + x][i]).sum::<f32>()).sum::<f32>() > 0.97
    }
}

/// Ekranın bir yerinin `FINE` ölçeğinde, her yandan `PAD` taşan hâli.
struct Patch {
    w: usize,
    data: Vec<[f32; 4]>,
}

impl Patch {
    fn new(shot: &Shot, [x, y]: [f32; 2], (w, h): (usize, usize), cell: f32) -> Option<Self> {
        let pad = PAD as f32 * cell / FINE as f32;
        let area = [x - pad, y - pad, w as f32 * cell + 2.0 * pad, h as f32 * cell + 2.0 * pad];
        if area[0] < 0.0 || area[1] < 0.0 || area[0] + area[2] > shot.w as f32 || area[1] + area[3] > shot.h as f32 {
            return None;
        }
        let size = (w * FINE + 2 * PAD, h * FINE + 2 * PAD);
        Some(Self { w: size.0, data: shrink(&shot.bgra, (shot.w as usize, shot.h as usize), area, size, false) })
    }

    /// Simgeye benzerlik (-1…1). Renklerin ortalaması çıkarıldığı için karenin zemin rengi ve parlaklığı etkilemez.
    fn score(&self, points: &Points, dx: usize, dy: usize) -> f32 {
        let (mut sum, mut squares, mut dot) = ([0f32; 3], 0f32, 0f32);
        for (x, y, color) in points {
            let p = &self.data[(y + dy) * self.w + x + dx];
            for c in 0..3 {
                sum[c] += p[c];
                squares += p[c] * p[c];
                dot += p[c] * color[c];
            }
        }
        let spread = squares - sum.iter().map(|s| s * s).sum::<f32>() / points.len() as f32;
        dot / spread.max(1.0).sqrt()
    }

    fn best(&self, points: &Points, from: (usize, usize), reach: usize) -> (f32, usize, usize) {
        let range = |at: usize| at.saturating_sub(reach)..=(at + reach).min(2 * PAD);
        let all = range(from.1).flat_map(|dy| range(from.0).map(move |dx| (dx, dy)));
        all.map(|(dx, dy)| (self.score(points, dx, dy), dx, dy)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or_default()
    }
}

#[derive(Default)]
pub struct Finder {
    /// Ekranın `COARSE` ölçeğindeki parlaklığı.
    small: Vec<f32>,
    size: (usize, usize),
    /// Her karenin kaç bakıştır değişmediği.
    still: Vec<u8>,
    seen: Vec<Seen>,
}

impl Finder {
    /// Her yere yeniden bakılsın.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn seen(&self) -> &[Seen] {
        &self.seen
    }

    /// `wanted`: aranan simgeler; ötekiler yalnızca karışmasın diye karşılaştırılır.
    pub fn scan(&mut self, shot: &Shot, icons: &[Icon], wanted: &[bool]) -> &[Seen] {
        let cell = shot.h as f32 * CELL;
        let step = cell / COARSE as f32;
        let size = ((shot.w as f32 / step) as usize, (shot.h as f32 / step) as usize);
        let area = [0.0, 0.0, size.0 as f32 * step, size.1 as f32 * step];
        let small: Vec<f32> = shrink(&shot.bgra, (shot.w as usize, shot.h as usize), area, size, false).iter().map(light).collect();
        let blocks = (size.0 / COARSE, size.1 / COARSE);
        if self.size != size {
            (self.size, self.still, self.seen) = (size, vec![0; blocks.0 * blocks.1], Vec::new());
            self.small = small;
            return &self.seen;
        }
        for (i, still) in self.still.iter_mut().enumerate() {
            let (bx, by) = (i % blocks.0 * COARSE, i / blocks.0 * COARSE);
            let moved = (by..by + COARSE).flat_map(|y| (bx..bx + COARSE).map(move |x| y * size.0 + x)).map(|at| (small[at] - self.small[at]).abs()).sum::<f32>();
            *still = if moved > 1.5 * (COARSE * COARSE) as f32 { 0 } else { still.saturating_add(1) };
        }
        self.small = small;

        // Altı değişen işaret (üstüne gelince zemini parlayan item gibi) yerinde yeniden sınanır.
        let still = |r: &Rect| {
            let at = |v: i32, most: usize| ((v.max(0) as f32 / cell) as usize).min(most - 1);
            let (xs, ys) = (at(r.x, blocks.0)..=at(r.x + r.w - 1, blocks.0), at(r.y, blocks.1)..=at(r.y + r.h - 1, blocks.1));
            ys.into_iter().all(|y| xs.clone().all(|x| self.still[y * blocks.0 + x] > 0))
        };
        let kept: Vec<Seen> = std::mem::take(&mut self.seen)
            .into_iter()
            .filter(|s| wanted.get(s.icon) == Some(&true))
            .filter(|s| still(&s.area) || {
                let icon = &icons[s.icon];
                let patch = Patch::new(shot, [s.area.x as f32, s.area.y as f32], (icon.w, icon.h), s.area.w as f32 / icon.w as f32);
                patch.is_some_and(|p| p.best(&icon.fine, (PAD, PAD), 1).0 >= SURE)
            })
            .collect();
        self.seen = kept;

        let mut maybe: Vec<(f32, usize, usize, usize)> = Vec::new();
        let mut shapes: Vec<(usize, usize)> = icons.iter().zip(wanted).filter(|(_, w)| **w).map(|(i, _)| (i.w, i.h)).collect();
        shapes.sort_unstable();
        shapes.dedup();
        for shape in shapes {
            let places = self.fresh(shape, blocks);
            if places.is_empty() {
                continue;
            }
            for (at, icon) in icons.iter().enumerate().filter(|(i, icon)| wanted[*i] && (icon.w, icon.h) == shape) {
                let points: Vec<(usize, f32)> = icon.coarse.iter().map(|(x, y, v)| (y * size.0 + x, *v)).collect();
                let mut hits: Vec<(f32, usize, usize, usize)> = Vec::new();
                for &(x, y) in &places {
                    let base = y * size.0 + x;
                    let (mut sum, mut squares, mut dot) = (0f32, 0f32, 0f32);
                    for (offset, value) in &points {
                        let v = self.small[base + offset];
                        sum += v;
                        squares += v * v;
                        dot += v * value;
                    }
                    let spread = squares - sum * sum / points.len() as f32;
                    // Düz zemin hiçbir simgeye benzemez.
                    if dot > 0.0 && spread > 30.0 * points.len() as f32 && dot * dot > MAYBE * MAYBE * spread {
                        hits.push((dot / spread.sqrt(), at, x, y));
                    }
                }
                hits.sort_by(|a, b| b.0.total_cmp(&a.0));
                // Küçük simgelere kaba ölçekte çok yer benzer.
                let most = 12 + 60 / (icon.w * icon.h);
                let mut own: Vec<(f32, usize, usize, usize)> = Vec::new();
                for hit in hits {
                    if own.len() < most && own.iter().all(|o| o.2.abs_diff(hit.2).max(o.3.abs_diff(hit.3)) > 1) {
                        own.push(hit);
                    }
                }
                maybe.extend(own.into_iter().filter_map(|(_, at, x, y)| {
                    let patch = Patch::new(shot, [x as f32 * step, y as f32 * step], shape, cell)?;
                    let score = patch.best(&icon.quick, (PAD, PAD), PAD).0;
                    (score >= LIKELY).then_some((score, at, x, y))
                }));
            }
        }
        maybe.sort_by(|a, b| b.0.total_cmp(&a.0));
        maybe.truncate(MOST);
        let mut found: Vec<Seen> = maybe.into_iter().filter_map(|(_, at, x, y)| verify(shot, icons, at, [x as f32 * step, y as f32 * step], cell)).collect();
        found.sort_by(|a, b| b.score.total_cmp(&a.score));
        for new in found {
            let apart = |o: &Seen| {
                let gap = |a: i32, aw: i32, b: i32, bw: i32| (a + aw).min(b + bw) - a.max(b);
                let half = cell as i32 / 2;
                gap(o.area.x, o.area.w, new.area.x, new.area.w) < half || gap(o.area.y, o.area.h, new.area.y, new.area.h) < half
            };
            if wanted[new.icon] && self.seen.iter().all(apart) {
                self.seen.push(new);
            }
        }
        &self.seen
    }

    /// Simgenin sığdığı, kapladığı yer duran ve en az bir köşesi ya da ortası yeni durulan konumlar.
    fn fresh(&self, (w, h): (usize, usize), blocks: (usize, usize)) -> Vec<(usize, usize)> {
        let (w, h) = (w * COARSE, h * COARSE);
        let still = |x: usize, y: usize| self.still[(y / COARSE).min(blocks.1 - 1) * blocks.0 + (x / COARSE).min(blocks.0 - 1)];
        let mut places = Vec::new();
        for y in 0..self.size.1.saturating_sub(h) {
            for x in 0..self.size.0.saturating_sub(w) {
                let all = [still(x, y), still(x + w / 2, y + h / 2), still(x + w - 1, y + h - 1)];
                if all.iter().all(|s| *s > 0) && all.contains(&1) {
                    places.push((x, y));
                }
            }
        }
        places
    }
}

/// Kaba yerdeki item'ı bütün renkleriyle karşılaştırır. Aynı boydaki başka bir simge daha çok benziyorsa o döner.
fn verify(shot: &Shot, icons: &[Icon], at: usize, [x, y]: [f32; 2], cell: f32) -> Option<Seen> {
    let icon = &icons[at];
    let patches = SCALES.iter().filter_map(|scale| {
        let size = cell * scale;
        // Boy değişince simgenin ortası yerinde kalsın.
        let place = [x + icon.w as f32 * (cell - size) / 2.0, y + icon.h as f32 * (cell - size) / 2.0];
        let patch = Patch::new(shot, place, (icon.w, icon.h), size)?;
        let best = patch.best(&icon.fine, (PAD, PAD), PAD);
        Some((best, place, size))
    });
    let ((score, dx, dy), place, size) = patches.max_by(|a, b| a.0 .0.total_cmp(&b.0 .0))?;
    if score < LIKELY {
        return None;
    }
    // Ayrıntılı küçük simgelerde yarım piksellik kayma bile puanı düşürür.
    let unit = size / FINE as f32;
    let corner = [place[0] + (dx as f32 - PAD as f32) * unit, place[1] + (dy as f32 - PAD as f32) * unit];
    let halves = [-0.5, 0.0, 0.5].into_iter().flat_map(|a| [-0.5, 0.0, 0.5].map(|b| [corner[0] + a * unit, corner[1] + b * unit]));
    let refined = halves.filter_map(|place| {
        let patch = Patch::new(shot, place, (icon.w, icon.h), size)?;
        Some((patch.score(&icon.fine, PAD, PAD), place, patch))
    });
    let (score, place, patch) = refined.max_by(|a, b| a.0.total_cmp(&b.0))?;
    if score < SURE {
        return None;
    }
    let others = icons.iter().enumerate().filter(|(i, o)| *i != at && (o.w, o.h) == (icon.w, icon.h));
    let rival = others.map(|(i, o)| (patch.best(&o.fine, (PAD, PAD), 1).0, i)).max_by(|a, b| a.0.total_cmp(&b.0)).filter(|r| r.0 > score);
    let (score, winner) = rival.unwrap_or((score, at));
    let area = Rect {
        x: place[0].round() as i32,
        y: place[1].round() as i32,
        w: (icon.w as f32 * size).round() as i32,
        h: (icon.h as f32 * size).round() as i32,
    };
    Some(Seen { icon: winner, area, score })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Tekrarlanabilir sayılar (0–255).
    pub fn noise(seed: u32) -> impl FnMut() -> u8 {
        let mut state = seed.wrapping_mul(2654435761) | 1;
        move || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state >> 11) as u8
        }
    }

    /// Yumuşak lekelerden bir simge; kenarları saydam.
    fn picture(seed: u32, w: usize, h: usize) -> Vec<u8> {
        let mut next = noise(seed);
        let spots: Vec<[f32; 6]> = (0..14 * w * h).map(|_| [next() as f32 / 255.0 * 47.0 * w as f32, next() as f32 / 255.0 * 47.0 * h as f32, 4.0 + next() as f32 / 40.0, next() as f32, next() as f32, next() as f32]).collect();
        let (pw, ph) = (47 * w, 47 * h);
        (0..pw * ph)
            .flat_map(|i| {
                let (x, y) = ((i % pw) as f32, (i / pw) as f32);
                let mut color = [40.0, 40.0, 40.0];
                for s in &spots {
                    if (x - s[0]).hypot(y - s[1]) < s[2] {
                        color = [s[3], s[4], s[5]];
                    }
                }
                let edge = x.min(y).min(pw as f32 - 1.0 - x).min(ph as f32 - 1.0 - y);
                [color[0] as u8, color[1] as u8, color[2] as u8, if edge < 4.0 { 0 } else { 255 }]
            })
            .collect()
    }

    /// Simgeyi oyunun yapacağı gibi büyütüp zeminin üstüne çizer.
    pub fn paste(shot: &mut Shot, picture: &[u8], (pw, ph): (usize, usize), (x, y): (i32, i32), cell: f32) {
        let scale = cell / SOURCE;
        let (w, h) = ((pw as f32 * scale) as i32, (ph as f32 * scale) as i32);
        for oy in 0..h {
            for ox in 0..w {
                let (sx, sy) = (((ox as f32 + 0.5) / scale - 0.5).clamp(0.0, pw as f32 - 1.001), ((oy as f32 + 0.5) / scale - 0.5).clamp(0.0, ph as f32 - 1.001));
                let (ix, iy, fx, fy) = (sx as usize, sy as usize, sx.fract(), sy.fract());
                let mut sum = [0f32; 4];
                for (px, py, part) in [(ix, iy, (1.0 - fx) * (1.0 - fy)), (ix + 1, iy, fx * (1.0 - fy)), (ix, iy + 1, (1.0 - fx) * fy), (ix + 1, iy + 1, fx * fy)] {
                    let p = &picture[(py.min(ph - 1) * pw + px.min(pw - 1)) * 4..][..4];
                    let a = p[3] as f32 / 255.0 * part;
                    (0..3).for_each(|c| sum[c] += p[c] as f32 * a);
                    sum[3] += a;
                }
                let at = (((y + oy) * shot.w + x + ox) * 4) as usize;
                for c in 0..3 {
                    // Unique item'ın karesinin zemini kahverengidir.
                    let ground = [14.0, 30.0, 52.0][c];
                    shot.bgra[at + c] = (sum[c] + ground * (1.0 - sum[3])) as u8;
                }
            }
        }
    }

    pub fn empty(w: i32, h: i32, seed: u32) -> Shot {
        let mut next = noise(seed);
        Shot { w, h, bgra: (0..w * h).flat_map(|i| { let v = 20 + (i % w / 90 + i / w / 70) as u8 % 9 * 12 + next() / 16; [v, v, v / 2 + 20, 255] }).collect() }
    }

    #[test]
    fn finds_icons_when_the_screen_settles() {
        let pictures: Vec<_> = [(1, 1, 1), (2, 1, 1), (3, 2, 1), (4, 2, 2), (5, 2, 4), (6, 2, 4)].map(|(seed, w, h)| (picture(seed, w, h), w, h)).into();
        let icons: Vec<Icon> = pictures.iter().map(|(p, w, h)| Icon::new(p, 47 * w, 47 * h).unwrap()).collect();
        let wanted = [true, false, true, true, true, false];
        let mut shot = empty(1280, 720, 9);
        let mut finder = Finder::default();
        let cell = 35.1;
        for (i, at) in [(300, 200), (400, 200), (500, 203), (607, 300), (700, 311), (900, 311)].into_iter().enumerate() {
            let (p, w, h) = &pictures[i];
            paste(&mut shot, p, (47 * w, 47 * h), at, cell);
        }
        // İlk bakışta neyin durduğu bilinmez.
        assert!(finder.scan(&shot, &icons, &wanted).is_empty());
        let mut seen: Vec<_> = finder.scan(&shot, &icons, &wanted).iter().map(|s| (s.icon, s.area.x, s.area.y)).collect();
        seen.sort_unstable();
        assert_eq!(seen.iter().map(|s| s.0).collect::<Vec<_>>(), [0, 2, 3, 4], "{seen:?}");
        assert!(seen.iter().zip([(300, 200), (500, 203), (607, 300), (700, 311)]).all(|(s, at)| (s.1 - at.0).abs() <= 2 && (s.2 - at.1).abs() <= 2), "{seen:?}");
        // Duran ekranda işaretler kalır; item gidince silinir.
        assert_eq!(finder.scan(&shot, &icons, &wanted).len(), 4);
        let clear = empty(1280, 720, 9);
        assert!(finder.scan(&clear, &icons, &wanted).is_empty());
        assert!(finder.scan(&clear, &icons, &wanted).is_empty());
    }

    #[test]
    fn same_picture_is_one_icon() {
        let icon = |seed| Icon::new(&picture(seed, 2, 2), 94, 94).unwrap();
        assert!(icon(4).same(&icon(4)) && !icon(4).same(&icon(7)));
    }
}
