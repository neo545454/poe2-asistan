//! Expedition taşlarının (remnant) rünleri: paneldeki ödülün rün dizisi listeden bulunur, sarı çerçeveli yuvadaki rün
//! zincirde sonra patlayan taşların canavarlarına da geçer.

use crate::{game::Rect, league::Shot};
use std::{sync::LazyLock, time::Instant};

/// Ödülün adı, sayısı ve soldan sağa rünleri (kaynak: poe2db).
pub static RECIPES: LazyLock<Vec<(String, u32, Vec<String>)>> = LazyLock::new(|| serde_json::from_str(include_str!("rune-recipes.json")).expect("rün listesi"));

/// Panelin sağ kenarından ilk yuvanın ortasına, yuvadan yuvaya ve yuvanın ortasından çerçevesine uzaklık (1440 yüksekliğinde).
const FIRST: f32 = 635.0;
const NEXT: f32 = 54.0;
const FRAME: f32 = 24.0;
const SLOTS: usize = 10;
/// Panelin yuvalarla birlikte genişliği.
const WIDTH: f32 = 680.0;
/// Taşın bir birim kazancının (`Worth::gain`) divine karşılığı. Tahmindir: rehberlere göre başta geçen Opulent,
/// sonraki 6 rünlü taşlarda yaklaşık 1 divine getirir; bu hesapta öyle bir taşın kazancı 90 civarıdır.
const DIVINE: f64 = 0.01;
/// Sırası bilinmeyen taştan sonra patlayacağı varsayılan taşlar.
const LATER: usize = 3;
/// Sırası kesin hesaplanacak en çok taş.
const EXACT: usize = 14;
/// En çok rünlü taş, toplam kazanç bu orandan fazla düşmüyorsa sona bırakılır: önem sayıları tahmindir, küçük farklar anlam taşımaz.
const CLOSE: f64 = 0.95;
/// Paneli açılmamış taşın dalgaları bilinmez; ortalama sayılır.
pub const UNREAD: Worth = Worth { waves: 3.0, own: 0, gives: 0, read: false };

/// Sonraki taşlara geçince kazancı artıran rünler ve önemleri. Tehlikeli olanlar ile hatalı olabileceği yazılanlar (Bond, Life) önerilmez.
const GOOD: [(&str, f64); 3] = [("Opulent", 3.0), ("Power", 0.0), ("Time", 2.0)];

/// Ganimeti artıran ama zorluğu yüzünden adı önerilmeyen rünler (Oath: yandaş çağıran canavar, Bond: daha çok ve daha
/// özellikli Rare, Death: birleşip güçlenen canavarlar); Wisdom yalnızca deneyim verir. Listede olmayan rünler (Earth, Sky,
/// Life, Soul, Cold...) yalnızca zorluk katar, ganimete etkisi yoktur (kaynak: poe2db'deki rün özellikleri).
const OTHERS: [(&str, f64); 4] = [("Oath", 1.5), ("Bond", 0.8), ("Death", 0.8), ("Wisdom", 0.3)];
/// Power tek başına ganimet katmaz, taştaki bütün öteki rünleri güçlendirir; bu yüzden ağırlığı 0, çarpanı vardır.
const POWER: f64 = 1.5;
/// Patlayan her taş, sonrakilerdeki canavarların nadirliğini bu oranda artırır.
const RARITY: f64 = 0.5;
/// Rünleri okunmamış taşın kendi rünlerinin ve geçirdiğinin tahminî önemi.
const UNKNOWN_OWN: f64 = 0.8;
const UNKNOWN_GIFT: f64 = 0.25;

/// Bütün rünler; `GOOD` olanlar kendi sırasıyla başta.
static RUNES: LazyLock<Vec<&str>> = LazyLock::new(|| {
    let mut all: Vec<&str> = RECIPES.iter().flat_map(|r| r.2.iter().map(String::as_str)).filter(|r| !GOOD.iter().any(|g| g.0 == *r)).collect();
    all.sort_unstable();
    all.dedup();
    GOOD.iter().map(|g| g.0).chain(all).collect()
});

/// Taşta seçilebilecek bir ödül.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub name: String,
    pub amount: u32,
    /// Rün sayısı; ilkinden sonraki her rün bir canavar dalgası getirir.
    pub size: usize,
    pub runes: Vec<String>,
    /// Sarı yuvalardaki rünler; bir taşta birden çok olabilir, ödül o yuvaya kadar uzamıyorsa olmaz.
    pub gives: Vec<String>,
    pub divine: Option<f64>,
}

/// Paneli okunan taş.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stone {
    pub choices: Vec<Choice>,
}

/// Rotanın sırası için taşın değeri.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Worth {
    pub waves: f64,
    /// Kendi rünleri ve sonrakilere geçirdikleri; bitler `RUNES` içindeki sıradır.
    pub own: u64,
    pub gives: u64,
    /// Paneli okundu.
    pub read: bool,
}

/// Bir taştan önce patlayanların ona kattığı.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Passed {
    runes: u64,
    stones: usize,
    unread: usize,
}

impl Passed {
    pub fn and(self, stone: &Worth) -> Self {
        Self { runes: self.runes | stone.gives, stones: self.stones + 1, unread: self.unread + !stone.read as usize }
    }
}

impl Worth {
    /// Taşın kazancı: dalgaları, kendi ve ona geçen farklı rünlerle, sonra önündeki taşların nadirliğiyle katlanır.
    /// Taşta zaten olan rünün bir daha geçmesi bir şey katmaz.
    pub fn gain(&self, passed: &Passed) -> f64 {
        let mut left = self.own | passed.runes;
        let mut runes = UNKNOWN_GIFT * passed.unread as f64 + if self.read { 0.0 } else { UNKNOWN_OWN };
        let power = left >> *POWER_BIT & 1 == 1;
        while left != 0 {
            runes += WEIGHTS[left.trailing_zeros() as usize];
            left &= left - 1;
        }
        self.waves * (1.0 + runes * if power { POWER } else { 1.0 }) * (1.0 + RARITY * passed.stones as f64)
    }
}

static WEIGHTS: LazyLock<Vec<f64>> = LazyLock::new(|| RUNES.iter().map(|r| GOOD.iter().chain(&OTHERS).find(|g| g.0 == *r).map_or(0.0, |g| g.1)).collect());
static POWER_BIT: LazyLock<usize> = LazyLock::new(|| RUNES.iter().position(|r| *r == "Power").unwrap_or(63));

/// Rünlerin `RUNES` içindeki sıraları, küme olarak.
pub fn bits(runes: &[String]) -> u64 {
    runes.iter().filter_map(|r| RUNES.iter().position(|x| x == r)).fold(0, |all, i| all | 1 << i)
}

impl Choice {
    /// Geçirdiği iyi rünler, `GOOD` sırasıyla.
    pub fn good(&self) -> impl Iterator<Item = &'static str> + '_ {
        GOOD.iter().map(|g| g.0).filter(|name| self.gives.iter().any(|g| g == name))
    }

    fn price(&self) -> f64 {
        self.divine.unwrap_or(0.0)
    }

    pub fn worth(&self) -> Worth {
        Worth { waves: self.size.saturating_sub(1) as f64, own: bits(&self.runes), gives: bits(&self.gives), read: true }
    }
}

impl Stone {
    /// Panel kaydırıldıkça görünen ödüller birleştirilir; fiyatı sonradan bulunan güncellenir.
    pub fn add(&mut self, choices: Vec<Choice>) {
        for new in choices {
            match self.choices.iter_mut().find(|c| c.name == new.name && c.amount == new.amount) {
                Some(old) => *old = Choice { divine: new.divine.or(old.divine), ..new },
                None => self.choices.push(new),
            }
        }
    }

    /// Yeni açılan panel bu taşın olabilir mi: ödüllerin en az yarısı aynı rünle burada da var.
    pub fn fits(&self, seen: &Stone) -> bool {
        let known = |c: &&Choice| self.choices.iter().any(|o| o.name == c.name && o.amount == c.amount && o.gives == c.gives);
        seen.choices.iter().filter(known).count() * 2 >= seen.choices.len()
    }

    /// Seçilecek ödül: fiyatı ile taşın kendi ganimeti ve ardından patlayacak birkaç taşa kattığı birlikte en çok olan.
    pub fn alone(&self) -> Option<&Choice> {
        let total = |c: &Choice| {
            let mut passed = Passed::default().and(&c.worth());
            let mut gain = c.worth().gain(&Passed::default());
            for _ in 0..LATER {
                gain += UNREAD.gain(&passed);
                passed = passed.and(&UNREAD);
            }
            c.price() + gain * DIVINE
        };
        self.choices.iter().max_by(|a, b| total(a).total_cmp(&total(b)).then(a.price().total_cmp(&b.price())))
    }

    pub fn worth(&self) -> Worth {
        self.alone().map_or(UNREAD, Choice::worth)
    }
}

/// Taşların en çok kazandıran patlatma sırası. Bir taşın kazancı yalnızca önündekilerin hangileri olduğuna bağlıdır;
/// bu yüzden her küme için en iyi son taşı bulmak yeter (dinamik programlama).
pub fn order(stones: &[Worth]) -> Vec<usize> {
    let mut all: Vec<usize> = (0..stones.len()).collect();
    let alone = |i: &usize| stones[*i].gain(&Passed::default());
    all.sort_by(|a, b| alone(a).total_cmp(&alone(b)));
    // Hesabın süresi taş sayısıyla katlanır; fazlasının en değersizleri başa konur.
    let rest = all.split_off(all.len().saturating_sub(EXACT));
    let (mut line, n) = (all, rest.len());
    let before = line.iter().fold(Passed::default(), |p, i| p.and(&stones[*i]));
    let mut passed = vec![before; 1 << n];
    let mut best = vec![(0.0f64, 0usize); 1 << n];
    for set in 1..1usize << n {
        let first = set.trailing_zeros() as usize;
        passed[set] = passed[set & (set - 1)].and(&stones[rest[first]]);
        let ends = (0..n).filter(|i| set >> i & 1 == 1).map(|i| {
            let others = set & !(1 << i);
            (best[others].0 + stones[rest[i]].gain(&passed[others]), i)
        });
        // Eşitlikte tek başına daha değerli olan sona kalır.
        best[set] = ends.max_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))).unwrap_or_default();
    }
    let mut set = (1usize << n) - 1;
    let mut end = Vec::new();
    while set != 0 {
        let last = best[set].1;
        end.push(rest[last]);
        set &= !(1 << last);
    }
    line.extend(end.into_iter().rev());
    if let Some(at) = (0..line.len()).max_by(|a, b| stones[line[*a]].waves.total_cmp(&stones[line[*b]].waves)) {
        let mut last = line.clone();
        let biggest = last.remove(at);
        last.push(biggest);
        if total(stones, &last) >= total(stones, &line) * CLOSE {
            return last;
        }
    }
    line
}

/// Taşlar bu sırayla patlayınca toplam kazanç.
fn total(stones: &[Worth], line: &[usize]) -> f64 {
    line.iter().fold((0.0, Passed::default()), |(sum, passed), i| (sum + stones[*i].gain(&passed), passed.and(&stones[*i]))).0
}

/// Ekranda açılan bir taş paneli.
#[derive(Clone, Debug)]
pub struct Inspected {
    pub since: Instant,
    /// Kapandığı an; açıksa boş.
    pub closed: Option<Instant>,
    pub stone: Stone,
}

/// Panelin yuvalarla birlikte kapladığı alan. `at`: ödül yazılarının alanı.
pub fn panel_area(at: Rect, screen: Rect) -> Rect {
    let right = at.x + at.w;
    let x = (right - (screen.h as f32 / 1440.0 * WIDTH) as i32).max(screen.x);
    Rect { x, w: right - x, ..at }
}

/// Sarı çerçeveli yuvaların sıraları (0'dan). `shot`ın sağ kenarı panelin sağ kenarıdır. Çerçeve bütün satırlarda aynı yuvadadır.
pub fn gold_slots(shot: &Shot, scale: f32) -> Vec<usize> {
    let mut columns = vec![0u32; shot.w as usize];
    for row in shot.bgra.chunks_exact(shot.w as usize * 4) {
        for (n, p) in columns.iter_mut().zip(row.chunks_exact(4)) {
            let (b, g, r) = (p[0] as i32, p[1] as i32, p[2] as i32);
            *n += (r >= 150 && g >= 120 && g <= r && r - b >= 85 && g - b >= 60) as u32;
        }
    }
    let most = |center: f32| {
        let (from, to) = ((center - 1.5 * scale).max(0.0) as usize, (center + 1.5 * scale).max(0.0).ceil() as usize);
        columns.get(from..to.min(columns.len())).and_then(|c| c.iter().max()).copied().unwrap_or(0)
    };
    // Panel birkaç piksel kayık bulunabilir. İki sarı yuvanın arasındaki yuva, komşularının çerçeveleriyle sarı sanılmasın
    // diye bütün yuvalar aynı kaymayla ölçülür; çerçevelerin en iyi oturduğu kayma doğrudur.
    let at = |shift: i32| -> Vec<(u32, usize)> {
        let edges = |slot: usize| {
            let center = shot.w as f32 + (slot as f32 * NEXT - FIRST + shift as f32) * scale;
            most(center - FRAME * scale).min(most(center + FRAME * scale))
        };
        (0..SLOTS).map(|slot| (edges(slot), slot)).filter(|(n, _)| *n as f32 >= 30.0 * scale).collect()
    };
    let shifts = (-10..=10).map(|shift| (at(shift), shift)).max_by_key(|(found, shift)| (found.iter().map(|f| f.0).sum::<u32>(), -shift.abs()));
    let found = shifts.map(|s| s.0).unwrap_or_default();
    let best = found.iter().map(|f| f.0).max().unwrap_or(0);
    found.into_iter().filter(|(n, _)| n * 2 >= best).map(|(_, slot)| slot).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(name: &str, size: usize, gives: &str, divine: f64) -> Choice {
        Choice { name: name.into(), amount: 1, size, runes: vec![], gives: vec![gives.into()], divine: Some(divine) }
    }

    #[test]
    fn picks_what_pays_most() {
        let given = |name: &str, gives: &str, divine: f64| Choice { runes: vec![gives.into()], ..choice(name, 4, gives, divine) };
        let best = |choices: Vec<Choice>| Stone { choices }.alone().unwrap().name.clone();
        assert_eq!(best(vec![given("Pahalı", "Cold", 0.1), given("Geçiren", "Opulent", 0.05)]), "Geçiren");
        // Çok değerli ödül rün için harcanmaz.
        assert_eq!(best(vec![given("Pahalı", "Cold", 9.0), given("Geçiren", "Opulent", 0.05)]), "Pahalı");
        assert!(RUNES.len() <= 64 && RUNES[0] == "Opulent");
    }

    #[test]
    fn orders_the_chosen_stones() {
        let stone = |size: usize, own: &[&str], gives: &[&str]| {
            let set = |r: &[&str]| bits(&r.iter().map(|r| r.to_string()).collect::<Vec<_>>());
            Worth { waves: size as f64 - 1.0, own: set(own), gives: set(gives), read: true }
        };
        // Opulent geçiren küçük taş başa, en çok rünlü olan sona.
        assert_eq!(order(&[stone(7, &["Bond", "Power", "Wisdom"], &["Power"]), stone(4, &["Fire"], &["Fire"]), stone(3, &["Opulent"], &["Opulent"]), stone(5, &["Cold"], &[])]), [2, 1, 3, 0]);
        assert_eq!((order(&[]), order(&[stone(3, &[], &[])])), (vec![], vec![0]));
        assert_eq!(order(&vec![stone(4, &["Time"], &["Time"]); 20]).len(), 20);
        // Bütün sıraları tek tek denemekle aynı sonuç.
        let stones = [stone(6, &["Opulent"], &["Opulent"]), stone(4, &["Power"], &["Power"]), stone(3, &["Time"], &["Time"]), stone(5, &["Oath"], &["Oath"]), stone(8, &["Death"], &[]), stone(3, &[], &[])];
        fn every(left: Vec<usize>, line: Vec<usize>, all: &mut Vec<Vec<usize>>) {
            if left.is_empty() {
                all.push(line);
                return;
            }
            for i in &left {
                every(left.iter().copied().filter(|j| j != i).collect(), line.iter().copied().chain([*i]).collect(), all);
            }
        }
        let mut all = Vec::new();
        every((0..6).collect(), vec![], &mut all);
        let most = all.iter().map(|l| total(&stones, l)).fold(0.0, f64::max);
        assert!(all.len() == 720 && (total(&stones, &order(&stones)) - most).abs() < 1e-9);
    }

    /// Oyundan bir panel: Earth geçiren ucuz Regal Orb önerilmişti, oysa Earth ganimete bir şey katmaz.
    #[test]
    fn ignores_runes_that_only_add_danger() {
        let panel = [("Cyclonic Alloy", 1, 6.1), ("Orb of Alchemy", 3, 4.8), ("Glassblower's Bauble", 3, 7.4), ("Expansive Alloy", 1, 6.1), ("Glassblower's Bauble", 2, 5.0), ("Regal Orb", 3, 2.9), ("Exalted Orb", 2, 2.0)];
        let choices = panel.map(|(name, amount, exalted)| {
            let runes = RECIPES.iter().find(|r| r.0 == name && r.1 == amount).unwrap().2.clone();
            Choice { name: name.into(), amount, size: runes.len(), gives: vec![runes[0].clone()], runes, divine: Some(exalted / 200.0) }
        });
        let stone = Stone { choices: choices.to_vec() };
        let best = stone.alone().unwrap();
        assert_eq!((best.name.as_str(), best.amount), ("Glassblower's Bauble", 3));
    }

    #[test]
    fn counts_each_passed_rune_once() {
        let worth = |own: &[&str], gives: &[&str]| {
            let set = |r: &[&str]| bits(&r.iter().map(|r| r.to_string()).collect::<Vec<_>>());
            Worth { waves: 4.0, own: set(own), gives: set(gives), read: true }
        };
        let plain = Passed::default().and(&worth(&[], &["Cold"]));
        let time = Passed::default().and(&worth(&[], &["Time"]));
        let both = Passed::default().and(&worth(&[], &["Time", "Oath"]));
        let stone = worth(&["Fire"], &[]);
        assert!(stone.gain(&Passed::default()) < stone.gain(&plain) && stone.gain(&plain) < stone.gain(&time) && stone.gain(&time) < stone.gain(&both));
        // Aynı rün iki taştan geçse de bir kez sayılır; geriye yalnızca ikinci taşın nadirliği kalır.
        let twice = time.and(&worth(&[], &["Time"]));
        assert!((stone.gain(&twice) / stone.gain(&time) - 2.0 / 1.5).abs() < 1e-9);
        // Taşta zaten varsa geçmesi bir şey katmaz.
        let own = worth(&["Time"], &[]);
        assert_eq!(own.gain(&time), own.gain(&Passed::default().and(&worth(&[], &[]))));
    }

    #[test]
    fn finds_the_gold_slots() {
        // Aradaki yuva, iki yanındaki sarı çerçeveler yüzünden sarı sanılmamalı.
        for (slots, off) in [(vec![0usize], 0), (vec![4], 6), (vec![9], -7), (vec![1, 4], 0), (vec![1, 3], 5), (vec![2, 4], -6), (vec![2, 3], 0)] {
            let (w, h) = (680i32, 200i32);
            let centers: Vec<i32> = slots.iter().map(|s| w + off + (*s as f32 * NEXT - FIRST) as i32).collect();
            let pixel = |i: i32| if centers.iter().any(|c| ((i % w - c).abs() - 24).abs() <= 1) && i / w % 70 > 15 { [70, 175, 215, 255] } else { [130, 160, 175, 255] };
            let mut shot = Shot { w, h, bgra: (0..w * h).flat_map(pixel).collect() };
            assert_eq!(gold_slots(&shot, 1.0), slots, "{off}");
            shot.bgra.fill(150);
            assert!(gold_slots(&shot, 1.0).is_empty());
        }
    }

    #[test]
    fn every_recipe_is_complete() {
        assert_eq!(RECIPES.len(), 301);
        assert!(RECIPES.iter().all(|(name, amount, runes)| !name.is_empty() && *amount > 0 && (2..=10).contains(&runes.len())));
        assert!(GOOD.iter().chain(&OTHERS).all(|(good, _)| RECIPES.iter().any(|r| r.2.iter().any(|rune| rune == good))));
    }
}
