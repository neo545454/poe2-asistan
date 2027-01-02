mod build;
mod coins;
mod engine;
mod filter;
mod game;
mod icons;
mod labels;
mod league;
mod limiter;
mod names;
mod patches;
mod pob;
mod rewards;
mod runes;
mod settings;
mod trade;
mod uniques;

use serde::Serialize;
use serde_json::Value;
use settings::Settings;
use std::{
    path::PathBuf,
    str::FromStr,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tauri_plugin_updater::UpdaterExt;
use trade::{Trade, TradeError};

const POPUP_WIDTH: f64 = 560.0;
/// Pencere en fazla oyun yüksekliğinin bu kadarını kaplar.
const POPUP_HEIGHT: f64 = 0.92;

#[derive(Clone, Serialize)]
struct PopupContent {
    mode: &'static str,
    /// Oyundan metin alınamadıysa boştur.
    text: Option<String>,
    /// Ekrandan okunan satırlar. Oyunun metin vermediği yerlerde (yetenek paneli, pasif ağacı) büyütülmüş ve asıl boydaki okuma, item'da yalnızca asıl boydaki.
    screens: Vec<Vec<league::Line>>,
    /// Farenin yeri, oyun ekranının oranı olarak (0–1).
    cursor: [f32; 2],
}

/// Açık pencerenin yeri. İçerik çizilip boyu bildirilene kadar `placed` yanlıştır.
struct Placement {
    view: game::GameView,
    /// Oyunun kartının ekrandaki yeri; bulunamadıysa boş.
    tip: Option<game::Rect>,
    placed: bool,
}

struct App {
    settings: Mutex<Settings>,
    settings_path: PathBuf,
    trade: Trade,
    build: build::Build,
    popup: Mutex<Option<PopupContent>>,
    placement: Mutex<Option<Placement>>,
    copying: AtomicBool,
    /// Kaçıncı açılış olduğu; gecikmiş işler yeni pencereye karışmasın.
    opened: AtomicU64,
    /// Açılıştaki program dosyasının zamanı; değiştiyse yeni sürüm kurulmuştur.
    built: Option<std::time::SystemTime>,
    /// Ekranın son tam görüntüsü. Unique işaretleri için ikinci kez alınmaz.
    screen: Mutex<Option<Arc<league::Shot>>>,
}

#[tauri::command]
fn get_settings(app: State<App>) -> Settings {
    app.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_settings(handle: AppHandle, app: State<App>, settings: Settings) -> Result<(), String> {
    let mut keys = Vec::new();
    for key in [&settings.price_hotkey, &settings.translate_hotkey, &settings.app_hotkey] {
        let key = Shortcut::from_str(key).map_err(|_| "hotkey_invalid")?;
        if keys.contains(&key) {
            return Err("hotkey_same".into());
        }
        keys.push(key);
    }
    settings.save(&app.settings_path)?;
    set_popup_size(&handle, &settings);
    *app.settings.lock().unwrap() = settings.clone();
    let _ = handle.emit("settings", settings);
    Ok(())
}

/// Yazılar, boşluklar ve pencere aynı oranda küçülür.
fn set_popup_size(handle: &AppHandle, settings: &Settings) {
    if let Some(window) = handle.get_webview_window("popup") {
        let _ = window.set_zoom(settings.popup_scale());
    }
}

/// En son patch notları; internet yoksa son indirilenler.
#[tauri::command]
async fn patch_notes(app: State<'_, App>) -> Result<Value, String> {
    patches::load(&app.settings_path.with_file_name("patches.json")).await
}

#[tauri::command]
async fn get_leagues(app: State<'_, App>) -> Result<Value, TradeError> {
    app.trade.leagues().await
}

#[tauri::command]
async fn trade_search(app: State<'_, App>, league: String, body: Value) -> Result<Value, TradeError> {
    app.trade.search(&league, &body).await
}

#[tauri::command]
async fn trade_exchange(app: State<'_, App>, league: String, body: Value) -> Result<Value, TradeError> {
    app.trade.exchange(&league, &body).await
}

#[tauri::command]
async fn trade_fetch(app: State<'_, App>, ids: Vec<String>, query: String) -> Result<Value, TradeError> {
    app.trade.fetch(&ids, &query).await
}

/// Trade sitesindeki istek hakkının yarısı boş mu? Uzun süren maliyet hesabı Ctrl+D'yi bekletmesin.
#[tauri::command]
fn trade_spare(app: State<App>) -> bool {
    app.trade.has_spare(false)
}

/// poe.ninja'dan önceden alınmış fiyat. `base` verilirse unique aranır.
#[tauri::command(async)]
fn known_price(app: State<'_, App>, league: String, name: String, base: Option<String>, level: Option<u32>) -> Option<rewards::Known> {
    let file = |name: &str| app.settings_path.with_file_name(name);
    match base {
        Some(base) => uniques::lookup(&file("unique-prices.json"), &league, &name, &base),
        None => rewards::Prices::load(&file("reward-prices.json")).lookup(&league, &name, level, rewards::now()),
    }
}

#[tauri::command]
async fn currency_rates(league: String) -> Result<std::collections::HashMap<String, f64>, String> {
    rewards::rates(&league).await.ok_or_else(|| "network".into())
}

#[tauri::command]
async fn get_build(app: State<'_, App>) -> Result<Option<Value>, Value> {
    app.build.info().await
}

#[tauri::command]
async fn load_build(app: State<'_, App>, code: String) -> Result<Value, Value> {
    app.build.load(&code).await
}

/// PoB2'nin kayıt klasöründeki build'ler
#[tauri::command]
fn saved_builds(handle: AppHandle) -> Vec<pob::Saved> {
    handle.path().document_dir().map(|dir| pob::list(&pob::folder(&dir))).unwrap_or_default()
}

#[tauri::command]
fn open_pob2() -> bool {
    pob::open()
}

/// Oyunun ayar ve filtre klasörü
fn game_folder(handle: &AppHandle) -> std::path::PathBuf {
    handle.path().document_dir().unwrap_or_default().join("My Games").join("Path of Exile 2")
}

fn sound_folder(app: &App) -> std::path::PathBuf {
    app.settings_path.with_file_name("sounds")
}

#[derive(serde::Serialize)]
struct Sounds {
    names: Vec<String>,
    /// Filtrelerde sesi değiştirilebilecek item'lar
    items: std::collections::BTreeSet<String>,
}

#[tauri::command(async)]
fn drop_sounds(handle: AppHandle, app: State<'_, App>) -> Sounds {
    Sounds { names: filter::sounds(&sound_folder(&app)), items: filter::items(&game_folder(&handle)) }
}

/// Sesleri filtrelere koyar ve ayarlara yazar; değiştirilemeyen item'ları verir.
#[tauri::command(async)]
fn set_drop_sounds(handle: AppHandle, app: State<'_, App>, chosen: filter::Chosen) -> Result<Vec<String>, String> {
    let left = filter::apply(&game_folder(&handle), &sound_folder(&app), &chosen)?;
    remember_sounds(&handle, chosen)?;
    Ok(left)
}

fn remember_sounds(handle: &AppHandle, chosen: filter::Chosen) -> Result<(), String> {
    let app = handle.state::<App>();
    let mut settings = app.settings.lock().unwrap();
    settings.drop_sounds = chosen;
    settings.save(&app.settings_path)?;
    let _ = handle.emit("settings", settings.clone());
    Ok(())
}

/// Ses dosyasının içeriği gövdede, adı başlıkta gelir.
#[tauri::command(async)]
fn add_sound(app: State<'_, App>, request: tauri::ipc::Request<'_>) -> Result<String, String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else { return Err("sound_type".into()) };
    let name = request.headers().get("name").and_then(|n| n.to_str().ok()).unwrap_or_default();
    let url = reqwest::Url::parse(&format!("http://x/?n={name}")).map_err(|e| e.to_string())?;
    let name = url.query_pairs().next().map(|(_, n)| n.into_owned()).unwrap_or_default();
    filter::add(&sound_folder(&app), &name, bytes)
}

/// NeverSink'in bütün sıkılıklarını kurar; seçili sesler yeni filtrelerde de kalır.
#[tauri::command]
async fn install_filter(handle: AppHandle, app: State<'_, App>) -> Result<String, String> {
    let files = filter::download().await?;
    let (game, sounds, backup) = (game_folder(&handle), sound_folder(&app), app.settings_path.with_file_name("filter-backup"));
    let chosen = app.settings.lock().unwrap().drop_sounds.clone();
    filter::install(&game, &sounds, &backup, &files, &chosen)
}

/// Fubgun'ın filtrelerinin listesini tarayıcıda açar.
#[tauri::command]
fn open_fubgun() {
    browse(filter::FUBGUN);
}

#[tauri::command(async)]
fn read_sound(app: State<'_, App>, name: String) -> Result<tauri::ipc::Response, String> {
    filter::read(&sound_folder(&app), &name).map(tauri::ipc::Response::new).ok_or_else(|| "sound_missing".into())
}

#[tauri::command(async)]
fn open_sounds(app: State<'_, App>) {
    let folder = sound_folder(&app);
    let _ = std::fs::create_dir_all(&folder);
    browse(&folder.to_string_lossy());
}

/// Topluluğun Discord davetini tarayıcıda açar.
#[tauri::command]
fn open_discord() {
    browse("https://discord.gg/txkeu2UwWf");
}

/// PoB2'nin son sürümünün kurulum dosyasını tarayıcıda indirir.
#[tauri::command]
fn download_pob2() {
    browse(pob::DOWNLOAD);
}

#[tauri::command]
async fn follow_build(app: State<'_, App>, path: String) -> Result<Value, Value> {
    app.build.follow(std::path::Path::new(&path)).await
}

#[tauri::command]
async fn set_build_skills(app: State<'_, App>, skills: Vec<u32>) -> Result<Value, Value> {
    app.build.skills(skills).await
}

#[tauri::command]
fn remove_build(app: State<App>) -> Result<(), Value> {
    app.build.remove()
}

#[tauri::command]
async fn compare_item(app: State<'_, App>, item: String) -> Result<Option<Value>, Value> {
    app.build.compare(item).await
}

#[tauri::command]
async fn improve_build(app: State<'_, App>, part: String, goal: String) -> Result<Value, Value> {
    app.build.improve(&part, &goal).await
}

#[tauri::command]
async fn passive_tree(app: State<'_, App>) -> Result<Value, Value> {
    app.build.tree().await
}

#[tauri::command]
async fn passive_node(app: State<'_, App>, id: u32) -> Result<Value, Value> {
    app.build.node(id).await
}

#[tauri::command]
async fn apply_build(app: State<'_, App>, changes: Value, goal: String) -> Result<Value, Value> {
    app.build.apply(changes, &goal).await
}

#[tauri::command]
async fn adopt_build(app: State<'_, App>, code: String) -> Result<Value, Value> {
    app.build.adopt(&code).await
}

#[tauri::command]
async fn revert_build(app: State<'_, App>) -> Result<Value, Value> {
    app.build.revert().await
}

#[tauri::command]
fn get_popup(app: State<App>) -> Option<PopupContent> {
    app.popup.lock().unwrap().clone()
}

#[tauri::command]
fn close_popup(handle: AppHandle) {
    hide_popup(&handle);
}

/// Pencereyi içeriğin boyuna getirir. İlk çağrıda oyunun kartının yanına koyup gösterir; sonrakiler yalnızca büyütür.
/// `area`: ekrandan tanınan kartın yazılarının kapladığı alan.
#[tauri::command]
fn fit_popup(handle: AppHandle, height: f64, area: Option<[f32; 4]>) {
    let app = handle.state::<App>();
    let Some(window) = handle.get_webview_window("popup") else { return };
    let mut guard = app.placement.lock().unwrap();
    let Some(placement) = guard.as_mut() else { return };
    let game::GameView { rect, cursor, scale } = placement.view;
    let wanted = popup_height(rect.h, height * scale);
    if placement.placed {
        let (Ok(size), Ok(at)) = (window.inner_size(), window.outer_position()) else { return };
        if wanted <= size.height as i32 {
            return;
        }
        let y = at.y.min(rect.y + rect.h - wanted).max(rect.y);
        let _ = window.set_position(PhysicalPosition::new(at.x, y));
        let _ = window.set_size(PhysicalSize::new(size.width, wanted as u32));
        return;
    }
    placement.placed = true;
    let tip = area.map(|area| league::tip_rect(area, rect)).or(placement.tip);
    drop(guard);
    let width = (POPUP_WIDTH * scale) as i32;
    let (x, y) = game::place(rect, cursor, tip, width, wanted);
    let _ = window.set_size(PhysicalSize::new(width as u32, wanted as u32));
    let _ = window.set_position(PhysicalPosition::new(x, y));
    // Oyun önde kalır; böylece başka bir item'a geçip kısayola tekrar basmak yeter.
    if let Ok(hwnd) = window.hwnd() {
        game::show_quietly(hwnd.0);
    }
}

fn popup_height(game: i32, content: f64) -> i32 {
    let max = (game as f64 * POPUP_HEIGHT) as i32;
    (content.ceil() as i32).clamp(200.min(max), max)
}

/// Yalnızca trade sitesi açılabilir.
#[tauri::command]
fn open_trade_site(url: String) -> Result<(), String> {
    let parsed = reqwest::Url::parse(&url).map_err(|e| e.to_string())?;
    if parsed.scheme() != "https" || parsed.host_str() != Some("www.pathofexile.com") {
        return Err("Adrese izin verilmiyor".into());
    }
    browse(parsed.as_str());
    Ok(())
}

/// Adresi varsayılan tarayıcıda açar.
fn browse(url: &str) {
    use windows::{
        core::{w, HSTRING},
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL) };
}

/// Güncelleme adresi henüz ayarlanmadıysa "not_configured" döner.
#[tauri::command]
async fn check_update(handle: AppHandle, install: bool) -> Result<Option<String>, String> {
    let has_endpoint = handle.config().plugins.0["updater"]["endpoints"]
        .as_array()
        .is_some_and(|list| !list.is_empty());
    if !has_endpoint {
        return Err("not_configured".into());
    }
    let update = handle.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    let Some(update) = update else { return Ok(None) };
    let version = update.version.clone();
    if install {
        update.download_and_install(|_, _| {}, || {}).await.map_err(|e| e.to_string())?;
        handle.restart();
    }
    Ok(Some(version))
}

/// Açılışta güncelleme bulununca pencereyi gösterir. Oyun öndeyse araya girmez; düğme F11 ile açılınca görünür.
#[tauri::command]
fn announce_update(handle: AppHandle) {
    if !game::is_foreground() {
        show_main(&handle);
    }
}

/// Program dosyasının değişme zamanı. Dosya bir an yoksa (derleme, kurulum) boş döner.
fn exe_time() -> Option<std::time::SystemTime> {
    std::env::current_exe().ok()?.metadata().ok()?.modified().ok()
}

fn hide_popup(handle: &AppHandle) {
    // Geç gelen arama sonucu kapatılmış pencereyi geri açmasın.
    *handle.state::<App>().placement.lock().unwrap() = None;
    if let Some(hwnd) = handle.get_webview_window("popup").and_then(|w| w.hwnd().ok()) {
        game::hide(hwnd.0);
    }
}

/// Çökmeden sonraki kendiliğinden açılışta pencerenin gösterilmeyeceğini yeni programa bildirir.
const QUIET: &str = "POE2_ASISTAN_QUIET";

/// Ekran kartı çökünce WebView2'nin çizim süreci ölür. Yenisi açılsa da saydam pencerelerin arkası siyah kalır;
/// pencereler hemen gizlenir, kart toparlanınca program kendini yeniden başlatır.
fn watch_drawing(handle: &AppHandle) {
    use webview2_com::{Microsoft::Web::WebView2::Win32::COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED, ProcessFailedEventHandler};
    let Some(window) = handle.get_webview_window("main") else { return };
    let (handle, started) = (handle.clone(), std::time::Instant::now());
    let _ = window.with_webview(move |view| {
        let failed = ProcessFailedEventHandler::create(Box::new(move |_, args| {
            let mut kind = Default::default();
            if let Some(args) = args {
                unsafe { args.ProcessFailedKind(&mut kind)? };
            }
            if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED && !game::BROKEN.swap(true, Ordering::SeqCst) {
                let handle = handle.clone();
                std::thread::spawn(move || restart_quietly(&handle, started));
            }
            Ok(())
        }));
        let mut token = 0;
        unsafe {
            let _ = view.controller().CoreWebView2().and_then(|web| web.add_ProcessFailed(&failed, &mut token));
        }
    });
}

fn restart_quietly(handle: &AppHandle, started: std::time::Instant) {
    for label in ["rewards", "uniques"] {
        if let Some(Ok(hwnd)) = handle.get_webview_window(label).map(|w| w.hwnd()) {
            game::hide(hwnd.0);
        }
    }
    // Kartın toparlanması yarım dakikayı bulabiliyor. Kart sürekli çöküyorsa dakikada birden sık açılmaz.
    std::thread::sleep(Duration::from_secs(25).max(Duration::from_secs(60).saturating_sub(started.elapsed())));
    let open = handle.get_webview_window("main").is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false));
    if !open || game::is_foreground() {
        std::env::set_var(QUIET, "1");
    }
    handle.request_restart();
}

fn show_main(handle: &AppHandle) {
    if let Some(window) = handle.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn toggle_main(handle: &AppHandle) {
    match handle.get_webview_window("main") {
        Some(window) if window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false) => {
            let _ = window.hide();
        }
        _ => show_main(handle),
    }
}

/// Ekrandaki lig kayıtlı olandan farklıysa ona geçer. Okunamazsa kayıtlı lig kalır.
fn update_league(handle: &AppHandle, lines: &[league::Line]) {
    let app = handle.state::<App>();
    let mut leagues = app.settings.lock().unwrap().leagues.clone();
    if leagues.is_empty() {
        leagues.push(settings::DEFAULT_LEAGUE.into());
    }
    let Some(found) = league::find(lines, &leagues) else { return };
    let changed = {
        let mut settings = app.settings.lock().unwrap();
        if settings.league == found {
            return;
        }
        settings.league = found;
        let _ = settings.save(&app.settings_path);
        settings.clone()
    };
    let _ = handle.emit("settings", changed);
}

/// Kopyalama nasıl biterse bitsin (hata dahil) bir sonraki tuşa izin verir.
struct Copying(AppHandle);

impl Drop for Copying {
    fn drop(&mut self) {
        self.0.state::<App>().copying.store(false, Ordering::SeqCst);
    }
}

fn open_popup(handle: AppHandle, mode: &'static str) {
    let app = handle.state::<App>();
    // Tuş tekrarında oyuna ikinci kez kopyalama gönderilmez.
    if app.copying.swap(true, Ordering::SeqCst) {
        return;
    }
    let _copying = Copying(handle.clone());
    let started = std::time::Instant::now();
    let note = |what: &str| log_key(&app.settings_path, mode, what, started.elapsed());
    // Açık pencere yeni kartın üstünde olabilir; ekran alınmadan önce kapanır.
    if popup_visible(&handle) {
        hide_popup(&handle);
        game::wait_for_screen();
    }
    if !game::is_foreground() {
        game::focus_under_cursor();
    }
    if let Some(mut view) = game::view() {
        view.scale *= app.settings.lock().unwrap().popup_scale();
        // Kopyalama tuşları kartı değiştirmeden önce alınır; okuma, oyundan metin beklenirken sürer.
        let (send, lines) = std::sync::mpsc::channel();
        let (send_large, large) = std::sync::mpsc::channel();
        if let Some(shot) = league::capture(view.rect).map(Arc::new) {
            let handle = handle.clone();
            if mode == "translate" {
                let shot = shot.clone();
                std::thread::spawn(move || send_large.send(league::read_large(&shot).unwrap_or_default()));
            }
            std::thread::spawn(move || {
                let Ok(lines) = league::read(&shot) else { return };
                let _ = send.send(lines.clone());
                if mode == "price" {
                    update_league(&handle, &lines);
                }
            });
        }
        let text = if mode == "price" { game::copy_hovered(&[350, 350, 500]) } else { game::copy_hovered(&[200, 100]) };
        // Metin geldiyse ekran yalnızca kartın yeri için gerekir; okuma gecikirse beklenmez.
        // Fiyat için metin gelmediyse ekran hiç kullanılmaz; beklenirse o sırada yeniden basılan tuş boşa giderdi.
        let limit = match (text.is_some(), mode) {
            (true, _) => 400,
            (false, "price") => 0,
            _ => 3000,
        };
        note(if game::BROKEN.load(Ordering::SeqCst) {
            "ekran kartı çöktü, pencere gösterilemiyor"
        } else if text.is_some() {
            "tamam"
        } else {
            "item metni gelmedi"
        });
        let lines = lines.recv_timeout(Duration::from_millis(limit)).ok();
        let tip = text.as_ref().zip(lines.as_ref()).and_then(|(text, lines)| league::find_tip(lines, text, view.rect));
        let screens = if mode != "translate" {
            Vec::new()
        } else if text.is_none() {
            let large = large.recv_timeout(Duration::from_millis(3000)).ok();
            large.into_iter().chain(lines).filter(|lines| !lines.is_empty()).collect()
        } else {
            // Item'ın kendisi kopyalandı; ekrandan yalnızca altındaki terim kutuları okunur.
            lines.into_iter().collect()
        };
        let cursor = [(view.cursor.0 - view.rect.x) as f32 / view.rect.w as f32, (view.cursor.1 - view.rect.y) as f32 / view.rect.h as f32];
        let content = PopupContent { mode, text, screens, cursor };
        *app.popup.lock().unwrap() = Some(content.clone());
        if let Some(window) = handle.get_webview_window("popup") {
            // Farklı ölçekli monitöre geçişte boyut değiştiği için pencere önce oyunun monitörüne alınır.
            let _ = window.set_position(PhysicalPosition::new(view.rect.x, view.rect.y));
            let width = (POPUP_WIDTH * view.scale) as u32;
            let _ = window.set_size(PhysicalSize::new(width, popup_height(view.rect.h, f64::MAX) as u32));
            let id = app.opened.fetch_add(1, Ordering::SeqCst) + 1;
            *app.placement.lock().unwrap() = Some(Placement { view, tip, placed: false });
            let _ = window.emit("popup", content);
            // Pencereyi arayüz, içeriği çizince fit_popup ile gösterir. Yanıt gelmezse yine de açılır.
            let handle = handle.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(600));
                if handle.state::<App>().opened.load(Ordering::SeqCst) == id {
                    fit_popup_if_waiting(&handle);
                }
            });
        }
    } else {
        note("oyun önde değil");
    }
}

/// Kısayolun her basılışının sonucu `hotkeys.log` dosyasına yazılır; item'ın kendisi yazılmaz.
fn log_key(settings: &std::path::Path, mode: &str, what: &str, took: Duration) {
    use std::io::Write;
    let path = settings.with_file_name("hotkeys.log");
    let full = path.metadata().is_ok_and(|m| m.len() > 100_000);
    let file = std::fs::OpenOptions::new().create(true).write(true).append(!full).truncate(full).open(path);
    if let Ok(mut file) = file {
        let _ = writeln!(file, "{} {mode} {what} {} ms", rewards::now(), took.as_millis());
    }
}

fn popup_visible(handle: &AppHandle) -> bool {
    handle.get_webview_window("popup").is_some_and(|w| w.is_visible().unwrap_or(false))
}

fn fit_popup_if_waiting(handle: &AppHandle) {
    let waiting = handle.state::<App>().placement.lock().unwrap().as_ref().is_some_and(|p| !p.placed);
    if waiting {
        fit_popup(handle.clone(), f64::MAX, None);
    }
}

/// İzlenen PoB2 kaydı değişince karakteri yeniler ve arayüze haber verir.
fn watch_build(handle: AppHandle) {
    loop {
        std::thread::sleep(Duration::from_secs(2));
        match tauri::async_runtime::block_on(handle.state::<App>().build.refresh()) {
            Some(Ok(info)) => drop(handle.emit_to("main", "build", info)),
            Some(Err(error)) => drop(handle.emit_to("main", "build-failed", error)),
            None => {}
        }
    }
}

/// Kısayollar yalnızca oyun veya oyunun üstünde açılan pencere öndeyken kayıtlıdır; diğer programlarda Ctrl+D ve Ctrl+T çalışmaya devam eder.
fn watch_game(handle: AppHandle) {
    let mut active: Vec<Shortcut> = Vec::new();
    // Başka bir programın tuttuğu tuşlar: bırakılınca alınabilsin diye yeniden denenir, uyarı bir kez verilir.
    let mut busy: Vec<Shortcut> = Vec::new();
    loop {
        handle.state::<App>().build.close_when_idle();
        let mut wanted = Vec::new();
        let clicked = game::clicked();
        let main_focused = handle.get_webview_window("main").is_some_and(|w| w.is_focused().unwrap_or(false));
        let in_game = game::is_foreground();
        if in_game || main_focused {
            let hotkey = handle.state::<App>().settings.lock().unwrap().app_hotkey.clone();
            wanted.extend(Shortcut::from_str(&hotkey).ok());
        }
        let popup_focused = handle.get_webview_window("popup").and_then(|w| w.hwnd().ok()).is_some_and(|h| game::is_front(h.0));
        if in_game || popup_focused {
            let app = handle.state::<App>();
            let settings = app.settings.lock().unwrap();
            wanted.extend(Shortcut::from_str(&settings.price_hotkey).ok());
            wanted.extend(Shortcut::from_str(&settings.translate_hotkey).ok());
            if let Some(key) = with_alt(&settings.translate_hotkey).filter(|key| !wanted.contains(key)) {
                wanted.push(key);
            }
        }
        if in_game && popup_visible(&handle) {
            if clicked {
                hide_popup(&handle);
            } else {
                wanted.extend(Shortcut::from_str("Escape").ok());
            }
        }
        busy.retain(|s| wanted.contains(s));
        if wanted != active {
            let shortcuts = handle.global_shortcut();
            for old in active.iter().filter(|s| !wanted.contains(s)) {
                let _ = shortcuts.unregister(*old);
            }
            let mut held = Vec::new();
            for new in wanted.iter().filter(|s| !active.contains(s)) {
                let extra = with_alt(&handle.state::<App>().settings.lock().unwrap().translate_hotkey) == Some(*new);
                if shortcuts.register(*new).is_ok() {
                    continue;
                }
                held.push(*new);
                if !extra && !busy.contains(new) {
                    busy.push(*new);
                    let key = new.into_string();
                    log_key(&handle.state::<App>().settings_path, &key, "tuşu başka bir program tutuyor", Duration::ZERO);
                    let _ = handle.emit("hotkey-busy", key);
                }
            }
            active = wanted.into_iter().filter(|s| !held.contains(s)).collect();
        }
        std::thread::sleep(Duration::from_millis(120));
    }
}

#[derive(Clone, Serialize)]
struct RewardPrices {
    /// Pencerenin üstünden piksel.
    rows: Vec<rewards::Row>,
    font: f64,
    /// Pencere panelin solunda mı? Yazılar panele yaslanır.
    left: bool,
}

/// Oyun öndeyken "Runeshape Combinations" panelini arar ve fiyatları yanına yazar.
fn watch_rewards(handle: AppHandle) {
    /// Panel bir an okunamazsa (üstünden geçen kart gibi) fiyatlar hemen kaybolmasın.
    const MISSES: u32 = 2;
    let Some(window) = handle.get_webview_window("rewards") else { return };
    let _ = window.set_ignore_cursor_events(true);
    let Ok(hwnd) = window.hwnd().map(|h| h.0 as usize) else { return };
    let cache = handle.state::<App>().settings_path.with_file_name("reward-prices.json");
    let prices = Arc::new(Mutex::new(rewards::Prices::load(&cache)));
    // Gösterilen panel ve son okunan görüntüsü.
    let mut panel: Option<game::Rect> = None;
    let mut last = Vec::new();
    let mut found = Vec::new();
    let mut shown: Option<(game::Rect, Vec<rewards::Row>)> = None;
    let mut misses = 0;
    // Panelin sarı çerçeveli yuvaları.
    let mut gold = Vec::new();
    // Açık paneldeki ödüller; kaydırıldıkça tamamlanır.
    let mut stone = runes::Stone::default();
    // Skill araması sürerken ve hemen sonrasında yenisi başlamaz: bu saniyeye kadar beklenir.
    let skill_wait = Arc::new(AtomicU64::new(0));
    let mut pause = 3000;
    // Oyunun dili, kendi ayar dosyasından okunur.
    let config = game_folder(&handle).join("poe2_production_Config.ini");
    let mut language = None;
    loop {
        std::thread::sleep(Duration::from_millis(pause));
        let (enabled, uniques, league) = {
            let app = handle.state::<App>();
            let settings = app.settings.lock().unwrap();
            (settings.reward_prices, settings.unique_prices || settings.coin_prices, settings.league.clone())
        };
        names::watch_language(&config, &mut language);
        let view = if enabled || uniques { game::view() } else { None };
        // Panel açıkken yalnızca onun bulunduğu şerit alınır.
        let area = view.as_ref().map(|view| match panel {
            Some(p) if p.x >= view.rect.x && p.x + p.w <= view.rect.x + view.rect.w => game::Rect { x: p.x, w: p.w, ..view.rect },
            _ => view.rect,
        });
        let seen = view.as_ref().zip(area).and_then(|(view, area)| {
            let shot = Arc::new(league::capture(area)?);
            let at = if enabled { rewards::find_panel(&shot, view.rect.h) } else { None };
            if uniques && area == view.rect {
                *handle.state::<App>().screen.lock().unwrap() = Some(shot.clone());
            }
            Some((at?, area, rewards::crop(&shot, at?)))
        });
        if view.is_none() || !uniques {
            *handle.state::<App>().screen.lock().unwrap() = None;
        }
        pause = if panel.is_some() { 350 } else { 700 };
        if let Some((at, area, shot)) = &seen {
            let place = game::Rect { x: area.x + at.x, y: area.y + at.y, ..*at };
            if panel != Some(place) || last != shot.bgra {
                let rows = rewards::read(shot);
                if !rows.is_empty() {
                    let screen = view.as_ref().map_or(place, |v| v.rect);
                    let slots = league::capture(runes::panel_area(place, screen)).map(|s| runes::gold_slots(&s, screen.h as f32 / 1440.0)).unwrap_or_default();
                    if panel.is_none() {
                        gold.clear();
                        stone = runes::Stone::default();
                    }
                    // Panel açılırken çerçevelerin hepsi görünmeyebilir; en çok bulunan geçerlidir.
                    if slots.len() > gold.len() {
                        gold = slots;
                    }
                    (panel, found) = (Some(place), rows);
                    last.clone_from(&shot.bgra);
                    misses = 0;
                } else {
                    misses += 1;
                    if panel.is_none() {
                        // Parşömene benzeyen başka bir ekran; boşuna sık okunmasın.
                        pause = 2000;
                    }
                }
            } else {
                misses = 0;
            }
        } else {
            misses += 1;
        }
        let now = rewards::now();
        // Panel kapansa da görülen skill'lerin fiyatı aranır; yeniden açılınca hazır olur.
        if enabled && now >= skill_wait.load(Ordering::SeqCst) && handle.state::<App>().trade.has_spare(true) {
            let visible: &[_] = if panel.is_some() { &found } else { &[] };
            let next = {
                let mut prices = prices.lock().unwrap();
                prices.queue(visible);
                // Lig değiştiyse fiyatlar yenilenene kadar aranmaz; bulunanlar eski lige yazılırdı.
                let next = if prices.is_for(&league) { prices.next_skill(visible, now) } else { None };
                prices.search(next.as_ref());
                next
            };
            if let Some(skill) = next {
                skill_wait.store(now + 60, Ordering::SeqCst);
                let league = league.clone();
                let (handle, prices, cache, wait) = (handle.clone(), prices.clone(), cache.clone(), skill_wait.clone());
                tauri::async_runtime::spawn(async move {
                    let result = rewards::offers(&handle.state::<App>().trade, &league, &skill).await;
                    let now = rewards::now();
                    let pause = match result {
                        Ok(offers) => {
                            prices.lock().unwrap().add_skill(&league, &skill, &offers, now, &cache);
                            1
                        }
                        Err(TradeError::RateLimit { seconds }) => seconds.max(60),
                        Err(TradeError::Site { .. }) => {
                            prices.lock().unwrap().fail_skill(&skill, now);
                            10
                        }
                        Err(TradeError::Network { .. }) => 60,
                    };
                    prices.lock().unwrap().search(None);
                    wait.store(now + pause, Ordering::SeqCst);
                });
            }
        }
        if view.is_none() || misses >= MISSES || panel.is_none() {
            panel = None;
            last.clear();
            misses = 0;
            if shown.take().is_some() {
                game::hide(hwnd as _);
            }
            continue;
        }
        let (Some(view), Some(at)) = (view, panel) else { continue };
        if prices.lock().unwrap().start_refresh(&league, now) {
            let (prices, cache, league) = (prices.clone(), cache.clone(), league.clone());
            tauri::async_runtime::spawn(async move {
                if let Some(new) = rewards::download(league).await {
                    prices.lock().unwrap().merge(new, &cache);
                }
            });
        }
        if !gold.is_empty() {
            stone.add(rewards::choices(&found, &prices.lock().unwrap(), &gold, now));
        }
        if !enabled {
            if shown.take().is_some() {
                game::hide(hwnd as _);
            }
            continue;
        }
        let Some(mut rows) = prices.lock().unwrap().price(&found, now) else { continue };
        let pick = stone.best().and_then(|c| rewards::row_of(&found, &c.name, c.amount));
        rows.iter_mut().for_each(|r| r.pick = Some(r.y) == pick);
        if shown.as_ref().is_some_and(|(p, r)| *p == at && *r == rows) {
            continue;
        }
        let (rect, height) = (view.rect, view.rect.h as f64);
        let (width, gap) = ((height * 0.19) as i32, (height * 0.012) as i32);
        let left = at.x + at.w + gap + width > rect.x + rect.w;
        // Panelin genişliği oyun yüksekliğinin yaklaşık 0,46'sıdır.
        let x = if left { at.x + at.w - (height * 0.47) as i32 - gap - width } else { at.x + at.w + gap };
        let _ = window.set_size(PhysicalSize::new(width as u32, at.h as u32));
        let _ = window.set_position(PhysicalPosition::new(x.max(rect.x), at.y));
        let _ = window.emit("rewards", RewardPrices { rows: rows.clone(), font: height * 0.0155, left });
        game::show_quietly(hwnd as _);
        shown = Some((at, rows));
    }
}

/// Oyun terim kutularını Alt basılıyken gösterir; açıklama tuşu o sırada da çalışmalıdır. Tuşta zaten Alt varsa boş.
fn with_alt(key: &str) -> Option<Shortcut> {
    let key = Shortcut::from_str(key).ok()?;
    (!key.mods.contains(Modifiers::ALT)).then(|| Shortcut::new(Some(key.mods | Modifiers::ALT), key.key))
}

fn on_shortcut(handle: &AppHandle, shortcut: &Shortcut) {
    let (price, translate, alt, open) = {
        let app = handle.state::<App>();
        let s = app.settings.lock().unwrap();
        (Shortcut::from_str(&s.price_hotkey).ok(), Shortcut::from_str(&s.translate_hotkey).ok(), with_alt(&s.translate_hotkey), Shortcut::from_str(&s.app_hotkey).ok())
    };
    let mode = if Some(*shortcut) == price {
        "price"
    } else if Some(*shortcut) == translate {
        "translate"
    } else if Some(*shortcut) == open {
        return toggle_main(handle);
    } else if Some(*shortcut) == alt {
        "translate"
    } else {
        return hide_popup(handle);
    };
    let handle = handle.clone();
    std::thread::spawn(move || open_popup(handle, mode));
}

pub fn run() {
    if std::env::args().nth(1).as_deref() == Some(engine::ARGUMENT) {
        return engine::serve();
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|handle, _, _| {
            // Program dosyası yenilendiyse kısayol eski sürümü öne getirmek yerine yenisini açar.
            if handle.state::<App>().built != exe_time() {
                handle.request_restart();
            } else {
                show_main(handle);
            }
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|handle, shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        on_shortcut(handle, shortcut);
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            get_leagues,
            trade_search,
            trade_exchange,
            trade_fetch,
            trade_spare,
            currency_rates,
            known_price,
            patch_notes,
            get_build,
            load_build,
            saved_builds,
            follow_build,
            open_pob2,
            download_pob2,
            open_discord,
            drop_sounds,
            set_drop_sounds,
            add_sound,
            read_sound,
            open_sounds,
            install_filter,
            open_fubgun,
            set_build_skills,
            remove_build,
            compare_item,
            improve_build,
            passive_tree,
            passive_node,
            apply_build,
            adopt_build,
            revert_build,
            get_popup,
            close_popup,
            fit_popup,
            open_trade_site,
            check_update,
            announce_update
        ])
        .setup(|app| {
            let settings_path = app.path().app_config_dir()?.join("settings.json");
            let settings = Settings::load(&settings_path);
            let turkish = settings.language != "en";
            app.manage(App {
                screen: Mutex::default(),
                settings: Mutex::new(settings),
                settings_path,
                trade: Trade::new(app.path().app_config_dir().ok().as_deref()),
                build: build::Build::new(app.path().app_config_dir()?.join("character.json")),
                popup: Mutex::new(None),
                placement: Mutex::new(None),
                copying: AtomicBool::new(false),
                opened: AtomicU64::new(0),
                built: exe_time(),
            });
            // Tauri pencereleri kendisi açarsa arayüz, ayarlar hazır olmadan yüklenip boş kalabiliyor.
            for config in &app.config().app.windows {
                WebviewWindowBuilder::from_config(app.handle(), config)?.build()?;
            }

            set_popup_size(app.handle(), &app.state::<App>().settings.lock().unwrap());

            let open = MenuItem::with_id(app, "open", if turkish { "Aç" } else { "Open" }, true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", if turkish { "Çıkış" } else { "Quit" }, true, None::<&str>)?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().expect("simge").clone())
                .tooltip("PoE2 Asistan")
                .menu(&Menu::with_items(app, &[&open, &quit])?)
                .show_menu_on_left_click(false)
                .on_menu_event(|handle, event| match event.id.as_ref() {
                    "open" => show_main(handle),
                    "quit" => handle.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, .. } = event {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;

            // Kullanıcı programı açtığında penceresini görür; çarpıya basınca saatin yanında çalışmayı sürdürür.
            if std::env::var_os(QUIET).is_none() {
                show_main(app.handle());
            }
            std::env::remove_var(QUIET);
            watch_drawing(app.handle());
            // Filtre güncellenince ses kuralları silinir; seçilmiş sesler yeniden konur.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let app = handle.state::<App>();
                let (game, folder) = (game_folder(&handle), sound_folder(&app));
                let chosen = app.settings.lock().unwrap().drop_sounds.clone();
                if !chosen.is_empty() {
                    let _ = filter::apply(&game, &folder, &chosen);
                } else if let Some(name) = filter::old_divine(&game, &folder) {
                    let _ = remember_sounds(&handle, [("Divine Orb".to_owned(), name)].into());
                }
            });
            let handle = app.handle().clone();
            std::thread::spawn(move || watch_game(handle));
            let handle = app.handle().clone();
            std::thread::spawn(move || watch_rewards(handle));
            let handle = app.handle().clone();
            std::thread::spawn(move || uniques::watch(handle));
            let handle = app.handle().clone();
            std::thread::spawn(move || watch_build(handle));
            Ok(())
        })
        .on_window_event(|window, event| {
            // Çarpı pencereyi yalnızca gizler. Program saatin yanındaki simgede çalışmayı sürdürür, oradaki Çıkış ile kapanır.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if window.label() == "popup" {
                    hide_popup(window.app_handle());
                } else {
                    let _ = window.hide();
                }
            }
            // Oyuna tıklanınca fiyat ve Türkçe penceresi kapanır; tarayıcıya geçince açık kalır.
            if matches!(event, WindowEvent::Focused(false)) && window.label() == "popup" {
                let handle = window.app_handle().clone();
                std::thread::spawn(move || {
                    // Öndeki pencere, odak olayından hemen sonra değişir.
                    std::thread::sleep(Duration::from_millis(40));
                    if game::is_foreground() {
                        hide_popup(&handle);
                    }
                });
            }
        })
        .run(tauri::generate_context!())
        .expect("program başlatılamadı");
}

#[cfg(test)]
mod hotkey_tests {
    use super::*;

    #[test]
    fn translate_key_also_works_with_alt() {
        assert_eq!(with_alt("Ctrl+T"), Shortcut::from_str("Ctrl+Alt+T").ok());
        assert_eq!(with_alt("Alt+T"), None);
    }
}
