//! Haritadaki duvarlar: duvarları gösteren mor ya da beyaz çizgileri kareler boyunca birleştirir, duvarın etrafından en kısa yolu bulur.

use crate::{league::Shot, route::Point};
use std::{cmp::Reverse, collections::BinaryHeap};

/// Bir karenin kenarı. Duvarlar, haritanın eğikliği düzeltilmiş ölçüyle tutulur.
const CELL: f64 = 4.0;
/// Toplanan alanın kare olarak kenarı; ilk görüntünün sol üstü ortaya yakındır.
const SIDE: usize = 1600;
const ORIGIN: f64 = -2200.0;
/// Harita bundan az kaydıysa aynı kare yeniden sayılmaz: duran arka plan çizgi sanılmasın.
const MOVED: f32 = 10.0;
/// Bir işaretin kapladığı yerin yarıçapı, kare olarak.
const ICON: i32 = 4;
/// Çizgideki bunun iki katı kareye kadar boşluk kopukluktur, geçit değildir.
const GAP: usize = 2;
/// Bundan az kareye yayılan parça duvar değildir.
const SPECK: usize = 9;
/// Başka yol yoksa duvardan geçilebilir; çizgi yanlış okunduysa rota büsbütün kaybolmasın.
const THROUGH: u32 = 150;

/// Haritanın çizgi renginde olan pikselleri, ekran ölçüsüyle (1440 yükseklik): mor ve ince beyaz çizgiler ayrı ayrı.
pub type Lines = [Vec<(f32, f32)>; 2];
const WHITE: usize = 1;

pub fn lines(shot: &Shot, scale: f32) -> Lines {
    let mut found = Lines::default();
    // Beyaz çizgi incedir: iki yanında bu kadar ötesi belirgin koyudur. Kalın beyaz yerler (kar, taş) çizgi değildir.
    let side = ((3.0 * scale).round() as i32).max(2);
    let dark = |x: i32, y: i32| {
        let i = ((y.clamp(0, shot.h - 1) * shot.w + x.clamp(0, shot.w - 1)) * 4) as usize;
        shot.bgra[i..i + 3].iter().copied().min().unwrap_or(0) as i32
    };
    let thin = |x: i32, y: i32, light: i32| {
        [(side, 0), (0, side), (side - 1, side - 1), (side - 1, 1 - side)].iter().any(|(dx, dy)| light - dark(x + dx, y + dy).max(dark(x - dx, y - dy)) >= 45)
    };
    for (i, p) in shot.bgra.chunks_exact(4).enumerate() {
        let (b, g, r) = (p[0] as i32, p[1] as i32, p[2] as i32);
        let i = i as i32;
        let purple = (95..=215).contains(&b) && b - r.max(g) >= 24 && (r - g).abs() <= 20 && b - r.min(g) <= 75;
        let least = b.min(g).min(r);
        let white = !purple && least >= 140 && b.max(g).max(r) - least <= 30 && thin(i % shot.w, i / shot.w, least);
        if purple || white {
            found[white as usize].push(((i % shot.w) as f32 / scale, (i / shot.w) as f32 / scale));
        }
    }
    found
}

/// Kareler boyunca görülen çizgiler. Çizgiler haritayla birlikte kayar, arka plan kaymaz; oyların yarısını alan yer duvardır.
#[derive(Default)]
pub struct Walls {
    hit: [Vec<u8>; 2],
    seen: Vec<u8>,
    last: Option<(f32, f32)>,
}

fn index(x: f64, y: f64) -> Option<usize> {
    let at = |v: f64| Some(((v - ORIGIN) / CELL).floor()).filter(|v| (0.0..SIDE as f64).contains(v)).map(|v| v as usize);
    Some(at(y)? * SIDE + at(x)?)
}

impl Walls {
    /// `areas`: ekranda haritanın göründüğü yerler (sol, üst, sağ, alt). `tilt`: yukarı-aşağı mesafelerin görünen payı.
    pub fn add(&mut self, lines: &Lines, areas: &[[f32; 4]], offset: (f32, f32), tilt: f64) {
        if self.last.is_some_and(|l| (l.0 - offset.0).hypot(l.1 - offset.1) < MOVED) {
            return;
        }
        self.last = Some(offset);
        self.hit.iter_mut().for_each(|h| h.resize(SIDE * SIDE, 0));
        self.seen.resize(SIDE * SIDE, 0);
        let flat = |x: f32, y: f32| ((x - offset.0) as f64, (y - offset.1) as f64 / tilt);
        for [left, top, right, bottom] in areas {
            let (from, to) = (flat(*left, *top), flat(*right, *bottom));
            let mut y = from.1 + CELL / 2.0;
            while y < to.1 {
                if let (Some(a), Some(b)) = (index(from.0, y), index(to.0, y)) {
                    self.seen[a..b].iter_mut().for_each(|n| *n = n.saturating_add(1));
                }
                y += CELL;
            }
        }
        for (hit, lines) in self.hit.iter_mut().zip(lines) {
            let inside = lines.iter().filter(|(x, y)| areas.iter().any(|[left, top, right, bottom]| x > left && x < right && y > top && y < bottom));
            let mut cells: Vec<usize> = inside
                .filter_map(|(x, y)| {
                    let (x, y) = flat(*x, *y);
                    index(x, y)
                })
                .collect();
            cells.sort_unstable();
            cells.dedup();
            for i in cells {
                hit[i] = hit[i].saturating_add(1);
            }
        }
    }

    /// Verilen işaretlerin çevresindeki duvarlar. İşaretin kendi renkleri çizgi sayılmaz. Hiç görüntü yoksa boş.
    pub fn grid(&self, icons: &[Point]) -> Option<Grid> {
        self.last?;
        let (mut from, mut to) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        for p in icons {
            from = (from.0.min(p.0), from.1.min(p.1));
            to = (to.0.max(p.0), to.1.max(p.1));
        }
        if from.0 > to.0 {
            return None;
        }
        let first = |v: f64| (((v - 250.0 - ORIGIN) / CELL).max(1.0) as usize).min(SIDE - 2);
        let last = |v: f64| (((v + 250.0 - ORIGIN) / CELL).max(1.0) as usize).min(SIDE - 2);
        let (x0, y0, x1, y1) = (first(from.0), first(from.1), last(to.0), last(to.1));
        let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
        let line = |color: usize, x: usize, y: usize| {
            let (hit, seen) = (self.hit[color][y * SIDE + x] as u32, self.seen[y * SIDE + x] as u32);
            hit > 0 && hit * 2 >= seen && (hit > 1 || seen <= 1)
        };
        // Haritanın çizgileri tek renktir; öteki renkte görünenler yazı ya da işarettir.
        let count = |color: usize| (0..w * h).filter(|i| line(color, i % w + x0, i / w + y0)).count();
        let color = if count(WHITE) > count(0) { WHITE } else { 0 };
        // Mor çizgi kalın ve soluktur, kopuklarını kapatmak için genişletilir. Beyaz çizgi kesintisizdir; genişletilirse dar geçitler kapanır.
        let wide = if color == WHITE { 0 } else { 1 };
        let mut wall = vec![false; w * h];
        for y in 0..h {
            for x in 0..w {
                // Tek başına duran kare çizgi değildir.
                if line(color, x + x0, y + y0) && (0..9).filter(|i| line(color, x + x0 + i % 3 - 1, y + y0 + i / 3 - 1)).count() > 1 {
                    for i in 0..(2 * wide + 1) * (2 * wide + 1) {
                        let (x, y) = ((x + i % 3).wrapping_sub(wide), (y + i / 3).wrapping_sub(wide));
                        if x < w && y < h {
                            wall[y * w + x] = true;
                        }
                    }
                }
            }
        }
        if color == WHITE {
            wall = without_specks(close(wall, w, h, 1), w, h);
            let cell = |p: &Point| ((p.1 - ORIGIN) / CELL) as usize - y0;
            let cells: Vec<usize> = icons.iter().map(|p| cell(p) * w + ((p.0 - ORIGIN) / CELL) as usize - x0).filter(|c| *c < w * h).collect();
            block_outside(&mut wall, w, h, &cells);
        }
        for p in icons {
            let (cx, cy) = (((p.0 - ORIGIN) / CELL) as i32 - x0 as i32, ((p.1 - ORIGIN) / CELL) as i32 - y0 as i32);
            for (dx, dy) in (-ICON..=ICON).flat_map(|dy| (-ICON..=ICON).map(move |dx| (dx, dy))).filter(|(x, y)| x * x + y * y <= ICON * ICON) {
                let (x, y) = (cx + dx, cy + dy);
                if (0..w as i32).contains(&x) && (0..h as i32).contains(&y) {
                    wall[y as usize * w + x as usize] = false;
                }
            }
        }
        let wall = if color == WHITE { wall } else { without_specks(close(wall, w, h, GAP), w, h) };
        Some(Grid { w, h, from: (ORIGIN + x0 as f64 * CELL, ORIGIN + y0 as f64 * CELL), wall })
    }
}

/// Haritanın dışını da duvar sayar: kenardan başlayıp çizgiye değmeden ulaşılan yerler. Sınır tam görülmediyse
/// (içerideki işaretlere de ulaşılıyorsa) hiçbir şey değişmez.
fn block_outside(wall: &mut [bool], w: usize, h: usize, icons: &[usize]) {
    // Sınırdaki kopukluklardan içeri sızılmasın.
    let sealed = close(wall.to_vec(), w, h, 2 * GAP);
    let mut outside = vec![false; w * h];
    let mut open: Vec<usize> = (0..w * h).filter(|i| (i % w == 0 || i % w == w - 1 || i / w == 0 || i / w == h - 1) && !sealed[*i]).collect();
    open.iter().for_each(|i| outside[*i] = true);
    while let Some(at) = open.pop() {
        let (x, y) = (at % w, at / w);
        for (x, y) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
            if x < w && y < h && !sealed[y * w + x] && !outside[y * w + x] {
                outside[y * w + x] = true;
                open.push(y * w + x);
            }
        }
    }
    if icons.iter().filter(|i| outside[**i]).count() * 5 <= icons.len() {
        wall.iter_mut().zip(outside).for_each(|(wall, out)| *wall |= out);
    }
}

/// Çizgilerin küçük kopukluklarını kapatır: `gap` kare genişletir, sonra o kadar daraltır.
fn close(wall: Vec<bool>, w: usize, h: usize, gap: usize) -> Vec<bool> {
    let grow = |from: &[bool], value: bool| {
        let mut to = from.to_vec();
        for y in gap..h.saturating_sub(gap) {
            for x in gap..w.saturating_sub(gap) {
                let near = |dy: usize| &from[(y + dy - gap) * w + x - gap..][..2 * gap + 1];
                if (0..=2 * gap).any(|dy| near(dy).contains(&value)) {
                    to[y * w + x] = value;
                }
            }
        }
        to
    };
    grow(&grow(&wall, true), false)
}

/// Duvar olamayacak kadar küçük parçaları siler: işaretlerin ve yazıların çizgi renginde kalan yerleri.
fn without_specks(mut wall: Vec<bool>, w: usize, h: usize) -> Vec<bool> {
    let mut seen = vec![false; wall.len()];
    for first in 0..wall.len() {
        if !wall[first] || seen[first] {
            continue;
        }
        seen[first] = true;
        let (mut piece, mut i) = (vec![first], 0);
        while let Some(&at) = piece.get(i) {
            i += 1;
            for k in 0..9 {
                let (x, y) = ((at % w + k % 3).wrapping_sub(1), (at / w + k / 3).wrapping_sub(1));
                if x < w && y < h && wall[y * w + x] && !seen[y * w + x] {
                    seen[y * w + x] = true;
                    piece.push(y * w + x);
                }
            }
        }
        let span = |of: fn(usize, usize) -> usize| piece.iter().map(|c| of(*c, w)).max().unwrap_or(0) - piece.iter().map(|c| of(*c, w)).min().unwrap_or(0);
        if span(|c, w| c % w).max(span(|c, w| c / w)) < SPECK {
            piece.iter().for_each(|c| wall[*c] = false);
        }
    }
    wall
}

/// Duvarların bulunduğu kareler.
pub struct Grid {
    pub w: usize,
    pub h: usize,
    pub from: Point,
    pub wall: Vec<bool>,
}

impl Grid {
    #[cfg(test)]
    pub fn from_shape(from: Point, side: usize, shape: fn(f64, f64) -> bool) -> Grid {
        let mut grid = Grid { w: side, h: side, from, wall: vec![] };
        grid.wall = (0..side * side).map(|i| grid.center(i)).map(|(x, y)| shape(x, y)).collect();
        grid
    }

    fn cell(&self, p: Point) -> usize {
        let at = |v: f64, n: usize| ((v / CELL).max(0.0) as usize).min(n - 1);
        at(p.1 - self.from.1, self.h) * self.w + at(p.0 - self.from.0, self.w)
    }

    fn center(&self, cell: usize) -> Point {
        (self.from.0 + ((cell % self.w) as f64 + 0.5) * CELL, self.from.1 + ((cell / self.w) as f64 + 0.5) * CELL)
    }

    pub fn is_wall(&self, p: Point) -> bool {
        self.wall[self.cell(p)]
    }

    /// İki nokta arasındaki düz çizgi duvara değmiyor mu?
    pub fn clear(&self, a: Point, b: Point) -> bool {
        let steps = ((a.0 - b.0).hypot(a.1 - b.1) / (CELL * 0.5)).ceil().max(1.0) as usize;
        (0..=steps).map(|i| i as f64 / steps as f64).all(|t| !self.is_wall((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)))
    }

    /// Noktanın kendisi ya da en yakın boş yer.
    pub fn open(&self, p: Point) -> Point {
        if !self.is_wall(p) {
            return p;
        }
        let away = |c: &usize| {
            let q = self.center(*c);
            (q.0 - p.0).hypot(q.1 - p.1)
        };
        let (x, y) = ((self.cell(p) % self.w) as i32, (self.cell(p) / self.w) as i32);
        let near = (-12..=12).flat_map(|dy| (-12..=12).map(move |dx| (x + dx, y + dy)));
        let free = near.filter(|(x, y)| (0..self.w as i32).contains(x) && (0..self.h as i32).contains(y)).map(|(x, y)| y as usize * self.w + x as usize);
        free.filter(|c| !self.wall[*c]).min_by(|a, b| away(a).total_cmp(&away(b))).map_or(p, |c| self.center(c))
    }

    /// En çok `limit` uzunluğunda, duvara değmeyen yolun köşeleri; yalnızca iki noktanın çevresine bakar.
    pub fn short_way(&self, a: Point, b: Point, limit: f64) -> Option<Vec<Point>> {
        let half = (limit / 2.0 / CELL) as usize + 2;
        let middle = self.cell(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0));
        let (x, y) = (middle % self.w, middle / self.w);
        let (x0, y0) = (x.saturating_sub(half), y.saturating_sub(half));
        let (x1, y1) = ((x + half).min(self.w - 1), (y + half).min(self.h - 1));
        let wall = (y0..=y1).flat_map(|y| &self.wall[y * self.w + x0..=y * self.w + x1]).copied().collect();
        let part = Grid { w: x1 - x0 + 1, h: y1 - y0 + 1, from: (self.from.0 + x0 as f64 * CELL, self.from.1 + y0 as f64 * CELL), wall };
        let corners = part.corners(&part.explore(a, Some(b)), a, b);
        let all: Vec<Point> = [a].into_iter().chain(corners.iter().copied()).chain([b]).collect();
        let far: f64 = all.windows(2).map(|p| (p[0].0 - p[1].0).hypot(p[0].1 - p[1].1)).sum();
        (far <= limit && all.windows(2).all(|p| self.clear(p[0], p[1]))).then_some(corners)
    }

    /// `from`dan her kareye en kısa yolun bir önceki karesi. `to` verilirse oraya varınca durur.
    pub fn explore(&self, from: Point, to: Option<Point>) -> Vec<u32> {
        let mut cost = vec![u32::MAX; self.wall.len()];
        let mut before = vec![u32::MAX; self.wall.len()];
        let (start, end) = (self.cell(from), to.map(|p| self.cell(p)));
        let mut open = BinaryHeap::from([Reverse((0u32, start))]);
        cost[start] = 0;
        while let Some(Reverse((far, at))) = open.pop() {
            if Some(at) == end {
                break;
            }
            if far > cost[at] {
                continue;
            }
            let (x, y) = ((at % self.w) as i32, (at / self.w) as i32);
            for (dx, dy, step) in [(1, 0, 10), (-1, 0, 10), (0, 1, 10), (0, -1, 10), (1, 1, 14), (1, -1, 14), (-1, 1, 14), (-1, -1, 14)] {
                let (x, y) = (x + dx, y + dy);
                if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
                    continue;
                }
                let next = y as usize * self.w + x as usize;
                let far = far + if self.wall[next] { step * THROUGH } else { step };
                if far < cost[next] {
                    cost[next] = far;
                    before[next] = at as u32;
                    open.push(Reverse((far, next)));
                }
            }
        }
        before
    }

    /// `explore` sonucuna göre `from`dan `to`ya yolun köşeleri; uçlar dahil değildir.
    pub fn corners(&self, before: &[u32], from: Point, to: Point) -> Vec<Point> {
        let mut cells = vec![to];
        let mut at = self.cell(to);
        while before[at] != u32::MAX {
            at = before[at] as usize;
            cells.push(self.center(at));
        }
        cells.pop();
        cells.push(from);
        cells.reverse();
        // Görüş açık olduğu sürece aradaki kareler atlanır.
        let (mut corners, mut i) = (Vec::new(), 0);
        while i + 1 < cells.len() {
            let mut next = i + 1;
            let mut jump = 1;
            while i + jump < cells.len() && self.clear(cells[i], cells[i + jump]) {
                next = i + jump;
                jump += 1;
            }
            i = next;
            if i + 1 < cells.len() {
                corners.push(cells[i]);
            }
        }
        corners
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sees_purple_and_white_lines() {
        let (w, h) = (120, 60);
        // x=20 mor çizgi, x=50 beyaz ince çizgi, x=80-100 kalın beyaz alan; zemin kum rengi.
        let color = |x: i32| match x { 20 | 21 => [160, 120, 118, 255], 50 | 51 => [220, 220, 220, 255], 80..=100 => [230, 230, 230, 255], _ => [60, 90, 150, 255] };
        let shot = Shot { w, h, bgra: (0..w * h).flat_map(|i| color(i % w)).collect() };
        let columns = lines(&shot, 1.0).map(|points| {
            let mut all: Vec<i32> = points.iter().map(|p| p.0 as i32).collect();
            all.sort_unstable();
            all.dedup();
            all
        });
        assert_eq!(columns, [[20, 21], [50, 51]]);
    }

    /// Beyaz çizgili harita: dışarısı kapalı, içerideki dağın iki yanı açık, dar geçit (20 piksel) geçilebilir.
    #[test]
    fn stays_inside_a_white_map() {
        let frame = |x0: i32, y0: i32, x1: i32, y1: i32| (x0..x1).flat_map(move |x| [(x as f32, y0 as f32), (x as f32, y1 as f32)]).chain((y0..y1).flat_map(move |y| [(x0 as f32, y as f32), (x1 as f32, y as f32)]));
        let mountain = frame(280, 100, 340, 380);
        let mut walls = Walls::default();
        walls.add(&[vec![(150.0, 150.0); 5], frame(100, 80, 500, 400).chain(mountain).collect()], &[[0.0, 0.0, 800.0, 600.0]], (0.0, 0.0), 1.0);
        let (a, b) = ((200.0, 240.0), (420.0, 240.0));
        let grid = walls.grid(&[a, b]).unwrap();
        assert!(grid.is_wall((40.0, 240.0)) && grid.is_wall((560.0, 240.0)) && !grid.is_wall((310.0, 90.0)) && !grid.is_wall((150.0, 150.0)));
        let corners = grid.corners(&grid.explore(a, None), a, b);
        let all: Vec<Point> = [a].into_iter().chain(corners).chain([b]).collect();
        assert!(all.len() > 2 && all.windows(2).all(|p| grid.clear(p[0], p[1])), "{all:?}");
        // Sınırın yarısı görülmediyse dışarısı bilinmez, içerisi kapanmaz.
        let mut open = Walls::default();
        open.add(&[vec![], frame(100, 80, 500, 400).filter(|p| p.0 < 300.0).collect()], &[[0.0, 0.0, 800.0, 600.0]], (0.0, 0.0), 1.0);
        assert!(open.grid(&[a, b]).unwrap().clear(a, b));
    }

    #[test]
    fn learns_walls_while_the_map_moves() {
        let mut walls = Walls::default();
        assert!(walls.grid(&[(0.0, 0.0)]).is_none());
        // Haritada x=300'de dikey bir duvar; ekranda x=100'de haritayla kaymayan bir çizgi.
        for i in 0..6 {
            let offset = (i as f32 * 15.0, 0.0);
            // Duvarın ortasında küçük bir kopukluk, yanında duvar olmayan bir leke var.
            let lines: Vec<_> = (100..300).filter(|y| !(195..207).contains(y)).flat_map(|y| [(300.0 + offset.0, y as f32), (100.0, y as f32)])
                .chain((200..212).map(|x| (x as f32 + offset.0, 150.0))).collect();
            walls.add(&[lines, vec![]], &[[0.0, 0.0, 800.0, 600.0]], offset, 0.8);
        }
        let grid = walls.grid(&[(150.0, 250.0), (450.0, 250.0)]).unwrap();
        assert!(grid.is_wall((301.0, 250.0)) && !grid.is_wall((40.0, 250.0)) && !grid.is_wall((250.0, 250.0)) && !grid.is_wall((206.0, 187.5)));
        let (a, b) = ((200.0, 250.0), (400.0, 250.0));
        assert!(!grid.clear(a, b) && grid.clear(a, (200.0, 60.0)));
        // Duvar 125–375 arasında; yol üstünden dolaşır.
        let corners = grid.corners(&grid.explore(a, None), a, b);
        assert!(!corners.is_empty() && corners.iter().any(|c| !(124.0..376.0).contains(&c.1)), "{corners:?}");
        let mut from = a;
        for to in corners.iter().chain([&b]) {
            assert!(grid.clear(from, *to), "{from:?} {to:?}");
            from = *to;
        }
        assert!(!grid.is_wall(grid.open((301.0, 250.0))));
    }
}
