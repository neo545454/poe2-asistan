//! PoB2'nin bilgisayardaki kayıtlı build'leri. Dosyalar yalnızca okunur; PoB2'nin ayarlarından yalnızca kayıt klasörünün yeri alınır.
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

const MAX_BUILDS: usize = 200;
const MAX_SIZE: u64 = 20 * 1024 * 1024;

#[derive(Debug, Serialize)]
pub struct Saved {
    path: String,
    /// Kayıt klasörüne göre ad: "Lig/Ranger"
    name: String,
    /// Son kayıt zamanı (1970'ten beri milisaniye)
    time: u64,
}

/// `documents`: Windows'un Belgeler klasörü.
pub fn folder(documents: &Path) -> PathBuf {
    let home = documents.join("Path of Building (PoE2)");
    fs::read_to_string(home.join("Settings.xml")).ok().and_then(|xml| build_path(&xml)).unwrap_or_else(|| home.join("Builds"))
}

/// Klasör PoB2'de değiştirilmediyse ayarda yazmaz.
fn build_path(settings: &str) -> Option<PathBuf> {
    let value = settings.split("buildPath=\"").nth(1)?.split('"').next()?;
    let value = value.replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");
    (!value.is_empty()).then(|| value.into())
}

/// En son kaydedilen başta.
pub fn list(folder: &Path) -> Vec<Saved> {
    let mut found = Vec::new();
    collect(folder, folder, 0, &mut found);
    found.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| a.name.cmp(&b.name)));
    found.truncate(MAX_BUILDS);
    found
}

fn collect(root: &Path, dir: &Path, depth: u32, found: &mut Vec<Saved>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let (path, Ok(kind)) = (entry.path(), entry.file_type()) else { continue };
        if kind.is_dir() && depth < 4 {
            collect(root, &path, depth + 1, found);
        } else if kind.is_file() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("xml")) {
            let Some(time) = modified(&path) else { continue };
            let name = path.strip_prefix(root).unwrap_or(&path).with_extension("").to_string_lossy().replace('\\', "/");
            found.push(Saved { path: path.to_string_lossy().into_owned(), name, time });
        }
    }
}

pub fn modified(path: &Path) -> Option<u64> {
    let time = fs::metadata(path).ok()?.modified().ok()?;
    time.duration_since(UNIX_EPOCH).ok().map(|d| d.as_millis() as u64)
}

pub fn read(path: &Path) -> Option<String> {
    (fs::metadata(path).ok()?.len() <= MAX_SIZE).then(|| fs::read_to_string(path).ok()).flatten()
}

/// PoB2'yi açar; zaten açıksa penceresini öne getirir. Bilgisayarda bulunamazsa `false` döner.
pub fn open() -> bool {
    if focus_open_window() {
        return true;
    }
    let candidates = [installed(), std::env::var_os("APPDATA").map(|dir| Path::new(&dir).join(INSTALL_NAME))];
    candidates.into_iter().flatten().any(|dir| {
        let (exe, script) = (dir.join("Path of Building-PoE2.exe"), dir.join("Launch.lua"));
        exe.is_file() && script.is_file() && std::process::Command::new(exe).arg(script).current_dir(&dir).spawn().is_ok()
    })
}

/// GitHub bu adresi her zaman son sürümün kurulum dosyasına yönlendirir.
pub const DOWNLOAD: &str = "https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/releases/latest/download/PathOfBuildingCommunity-PoE2-Setup.exe";

const INSTALL_NAME: &str = "Path of Building Community (PoE2)";
const WINDOW_TITLE: &str = "Path of Building (PoE2)";

/// Kurulum programının Windows'a yazdığı klasör
fn installed() -> Option<PathBuf> {
    use windows::{
        core::{w, HSTRING},
        Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ},
    };
    let key = HSTRING::from(format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{INSTALL_NAME}"));
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| {
        let mut text = [0u16; 1024];
        let mut size = std::mem::size_of_val(&text) as u32;
        let read = unsafe { RegGetValueW(root, &key, w!("InstallLocation"), RRF_RT_REG_SZ, None, Some(text.as_mut_ptr().cast()), Some(&mut size)) };
        read.ok().ok()?;
        let end = text.iter().position(|c| *c == 0)?;
        let path = String::from_utf16_lossy(&text[..end]);
        let path = path.trim_matches('"');
        (!path.is_empty()).then(|| path.into())
    })
}

/// Pencere başlığı "Path of Building (PoE2)" veya "build adı - Path of Building (PoE2)" olur.
/// Aynı adlı klasörü gösteren Dosya Gezgini karışmasın diye pencere türüne de bakılır.
fn focus_open_window() -> bool {
    use windows::{
        core::BOOL,
        Win32::{
            Foundation::{HWND, LPARAM},
            UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, GetWindowTextW, IsIconic, IsWindowVisible, SetForegroundWindow, ShowWindow, SW_RESTORE},
        },
    };
    unsafe extern "system" fn check(hwnd: HWND, found: LPARAM) -> BOOL {
        let (mut title, mut class) = ([0u16; 512], [0u16; 64]);
        let (t, c) = unsafe { (GetWindowTextW(hwnd, &mut title) as usize, GetClassNameW(hwnd, &mut class) as usize) };
        let matches = String::from_utf16_lossy(&title[..t]).ends_with(WINDOW_TITLE) && String::from_utf16_lossy(&class[..c]).starts_with("GLFW");
        if matches && unsafe { IsWindowVisible(hwnd) }.as_bool() {
            unsafe { *(found.0 as *mut HWND) = hwnd };
            return false.into();
        }
        true.into()
    }
    let mut found = HWND::default();
    unsafe {
        // Aranan pencere bulununca sayım durdurulur; Windows bunu hata olarak bildirir.
        let _ = EnumWindows(Some(check), LPARAM(&raw mut found as isize));
        if found.is_invalid() {
            return false;
        }
        if IsIconic(found).as_bool() {
            let _ = ShowWindow(found, SW_RESTORE);
        }
        let _ = SetForegroundWindow(found);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// PoB2'nin kurulu olduğu bilgisayarda; programı açmaz.
    #[test]
    #[ignore]
    fn finds_the_installed_program() {
        let dir = installed().expect("kayıt yok");
        assert!(dir.join("Path of Building-PoE2.exe").is_file() && dir.join("Launch.lua").is_file(), "{dir:?}");
    }

    #[test]
    fn lists_saved_builds_in_the_chosen_folder() {
        assert_eq!(build_path(r#"<PathOfBuilding2><Misc x="1" buildPath="D:\A &amp; B\"/></PathOfBuilding2>"#), Some(r"D:\A & B\".into()));
        assert_eq!(build_path("<PathOfBuilding2><Misc x=\"1\"/></PathOfBuilding2>"), None);
        let root = std::env::temp_dir().join(format!("poe2-asistan-pob-{}", std::process::id()));
        let home = root.join("Path of Building (PoE2)");
        fs::create_dir_all(home.join("Builds/Lig")).unwrap();
        fs::write(home.join("Builds/Lig/Ranger.xml"), "x").unwrap();
        fs::write(home.join("Builds/not.txt"), "x").unwrap();
        let found = list(&folder(&root));
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(found.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Lig/Ranger"]);
    }
}
