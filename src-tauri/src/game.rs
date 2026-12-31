//! Oyun penceresi, fare konumu ve item metnini kopyalatma.
//! Oyunun belleğine veya dosyalarına erişilmez; yalnızca oyunun kendi kopyalama tuşu kullanılır.

use std::{
    ffi::c_void,
    thread::sleep,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::{Dwm::DwmFlush, Gdi::ClientToScreen},
    System::{
        DataExchange::GetClipboardSequenceNumber,
        Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST},
    },
    UI::{
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::{
            GetAncestor, GetClientRect, GetCursorPos, GetForegroundWindow, GetWindowTextW, SetForegroundWindow, SetWindowDisplayAffinity, ShowWindow,
            WindowFromPoint, GA_ROOT, SW_HIDE, SW_SHOWNOACTIVATE, WDA_EXCLUDEFROMCAPTURE,
        },
    },
};

const GAME_TITLE: &str = "Path of Exile 2";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Copy)]
pub struct GameView {
    pub rect: Rect,
    pub cursor: (i32, i32),
    pub scale: f64,
}

fn is_game(hwnd: HWND) -> bool {
    let mut title = [0u16; 64];
    let len = unsafe { GetWindowTextW(hwnd, &mut title) } as usize;
    String::from_utf16_lossy(&title[..len]) == GAME_TITLE
}

fn foreground_game() -> Option<HWND> {
    let hwnd = unsafe { GetForegroundWindow() };
    is_game(hwnd).then_some(hwnd)
}

/// Son çağrıdan beri oyunun üstüne yeni bir tıklama oldu mu? Yalnızca farenin sol tuşuna bakılır.
/// Saldırırken basılı tutulan tuş tıklama sayılmaz; yoksa açılan pencere hemen kapanırdı.
pub fn clicked() -> bool {
    static HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let state = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) };
    let held = HELD.swap(state < 0, std::sync::atomic::Ordering::SeqCst);
    let pressed = state != 0 && !held;
    let mut cursor = POINT::default();
    pressed && unsafe { GetCursorPos(&mut cursor).is_ok() && is_game(GetAncestor(WindowFromPoint(cursor), GA_ROOT)) }
}

/// Fare oyunun üstündeyse oyunu öne alır. Kullanıcı bizim pencereye tıkladıktan sonra
/// başka bir item'a geçince oyuna ayrıca tıklaması gerekmesin diye kullanılır.
pub fn focus_under_cursor() {
    let mut cursor = POINT::default();
    unsafe {
        if GetCursorPos(&mut cursor).is_err() {
            return;
        }
        let hwnd = GetAncestor(WindowFromPoint(cursor), GA_ROOT);
        if is_game(hwnd) && SetForegroundWindow(hwnd).as_bool() {
            // Oyun takılıyorsa öne geçmesi gecikir.
            for _ in 0..50 {
                if is_foreground() {
                    break;
                }
                sleep(Duration::from_millis(10));
            }
            sleep(Duration::from_millis(80));
        }
    }
}

/// Ekran kartı çöktü: saydam pencereler program yeniden açılana kadar siyah bir kutu olarak görünür, bu yüzden gösterilmez.
pub static BROKEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Pencereyi odağı oyundan almadan gösterir. `show_quietly` ile açılan pencere `hide` ile kapatılmalıdır.
pub fn show_quietly(hwnd: *mut c_void) {
    if BROKEN.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let _ = unsafe { ShowWindow(HWND(hwnd), SW_SHOWNOACTIVATE) };
}

pub fn hide(hwnd: *mut c_void) {
    let _ = unsafe { ShowWindow(HWND(hwnd), SW_HIDE) };
}

/// Pencere ekran görüntülerinde çıkmaz; kendi çizdiğimiz işaretler ekranı okurken karışmaz. Eski Windows'ta etkisizdir.
/// Windows bunu tıklama geçiren pencerede reddeder: `set_ignore_cursor_events`ten önce çağrılmalıdır, sonra da geçerli kalır.
pub fn hide_from_capture(hwnd: *mut c_void) {
    let _ = unsafe { SetWindowDisplayAffinity(HWND(hwnd), WDA_EXCLUDEFROMCAPTURE) };
}

/// Çağıran iş parçacığı oyunun işlemci payını almasın.
pub fn lower_priority() {
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST) };
}

pub fn is_front(hwnd: *mut c_void) -> bool {
    unsafe { GetForegroundWindow() }.0 == hwnd
}

/// Kapatılan pencerenin ekrandan silinmesini bekler; yoksa ekran görüntüsünde kalır.
pub fn wait_for_screen() {
    for _ in 0..2 {
        let _ = unsafe { DwmFlush() };
    }
}

pub fn is_foreground() -> bool {
    foreground_game().is_some()
}

pub fn view() -> Option<GameView> {
    let hwnd = foreground_game()?;
    let (mut client, mut origin, mut cursor) = (RECT::default(), POINT::default(), POINT::default());
    unsafe {
        GetClientRect(hwnd, &mut client).ok()?;
        ClientToScreen(hwnd, &mut origin).ok().ok()?;
        GetCursorPos(&mut cursor).ok()?;
    }
    Some(GameView {
        rect: Rect { x: origin.x, y: origin.y, w: client.right, h: client.bottom },
        cursor: (cursor.x, cursor.y),
        scale: unsafe { GetDpiForWindow(hwnd) }.max(96) as f64 / 96.0,
    })
}

/// Pencereyi oyunun kartına (`tip`) bitişik koyar ve kartın üst kenarıyla hizalar.
/// Kartın yeri bilinmiyorsa farenin etrafında ortalanmış bir kart varsayılır.
pub fn place(game: Rect, cursor: (i32, i32), tip: Option<Rect>, w: i32, h: i32) -> (i32, i32) {
    let gap = 8;
    let right_edge = game.x + game.w;
    let (from, to, top) = match tip {
        Some(tip) => (tip.x, tip.x + tip.w, tip.y),
        None => {
            let half = ((game.h as f64 * 0.2) as i32).min(game.w / 2);
            let center = cursor.0.clamp(game.x + half, right_edge - half);
            (center - half, center + half, cursor.1 - h / 2)
        }
    };
    let (left, right) = (from - gap - w, to + gap);
    // Fareye yakın olan yan önce gelir.
    let prefer_left = cursor.0 - from < to - cursor.0 || (cursor.0 - from == to - cursor.0 && cursor.0 >= game.x + game.w / 2);
    let x = match (left >= game.x, right + w <= right_edge) {
        (true, true) if prefer_left => left,
        (true, false) => left,
        (_, true) => right,
        // Hiçbir yana sığmıyorsa farenin uzağındaki kenara yaslanır.
        (false, false) if cursor.0 >= game.x + game.w / 2 => game.x,
        (false, false) => right_edge - w,
    };
    (x, top.clamp(game.y, (game.y + game.h - h).max(game.y)))
}

fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: unsafe { MapVirtualKeyW(vk.0 as u32, MAPVK_VK_TO_VSC) } as u16,
                dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                ..Default::default()
            },
        },
    }
}

fn press(keys: &[VIRTUAL_KEY]) {
    // Kullanıcının zaten basılı tuttuğu tuşlara dokunulmaz.
    let ours: Vec<_> = keys
        .iter()
        .copied()
        .filter(|vk| unsafe { GetAsyncKeyState(vk.0 as i32) } >= 0)
        .collect();
    let down: Vec<_> = ours.iter().map(|&vk| key(vk, false)).collect();
    let up: Vec<_> = ours.iter().rev().map(|&vk| key(vk, true)).collect();
    unsafe { SendInput(&down, size_of::<INPUT>() as i32) };
    sleep(Duration::from_millis(15));
    unsafe { SendInput(&up, size_of::<INPUT>() as i32) };
}

/// İngilizce oyunda item metni hep bu satırlardan biriyle başlar. Öteki dillerde (Türkçe dahil) bölüm çizgilerinden tanınır.
fn is_item(text: &str) -> bool {
    let text = text.trim_start();
    text.starts_with("Item Class: ") || text.starts_with("Rarity: ") || text.lines().any(|line| line.trim() == "--------")
}

/// Oyun bazı özelliklerin arasına görünmez karakterler koyuyor ("Quantity of \u{200B}Expedition Logbooks"); satır onlarla tanınmaz.
fn visible(text: &str) -> String {
    text.replace(['\u{200B}', '\u{200C}', '\u{200D}', '\u{2060}', '\u{FEFF}', '\u{00AD}'], "")
}

fn wait_for_copy(before: u32, limit: Duration) -> Option<String> {
    let start = Instant::now();
    while start.elapsed() < limit {
        sleep(Duration::from_millis(10));
        if unsafe { GetClipboardSequenceNumber() } != before {
            // Oyun panoyu henüz bırakmamış olabilir.
            for _ in 0..5 {
                if let Ok(text) = arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                    // Pano başka bir programın veya eski bir kopyanın metniyle de değişebilir; oyununki beklenir.
                    if is_item(&text) {
                        return Some(visible(&text));
                    }
                }
                sleep(Duration::from_millis(10));
            }
        }
    }
    None
}

/// Farenin altındaki item'ın metnini oyuna kopyalatır ve eski pano metnini geri koyar.
/// `waits`: her denemeden sonra beklenecek süre (ms). Denemeler sırayla ayrıntılı ve düz kopyalama tuşlarını gönderir.
pub fn copy_hovered(waits: &[u64]) -> Option<String> {
    let old = arboard::Clipboard::new().and_then(|mut c| c.get_text()).ok();
    // Panoda önceden duran item yeni kopyalanmış sanılmasın.
    if old.is_some() {
        let _ = arboard::Clipboard::new().and_then(|mut c| c.clear());
    }
    let before = unsafe { GetClipboardSequenceNumber() };
    let mut text = None;
    for (n, &wait) in waits.iter().enumerate() {
        if text.is_some() || !is_foreground() {
            break;
        }
        press(if n % 2 == 0 { &[VK_CONTROL, VK_MENU, VK_C] } else { &[VK_CONTROL, VK_C] });
        text = wait_for_copy(before, Duration::from_millis(wait));
    }
    if let Some(old) = old {
        let _ = arboard::Clipboard::new().and_then(|mut c| c.set_text(old));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: Rect = Rect { x: 0, y: 0, w: 1920, h: 1080 };

    fn covers_item(cursor: (i32, i32), x: i32, w: i32) -> bool {
        let half = (HD.h as f64 * 0.2) as i32;
        let c = cursor.0.clamp(half, HD.w - half);
        x < c + half && x + w > c - half
    }

    #[test]
    fn only_item_text_counts_as_a_copy() {
        assert!(is_item("Item Class: Bows\r\nRarity: Rare"));
        assert!(is_item("Rarity: Gem\nFireball"));
        assert!(is_item("Baska dilde baslik\r\n--------\r\nozellik"));
        assert!(!is_item("bu metin bir item değil"));
        assert!(!is_item(""));
        assert_eq!(visible("Quantity of \u{200B}Expedition Logbooks"), "Quantity of Expedition Logbooks");
    }

    #[test]
    fn popup_never_covers_item_on_full_hd() {
        for cx in (0..1920).step_by(10) {
            let (x, y) = place(HD, (cx, 600), None, 560, 900);
            assert!(!covers_item((cx, 600), x, 560), "cursor {cx} -> {x}");
            assert!(x >= 0 && x + 560 <= 1920 && y >= 0 && y + 900 <= 1080);
        }
    }

    #[test]
    fn popup_opens_left_of_inventory_and_right_of_stash() {
        assert!(place(HD, (1600, 700), None, 560, 900).0 < 1600);
        assert!(place(HD, (300, 400), None, 560, 900).0 > 300);
    }

    #[test]
    fn popup_stays_on_second_monitor() {
        let game = Rect { x: -2560, y: 100, w: 2560, h: 1560 };
        let (x, y) = place(game, (-100, 1500), None, 560, 900);
        assert!(x >= -2560 && x + 560 <= 0);
        assert_eq!(y, 100 + 1560 - 900);
    }

    #[test]
    fn popup_sits_next_to_the_tooltip() {
        let tip = Rect { x: 1300, y: 200, w: 400, h: 500 };
        assert_eq!(place(HD, (1650, 750), Some(tip), 560, 400), (1300 - 8 - 560, 200));
        let tip = Rect { x: 500, ..tip };
        assert_eq!(place(HD, (850, 750), Some(tip), 560, 400), (908, 200));
        assert_eq!(place(HD, (850, 750), Some(tip), 560, 1000), (908, 80));
    }
}
