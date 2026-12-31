//! Expedition taşlarının (remnant) rünleri: paneldeki ödülün rün dizisi listeden bulunur, sarı çerçeveli yuvadaki rün
//! zincirde sonra patlayan taşların canavarlarına da geçer.

use crate::{game::Rect, league::Shot};
use std::sync::LazyLock;

/// Ödülün adı, sayısı ve soldan sağa rünleri (kaynak: poe2db).
pub static RECIPES: LazyLock<Vec<(String, u32, Vec<String>)>> = LazyLock::new(|| serde_json::from_str(include_str!("rune-recipes.json")).expect("rün listesi"));

/// Panelin sağ kenarından ilk yuvanın ortasına, yuvadan yuvaya ve yuvanın ortasından çerçevesine uzaklık (1440 yüksekliğinde).
const FIRST: f32 = 635.0;
const NEXT: f32 = 54.0;
const FRAME: f32 = 24.0;
const SLOTS: usize = 10;
/// Panelin yuvalarla birlikte genişliği.
const WIDTH: f32 = 680.0;
/// Bir birim kazancın (`gain`) divine karşılığı. Tahmindir: sonraki taşlara geçen Opulent yaklaşık 0,5 divine sayılır.
const DIVINE: f64 = 0.01;

/// Ganimeti artıran rünler ve önemleri; tier sırasıyla S+, S, A (kaynak: poe2mt.com/app/expedition/runes, 31 Aralık 2026).
/// B (Earth, Life, Sky, Soul, Ward) ve C yalnızca canavarı zorlaştırır, ganimete katkısı yoktur; listede olmayan 0 sayılır.
const TIERS: [(&str, f64); 6] = [("Opulent", 3.0), ("Death", 0.7), ("Bond", 0.65), ("Time", 0.4), ("Oath", 0.35), ("Rebirth", 0.3)];
/// S tier: tek başına ganimet katmaz, taştaki bütün öteki rünleri ikiye katlar. En güçlü ikili Opulent ile olanıdır.
const POWER: &str = "Power";
/// Sarı yuvadaki rünün geçeceği taşların toplam dalgası ve oradaki rünlerin ortalama önemi. Kaç taş kaldığı bilinmez, üç sayılır.
const AHEAD: f64 = 18.0;
const AVERAGE: f64 = 1.0;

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

/// Rünlerin birlikte ganimete katkısı. Aynı rünün ikincisi bir şey katmaz.
fn strength(runes: &[String], others: f64) -> f64 {
    let has = |name: &str| runes.iter().any(|r| r == name);
    let sum: f64 = TIERS.iter().filter(|(name, _)| has(name)).map(|t| t.1).sum();
    (sum + others) * if has(POWER) { 2.0 } else { 1.0 }
}

impl Choice {
    fn price(&self) -> f64 {
        self.divine.unwrap_or(0.0)
    }

    /// Taşın kendi dalgalarının ve sarı yuvadaki rünlerin sonraki taşlara kattığının toplamı.
    fn gain(&self) -> f64 {
        self.size.saturating_sub(1) as f64 * (1.0 + strength(&self.runes, 0.0)) + AHEAD * (strength(&self.gives, AVERAGE) - AVERAGE)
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

    /// Seçilecek ödül: rünlerinin kazancı ile fiyatı birlikte en çok olan.
    pub fn best(&self) -> Option<&Choice> {
        let total = |c: &Choice| c.price() + c.gain() * DIVINE;
        self.choices.iter().max_by(|a, b| total(a).total_cmp(&total(b)).then(a.price().total_cmp(&b.price())))
    }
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

    /// Sarı yuvasında verilen rünler olan 5 rünlü ödül.
    fn giving(gives: &[&str], divine: f64) -> Choice {
        let gives: Vec<String> = gives.iter().map(|r| r.to_string()).collect();
        Choice { name: gives.join("+"), amount: 1, size: 5, runes: gives.clone(), gives, divine: Some(divine) }
    }

    fn best(choices: &[Choice]) -> String {
        Stone { choices: choices.to_vec() }.best().unwrap().name.clone()
    }

    #[test]
    fn follows_the_tier_list() {
        // S+, S ve A sırasıyla; B ile C'nin hepsi eşittir, aralarında fiyat belirler.
        let tiers = ["Opulent", "Power", "Death", "Bond", "Time", "Oath", "Rebirth", "Earth"];
        for pair in tiers.windows(2) {
            assert_eq!(best(&[giving(&[pair[1]], 0.0), giving(&[pair[0]], 0.0)]), pair[0]);
        }
        for rune in ["Life", "Sky", "Soul", "Ward", "Cold", "Wisdom"] {
            assert_eq!(best(&[giving(&[rune], 0.02), giving(&["Earth"], 0.01)]), rune);
        }
        // Birkaç exalted fark, iyi rünün önüne geçmez; çok değerli ödül geçer.
        assert_eq!(best(&[giving(&["Cold"], 0.1), giving(&["Opulent"], 0.0)]), "Opulent");
        assert_eq!(best(&[giving(&["Cold"], 9.0), giving(&["Opulent"], 0.0)]), "Cold");
    }

    #[test]
    fn knows_the_combinations() {
        // En güçlü ikili; Power ötekileri ikiye katlar.
        assert_eq!(best(&[giving(&["Opulent", "Death"], 0.0), giving(&["Opulent", "Power"], 0.0), giving(&["Death", "Bond"], 0.0)]), "Opulent+Power");
        // Aynı rünün ikincisi bir şey katmaz.
        assert_eq!(giving(&["Opulent", "Opulent"], 0.0).gain(), giving(&["Opulent"], 0.0).gain());
        // Sarı yuvada iyi rün yoksa taşın kendi rünleri belirler: Opulent'e kadar uzayan ödül.
        let own = |name: &str, size: usize, runes: &[&str]| Choice { name: name.into(), size, runes: runes.iter().map(|r| r.to_string()).collect(), ..giving(&["Cold"], 0.0) };
        assert_eq!(best(&[own("kısa", 4, &["Cold", "Fire"]), own("uzun", 9, &["Cold", "Fire", "Opulent"]), own("orta", 8, &["Cold", "Fire"])]), "uzun");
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
        let best = stone.best().unwrap();
        // 1,3 exalted ucuz ama taşın kendisinde Rebirth var (A tier).
        assert_eq!((best.name.as_str(), best.amount), ("Cyclonic Alloy", 1));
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
        assert!(TIERS.iter().map(|t| t.0).chain([POWER]).all(|good| RECIPES.iter().any(|r| r.2.iter().any(|rune| rune == good))));
    }
}
