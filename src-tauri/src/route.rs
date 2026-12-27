//! Expedition'da patlayıcıların konacağı sırayı hesaplar.
//!
//! 1. Tek patlamaya sığan remnant'lar bir grup sayılır; her grubun çevresinde patlayıcı konabilecek birkaç yer vardır.
//! 2. Her grup kümesi için, kümeye uğramanın en az kaç patlayıcı tuttuğu dinamik programlamayla (Held–Karp) bulunur.
//! 3. Eldeki patlayıcıya sığan kümelerden en çok remnant alanlar seçilir; aralarından, artan patlayıcılarla
//!    en çok sandık toplayan rota kazanır.
//!
//! Duvar varsa bütün mesafeler duvarın etrafından dolaşan yol boyunca ölçülür.
//! Ekranla ilgisi yoktur; yalnızca noktalarla çalışır.

use crate::{runes::{Passed, Worth}, walls::Grid};
use std::ops::Deref;

pub type Point = (f64, f64);

pub struct Input {
    /// Detonatörün yeri.
    pub start: Point,
    /// Art arda iki patlayıcı arasındaki en uzun mesafe.
    pub range: f64,
    /// Bir patlamanın yarıçapı.
    pub radius: f64,
    pub count: usize,
    /// Uğranması istenen yerler ve remnant olup olmadıkları.
    pub targets: Vec<(Point, bool)>,
    /// Hedeflerin rünleri, aynı sırada; bilinmiyorsa boş liste.
    pub worth: Vec<Worth>,
    /// Patlayıcı artarsa toplanacaklar.
    pub bonus: Vec<Point>,
    /// Seçilmeyen remnant'lar: özellikleri istenmediği için patlatılmaz.
    pub avoid: Vec<Point>,
    /// Üstünden geçilemeyen duvarlar; bilinmiyorsa boş.
    pub walls: Option<Grid>,
}

impl Input {
    /// Taşların toplam kazancı; her taşa, kendisinden önce patlayan taşların rünleri ve nadirliği katılır.
    /// `hits`: her taşı patlatan patlayıcının sırası.
    pub fn gain(&self, hits: &[Option<usize>]) -> f64 {
        if self.worth.is_empty() {
            return 0.0;
        }
        let mut order: Vec<usize> = (0..hits.len()).filter(|i| hits[*i].is_some()).collect();
        order.sort_by_key(|i| hits[*i]);
        let given = |at: usize| {
            order.iter().take_while(|j| hits[**j] < Some(at)).fold(Passed::default(), |all, j| all.and(&self.worth[*j]))
        };
        order.iter().map(|i| self.worth[*i].gain(&given(hits[*i].unwrap_or(0)))).sum()
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Route {
    pub points: Vec<Point>,
    /// Detonatörden son patlayıcıya yol; duvarların etrafındaki köşeler dahil.
    pub path: Vec<Point>,
    /// Patlayıcılar yetmediği için dışarıda kalan hedeflerin sırası.
    pub left_out: Vec<usize>,
    /// Seçilmeyen bir remnant'ı da patlatan patlayıcıların sırası.
    pub risky: Vec<usize>,
    /// Her hedefi patlatan ilk patlayıcının sırası; dışarıda kalan için boş.
    pub hits: Vec<Option<usize>>,
}

#[derive(Clone, Copy)]
struct Stop {
    at: Point,
    /// Patlayıcı buradan en çok bu kadar uzağa konabilir.
    reach: f64,
    boost: bool,
    /// `Planner::anchors` içindeki sırası.
    anchor: usize,
}

/// Tek patlayıcıyla alınabilecek kadar yakın hedefler.
struct Group {
    stop: Stop,
    targets: Vec<usize>,
}

/// Kesin hesaba girebilecek en çok grup; fazlası detonatöre uzaklığa göre dışarıda kalır.
const MOST: usize = 18;
/// Sandıklarla birlikte karşılaştırılacak rota sayısı.
const FINALISTS: usize = 10;

/// Rünlerin sırası için bir patlayıcıdan ne kadar vazgeçileceği; her biriyle ayrı rota denenir, sığanların en iyisi kalır.
const PULLS: [f32; 5] = [0.0, 0.03, 0.2, 1.2, 8.0];

/// Bir grubun patlayıcı konabilecek yerlerinden biri.
struct Spot {
    group: usize,
    at: Point,
}

fn distance(a: Point, b: Point) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// `a`dan `b`ye giden doğru parçasının `p`ye en yakın noktası.
fn nearest(a: Point, b: Point, p: Point) -> Point {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length).clamp(0.0, 1.0) } else { 0.0 };
    (a.0 + t * dx, a.1 + t * dy)
}

/// Verilen yol boyunca başlangıçtan `far` uzaktaki nokta.
fn along(path: &[Point], mut far: f64) -> Point {
    for p in path.windows(2) {
        let part = distance(p[0], p[1]);
        if far <= part && part > 0.0 {
            return (p[0].0 + (p[1].0 - p[0].0) * far / part, p[0].1 + (p[1].1 - p[0].1) * far / part);
        }
        far -= part;
    }
    path[path.len() - 1]
}

fn length(path: &[Point]) -> f64 {
    path.windows(2).map(|p| distance(p[0], p[1])).sum()
}

/// Hesap boyunca değişmeyenler: girdi ve sabit yerler arasındaki yollar.
struct Planner<'a> {
    input: &'a Input,
    start: Point,
    /// Başlangıç, sonra grupların, sonra sandıkların yeri.
    anchors: Vec<Point>,
    /// İki sabit yer arasındaki yolun duvar köşeleri; `a * n + b` sırasında.
    ways: Vec<Vec<Point>>,
}

impl Deref for Planner<'_> {
    type Target = Input;
    fn deref(&self) -> &Input {
        self.input
    }
}

impl Input {
    pub fn solve(&self) -> Route {
        if self.count == 0 || self.range <= 0.0 {
            return Route { left_out: (0..self.targets.len()).collect(), ..Default::default() };
        }
        let open = |p: Point| self.walls.as_ref().map_or(p, |w| w.open(p));
        let mut planner = Planner { input: self, start: open(self.start), anchors: vec![], ways: vec![] };
        let groups = planner.groups();
        planner.anchors = [planner.start].into_iter().chain(groups.iter().map(|g| g.stop.at)).chain(self.bonus.iter().map(|b| open(*b))).collect();
        if let Some(walls) = &self.walls {
            let anchors = &planner.anchors;
            let from = |a: &Point| {
                let before = walls.explore(*a, None);
                anchors.iter().map(|b| walls.corners(&before, *a, *b)).collect::<Vec<_>>()
            };
            planner.ways = std::thread::scope(|scope| {
                let jobs: Vec<_> = anchors.chunks(anchors.len().div_ceil(6)).map(|part| scope.spawn(move || part.iter().flat_map(from).collect::<Vec<_>>())).collect();
                jobs.into_iter().flat_map(|job| job.join().unwrap()).collect()
            });
        }
        planner.solve(&groups)
    }
}

impl Planner<'_> {
    /// Ekrandan tıklayarak koyarken biraz pay kalsın.
    fn step(&self) -> f64 {
        self.range * 0.98
    }

    /// Çemberin hedefe değmesi yeter; pay, patlayıcı haritaya bakarak elle konduğu içindir.
    fn cover(&self) -> f64 {
        self.radius * 0.88
    }

    fn clear(&self, a: Point, b: Point) -> bool {
        self.walls.as_ref().is_none_or(|w| w.clear(a, b))
    }

    /// Sabit yerlerin (`anchor`) yakınındaki iki nokta arasında dönülecek duvar köşeleri; önleri açıksa boş.
    fn way(&self, (a, from): (Point, usize), (b, to): (Point, usize)) -> Vec<Point> {
        if self.clear(a, b) {
            return vec![];
        }
        let all: Vec<Point> = [self.anchors[from]].into_iter().chain(self.ways[from * self.anchors.len() + to].iter().copied()).chain([self.anchors[to]]).collect();
        let first = all.iter().rposition(|p| self.clear(a, *p)).unwrap_or(0);
        let last = (first..all.len()).find(|i| self.clear(all[*i], b)).unwrap_or(all.len() - 1);
        all[first..=last].to_vec()
    }

    /// `way`, iki ucuyla birlikte.
    fn trip(&self, a: (Point, usize), b: (Point, usize)) -> Vec<Point> {
        [a.0].into_iter().chain(self.way(a, b)).chain([b.0]).collect()
    }

    /// Noktanın gördüğü en yakın sabit yer.
    fn anchor(&self, p: Point) -> usize {
        let mut near: Vec<usize> = (0..self.anchors.len()).collect();
        near.sort_by(|a, b| distance(self.anchors[*a], p).total_cmp(&distance(self.anchors[*b], p)));
        near.iter().copied().find(|i| self.clear(self.anchors[*i], p)).unwrap_or(near[0])
    }

    /// Art arda iki patlayıcı arasında dönülen köşeler; duvarın etrafından menzile sığmıyorsa boş döner.
    fn link(&self, a: Point, b: Point) -> Option<Vec<Point>> {
        if distance(a, b) > self.range {
            return None;
        }
        self.walls.as_ref().filter(|w| !w.clear(a, b)).map_or(Some(vec![]), |w| w.short_way(a, b, self.range))
    }

    /// Duraklara bu sırayla uğrayan en az patlayıcı. Patlama durağın tam üstünde olmak zorunda değildir; yol buna göre kısalır.
    fn points(&self, stops: &[Stop]) -> Vec<Point> {
        let mut via: Vec<Point> = stops.iter().map(|s| s.at).collect();
        // Her durağa bir öncekinden gelirken dönülen duvar köşeleri.
        let bends = |via: &[Point]| -> Vec<Vec<Point>> {
            let from = |i: usize| if i == 0 { (self.start, 0) } else { (via[i - 1], stops[i - 1].anchor) };
            (0..via.len()).map(|i| self.way(from(i), (via[i], stops[i].anchor))).collect()
        };
        let turns = bends(&via);
        for _ in 0..6 {
            for i in 0..via.len() {
                let from = turns[i].last().copied().unwrap_or(if i == 0 { self.start } else { via[i - 1] });
                let to = turns.get(i + 1).and_then(|t| t.first()).or(via.get(i + 1)).copied().unwrap_or(from);
                let near = nearest(from, to, stops[i].at);
                let (center, away, reach) = (stops[i].at, distance(stops[i].at, near), stops[i].reach * 0.9);
                let part = if away > reach { reach / away } else { 1.0 };
                via[i] = (center.0 + (near.0 - center.0) * part, center.1 + (near.1 - center.1) * part);
            }
        }
        for (at, stop) in via.iter_mut().zip(stops) {
            if !self.clear(*at, stop.at) {
                *at = stop.at;
            }
        }
        // Yolun köşeleri ve başlangıçtan uzaklıkları.
        let mut corners = vec![(self.start, 0.0)];
        let mut reached = Vec::new();
        for (turns, to) in bends(&via).into_iter().zip(&via) {
            for to in turns.into_iter().chain([*to]) {
                let (from, far) = corners[corners.len() - 1];
                corners.push((to, far + distance(from, to)));
            }
            reached.push(corners[corners.len() - 1].1);
        }
        let end = corners[corners.len() - 1].1;
        let at = |far: f64| {
            let i = corners.partition_point(|c| c.1 < far).clamp(1, corners.len().max(2) - 1);
            let (Some((a, from)), Some((b, to))) = (corners.get(i - 1), corners.get(i)) else { return self.start };
            let t = if to > from { ((far - from) / (to - from)).clamp(0.0, 1.0) } else { 1.0 };
            (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
        };
        // Her durağın yol üstünde patlatılabileceği aralık.
        let part = self.radius / 12.0;
        let mut open: Vec<(f64, f64)> = stops
            .iter()
            .zip(&reached)
            .map(|(stop, far)| {
                let (mut from, mut to) = (*far, *far);
                while from - part >= 0.0 && distance(at(from - part), stop.at) <= stop.reach {
                    from -= part;
                }
                while to + part <= end && distance(at(to + part), stop.at) <= stop.reach {
                    to += part;
                }
                (from, to)
            })
            .collect();
        // Her patlayıcı, hiçbir durağı atlamadan gidebileceği en uzak yere konur.
        let (mut points, mut far) = (Vec::new(), 0.0);
        while !open.is_empty() {
            far = open.iter().map(|o| o.1).fold(far + self.step(), f64::min);
            points.push(at(far));
            open.retain(|(from, to)| far < *from || far > *to);
        }
        points
    }

    /// Toplanan ek yerlerin değeri: kendisinden önce ya da kendisiyle patlayan her seçili remnant değerini artırır.
    fn value(&self, points: &[Point]) -> f64 {
        let hit = |p: &Point| points.iter().position(|q| distance(*p, *q) <= self.cover());
        let boosts: Vec<usize> = self.targets.iter().filter(|t| t.1).filter_map(|t| hit(&t.0)).collect();
        let bonus: f64 = self.bonus.iter().filter_map(hit).map(|at| 1.0 + boosts.iter().filter(|b| **b <= at).count() as f64).sum();
        bonus - 3.0 * points.iter().filter(|p| self.unwanted(**p)).count() as f64
    }

    fn hits(&self, points: &[Point]) -> Vec<Option<usize>> {
        self.targets.iter().map(|t| points.iter().position(|p| distance(*p, t.0) <= self.radius * 0.96)).collect()
    }

    fn passed_on(&self, points: &[Point]) -> f64 {
        self.gain(&self.hits(points))
    }

    fn unwanted(&self, p: Point) -> bool {
        self.avoid.iter().any(|a| distance(*a, p) <= self.radius * 1.12)
    }

    fn solve(&self, groups: &[Group]) -> Route {
        let (kept, order) = self.best(groups);
        let mut points = self.points(&order);
        self.dodge(&mut points, &kept);
        self.merge(&mut points, &kept);
        self.extend(&mut points);
        self.trim(&mut points);
        self.spread(&mut points, &kept);
        // Yol üstünde rastgele alınanlar da alınmış sayılır.
        let hits = self.hits(&points);
        let left_out = (0..hits.len()).filter(|i| hits[*i].is_none()).collect();
        let risky = (0..points.len()).filter(|i| self.unwanted(points[*i])).collect();
        let mut path = vec![self.start];
        for p in &points {
            path.extend(self.link(path[path.len() - 1], *p).unwrap_or_default());
            path.push(*p);
        }
        Route { points, path, left_out, risky, hits }
    }

    fn groups(&self) -> Vec<Group> {
        let mut groups: Vec<Group> = Vec::new();
        let open = |p: Point| self.walls.as_ref().map_or(p, |w| w.open(p));
        for (i, (at, boost)) in self.targets.iter().enumerate() {
            let joined = groups.iter_mut().filter(|g| g.stop.boost == *boost).find_map(|g| {
                let all: Vec<Point> = g.targets.iter().chain([&i]).map(|t| self.targets[*t].0).collect();
                let sum = all.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
                let center = open((sum.0 / all.len() as f64, sum.1 / all.len() as f64));
                let far = all.iter().map(|p| distance(*p, center)).fold(0.0, f64::max);
                let anchor = g.stop.anchor;
                (far <= self.radius * 0.88).then(|| (g, Stop { at: center, reach: (self.cover() - far).max(self.radius * 0.04), boost: *boost, anchor }))
            });
            match joined {
                Some((group, stop)) => {
                    group.stop = stop;
                    group.targets.push(i);
                }
                None => {
                    let place = open(*at);
                    let reach = (self.cover() - distance(place, *at)).max(self.radius * 0.04);
                    groups.push(Group { stop: Stop { at: place, reach, boost: *boost, anchor: groups.len() + 1 }, targets: vec![i] });
                }
            }
        }
        groups
    }

    /// `a`dan `b`ye giderken harcanan patlayıcı. Küsurat, eşit sayıda patlayıcıda kısa yolu seçtirir.
    fn leg(&self, a: (Point, usize), b: (Point, usize)) -> f32 {
        let path = self.trip(a, b);
        let far = length(&path);
        let hops = (far / self.step() - 1e-6).ceil().max(0.0);
        let bad = (1..=hops as usize).filter(|i| self.unwanted(along(&path, far * *i as f64 / hops))).count();
        (hops + 0.02 * far / self.range + 0.6 * bad as f64) as f32
    }

    /// En çok hedefi, sonra en çok sandığı alan rota: aldığı hedefler ve sırayla durakları.
    fn best(&self, groups: &[Group]) -> (Vec<usize>, Vec<Stop>) {
        let mut near: Vec<usize> = (0..groups.len()).collect();
        let away = |g: usize| length(&self.trip((self.start, 0), (groups[g].stop.at, groups[g].stop.anchor)));
        near.sort_by(|a, b| away(*a).total_cmp(&away(*b)));
        near.truncate(MOST);
        // Grup arttıkça küme sayısı katlanır; yer sayısı azaltılarak süre sınırlı tutulur.
        let around = match near.len() { 0..=10 => 32, 11..=12 => 20, 13..=14 => 12, 15..=16 => 4, _ => 0 };
        let mut spots: Vec<Spot> = Vec::new();
        for (group, i) in near.iter().enumerate() {
            let Stop { at, reach, .. } = groups[*i].stop;
            spots.push(Spot { group, at });
            let ring = if reach > self.radius * 0.1 { around } else { 0 };
            spots.extend((0..ring).map(|k| std::f64::consts::TAU * k as f64 / ring as f64).map(|t| Spot { group, at: (at.0 + t.cos() * reach * 0.98, at.1 + t.sin() * reach * 0.98) }).filter(|s| self.clear(at, s.at)));
        }
        let (n, limit) = (spots.len(), self.count as f32 + 1.0);
        let place = |s: &Spot| (s.at, groups[near[s.group]].stop.anchor);
        let first: Vec<f32> = spots.iter().map(|s| self.leg((self.start, 0), place(s)).max(1.0)).collect();
        let legs: Vec<f32> = spots.iter().flat_map(|b| spots.iter().map(|a| self.leg(place(a), place(b)))).collect();
        // least[küme * n + yer]: kümenin hepsine uğrayıp bu yerde biten en ucuz yol.
        let from = |least: &[f32], set: usize, to: usize| -> (f32, usize) {
            let row = &least[set * n..][..n];
            row.iter().zip(&legs[to * n..][..n]).map(|(a, b)| a + b).enumerate().fold((f32::INFINITY, n), |m, (i, c)| if c < m.0 { (c, i) } else { m })
        };
        // Her kümenin sonrakilere kattığı. Kazançlar, taşların tek başına kazancına oranlanır ki `PULLS` her haritada aynı ağırlıkta olsun.
        let worth = |g: usize| groups[near[g]].targets.iter().filter_map(|t| self.worth.get(*t));
        let alone = |w: &Worth| if w.waves > 0.0 { w.gain(&Passed::default()) / w.waves } else { 1.0 };
        let unit = self.worth.iter().map(alone).fold(1.0, f64::max);
        let passes = !self.worth.is_empty();
        let mut given = vec![Passed::default(); if passes { 1usize << near.len() } else { 0 }];
        for set in 1..given.len() {
            let first = set.trailing_zeros() as usize;
            given[set] = worth(first).fold(given[set & (set - 1)], |all, w| all.and(w));
        }
        let mut best: Option<(usize, f64, f64, Vec<usize>, Vec<Stop>)> = None;
        for pull in &PULLS[..if passes { PULLS.len() } else { 1 }] {
        let mut least = vec![f32::INFINITY; n << near.len()];
        // Rün kazancı düşülmeden, gerçekten harcanan patlayıcı.
        let mut spent = if *pull > 0.0 { least.clone() } else { Vec::new() };
        let mut ends: Vec<(usize, f32, usize, usize)> = Vec::new();
        let mut gains = vec![0f32; near.len()];
        for set in 1..1usize << near.len() {
            if *pull > 0.0 {
                for g in (0..near.len()).filter(|g| set >> g & 1 == 1) {
                    let passed = &given[set & !(1 << g)];
                    gains[g] = (worth(g).map(|w| w.gain(passed)).sum::<f64>() / unit) as f32;
                }
            }
            for (to, spot) in spots.iter().enumerate().filter(|(_, s)| set >> s.group & 1 == 1) {
                let rest = set & !(1 << spot.group);
                let (cost, before) = if rest == 0 { (first[to], n) } else { from(&least, rest, to) };
                if *pull == 0.0 {
                    if cost < limit {
                        least[set * n + to] = cost;
                    }
                } else if cost.is_finite() {
                    let real = if rest == 0 { cost } else { spent[rest * n + before] + legs[to * n + before] };
                    if real < limit {
                        spent[set * n + to] = real;
                        least[set * n + to] = cost - pull * gains[spot.group];
                    }
                }
            }
            let end = (0..n).min_by(|a, b| least[set * n + a].total_cmp(&least[set * n + b])).filter(|e| least[set * n + e].is_finite());
            if let Some(end) = end {
                let taken = near.iter().enumerate().filter(|(g, _)| set >> g & 1 == 1).map(|(_, i)| groups[*i].targets.len()).sum();
                ends.push((taken, least[set * n + end], set, end));
            }
        }
        ends.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)));
        let mut tried = 0;
        for (taken, _, mut set, mut to) in ends {
            if tried >= FINALISTS || best.as_ref().is_some_and(|b| b.0 > taken) {
                break;
            }
            let kept: Vec<usize> = near.iter().enumerate().filter(|(g, _)| set >> g & 1 == 1).flat_map(|(_, i)| groups[*i].targets.iter().copied()).collect();
            let mut path = vec![to];
            loop {
                set &= !(1 << spots[to].group);
                if set == 0 {
                    break;
                }
                to = from(&least, set, to).1;
                path.push(to);
            }
            path.reverse();
            // Duraklar hesaptaki yerlerinde ya da patlamanın yettiği herhangi bir yerde; hangisi daha çok alıyorsa.
            let loose: Vec<Stop> = path.iter().map(|s| groups[near[spots[*s].group]].stop).collect();
            let exact: Vec<Stop> = path.iter().zip(&loose).map(|(s, stop)| Stop { at: spots[*s].at, reach: self.radius * 0.02, ..*stop }).collect();
            let mut fitted = false;
            for mut order in [loose, exact] {
                if self.points(&order).len() > self.count {
                    continue;
                }
                fitted = true;
                self.collect(&mut order);
                let points = self.points(&order);
                let (passed, value) = (self.passed_on(&points), self.value(&points));
                if best.as_ref().is_none_or(|b| (taken, passed, value) > (b.0, b.1, b.2)) {
                    best = Some((taken, passed, value, kept.clone(), order));
                }
            }
            tried += fitted as usize;
        }
        }
        best.map(|(_, _, _, kept, order)| (kept, order)).unwrap_or_default()
    }

    /// Ara patlayıcıları komşularının ortasına çeker: zincir gevşer, hiçbiri dip dibe kalmaz.
    fn spread(&self, points: &mut [Point], kept: &[usize]) {
        for _ in 0..12 {
            for i in 0..points.len().saturating_sub(1) {
                let (old, value) = (points[i], self.value(points));
                let (a, b) = (if i == 0 { self.start } else { points[i - 1] }, points[i + 1]);
                points[i] = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
                if self.value(points) < value - 1e-9 || !self.follows_rules(points, kept) {
                    points[i] = old;
                }
            }
        }
    }

    /// Sonda hiçbir şey kazandırmayan patlayıcılar çizilmez.
    fn trim(&self, points: &mut Vec<Point>) {
        while let Some((last, rest)) = points.split_last() {
            let mut places = self.targets.iter().map(|t| t.0).chain(self.bonus.iter().copied());
            if places.any(|t| distance(*last, t) <= self.radius * 0.96 && !rest.iter().any(|p| distance(*p, t) <= self.radius * 0.96)) {
                return;
            }
            points.pop();
        }
    }

    /// Artan patlayıcılarla, harcanan patlayıcı başına en çok kazandıran yerler eklenir.
    fn collect(&self, order: &mut Vec<Stop>) {
        loop {
            let points = self.points(order);
            let (used, value) = (points.len(), self.value(&points));
            let mut best: Option<(f64, Vec<Stop>)> = None;
            let chests = self.anchors.len() - self.bonus.len();
            for (i, bonus) in self.bonus.iter().enumerate() {
                if points.iter().any(|p| distance(*p, *bonus) <= self.cover()) {
                    continue;
                }
                let place = self.anchors[chests + i];
                let reach = (self.cover() - distance(place, *bonus)).max(self.radius * 0.04);
                for at in 0..=order.len() {
                    let mut next = order.clone();
                    next.insert(at, Stop { at: place, reach, boost: false, anchor: chests + i });
                    let points = self.points(&next);
                    if points.len() > self.count {
                        continue;
                    }
                    let gain = (self.value(&points) - value) / (points.len().saturating_sub(used) as f64 + 0.3);
                    if gain > 1e-9 && best.as_ref().is_none_or(|(most, _)| gain > *most) {
                        best = Some((gain, next));
                    }
                }
            }
            match best {
                Some((_, next)) => *order = next,
                None => return,
            }
        }
    }

    /// Birbirine çok yakın iki patlayıcının işini, kurallar bozulmuyorsa tek patlayıcıya yaptırır.
    fn merge(&self, points: &mut Vec<Point>, kept: &[usize]) {
        let mut i = 1;
        while i < points.len() {
            let (a, b) = (points[i - 1], points[i]);
            if distance(a, b) < self.step() * 0.6 {
                let mut fewer = points.clone();
                fewer.remove(i);
                fewer[i - 1] = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
                // Boşa çıkan patlayıcıyla alınanlar, kaymadan kaybedilenleri karşılamalıdır.
                if let Some(mut found) = self.relax(fewer, kept) {
                    let more = |points: &[Point]| {
                        let mut points = points.to_vec();
                        self.extend(&mut points);
                        self.value(&points)
                    };
                    if more(&found) >= more(points) - 1e-9 {
                        std::mem::swap(points, &mut found);
                        continue;
                    }
                }
            }
            i += 1;
        }
    }

    /// Hâlâ patlayıcı kaldıysa son noktadan en yakın alınmamış yerlere devam eder.
    fn extend(&self, points: &mut Vec<Point>) {
        loop {
            let last = points.last().copied().unwrap_or(self.start);
            let left = self.count.saturating_sub(points.len());
            let (near, chests) = (self.anchor(last), self.anchors.len() - self.bonus.len());
            let open = self.bonus.iter().enumerate().filter(|(_, b)| distance(last, **b) <= self.step() * left as f64 + self.radius && !points.iter().any(|p| distance(*p, **b) <= self.cover()));
            let tails = open.filter_map(|(i, _)| {
                let path = self.trip((last, near), (self.anchors[chests + i], chests + i));
                let far = length(&path);
                let hops = (far / self.step()).ceil().max(1.0) as usize;
                let tail: Vec<Point> = (1..=hops).map(|i| along(&path, far * i as f64 / hops as f64)).collect();
                // Sandık duvarın içindeyse hiçbir yerden alınamaz.
                let taken = distance(tail[hops - 1], self.bonus[i]) <= self.cover();
                (hops <= left && taken && !tail.iter().any(|p| self.unwanted(*p))).then_some(tail)
            });
            match tails.min_by_key(Vec::len) {
                Some(tail) => points.extend(tail),
                None => return,
            }
        }
    }

    /// İstenmeyen remnant'a değen patlayıcıları, zinciri ve hedefleri bozmadan kenara çeker. Gerekirse artan patlayıcıları araya koyar.
    fn dodge(&self, points: &mut Vec<Point>, kept: &[usize]) {
        if !points.iter().any(|p| self.unwanted(*p)) {
            return;
        }
        let mut longer = points.clone();
        for _ in 0..4 {
            if let Some(found) = self.relax(longer.clone(), kept) {
                *points = found;
                return;
            }
            if longer.len() >= self.count {
                return;
            }
            // En sıkışık yerin önüne bir patlayıcı daha.
            let i = longer.iter().position(|p| self.unwanted(*p)).unwrap_or(0);
            let (from, to) = (if i == 0 { self.start } else { longer[i - 1] }, longer[i]);
            longer.insert(i, ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0));
        }
    }

    /// Noktaları kurallara uyana kadar azar azar iter; uymazlarsa boş döner.
    fn relax(&self, mut points: Vec<Point>, kept: &[usize]) -> Option<Vec<Point>> {
        let toward = |from: Point, to: Point, far: f64| {
            let all = distance(from, to).max(1e-9);
            (from.0 + (to.0 - from.0) * far / all, from.1 + (to.1 - from.1) * far / all)
        };
        for round in 0..400 {
            for i in 0..points.len() {
                for a in &self.avoid {
                    let far = distance(*a, points[i]);
                    if far < self.radius * 1.17 {
                        // Tam üstündeyse yolun yanına doğru itilir.
                        let side = if far < 1.0 { (a.0 + (i as f64 + 1.0).cos(), a.1 + (i as f64 + 1.0).sin()) } else { points[i] };
                        points[i] = toward(*a, side, self.radius * 1.17);
                    }
                }
                let before = if i == 0 { self.start } else { points[i - 1] };
                let extra = distance(before, points[i]) - self.step();
                if extra > 0.0 {
                    if i == 0 {
                        points[i] = toward(points[i], before, extra);
                    } else {
                        points[i - 1] = toward(before, points[i], extra / 2.0);
                        points[i] = toward(points[i], before, extra / 2.0);
                    }
                }
            }
            for k in kept {
                let target = self.targets[*k].0;
                let near = (0..points.len()).min_by(|a, b| distance(points[*a], target).total_cmp(&distance(points[*b], target)))?;
                if distance(points[near], target) > self.cover() {
                    points[near] = toward(target, points[near], self.cover());
                }
            }
            if round % 10 == 9 && self.follows_rules(&points, kept) {
                return Some(points);
            }
        }
        None
    }

    fn follows_rules(&self, points: &[Point], kept: &[usize]) -> bool {
        let mut from = self.start;
        points.iter().all(|p| {
            let from = std::mem::replace(&mut from, *p);
            distance(from, *p) <= self.range * 0.985 && !self.unwanted(*p) && self.link(from, *p).is_some()
        })
            && kept.iter().all(|k| points.iter().any(|p| distance(*p, self.targets[*k].0) <= self.radius * 0.96))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> Input {
        Input { start: (0.0, 0.0), range: 100.0, radius: 33.0, count: 20, targets: vec![], worth: vec![], bonus: vec![], avoid: vec![], walls: None }
    }

    fn check(input: &Input, route: &Route) {
        assert!(route.points.len() <= input.count);
        let mut from = input.start;
        for p in &route.points {
            assert!(distance(from, *p) <= input.range + 1e-6, "{from:?} -> {p:?}");
            from = *p;
        }
        for (i, (t, _)) in input.targets.iter().enumerate() {
            let hit = route.points.iter().any(|p| distance(*p, *t) <= input.radius);
            assert!(hit || route.left_out.contains(&i), "{t:?}");
        }
    }

    #[test]
    fn visits_every_target_in_a_sensible_order() {
        let input = Input { targets: vec![((500.0, 0.0), true), ((200.0, 0.0), true), ((350.0, 20.0), true)], ..input() };
        let route = input.solve();
        check(&input, &route);
        assert!(route.left_out.is_empty() && route.points.len() == 5, "{route:?}");
    }

    #[test]
    fn says_what_does_not_fit() {
        let input = Input { count: 3, targets: vec![((100.0, 0.0), true), ((-2000.0, 0.0), true), ((200.0, 0.0), true)], ..input() };
        let route = input.solve();
        check(&input, &route);
        assert_eq!(route.left_out, [1]);
        assert_eq!(Input { range: 0.0, ..input }.solve().left_out, [0, 1, 2]);
    }

    #[test]
    fn spends_the_rest_on_chests_after_the_remnants() {
        let input = Input { targets: vec![((90.0, 0.0), true)], bonus: vec![(-60.0, 0.0), (180.0, 0.0), (270.0, 0.0), (5000.0, 0.0)], count: 4, ..input() };
        let route = input.solve();
        check(&input, &route);
        for chest in &input.bonus[1..3] {
            assert!(route.points.iter().any(|p| distance(*p, *chest) <= input.radius), "{route:?}");
        }
    }

    #[test]
    fn goes_around_unwanted_remnants() {
        let input = Input { targets: vec![((300.0, 0.0), true)], avoid: vec![(150.0, 0.0), (95.0, 10.0)], ..input() };
        let route = input.solve();
        check(&input, &route);
        assert!(route.risky.is_empty(), "{route:?}");
        // İstenen remnant'ın dibindekinden kaçılamazsa söylenir.
        let input = Input { targets: vec![((90.0, 0.0), true)], avoid: vec![(90.0, 1.0)], ..self::input() };
        assert_eq!(input.solve().risky, [0]);
    }

    #[test]
    fn walks_around_walls() {
        // Detonatör ile remnant arasında, yalnızca üst ucu açık bir duvar.
        let cells = |wall: fn(f64, f64) -> bool| Grid::from_shape((-400.0, -400.0), 200, wall);
        let input = Input { targets: vec![((200.0, 0.0), true)], bonus: vec![(260.0, 60.0)], walls: Some(cells(|x, y| (96.0..108.0).contains(&x) && y > -150.0)), ..input() };
        let route = input.solve();
        check(&input, &route);
        assert!(route.left_out.is_empty() && route.points.len() >= 4, "{route:?}");
        let walls = input.walls.as_ref().unwrap();
        assert!(route.path.windows(2).all(|p| walls.clear(p[0], p[1])), "{route:?}");
        let mut from = 0;
        for p in &route.points {
            let at = from + route.path[from..].iter().position(|q| q == p).unwrap();
            assert!(length(&route.path[from..=at]) <= input.range + 1e-6, "{route:?}");
            from = at;
        }
    }

    #[test]
    fn leaves_the_stone_with_the_most_runes_last() {
        // En çok dalga detonatörün dibinde; iyi rün geçiren yok, rünlerden biri hiç okunamadı.
        let targets = vec![((60.0, 0.0), true), ((-250.0, 0.0), true), ((-250.0, 200.0), true)];
        let worth = vec![Worth { waves: 6.0, gives: 1 << 9, read: true, ..Default::default() }, Worth { waves: 2.0, gives: 1 << 12, read: true, ..Default::default() }, Worth { waves: 3.0, ..Default::default() }];
        let input = Input { targets, worth, count: 15, ..input() };
        let route = input.solve();
        check(&input, &route);
        assert!(route.left_out.is_empty() && route.hits[0] > route.hits[1] && route.hits[0] > route.hits[2], "{route:?}");
        // Patlayıcı yetmiyorsa bütün taşları almak önce gelir.
        assert!(Input { count: 7, ..input }.solve().left_out.is_empty());
    }

    /// Oyundan bir harita: 7 rünlü taş (ilk hedef) detonatörün dibinde, eski sıra ona ilk uğruyordu.
    #[test]
    fn saves_the_big_stone_of_a_real_map() {
        let stones = [(1351., 718., 6.), (1189., 657., 5.), (1189., 711., 3.), (1126., 495., 2.), (1090., 812., 4.), (882., 958., 2.), (992., 956., 2.)];
        let flat = |x: f64, y: f64| (x, y / 0.8);
        let input = Input {
            start: flat(1287., 762.),
            range: 164.0,
            radius: 48.5,
            count: 15,
            targets: stones.map(|s| (flat(s.0, s.1), true)).to_vec(),
            worth: stones.iter().enumerate().map(|(i, s)| Worth { waves: s.2, gives: 1 << (i + 3), read: true, ..Default::default() }).collect(),
            ..input()
        };
        let route = input.solve();
        check(&input, &route);
        println!("{:?} {:?}", route.hits, route.points.len());
        assert!(route.left_out.is_empty() && (1..7).all(|i| route.hits[i] < route.hits[0]), "{route:?}");
    }

    #[test]
    fn blasts_the_stone_that_passes_a_good_rune_first() {
        // Sağdaki daha yakın ama Opulent'i soldaki geçiriyor; en çok dalga sağın ucunda.
        let targets = vec![((190.0, 0.0), true), ((-480.0, 0.0), true), ((290.0, 0.0), true)];
        let worth = vec![Worth { waves: 2.0, ..Default::default() }, Worth { waves: 2.0, gives: 1 << 0, read: true, ..Default::default() }, Worth { waves: 7.0, ..Default::default() }];
        let plain = Input { targets: targets.clone(), count: 16, ..input() }.solve();
        assert!(plain.hits[1] > plain.hits[2], "{plain:?}");
        let aware = Input { targets, worth, count: 16, ..input() };
        let route = aware.solve();
        check(&aware, &route);
        assert!(route.left_out.is_empty() && route.hits[1] < route.hits[0] && route.hits[0] < route.hits[2], "{route:?}");
        // Patlayıcı yetmiyorsa taş dışarıda bırakılmaz, sıra değişir.
        let short = Input { count: plain.points.len(), ..aware };
        assert!(short.solve().left_out.is_empty());
    }

    /// Oyuncunun ekranı: detonatör sağ üstte. Opulent'li 6 rünlü taş en sona, iki rün geçiren 5'li ondan önceye kalmalı.
    #[test]
    fn stacks_the_runes_on_the_opulent_stone() {
        let set = |r: &[&str]| crate::runes::bits(&r.iter().map(|r| r.to_string()).collect::<Vec<_>>());
        let stone = |own: &[&str], gives: &[&str]| Worth { waves: own.len() as f64 - 1.0, own: set(own), gives: set(gives), read: true };
        let worth = vec![
            stone(&["Oath", "Ward", "Rage", "Volcanic", "Opulent", "Time"], &["Time"]),
            stone(&["Oath", "Arcane", "Bond", "Prismatic"], &["Oath"]),
            stone(&["Volcanic", "Toxic", "Adaptive", "Time", "Vision"], &["Toxic", "Vision"]),
        ];
        let targets = vec![((-260.0, -10.0), true), ((-185.0, 60.0), true), ((-55.0, 110.0), true)];
        for start in [(0.0, 0.0), (-300.0, 0.0)] {
            let input = Input { start, targets: targets.clone(), worth: worth.clone(), count: 12, ..input() };
            let route = input.solve();
            check(&input, &route);
            assert!(route.left_out.is_empty() && route.hits[0] > route.hits[1] && route.hits[0] > route.hits[2], "{route:?}");
        }
    }

    #[test]
    fn does_not_waste_explosives_when_turning_back() {
        let input = Input { targets: vec![((190.0, 100.0), true), ((190.0, -100.0), true), ((20.0, -100.0), true)], ..input() };
        let route = input.solve();
        check(&input, &route);
        assert!(route.points.windows(2).all(|p| distance(p[0], p[1]) > 25.0), "{route:?}");
    }

    /// Oyundan bir harita: 15 patlayıcıyla detonatörün yanındaki remnant dışarıda kalıyor, sonda üç patlayıcı dip dibe konuyordu.
    #[test]
    fn fits_the_near_remnants_of_a_real_map() {
        let flat = |(x, y): (f64, f64)| (x, y / 0.8);
        let remnants = [(837., 568.), (697., 735.), (653., 752.), (973., 761.), (1145., 736.), (1283., 577.), (1273., 467.), (1236., 358.), (1288., 353.), (1126., 398.), (865., 914.)];
        let chests = [(767., 540.), (768., 632.), (825., 658.), (685., 603.), (619., 494.), (376., 595.), (309., 670.), (676., 721.), (1065., 668.), (1111., 503.), (1088., 465.), (1145., 493.), (1340., 448.), (916., 861.), (836., 924.), (938., 915.), (1042., 997.), (796., 445.), (442., 638.), (1128., 610.), (1113., 516.), (900., 731.), (801., 748.), (929., 836.), (1117., 857.)];
        let input = Input {
            start: flat((985., 600.)),
            range: 149.0,
            radius: 48.0,
            count: 15,
            targets: remnants.map(|p| (flat(p), true)).to_vec(),
            worth: vec![],
            bonus: chests.map(flat).to_vec(),
            avoid: vec![flat((775., 0.))],
            walls: None,
        };
        let start = std::time::Instant::now();
        let route = input.solve();
        println!("{} ms, dışarıda {:?}", start.elapsed().as_millis(), route.left_out);
        for (x, y) in &route.points {
            println!("{x:.0},{:.0}", y * 0.8);
        }
        check(&input, &route);
        assert!(!route.left_out.contains(&0) && !route.left_out.contains(&9) && route.left_out.len() <= 1, "{route:?}");
        assert!(route.points.windows(2).all(|p| distance(p[0], p[1]) > 40.0), "{route:?}");
    }

    /// Oyuncu bu haritada 15 patlayıcıyla soldaki uzak remnant'ı da almıştı.
    #[test]
    fn takes_the_remnant_behind_the_detonator() {
        let flat = |(x, y): (f64, f64)| (x, y / 0.8);
        let remnants = [(287., 180.), (992., 475.), (1280., 467.), (1325., 503.), (1154., 541.), (1130., 587.), (962., 846.)];
        let chests = [(645., 260.), (622., 297.), (725., 324.), (806., 460.), (874., 517.), (1000., 455.), (1116., 490.), (1230., 544.), (1149., 703.), (1022., 785.), (862., 782.), (770., 856.)];
        let input = Input {
            start: flat((492., 240.)),
            range: 149.0,
            radius: 48.0,
            count: 15,
            targets: remnants.map(|p| (flat(p), true)).to_vec(),
            worth: vec![],
            bonus: chests.map(flat).to_vec(),
            avoid: [(410., 58.), (165., 498.)].map(flat).to_vec(),
            walls: None,
        };
        let route = input.solve();
        check(&input, &route);
        for (x, y) in &route.points {
            println!("{x:.0},{:.0}", y * 0.8);
        }
        assert!(route.left_out.is_empty() && route.risky.is_empty(), "{route:?}");
    }

    #[test]
    fn keeps_the_rules_on_random_maps() {
        let mut seed = 7u64;
        let mut next = |size: f64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 33) as f64 / (1u64 << 31) as f64 - 0.5) * size
        };
        for size in [600.0, 1500.0] {
            for _ in 0..6 {
                let mut some = |n: usize| (0..n).map(|_| (next(size), next(size))).collect::<Vec<_>>();
                let input = Input { targets: some(7).into_iter().enumerate().map(|(i, p)| (p, i % 3 != 0)).collect(), bonus: some(20), avoid: some(5), ..input() };
                check(&input, &input.solve());
            }
        }
    }
}
