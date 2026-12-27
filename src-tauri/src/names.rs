//! Oyunun Türkçe adlarının İngilizcesi ve oyunun dili. Fiyatlar ve tarifler İngilizce adla bulunur;
//! ekrandan okunan Türkçe ad önce buradan çevrilir. Liste oyunun kendi dosyalarından üretilir (tools/build-client-tr.mjs).

use crate::rewards::{distance, key};
use serde::Deserialize;
use std::{
    fs,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        LazyLock,
    },
    time::SystemTime,
};

static GAME_TURKISH: AtomicBool = AtomicBool::new(false);

/// Oyunun dili Türkçe mi? Yalnızca hangi OCR dilinin kullanılacağını belirler; adlar iki dilde de tanınır.
pub fn is_turkish() -> bool {
    GAME_TURKISH.load(Ordering::Relaxed)
}

/// Oyunun ayar dosyası değiştiyse dilini okur. `seen`: son okunan hâlinin zamanı.
pub fn watch_language(config: &Path, seen: &mut Option<SystemTime>) {
    let time = config.metadata().and_then(|m| m.modified()).ok();
    if time.is_some() && time != *seen {
        if let Ok(text) = fs::read(config) {
            *seen = time;
            GAME_TURKISH.store(has_turkish(&String::from_utf8_lossy(&text)), Ordering::Relaxed);
        }
    }
}

fn has_turkish(config: &str) -> bool {
    config.lines().filter_map(|line| line.trim().strip_prefix("language=")).any(|value| value.to_lowercase().starts_with("tr"))
}

/// Küçük harfe çevirir, Türkçe harfleri ve şapkalıları sade harfle değiştirir.
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(|c| {
            let plain = match c {
                'ı' | 'İ' | 'î' | 'Î' => 'i',
                'ş' | 'Ş' => 's',
                'ğ' | 'Ğ' => 'g',
                'ç' | 'Ç' => 'c',
                'ö' | 'Ö' => 'o',
                'ü' | 'Ü' | 'û' | 'Û' => 'u',
                'â' | 'Â' => 'a',
                c => c,
            };
            plain.to_lowercase()
        })
        .collect()
}

pub struct Name {
    /// Sade ad ve seviyesi.
    turkish: (String, Option<String>),
    english_key: (String, Option<String>),
    english: String,
}

pub struct Tables {
    pub items: Vec<Name>,
    pub uniques: Vec<Name>,
    pub skills: Vec<Name>,
}

pub static TURKISH: LazyLock<Tables> = LazyLock::new(|| {
    #[derive(Deserialize)]
    struct File {
        items: Vec<(String, String)>,
        uniques: Vec<(String, String)>,
        skills: Vec<(String, String)>,
    }
    let file: File = serde_json::from_str(include_str!("names-tr.json")).expect("Türkçe adlar");
    let table = |pairs: Vec<(String, String)>| pairs.into_iter().map(|(tr, en)| Name { turkish: key(&tr), english_key: key(&en), english: en }).collect();
    Tables { items: table(file.items), uniques: table(file.uniques), skills: table(file.skills) }
});

/// Türkçe adın İngilizcesi. Yazı zaten İngilizceyse, tanınmıyorsa veya iki ada aynı yakınlıktaysa boş; tahmin edilmez.
pub fn english(text: &str, table: &[Name]) -> Option<String> {
    let (name, level) = key(text);
    let near = |known: &(String, Option<String>), limit: usize| {
        let most = (known.0.len() / 6).min(limit);
        (known.1 == level && known.0.len().abs_diff(name.len()) <= most).then(|| distance(&known.0, &name)).filter(|errors| *errors <= most)
    };
    let (mut least, mut best, mut tie) = (usize::MAX, None, false);
    for entry in table {
        let Some(errors) = near(&entry.turkish, least) else { continue };
        if errors < least {
            (least, best, tie) = (errors, Some(entry), false);
        } else if best.is_some_and(|b| b.english != entry.english) {
            tie = true;
        }
    }
    let best = best.filter(|_| !tie)?;
    let already = table.iter().any(|entry| near(&entry.english_key, least).is_some());
    (!already).then(|| best.english.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_names() {
        let item = |text: &str| english(text, &TURKISH.items);
        assert_eq!(item("Ağır Kemer").as_deref(), Some("Heavy Belt"));
        assert_eq!(item("Agir Kemer").as_deref(), Some("Heavy Belt"));
        assert_eq!(item("AĞIR KEMER").as_deref(), Some("Heavy Belt"));
        assert_eq!(item("İşlenmemiş Yetenek Taşı (Seviye 19)").as_deref(), Some("Uncut Skill Gem (Level 19)"));
        assert_eq!(item("Heavy Belt"), None);
        assert_eq!(item("Merhaba dünya"), None);
    }

    #[test]
    fn finds_the_game_language() {
        assert!(has_turkish("[UI]\r\nlanguage=tr\r\n"));
        assert!(!has_turkish("[UI]\r\nlanguage=en\r\n") && !has_turkish(""));
    }
}
