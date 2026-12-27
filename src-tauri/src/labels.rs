//! Yerdeki unique item'ların etiketlerini renginden bulur. Oyunun ve NeverSink filtresinin unique renkleri aranır:
//! turuncu yazı, çerçeve ya da zemin ve en değerliler için beyaz zeminde kırmızı yazı. Yazıyı OCR okur.

use crate::{game::Rect, league::Shot};

/// Etiket parçalarının bağlandığı karelerin boyu (1440 yüksekliğinde piksel).
const PIECE: f32 = 8.0;

/// Etiket olabilecek yerler, büyükten küçüğe. `scale`: oyun yüksekliği / 1440.
pub fn boxes(shot: &Shot, scale: f32) -> Vec<Rect> {
    let size = ((PIECE * scale).round() as usize).max(3);
    let (w, h) = (shot.w as usize / size, shot.h as usize / size);
    let mut counts = vec![[0u16; 3]; w * h];
    for (y, row) in shot.bgra.chunks_exact(shot.w as usize * 4).take(h * size).enumerate() {
        let counts = &mut counts[y / size * w..][..w];
        for (x, p) in row.chunks_exact(4).take(w * size).enumerate() {
            let (b, g, r) = (p[0], p[1], p[2]);
            if r < 160 {
                continue;
            }
            let count = &mut counts[x / size];
            if r <= 206 && (78..=112).contains(&g) && (18..=58).contains(&b) {
                count[0] += 1;
            } else if r >= 225 && g <= 45 && b <= 45 {
                count[1] += 1;
            } else if r >= 235 && g >= 235 && b >= 235 {
                count[2] += 1;
            }
        }
    }
    let all = (size * size) as u16;
    let mut open: Vec<bool> = counts.iter().map(|[orange, red, white]| orange * 12 >= all || (red * 20 >= all && white * 10 >= all)).collect();
    let mut found = Vec::new();
    for start in 0..open.len() {
        if !std::mem::take(&mut open[start]) {
            continue;
        }
        let (mut left, mut right, mut top, mut bottom) = (start % w, start % w, start / w, start / w);
        let mut stack = vec![start];
        while let Some(at) = stack.pop() {
            let (x, y) = (at % w, at / w);
            (left, right, top, bottom) = (left.min(x), right.max(x), top.min(y), bottom.max(y));
            // Sözcüklerin arası yatayda daha açıktır.
            for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for nx in x.saturating_sub(3)..=(x + 3).min(w - 1) {
                    if std::mem::take(&mut open[ny * w + nx]) {
                        stack.push(ny * w + nx);
                    }
                }
            }
        }
        let area = Rect { x: (left * size) as i32, y: (top * size) as i32, w: ((right + 1 - left) * size) as i32, h: ((bottom + 1 - top) * size) as i32 };
        let part = |v: f32| (v * scale) as i32;
        if area.w >= part(50.0) && area.w <= part(1100.0) && area.h >= part(14.0) && area.h <= part(400.0) && area.w * 10 >= area.h * 9 {
            found.push(area);
        }
    }
    found.sort_by_key(|r| -(r.w * r.h));
    found
}

/// Kaydırılan ekranda aynı etiketin yeni yeri: boyu aynı kalan en yakın kutu.
pub fn follow(old: Rect, boxes: &[Rect], scale: f32) -> Option<Rect> {
    let slack = (PIECE * scale * 1.5) as i32;
    let same = boxes.iter().filter(|b| (b.w - old.w).abs() <= slack && (b.h - old.h).abs() <= slack);
    same.min_by_key(|b| (b.x - old.x).abs() + (b.y - old.y).abs()).copied()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::ffi::c_void;
    use windows::{
        core::w,
        Win32::{
            Foundation::{COLORREF, RECT},
            Graphics::Gdi::*,
        },
    };

    /// Zemini hazır görüntüye filtredeki gibi etiketler çizer: (yazılar, yer, yazı, çerçeve ve zemin rengi RGB).
    pub fn draw(shot: &mut Shot, labels: &[(&[&str], (i32, i32), [[u8; 3]; 3])]) -> Vec<Rect> {
        let mut bits: *mut c_void = std::ptr::null_mut();
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: shot.w, biHeight: -shot.h, biPlanes: 1, biBitCount: 32, ..Default::default() };
        let color = |[r, g, b]: [u8; 3]| COLORREF(u32::from_le_bytes([r, g, b, 0]));
        unsafe {
            let dc = CreateCompatibleDC(None);
            let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            SelectObject(dc, bitmap.into());
            let all = std::slice::from_raw_parts_mut(bits as *mut u8, shot.bgra.len());
            all.copy_from_slice(&shot.bgra);
            let font = CreateFontW(-32, 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Georgia"));
            SelectObject(dc, font.into());
            SetBkMode(dc, TRANSPARENT);
            let mut places = Vec::new();
            for (lines, (x, y), [text, border, ground]) in labels {
                let lines: Vec<Vec<u16>> = lines.iter().map(|l| l.encode_utf16().collect()).collect();
                let width = lines.iter().map(|l| { let mut size = Default::default(); let _ = GetTextExtentPoint32W(dc, l, &mut size); size.cx }).max().unwrap() + 24;
                let height = 38 * lines.len() as i32 + 8;
                for (inset, fill) in [(0, border), (2, ground)] {
                    let brush = CreateSolidBrush(color(*fill));
                    FillRect(dc, &RECT { left: x + inset, top: y + inset, right: x + width - inset, bottom: y + height - inset }, brush);
                    let _ = DeleteObject(brush.into());
                }
                SetTextColor(dc, color(*text));
                for (i, line) in lines.iter().enumerate() {
                    let _ = TextOutW(dc, x + 12, y + 3 + i as i32 * 38, line);
                }
                places.push(Rect { x: *x, y: *y, w: width, h: height });
            }
            let _ = GdiFlush();
            shot.bgra.copy_from_slice(all);
            let _ = DeleteDC(dc);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteObject(font.into());
            places
        }
    }

    pub const ORANGE: [u8; 3] = [188, 96, 37];
    /// Filtredeki dört unique görünümü ve filtresiz oyunun kendi görünümü.
    pub const STYLES: [[[u8; 3]; 3]; 5] = [
        [[255, 0, 0], [255, 0, 0], [255, 255, 255]],
        [[255, 255, 255], [255, 255, 255], ORANGE],
        [[0, 0, 0], [0, 0, 0], ORANGE],
        [ORANGE, ORANGE, [53, 13, 13]],
        [[175, 96, 37], [10, 10, 10], [10, 10, 10]],
    ];

    #[test]
    fn finds_every_label_style() {
        let mut shot = Shot { w: 1600, h: 900, bgra: [40, 50, 60, 255].repeat(1600 * 900) };
        let blue: [[u8; 3]; 3] = [[136, 136, 255], [136, 136, 255], [0, 0, 0]];
        let labels: Vec<(&[&str], (i32, i32), [[u8; 3]; 3])> = STYLES.iter().enumerate().map(|(i, s)| (&["Heavy Belt"] as &[&str], (100 + 250 * i as i32, 100 + 120 * i as i32), *s)).chain([(&["Heavy Belt"] as &[&str], (900, 100), blue)]).collect();
        let places = draw(&mut shot, &labels);
        let found = boxes(&shot, 1.0);
        assert_eq!(found.len(), 5, "{found:?}");
        for place in &places[..5] {
            assert!(found.iter().any(|f| (f.x - place.x).abs() < 28 && (f.y - place.y).abs() < 24 && (f.w - place.w).abs() < 48), "{place:?} {found:?}");
        }
        let moved = Rect { x: places[1].x + 40, ..found.iter().copied().find(|f| (f.x - places[1].x).abs() < 28 && f.y < 300).unwrap() };
        assert!(follow(moved, &found, 1.0).is_some_and(|f| (f.x - places[1].x).abs() < 28));
    }
}
