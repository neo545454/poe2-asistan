//! Oyun ekranındaki yazıları ve lig adını okur. Ekran kısayola basılınca bir kez, ödül panelini
//! aramak için de düzenli alınır (`rewards.rs`). Windows'un kendi OCR'ıyla bu bilgisayarda okunur; kaydedilmez ve gönderilmez.

use crate::game::Rect;
use serde::Serialize;
use std::ffi::c_void;
use windows::{
    core::{Result, HSTRING},
    Globalization::Language,
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Security::Cryptography::CryptographicBuffer,
    Win32::Graphics::Gdi::*,
};

pub struct Shot {
    pub w: i32,
    pub h: i32,
    pub bgra: Vec<u8>,
}

#[derive(Clone, Default, Serialize)]
pub struct Line {
    pub text: String,
    /// Satırın ortası, ekranın oranı olarak (0–1).
    pub x: f32,
    pub y: f32,
    pub left: f32,
    pub height: f32,
}

pub fn capture(area: Rect) -> Option<Shot> {
    if area.w <= 0 || area.h <= 0 {
        return None;
    }
    let mut bgra = vec![0u8; area.w as usize * area.h as usize * 4];
    let mut info = BITMAPINFO::default();
    info.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: area.w,
        biHeight: -area.h, // üstten alta
        biPlanes: 1,
        biBitCount: 32,
        ..Default::default()
    };
    let ok = unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, area.w, area.h);
        let old = SelectObject(memory, bitmap.into());
        let copied = BitBlt(memory, 0, 0, area.w, area.h, Some(screen), area.x, area.y, SRCCOPY).is_ok();
        SelectObject(memory, old);
        let rows = GetDIBits(memory, bitmap, 0, area.h as u32, Some(bgra.as_mut_ptr() as *mut c_void), &mut info, DIB_RGB_COLORS);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        copied && rows == area.h
    };
    ok.then_some(Shot { w: area.w, h: area.h, bgra })
}

pub fn read(shot: &Shot) -> Result<Vec<Line>> {
    let engine = OcrEngine::TryCreateFromLanguage(&Language::CreateLanguage(&HSTRING::from("en-US"))?)
        .or_else(|_| OcrEngine::TryCreateFromUserProfileLanguages())?;
    let buffer = CryptographicBuffer::CreateFromByteArray(&shot.bgra)?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Bgra8, shot.w, shot.h)?;
    let mut lines = Vec::new();
    for line in engine.RecognizeAsync(&bitmap)?.get()?.Lines()? {
        // OCR, yan yana duran iki ayrı yazıyı (kart ve arkasındaki panel) tek satır sayabilir.
        let mut parts: Vec<(String, f32, f32, f32, f32)> = Vec::new();
        for word in line.Words()? {
            let (text, r) = (word.Text()?.to_string(), word.BoundingRect()?);
            match parts.last_mut() {
                Some((all, _, right, _, height)) if r.X - *right < r.Height.max(*height) * 1.6 => {
                    all.push(' ');
                    all.push_str(&text);
                    *right = r.X + r.Width;
                    *height = r.Height.max(*height);
                }
                _ => parts.push((text, r.X, r.X + r.Width, r.Y + r.Height / 2.0, r.Height)),
            }
        }
        let (w, h) = (shot.w as f32, shot.h as f32);
        lines.extend(parts.into_iter().map(|(text, left, right, y, height)| Line {
            text,
            x: (left + right) / 2.0 / w,
            y: y / h,
            left: left / w,
            height: height / h,
        }));
    }
    Ok(lines)
}

/// Ekrandaki "<lig> League" yazısını bilinen liglerle eşleştirir.
pub fn find(lines: &[Line], leagues: &[String]) -> Option<String> {
    let mut best: Option<(usize, usize, &String)> = None;
    for line in lines {
        let text = letters(&line.text);
        // Sohbet kutusu sol alttadır; başkasının yazdığı cümle lig sayılmasın.
        let chat = line.x < 0.45 && line.y > 0.4;
        for league in leagues {
            let name = letters(league);
            let mut names = vec![name.clone()];
            if let Some(rest) = name.strip_prefix("hc") {
                names.push(format!("hardcore{rest}"));
            }
            for key in names.into_iter().map(|n| n + "league") {
                if chat && text.len() > key.len() + 4 {
                    continue;
                }
                let errors = distance(&key, &text);
                // Aynı uyumda uzun ad kazanır: "HC X League" içinde "X League" de geçer.
                if errors <= key.len() / 12 && best.is_none_or(|(e, len, _)| (errors, usize::MAX - key.len()) < (e, usize::MAX - len)) {
                    best = Some((errors, key.len(), league));
                }
            }
        }
    }
    best.map(|(_, _, league)| league.clone())
}

/// Kopyalanan metnin satırlarını ekranda arayıp oyunun kartının yerini bulur.
pub fn find_tip(lines: &[Line], text: &str, game: Rect) -> Option<Rect> {
    let text = letters(text);
    let mut found: Vec<&Line> = lines
        .iter()
        .filter(|line| {
            let key = letters(&line.text);
            key.len() >= 8 && distance(&key, &text) <= key.len() / 8
        })
        .collect();
    // Kartın satırları ortalıdır; başka yerde geçen aynı yazılar ortanca sütunun dışında kalır.
    found.sort_by(|a, b| a.x.total_cmp(&b.x));
    let center = found.get(found.len() / 2)?.x;
    found.retain(|line| (line.x - center).abs() < 0.015);
    if found.len() < 2 {
        return None;
    }
    let edge = |pick: fn(f32, f32) -> f32, of: fn(&Line) -> f32| found.iter().map(|l| of(l)).reduce(pick).unwrap_or(center);
    Some(tip_rect(
        [edge(f32::min, |l| l.left), edge(f32::min, |l| l.y), edge(f32::max, |l| 2.0 * l.x - l.left), edge(f32::max, |l| l.y)],
        game,
    ))
}

/// Yazıların kapladığı alanı [sol, üst, sağ, alt] (0–1) kartın kenar payıyla ekran konumuna çevirir.
pub fn tip_rect([left, top, right, bottom]: [f32; 4], game: Rect) -> Rect {
    let pad = game.h as f32 * 0.03;
    let (w, h) = (game.w as f32, game.h as f32);
    Rect {
        x: game.x + (left * w - pad) as i32,
        y: game.y + (top * h - pad) as i32,
        w: ((right - left) * w + pad * 2.0) as i32,
        h: ((bottom - top) * h + pad * 2.0) as i32,
    }
}

fn letters(s: &str) -> String {
    s.chars()
        .filter_map(|c| match c {
            'ı' | 'İ' => Some('i'),
            c if c.is_ascii_alphabetic() => Some(c.to_ascii_lowercase()),
            _ => None,
        })
        .collect()
}

/// `key`in `text` içindeki en yakın parçasına uzaklığı (harf hatası sayısı).
fn distance(key: &str, text: &str) -> usize {
    let text = text.as_bytes();
    let mut row = vec![0; text.len() + 1];
    for (i, k) in key.bytes().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, t) in text.iter().enumerate() {
            let cost = (diagonal + (k != *t) as usize).min(row[j] + 1).min(row[j + 1] + 1);
            diagonal = std::mem::replace(&mut row[j + 1], cost);
        }
    }
    row.into_iter().min().unwrap_or(key.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::{core::w, Win32::Foundation::COLORREF};

    fn leagues() -> Vec<String> {
        ["Conquerors of Wraeclast", "HC Conquerors of Wraeclast", "Standard", "Hardcore"].map(String::from).to_vec()
    }
    fn at(text: &str, x: f32, y: f32) -> Option<String> {
        find(&[Line { text: text.into(), x, y, ..Default::default() }], &leagues())
    }
    fn top(text: &str) -> Option<String> {
        at(text, 0.9, 0.1)
    }

    #[test]
    fn finds_the_league() {
        assert_eq!(top("Conquerors of Wraeclast League").unwrap(), "Conquerors of Wraeclast");
        assert_eq!(top("CONQUERORS OF WRAECIAST LEAGUE").unwrap(), "Conquerors of Wraeclast");
        assert_eq!(top("HC Conquerors of Wraeclast League").unwrap(), "HC Conquerors of Wraeclast");
        assert_eq!(top("Hardcore Conquerors of Wraeclast League").unwrap(), "HC Conquerors of Wraeclast");
        assert_eq!(top("Standard League").unwrap(), "Standard");
        assert_eq!(top("Hardcore League").unwrap(), "Hardcore");
    }

    #[test]
    fn ignores_other_text() {
        assert_eq!(top("Conquerors of Wraeclast"), None);
        assert_eq!(top("The Standard of the League"), None);
        assert_eq!(top(""), None);
        assert_eq!(at("Player: is this standard league", 0.1, 0.8), None);
        assert_eq!(at("Standard League", 0.1, 0.8).unwrap(), "Standard");
    }

    #[test]
    fn finds_the_tooltip() {
        let game = Rect { x: 0, y: 0, w: 2560, h: 1440 };
        let line = |text: &str, x: f32, y: f32, left: f32| Line { text: text.into(), x, y, left, height: 0.015 };
        let lines = [
            line("Oblivion Strike", 0.85, 0.30, 0.82), line("ltem Level: 80", 0.85, 0.36, 0.83),
            line("Adds 29 to 58 Physical Damage", 0.85, 0.40, 0.78), line("Inventory", 0.9, 0.05, 0.88),
            line("Physical Damage", 0.2, 0.40, 0.17),
        ];
        let text = "Rarity: Rare\nOblivion Strike\nRider Bow\n--------\nItem Level: 80\n--------\nAdds 29(20-30) to 58(50-60) Physical Damage";
        let tip = find_tip(&lines, text, game).unwrap();
        assert!((1940..1997).contains(&tip.x) && (2355..2410).contains(&(tip.x + tip.w)), "{tip:?}");
        assert!((380..432).contains(&tip.y), "{tip:?}");
        assert!(find_tip(&lines[3..], text, game).is_none());
    }

    /// Oyunun çözünürlüğünde, küçük ve soluk yazıyla gerçek OCR.
    #[test]
    fn reads_a_drawn_screen() {
        let (w, h) = (2560, 1440);
        let mut bits = std::ptr::null_mut();
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default()
        };
        let bgra = unsafe {
            let dc = CreateCompatibleDC(None);
            let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            SelectObject(dc, bitmap.into());
            let font = CreateFontW(-22, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Georgia"));
            SelectObject(dc, font.into());
            SetBkColor(dc, COLORREF(0x202830));
            SetTextColor(dc, COLORREF(0x80A8B8));
            for (y, line) in ["Clearfell Encampment", "Conquerors of Wraeclast League", "Monster Level: 65"].iter().enumerate() {
                let _ = TextOutW(dc, 2180, 40 + y as i32 * 30, &line.encode_utf16().collect::<Vec<_>>());
            }
            let _ = GdiFlush();
            let copy = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec();
            let _ = DeleteDC(dc);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteObject(font.into());
            copy
        };
        let start = std::time::Instant::now();
        let lines = read(&Shot { w, h, bgra }).unwrap();
        println!("OCR {:?}: {:?}", start.elapsed(), lines.iter().map(|l| &l.text).collect::<Vec<_>>());
        assert_eq!(find(&lines, &leagues()).unwrap(), "Conquerors of Wraeclast");
    }
}
