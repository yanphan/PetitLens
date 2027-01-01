//! Thin Tauri shell: windows, tray, IPC commands. Logic lives in the workspace crates.
//!
//! On start it opens the database and starts [`petitlens_app::live`], which counts catches
//! in the background. Commands read views from `petitlens_app::views`; the live loop's
//! status and catches are forwarded as the `live://status` and `live://catch` events.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use petitlens_app::assets::{self, AssetPack, Source, Stage};
use petitlens_app::live::{GAME_EXE, LAST_UID_KEY, Live, LiveConfig, LiveEvent, LiveStatus};
use petitlens_app::views::{self, StatsQuery};
use petitlens_app::{DEFAULT_ACCOUNT, FishingFilter, Storage};
use serde::Serialize;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::path::BaseDirectory;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, WebviewUrl,
    WebviewWindowBuilder, Wry,
};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_updater::{Update, UpdaterExt};

struct App {
    storage: Arc<Mutex<Storage>>,
    status: Mutex<StatusDto>,
    utc_offset: i32,
    _live: Mutex<Option<Live>>,
    data_dir: PathBuf,
    pack: Option<AssetPack>,
    images: Mutex<ImagesDto>,
}

/// State of the image pack, as the UI shows it.
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct ImagesDto {
    /// missing | downloading | ready | error | unavailable (no host and no local zip)
    state: &'static str,
    stage: Option<&'static str>,
    done: u64,
    total: u64,
    size: u64,
    version: u32,
    error: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct StatusDto {
    /// `starting`, `no_game`, `watching`, `minimized` or `error`.
    state: &'static str,
    foreground: bool,
    windowed: bool,
    width: u32,
    height: u32,
    message: Option<String>,
    uid: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CatchEvent {
    id: i64,
    item_id: i64,
    name: String,
    quality: &'static str,
    at: i64,
    foreground: bool,
}

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl App {
    fn storage(&self) -> std::sync::MutexGuard<'_, Storage> {
        self.storage.lock().expect("storage lock")
    }
}

#[tauri::command]
fn status(app: State<'_, App>) -> StatusDto {
    app.status.lock().expect("status lock").clone()
}

#[tauri::command]
fn today_view(app: State<'_, App>) -> CmdResult<views::TodayView> {
    views::today(&app.storage(), petitlens_app::unix_ms_now(), app.utc_offset).map_err(err)
}

#[tauri::command]
fn stats_view(app: State<'_, App>, query: StatsQuery) -> CmdResult<views::StatsView> {
    views::stats(
        &app.storage(),
        &query,
        petitlens_app::unix_ms_now(),
        app.utc_offset,
    )
    .map_err(err)
}

#[tauri::command]
fn manual_list(app: State<'_, App>, limit: Option<u32>) -> CmdResult<Vec<views::ManualDto>> {
    views::manual_list(
        &app.storage(),
        petitlens_app::unix_ms_now(),
        app.utc_offset,
        limit.unwrap_or(100),
    )
    .map_err(err)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ManualDetail {
    session: views::ManualDto,
    stats: views::StatsView,
    share_text: String,
}

#[tauri::command]
fn manual_detail(app: State<'_, App>, id: i64) -> CmdResult<Option<ManualDetail>> {
    let storage = app.storage();
    let now = petitlens_app::unix_ms_now();
    let Some(m) = storage.manual_session(id).map_err(err)? else {
        return Ok(None);
    };
    let session = views::manual_dto(&storage, &m, now, app.utc_offset, 0).map_err(err)?;
    let query = StatsQuery {
        manual_id: Some(id),
        ..StatsQuery::default()
    };
    Ok(Some(ManualDetail {
        stats: views::stats(&storage, &query, now, app.utc_offset).map_err(err)?,
        share_text: views::share_text(&storage, &session, app.utc_offset).map_err(err)?,
        session,
    }))
}

#[tauri::command]
fn manual_start(
    handle: AppHandle,
    app: State<'_, App>,
    label: Option<String>,
) -> CmdResult<views::ManualDto> {
    let storage = app.storage();
    let now = petitlens_app::unix_ms_now();
    let (m, _) = storage
        .start_manual_session(DEFAULT_ACCOUNT, label.as_deref(), now, app.utc_offset)
        .map_err(err)?;
    let dto = views::manual_dto(&storage, &m, now, app.utc_offset, 3).map_err(err)?;
    drop(storage);
    data_changed(&handle);
    Ok(dto)
}

#[tauri::command]
fn manual_stop(handle: AppHandle, app: State<'_, App>) -> CmdResult<Option<views::ManualDto>> {
    let storage = app.storage();
    let now = petitlens_app::unix_ms_now();
    let dto = storage
        .stop_manual_session(DEFAULT_ACCOUNT, now)
        .map_err(err)?
        .map(|m| views::manual_dto(&storage, &m, now, app.utc_offset, 0))
        .transpose()
        .map_err(err)?;
    drop(storage);
    data_changed(&handle);
    Ok(dto)
}

#[tauri::command]
fn auto_sessions(app: State<'_, App>, limit: Option<u32>) -> CmdResult<Vec<views::AutoSessionDto>> {
    views::auto_sessions(&app.storage(), limit.unwrap_or(100)).map_err(err)
}

#[tauri::command]
fn price_mode(app: State<'_, App>) -> CmdResult<String> {
    Ok(app.storage().fishing_price_mode().map_err(err)?.to_string())
}

#[tauri::command]
fn set_price_mode(handle: AppHandle, app: State<'_, App>, mode: String) -> CmdResult<()> {
    let mode = mode.parse().map_err(err)?;
    app.storage().set_fishing_price_mode(mode).map_err(err)?;
    data_changed(&handle);
    Ok(())
}

#[tauri::command]
fn images_status(app: State<'_, App>) -> ImagesDto {
    app.images.lock().expect("images lock").clone()
}

#[tauri::command]
fn images_download(handle: AppHandle) {
    start_image_download(&handle);
}

/// The update found by the last check, kept until it is installed.
#[derive(Default)]
struct PendingUpdate(Mutex<Option<Update>>);

/// A newer version on GitHub Releases, as the UI shows it.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateDto {
    version: String,
    current: String,
    notes: Option<String>,
    /// Publication date as YYYY-MM-DD.
    date: Option<String>,
}

#[derive(Clone, Serialize)]
struct UpdateProgress {
    done: u64,
    total: Option<u64>,
}

/// Asks the update endpoint for a newer version. `None` when this is the latest.
#[tauri::command]
async fn update_check(
    handle: AppHandle,
    pending: State<'_, PendingUpdate>,
) -> CmdResult<Option<UpdateDto>> {
    let found = handle.updater().map_err(err)?.check().await.map_err(|e| {
        format!("không kết nối được máy chủ cập nhật, hãy kiểm tra mạng rồi thử lại ({e})")
    })?;
    let dto = found.as_ref().map(|u| UpdateDto {
        version: u.version.clone(),
        current: u.current_version.clone(),
        notes: u.body.clone().filter(|b| !b.trim().is_empty()),
        date: u
            .date
            .map(|d| format!("{:04}-{:02}-{:02}", d.year(), u8::from(d.month()), d.day())),
    });
    *pending.0.lock().expect("update lock") = found;
    Ok(dto)
}

/// Downloads the update found by `update_check`, checks its signature and runs the
/// installer, which closes the app and opens the new version.
#[tauri::command]
async fn update_install(handle: AppHandle, pending: State<'_, PendingUpdate>) -> CmdResult<()> {
    let update = pending
        .0
        .lock()
        .expect("update lock")
        .take()
        .ok_or_else(|| "hãy bấm Kiểm tra cập nhật trước".to_string())?;
    let mut done = 0u64;
    let mut shown = u64::MAX;
    let result = update
        .download_and_install(
            |chunk, total| {
                done += chunk as u64;
                // One event per percent (or per 64 KiB when the size is unknown).
                let step = total
                    .and_then(|t| (done * 100).checked_div(t))
                    .unwrap_or(done >> 16);
                if step != shown {
                    shown = step;
                    let _ = handle.emit("update://progress", UpdateProgress { done, total });
                }
            },
            || {},
        )
        .await;
    if let Err(e) = result {
        // Keep the update so that "Thử lại" works without a new check.
        *pending.0.lock().expect("update lock") = Some(update);
        return Err(format!("không tải hoặc cài được bản mới ({e})"));
    }
    Ok(())
}

fn set_images(handle: &AppHandle, f: impl FnOnce(&mut ImagesDto)) {
    let app = handle.state::<App>();
    let mut images = app.images.lock().expect("images lock");
    f(&mut images);
    let _ = handle.emit("images://status", images.clone());
}

/// A local copy of the pack used instead of the download: `PETIT_ASSETS_ZIP`, or in debug builds
/// the `dist-assets/` folder that `scripts/build-asset-pack.mjs` writes.
fn local_pack(pack: &AssetPack) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("PETIT_ASSETS_ZIP") {
        return Some(PathBuf::from(p));
    }
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../dist-assets")
        .join(&pack.file);
    (cfg!(debug_assertions) && dev.is_file()).then_some(dev)
}

/// Downloads and installs the pack on a background thread, unless one is running or done.
fn start_image_download(handle: &AppHandle) {
    let app = handle.state::<App>();
    let Some(pack) = app.pack.clone() else { return };
    let local = local_pack(&pack);
    {
        let mut images = app.images.lock().expect("images lock");
        if matches!(images.state, "downloading" | "ready") {
            return;
        }
        if local.is_none() && pack.url.is_empty() {
            images.state = "unavailable";
            return;
        }
        images.state = "downloading";
        images.stage = Some("download");
        images.done = 0;
        images.total = pack.size;
        images.error = None;
        let _ = handle.emit("images://status", images.clone());
    }
    let data_dir = app.data_dir.clone();
    let handle = handle.clone();
    std::thread::spawn(move || {
        let client = format!("petitlens/{}", env!("CARGO_PKG_VERSION"));
        let source = match &local {
            Some(path) => Source::File(path),
            None => Source::Url {
                url: &pack.url,
                client: &client,
            },
        };
        let mut last_pct = u64::MAX;
        let result = assets::install(&pack, &data_dir, source, |p| {
            let pct = (p.done * 100).checked_div(p.total).unwrap_or(0);
            if pct != last_pct || p.done == p.total {
                last_pct = pct;
                set_images(&handle, |s| {
                    s.stage = Some(match p.stage {
                        Stage::Download => "download",
                        Stage::Verify => "verify",
                        Stage::Extract => "extract",
                    });
                    s.done = p.done;
                    s.total = p.total;
                });
            }
        });
        set_images(&handle, |s| match result {
            Ok(_) => {
                s.state = "ready";
                s.stage = None;
                s.error = None;
            }
            Err(e) => {
                s.state = "error";
                s.stage = None;
                s.error = Some(e.to_string());
            }
        });
    });
}

/// Serves `http://petimg.localhost/images/...` from the installed pack.
fn serve_image(handle: &AppHandle, path: &str) -> tauri::http::Response<Vec<u8>> {
    let not_found = || {
        tauri::http::Response::builder()
            .status(404)
            .body(Vec::new())
            .expect("static response")
    };
    let app = handle.state::<App>();
    let Some(pack) = &app.pack else {
        return not_found();
    };
    match assets::resolve(&pack.dir(&app.data_dir), path).and_then(|p| std::fs::read(p).ok()) {
        Some(bytes) => tauri::http::Response::builder()
            .header("Content-Type", "image/webp")
            .header("Cache-Control", "public, max-age=31536000, immutable")
            .body(bytes)
            .expect("static response"),
        None => not_found(),
    }
}

/// Tells every window (main and overlay) that lượt câu or price settings changed.
/// Deletes one catch (a misread, for example).
#[tauri::command]
fn delete_catch(handle: AppHandle, app: State<'_, App>, id: i64) -> CmdResult<bool> {
    let done = app.storage().delete_catch(id).map_err(err)?;
    data_changed(&handle);
    Ok(done)
}

/// Deletes an automatic lượt and its catches; returns how many catches went.
#[tauri::command]
fn delete_auto_session(handle: AppHandle, app: State<'_, App>, id: i64) -> CmdResult<usize> {
    let n = app.storage().delete_fishing_session(id).map_err(err)?;
    data_changed(&handle);
    Ok(n)
}

/// Deletes a manual lượt câu; its catches stay in the day's totals.
#[tauri::command]
fn delete_manual(handle: AppHandle, app: State<'_, App>, id: i64) -> CmdResult<bool> {
    let done = app.storage().delete_manual_session(id).map_err(err)?;
    data_changed(&handle);
    Ok(done)
}

/// Deletes every fishing record.
#[tauri::command]
fn delete_all_fishing(handle: AppHandle, app: State<'_, App>) -> CmdResult<()> {
    app.storage().delete_all_fishing().map_err(err)?;
    data_changed(&handle);
    Ok(())
}

fn data_changed(handle: &AppHandle) {
    let _ = handle.emit("data://changed", ());
}

const OVERLAY: &str = "overlay";
const OVERLAY_POS_KEY: &str = "overlay.position";
const OVERLAY_SIZE: (f64, f64) = (400.0, 236.0);
const OVERLAY_BAR: f64 = 34.0;

/// Tray check item that mirrors whether the overlay is open.
struct OverlayMenu(CheckMenuItem<Wry>);

#[tauri::command]
fn overlay_visible(handle: AppHandle) -> bool {
    handle.get_webview_window(OVERLAY).is_some()
}

/// Async: building a window inside a sync command deadlocks on Windows.
#[tauri::command]
async fn overlay_set(handle: AppHandle, visible: bool) -> CmdResult<()> {
    set_overlay(&handle, visible).map_err(err)
}

/// Opens the Mini Overlay (top right of the primary monitor, or where it was last left) or closes it.
fn set_overlay(handle: &AppHandle, visible: bool) -> tauri::Result<()> {
    let existing = handle.get_webview_window(OVERLAY);
    match (visible, existing) {
        (true, Some(w)) => {
            w.show()?;
        }
        (true, None) => {
            let saved = handle
                .state::<App>()
                .storage()
                .setting(OVERLAY_POS_KEY)
                .ok()
                .flatten()
                .and_then(|v| Some((v.get("x")?.as_i64()? as i32, v.get("y")?.as_i64()? as i32)));
            let w =
                WebviewWindowBuilder::new(handle, OVERLAY, WebviewUrl::App("index.html".into()))
                    .title("PetitLens – Mini Overlay")
                    .inner_size(OVERLAY_SIZE.0, OVERLAY_SIZE.1)
                    .decorations(false)
                    .transparent(true)
                    .shadow(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .resizable(false)
                    .maximizable(false)
                    .minimizable(false)
                    .focused(false)
                    .visible(false)
                    .build()?;
            let pos = match saved.filter(|&(x, y)| on_some_monitor(&w, x, y)) {
                Some((x, y)) => PhysicalPosition::new(x, y),
                None => default_overlay_position(&w),
            };
            w.set_position(pos)?;
            w.show()?;
        }
        (false, Some(w)) => {
            if let Ok(p) = w.outer_position() {
                let _ = handle
                    .state::<App>()
                    .storage()
                    .set_setting(OVERLAY_POS_KEY, &serde_json::json!({ "x": p.x, "y": p.y }));
            }
            w.destroy()?;
        }
        (false, None) => {}
    }
    if let Some(menu) = handle.try_state::<OverlayMenu>() {
        let _ = menu.0.set_checked(visible);
    }
    let _ = handle.emit("overlay://visible", visible);
    Ok(())
}

fn on_some_monitor(w: &tauri::WebviewWindow, x: i32, y: i32) -> bool {
    w.available_monitors().unwrap_or_default().iter().any(|m| {
        let (p, s) = (m.position(), m.size());
        x >= p.x && y >= p.y && x < p.x + s.width as i32 - 40 && y < p.y + s.height as i32 - 20
    })
}

fn default_overlay_position(w: &tauri::WebviewWindow) -> PhysicalPosition<i32> {
    let Some(m) = w.primary_monitor().ok().flatten() else {
        return PhysicalPosition::new(40, 40);
    };
    let scale = m.scale_factor();
    let width = (OVERLAY_SIZE.0 * scale) as i32;
    let margin = (24.0 * scale) as i32;
    PhysicalPosition::new(
        m.position().x + m.size().width as i32 - width - margin,
        m.position().y + (96.0 * scale) as i32,
    )
}

/// The overlay folds to its 32 px title bar and back.
#[tauri::command]
fn overlay_collapse(handle: AppHandle, collapsed: bool) -> CmdResult<()> {
    if let Some(w) = handle.get_webview_window(OVERLAY) {
        let h = if collapsed {
            OVERLAY_BAR
        } else {
            OVERLAY_SIZE.1
        };
        w.set_size(LogicalSize::new(OVERLAY_SIZE.0, h))
            .map_err(err)?;
    }
    Ok(())
}

#[tauri::command]
fn export_csv(app: State<'_, App>, path: String, query: StatsQuery) -> CmdResult<usize> {
    let storage = app.storage();
    let mut filter = FishingFilter {
        account_key: Some(DEFAULT_ACCOUNT.to_owned()),
        session_id: query.session_id,
        from_ms: query.from,
        to_ms: query.to,
    };
    if let Some(id) = query.manual_id
        && let Some(m) = storage.manual_session(id).map_err(err)?
    {
        filter = m.filter();
    }
    let mut file = std::io::BufWriter::new(std::fs::File::create(&path).map_err(err)?);
    storage.export_catches_csv(&filter, &mut file).map_err(err)
}

fn status_dto(status: &LiveStatus, uid: Option<String>) -> StatusDto {
    let base = StatusDto {
        uid,
        ..StatusDto::default()
    };
    match status {
        LiveStatus::Starting => StatusDto {
            state: "starting",
            ..base
        },
        LiveStatus::NoGame => StatusDto {
            state: "no_game",
            ..base
        },
        LiveStatus::Minimized => StatusDto {
            state: "minimized",
            ..base
        },
        LiveStatus::Watching {
            foreground,
            windowed,
            width,
            height,
        } => StatusDto {
            state: "watching",
            foreground: *foreground,
            windowed: *windowed,
            width: *width,
            height: *height,
            ..base
        },
        LiveStatus::Error(message) => StatusDto {
            state: "error",
            message: Some(message.clone()),
            ..base
        },
    }
}

fn on_live(handle: &AppHandle, event: LiveEvent) {
    let app = handle.state::<App>();
    match event {
        LiveEvent::Status(s) => {
            let mut current = app.status.lock().expect("status lock");
            *current = status_dto(&s, current.uid.clone());
            let _ = handle.emit("live://status", current.clone());
        }
        LiveEvent::Uid(uid) => {
            let mut current = app.status.lock().expect("status lock");
            current.uid = Some(uid);
            let _ = handle.emit("live://status", current.clone());
        }
        LiveEvent::Catch(c) => {
            let _ = handle.emit(
                "live://catch",
                CatchEvent {
                    id: c.event_id,
                    item_id: c.item_id,
                    name: c.name_vi,
                    quality: views::quality(c.rarity),
                    at: c.captured_at,
                    foreground: c.foreground,
                },
            );
        }
    }
}

/// Argument the Windows startup entry passes, so the app starts in the tray only.
const HIDDEN_ARG: &str = "--hidden";

/// Shows the main window, creating it first when it is closed. Closing the
/// window destroys its WebView, so the tray app keeps only the Rust side in memory.
fn show_main(handle: &AppHandle) {
    let window = match handle.get_webview_window("main") {
        Some(window) => window,
        None => {
            let Some(config) = handle
                .config()
                .app
                .windows
                .iter()
                .find(|w| w.label == "main")
            else {
                return;
            };
            match WebviewWindowBuilder::from_config(handle, config).and_then(|b| b.build()) {
                Ok(window) => window,
                Err(e) => {
                    eprintln!("could not open the main window: {e}");
                    return;
                }
            }
        }
    };
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

/// Whether the app starts with Windows, in the tray.
#[tauri::command]
fn autostart_enabled(handle: AppHandle) -> CmdResult<bool> {
    handle.autolaunch().is_enabled().map_err(err)
}

#[tauri::command]
fn autostart_set(handle: AppHandle, enabled: bool) -> CmdResult<()> {
    let launcher = handle.autolaunch();
    let result = if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    };
    result.map_err(|e| format!("không đổi được cài đặt khởi động cùng Windows ({e})"))
}

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Mở PetitLens", true, None::<&str>)?;
    let overlay =
        CheckMenuItem::with_id(app, "overlay", "Mini Overlay", true, false, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Thoát", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &overlay, &sep, &quit])?;
    app.manage(OverlayMenu(overlay));
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("PetitLens")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|handle, event| match event.id.as_ref() {
            "open" => show_main(handle),
            "overlay" => {
                let on = handle.get_webview_window(OVERLAY).is_none();
                let _ = set_overlay(handle, on);
            }
            "quit" => handle.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// Carries data over from before the app was named PetitLens: the old data folder
/// (`com.pettracker.app`) and database name (`tracker.db`). Runs before Tauri starts,
/// because the WebView creates the new folder as soon as a window opens. Best effort;
/// a failure leaves the old files where they are and the app starts with an empty database.
fn move_old_data() {
    let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
        return;
    };
    let data_dir = local.join("com.petitlens.app");
    let old = local.join("com.pettracker.app");
    if old.is_dir() && !data_dir.exists() {
        let _ = std::fs::rename(&old, &data_dir);
    }
    if data_dir.join("petitlens.db").exists() {
        return;
    }
    for ext in ["", "-wal", "-shm"] {
        let from = data_dir.join(format!("tracker.db{ext}"));
        if from.exists() {
            let _ = std::fs::rename(from, data_dir.join(format!("petitlens.db{ext}")));
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    move_old_data();
    tauri::Builder::default()
        // Must come first: a second launch only brings the running app forward.
        .plugin(tauri_plugin_single_instance::init(|handle, _args, _cwd| {
            show_main(handle);
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .app_name("PetitLens")
                .arg(HIDDEN_ARG)
                .build(),
        )
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(PendingUpdate::default())
        .setup(|app| {
            let data_dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let catalog = app
                .path()
                .resolve("resources/catalog.json", BaseDirectory::Resource)?;
            let tessdata = app
                .path()
                .resolve("resources/tessdata", BaseDirectory::Resource)?;
            let (storage, _) =
                petitlens_app::open_storage(&data_dir.join("petitlens.db"), &catalog)?;
            let uid = storage
                .setting(LAST_UID_KEY)?
                .and_then(|v| v.as_str().map(str::to_owned));
            let storage = Arc::new(Mutex::new(storage));
            let utc_offset = petitlens_app::local_utc_offset_secs();
            let pack = app
                .path()
                .resolve("resources/assets-pack.json", BaseDirectory::Resource)
                .ok()
                .and_then(|p| AssetPack::load(&p).ok());
            let images = match &pack {
                Some(pack) => ImagesDto {
                    state: if pack.is_installed(&data_dir) {
                        "ready"
                    } else {
                        "missing"
                    },
                    size: pack.size,
                    version: pack.pack_version,
                    ..ImagesDto::default()
                },
                None => ImagesDto {
                    state: "unavailable",
                    ..ImagesDto::default()
                },
            };
            let needs_download = images.state == "missing";
            app.manage(App {
                storage: storage.clone(),
                status: Mutex::new(status_dto(&LiveStatus::Starting, uid)),
                utc_offset,
                _live: Mutex::new(None),
                data_dir: data_dir.clone(),
                pack: pack.clone(),
                images: Mutex::new(images),
            });
            if needs_download {
                start_image_download(app.handle());
            }
            let handle = app.handle().clone();
            let live = Live::start(
                LiveConfig {
                    storage,
                    tessdata,
                    exe: GAME_EXE.to_owned(),
                    utc_offset_secs: utc_offset,
                },
                move |event| on_live(&handle, event),
            );
            *app.state::<App>()._live.lock().expect("live lock") = Some(live);
            setup_tray(app)?;
            if !std::env::args().any(|a| a == HIDDEN_ARG) {
                show_main(app.handle());
            }
            Ok(())
        })
        .register_uri_scheme_protocol("petimg", |ctx, request| {
            serve_image(ctx.app_handle(), request.uri().path())
        })
        .invoke_handler(tauri::generate_handler![
            delete_catch,
            delete_auto_session,
            delete_manual,
            delete_all_fishing,
            update_check,
            update_install,
            images_status,
            autostart_enabled,
            autostart_set,
            images_download,
            overlay_visible,
            overlay_set,
            overlay_collapse,
            status,
            today_view,
            stats_view,
            manual_list,
            manual_detail,
            manual_start,
            manual_stop,
            auto_sessions,
            price_mode,
            set_price_mode,
            export_csv,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|handle, event| {
            // Closing the last window keeps the app in the tray; only Thoát
            // (which exits with a code) ends it.
            if let tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } = &event
            {
                api.prevent_exit();
            }
            if let tauri::RunEvent::Exit = event {
                // Stop the live loop before the process ends.
                if let Some(live) = handle
                    .state::<App>()
                    ._live
                    .lock()
                    .expect("live lock")
                    .take()
                {
                    live.stop();
                }
            }
        });
}
