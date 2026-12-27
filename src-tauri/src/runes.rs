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

    /// Sırası bilinmezken seçilecek ödül: ardından okunmamış birkaç taş varmış gibi.
    pub fn alone(&self) -> Option<&Choice> {
        let mut line = vec![(0, Some(self))];
        line.extend((1..=LATER).map(|at| (at, None)));
        choose(&line)[0]
    }

    pub fn worth(&self) -> Worth {
        self.alone().map_or(UNREAD, Choice::worth)
    }
}

/// Taşlarda seçilecek ödüller. `line`: her taşı patlatan patlayıcının sırası ve okunduysa kendisi.
/// Ödüllerin fiyatı ile bütün taşların kazancı birlikte en çok olsun diye, her taşın seçimi ötekilere bakılarak düzeltilir.
pub fn choose<'a>(line: &[(usize, Option<&'a Stone>)]) -> Vec<Option<&'a Choice>> {
    let richest = |s: &'a Stone| s.choices.iter().max_by(|a, b| a.price().total_cmp(&b.price()).then(a.size.cmp(&b.size)));
    let mut picked: Vec<Option<&Choice>> = line.iter().map(|(_, stone)| stone.and_then(richest)).collect();
    let mut order: Vec<usize> = (0..line.len()).collect();
    order.sort_by_key(|i| line[*i].0);
    let total = |picked: &[Option<&Choice>]| {
        let worth = |i: usize| picked[i].map_or(UNREAD, Choice::worth);
        let (mut passed, mut sum) = (Passed::default(), 0.0);
        // Aynı patlamayla açılan taşlar birbirine rün geçirmez.
        for same in order.chunk_by(|a, b| line[*a].0 == line[*b].0) {
            sum += same.iter().map(|i| worth(*i).gain(&passed) * DIVINE + picked[*i].map_or(0.0, Choice::price)).sum::<f64>();
            passed = same.iter().fold(passed, |all, i| all.and(&worth(*i)));
        }
        sum
    };
    let mut most = total(&picked);
    for _ in 0..6 {
        let before = most;
        for i in 0..line.len() {
            for choice in line[i].1.iter().flat_map(|s| &s.choices) {
                let old = picked[i].replace(choice);
                let now = total(&picked);
                if now > most + 1e-9 { most = now } else { picked[i] = old }
            }
        }
        if most <= before {
            break;
        }
    }
    picked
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
    fn picks_what_pays_most_along_the_line() {
        let given = |name: &str, size: usize, gives: &str, divine: f64| Choice { runes: vec![gives.into()], ..choice(name, size, gives, divine) };
        let giver = Stone { choices: vec![given("Pahalı", 4, "Cold", 0.3), given("Geçiren", 4, "Opulent", 0.1)] };
        let big = Stone { choices: vec![choice("Uzun", 7, "", 0.2), choice("Kısa", 3, "", 0.25)] };
        let names = |line: &[(usize, Option<&Stone>)]| choose(line).iter().map(|c| c.map_or("-".into(), |c| c.name.clone())).collect::<Vec<_>>();
        // Ardında büyük taş varken Opulent geçirilir. Fiyatlar yakınsa çok dalgalı ödül seçilir.
        assert_eq!(names(&[(3, Some(&giver)), (9, Some(&big)), (5, None)]), ["Geçiren", "Uzun", "-"]);
        // Çok değerli ödül rün için harcanmaz.
        let rich = Stone { choices: vec![given("Pahalı", 4, "Cold", 9.0), given("Geçiren", 4, "Opulent", 0.1)] };
        assert_eq!(names(&[(3, Some(&rich)), (9, Some(&big))]), ["Pahalı", "Uzun"]);
        assert_eq!(rich.alone().unwrap().name, "Pahalı");
        // Opulent'i önceki taş geçirdiyse ikincisi pahalı ödülü alır.
        assert_eq!(names(&[(1, Some(&giver)), (2, Some(&giver)), (9, Some(&big))]).iter().filter(|n| *n == "Geçiren").count(), 1);
        assert!(RUNES.len() <= 64 && RUNES[0] == "Opulent");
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
