use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// "tr", "en" veya "both" (metinler iki dilde)
    pub language: String,
    pub league: String,
    pub leagues: Vec<String>,
    pub price_hotkey: String,
    pub translate_hotkey: String,
    /// Ana pencereyi açıp kapatır.
    pub app_hotkey: String,
    /// Aramada item'daki değerin yüzde kaç altına inileceği.
    pub range_percent: u32,
    pub listing_status: String,
    /// Oyun üstündeki pencerenin yüzde boyutu.
    pub popup_size: u32,
    /// Kalguuran Expedition ödüllerinin fiyatları panelin yanına yazılsın mı?
    pub reward_prices: bool,
    /// Expedition rotası: yer seçme, rotayı çizme ve detonatörün yerini değiştirme tuşları. Yalnızca harita okunurken çalışırlar.
    pub mark_hotkey: String,
    pub route_hotkey: String,
    pub detonator_hotkey: String,
    /// Seçimleri, detonatörü ve rotayı siler.
    pub reset_hotkey: String,
    /// Tablet ya da Logbook'tan gelen yüzde uzaklık artışı.
    pub route_bonus: u32,
    /// Patlayıcılar arasında, oyunda ölçülen en uzun mesafenin yüzde kaçı bırakılacağı.
    pub route_reach: u32,
    /// Tablet ya da Logbook'tan gelen yüzde patlama yarıçapı artışı.
    pub route_radius_bonus: u32,
    /// Ekrandan okunamazsa kullanılacak patlayıcı sayısı; 0 ise yok.
    pub route_count: u32,
}

/// Ekrandan lig okunana kadar kullanılan lig.
pub const DEFAULT_LEAGUE: &str = "Conquerors of Wraeclast";

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "tr".into(),
            league: DEFAULT_LEAGUE.into(),
            leagues: Vec::new(),
            price_hotkey: "Ctrl+D".into(),
            translate_hotkey: "Ctrl+T".into(),
            app_hotkey: "F11".into(),
            range_percent: 10,
            listing_status: "securable".into(),
            popup_size: 80,
            reward_prices: true,
            mark_hotkey: "F5".into(),
            route_hotkey: "F6".into(),
            detonator_hotkey: "F7".into(),
            reset_hotkey: "F8".into(),
            route_bonus: 0,
            route_reach: 92,
            route_radius_bonus: 0,
            route_count: 0,
        }
    }
}

impl Settings {
    pub fn popup_scale(&self) -> f64 {
        self.popup_size.clamp(50, 150) as f64 / 100.0
    }

    pub fn load(path: &Path) -> Self {
        let mut settings: Self = fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        if settings.league.is_empty() {
            settings.league = DEFAULT_LEAGUE.into();
        }
        settings
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        // Yarım kalan yazma ayarları bozmasın diye önce geçici dosyaya yazılır.
        let temp = path.with_extension("tmp");
        fs::write(&temp, serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?)
            .and_then(|_| fs::rename(&temp, path))
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_missing_fields() {
        let path = std::env::temp_dir().join(format!("poe2-asistan-{}", std::process::id())).join("s.json");
        let mut s = Settings { league: "Standard".into(), ..Default::default() };
        s.save(&path).unwrap();
        s.range_percent = 5;
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
        fs::write(&path, r#"{"language":"en"}"#).unwrap();
        assert_eq!(Settings::load(&path).language, "en");
        assert_eq!(Settings::load(&path).price_hotkey, "Ctrl+D");
        assert_eq!(Settings::load(&path).app_hotkey, "F11");
        fs::write(&path, r#"{"league":""}"#).unwrap();
        assert_eq!(Settings::load(&path).league, DEFAULT_LEAGUE);
        fs::write(&path, "bozuk").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
