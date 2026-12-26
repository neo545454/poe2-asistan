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
/// Rün geçirmek için en çok bu kadar divine'lık ödülden vazgeçilir.
const GIVE_UP: f64 = 0.5;

/// Sonraki taşlara geçince kazancı artıran rünler ve önemleri. Tehlikeli olanlar ile hatalı olabileceği yazılanlar (Bond, Life) önerilmez.
const GOOD: [(&str, f64); 3] = [("Opulent", 3.0), ("Power", 3.0), ("Time", 2.0)];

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
    /// Sarı yuvadaki rün; bu ödül o yuvaya kadar uzamıyorsa boş.
    pub gives: Option<String>,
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
    /// `RUNES` içindeki sırası.
    pub gives: Option<usize>,
}

/// Geçen rünün önemi. Ötekilerin ne kazandırdığı bilinmiyor; küçük payları, çok dalgalı taşları sona bırakmaya yeter.
pub fn weight(rune: usize) -> f64 {
    GOOD.get(rune).map_or(0.5, |g| g.1)
}

impl Choice {
    /// Geçirdiği iyi rünün `GOOD` içindeki sırası.
    pub fn good(&self) -> Option<usize> {
        GOOD.iter().position(|(name, _)| self.gives.as_deref() == Some(*name))
    }

    fn worth(&self) -> f64 {
        self.divine.unwrap_or(0.0)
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

    /// Yalnızca kendi ödülüne bakılınca en iyisi: en pahalı, fiyat bilinmiyorsa en uzun.
    fn richest(&self) -> Option<&Choice> {
        self.choices.iter().max_by(|a, b| a.worth().total_cmp(&b.worth()).then(a.size.cmp(&b.size)))
    }

    /// İyi bir rün geçiren ve ödülden çok şey kaybettirmeyen seçim.
    fn giver(&self) -> Option<&Choice> {
        let most = self.richest()?.worth();
        let good = self.choices.iter().filter(|c| c.good().is_some() && c.worth() >= most - GIVE_UP);
        good.max_by(|a, b| weight(a.good().unwrap_or(0)).total_cmp(&weight(b.good().unwrap_or(0))).then(a.worth().total_cmp(&b.worth())).then(a.size.cmp(&b.size)))
    }

    /// Seçilecek ödül. `more`: bundan sonra patlayacak taş var ve bu rün henüz geçirilmedi.
    pub fn pick(&self, more: impl Fn(usize) -> bool) -> Option<&Choice> {
        self.giver().filter(|c| c.good().is_some_and(more)).or_else(|| self.richest())
    }

    pub fn worth(&self) -> Worth {
        let size = self.richest().map_or(0, |c| c.size);
        let rune = self.giver().or_else(|| self.richest()).and_then(|c| c.gives.as_deref());
        Worth { waves: size.saturating_sub(1) as f64, gives: rune.and_then(|r| RUNES.iter().position(|x| *x == r)) }
    }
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

/// Sarı çerçeveli yuvanın sırası (0'dan). `shot`ın sağ kenarı panelin sağ kenarıdır. Çerçeve bütün satırlarda aynı yuvadadır.
pub fn gold_slot(shot: &Shot, scale: f32) -> Option<usize> {
    let mut columns = vec![0u32; shot.w as usize];
    for row in shot.bgra.chunks_exact(shot.w as usize * 4) {
        for (n, p) in columns.iter_mut().zip(row.chunks_exact(4)) {
            let (b, g, r) = (p[0] as i32, p[1] as i32, p[2] as i32);
            *n += (r >= 150 && g >= 120 && g <= r && r - b >= 85 && g - b >= 60) as u32;
        }
    }
    let most = |center: f32| {
        let (from, to) = ((center - 11.0 * scale).max(0.0) as usize, (center + 11.0 * scale).max(0.0) as usize);
        columns.get(from..to.min(columns.len())).and_then(|c| c.iter().max()).copied().unwrap_or(0)
    };
    let edges = |slot: usize| {
        let center = shot.w as f32 + (slot as f32 * NEXT - FIRST) * scale;
        most(center - FRAME * scale).min(most(center + FRAME * scale))
    };
    (0..SLOTS).map(|slot| (edges(slot), slot)).max_by_key(|(n, slot)| (*n, SLOTS - slot)).filter(|(n, _)| *n as f32 >= 30.0 * scale).map(|(_, slot)| slot)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(name: &str, size: usize, gives: &str, divine: f64) -> Choice {
        Choice { name: name.into(), amount: 1, size, gives: Some(gives.into()), divine: Some(divine) }
    }

    #[test]
    fn picks_the_giver_only_when_it_pays() {
        let mut stone = Stone { choices: vec![choice("Pahalı", 5, "Cold", 0.4), choice("Geçiren", 3, "Opulent", 0.1)] };
        assert_eq!(stone.worth(), Worth { waves: 4.0, gives: Some(0) });
        assert_eq!(stone.pick(|_| true).unwrap().name, "Geçiren");
        assert_eq!(stone.pick(|_| false).unwrap().name, "Pahalı");
        // Çok değerli ödül rün için harcanmaz.
        stone.add(vec![choice("Pahalı", 5, "Cold", 9.0), choice("Yeni", 2, "Bond", 0.0)]);
        assert_eq!((stone.choices.len(), stone.worth().gives.map(|g| RUNES[g]), &*stone.pick(|_| true).unwrap().name), (3, Some("Cold"), "Pahalı"));
        assert!(RUNES.len() <= 64 && RUNES[0] == "Opulent");
    }

    #[test]
    fn finds_the_gold_slot() {
        for slot in [0usize, 4, 9] {
            let (w, h) = (680i32, 200i32);
            let center = w + (slot as f32 * NEXT - FIRST) as i32;
            let pixel = |i: i32| if ((i % w - center).abs() - 24).abs() <= 1 && i / w % 70 > 15 { [70, 175, 215, 255] } else { [130, 160, 175, 255] };
            let mut shot = Shot { w, h, bgra: (0..w * h).flat_map(pixel).collect() };
            assert_eq!(gold_slot(&shot, 1.0), Some(slot));
            shot.bgra.fill(150);
            assert_eq!(gold_slot(&shot, 1.0), None);
        }
    }

    #[test]
    fn every_recipe_is_complete() {
        assert_eq!(RECIPES.len(), 301);
        assert!(RECIPES.iter().all(|(name, amount, runes)| !name.is_empty() && *amount > 0 && (2..=10).contains(&runes.len())));
        assert!(GOOD.iter().all(|(good, _)| RECIPES.iter().any(|r| r.2.iter().any(|rune| rune == good))));
    }
}
