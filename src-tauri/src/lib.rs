mod aria;

use aria::{
    AriaClient, Config, Download, DownloadLists, GlobalStat, HistoryEntry, ThemeConfig,
    list_themes, load_history, load_or_create_config, load_theme, save_config, save_history,
};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{
    AppHandle, Manager, State, WindowEvent,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_notification::NotificationExt;

struct AppState {
    client: Result<AriaClient, String>,
    config_dir: PathBuf,
    default_download_dir: PathBuf,
    history: Mutex<Vec<HistoryEntry>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsPayload {
    config: Config,
    themes: Vec<String>,
    config_path: String,
}

fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

fn notify_finished(app: &AppHandle, finished: Vec<HistoryEntry>) {
    for entry in finished {
        let (title, body) = match entry.status.as_str() {
            "complete" => ("Download complete", entry.name),
            "error" => (
                "Download failed",
                if entry.error_message.is_empty() {
                    entry.name
                } else {
                    format!("{} — {}", entry.name, entry.error_message)
                },
            ),
            _ => continue,
        };
        let _ = app.notification().builder().title(title).body(body).show();
    }
}

async fn process_stopped(
    app: &AppHandle,
    state: &AppState,
    client: &AriaClient,
    lists: &mut DownloadLists,
) {
    let mut metadata_gids = Vec::new();
    lists.stopped.retain(|dl| {
        if dl.is_magnet_metadata() {
            metadata_gids.push(dl.gid.clone());
            false
        } else {
            true
        }
    });

    for gid in metadata_gids {
        let _ = client.remove_stopped(&gid).await;
    }

    let finished = state.record_stopped(&lists.stopped);
    notify_finished(app, finished);
}

impl AppState {
    fn client(&self) -> Result<&AriaClient, String> {
        self.client.as_ref().map_err(|e| e.clone())
    }
    fn record_stopped(&self, stopped: &[Download]) -> Vec<HistoryEntry> {
        if stopped.is_empty() {
            return Vec::new();
        }
        let mut history = self.history.lock().unwrap();
        let mut changed = false;
        let mut newly_finished = Vec::new();

        for dl in stopped {
            if dl.is_magnet_metadata() {
                continue;
            }
            let entry = HistoryEntry::from_download(dl);
            if let Some(existing) = history.iter_mut().find(|h| h.gid == entry.gid) {
                let status_changed = existing.status != entry.status;
                if status_changed
                    || existing.completed_length != entry.completed_length
                    || (existing.path.is_empty() && !entry.path.is_empty())
                {
                    existing.name = entry.name;
                    existing.path = entry.path;
                    if existing.url.is_empty() {
                        existing.url = entry.url;
                    }
                    existing.status = entry.status;
                    existing.total_length = entry.total_length;
                    existing.completed_length = entry.completed_length;
                    existing.error_message = entry.error_message;
                    changed = true;

                    if status_changed && matches!(existing.status.as_str(), "complete" | "error") {
                        newly_finished.push(existing.clone());
                    }
                }
            } else {
                if matches!(entry.status.as_str(), "complete" | "error") {
                    newly_finished.push(entry.clone());
                }
                history.insert(0, entry);
                changed = true;
            }
        }

        if changed {
            history.truncate(500);
            let _ = save_history(&self.config_dir, &history);
        }
        newly_finished
    }
}

#[tauri::command]
fn check_engine(state: State<'_, AppState>) -> Result<(), String> {
    state.client().map(|_| ())
}

#[tauri::command]
fn reveal_in_folder(path: String) -> Result<(), String> {
    let target = Path::new(&path);
    if target.exists() {
        tauri_plugin_opener::reveal_item_in_dir(target).map_err(|e| e.to_string())
    } else if let Some(parent) = target.parent().filter(|p| p.exists()) {
        // Fallback if the file was moved/deleted after downloading
        tauri_plugin_opener::open_path(parent, None::<&str>).map_err(|e| e.to_string())
    } else {
        Err("File or folder no longer exists on disk.".into())
    }
}

#[tauri::command]
async fn resume_with_new_url(
    new_url: String,
    existing_file_path: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let trimmed = new_url.trim();
    if trimmed.is_empty() {
        return Err("New URL cannot be empty".into());
    }
    state
        .client()?
        .resume_with_new_url(trimmed, &existing_file_path)
        .await
}

#[tauri::command]
fn open_file(path: String) -> Result<(), String> {
    let target = Path::new(&path);
    if !target.exists() {
        return Err("File no longer exists on disk.".into());
    }
    tauri_plugin_opener::open_path(target, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_theme(state: State<'_, AppState>) -> ThemeConfig {
    let cfg = load_or_create_config(&state.config_dir, state.default_download_dir.clone());
    load_theme(&state.config_dir, &cfg.theme)
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> SettingsPayload {
    let config = load_or_create_config(&state.config_dir, state.default_download_dir.clone());
    let themes = list_themes(&state.config_dir);
    let config_path = state
        .config_dir
        .join("config.toml")
        .to_string_lossy()
        .into_owned();
    SettingsPayload {
        config,
        themes,
        config_path,
    }
}

#[tauri::command]
async fn save_settings(mut config: Config, state: State<'_, AppState>) -> Result<(), String> {
    config.max_concurrent_downloads = config.max_concurrent_downloads.clamp(1, 16);
    config.max_connections = config.max_connections.clamp(1, 16);
    config.splits = config.splits.clamp(1, 16);
    if config.max_download_limit.trim().is_empty() {
        config.max_download_limit = "0".into();
    }

    save_config(&state.config_dir, &config)?;

    if let Ok(client) = state.client() {
        client.apply_live_config(config).await?;
    }
    Ok(())
}

#[tauri::command]
fn get_history(state: State<'_, AppState>) -> Vec<HistoryEntry> {
    state.history.lock().unwrap().clone()
}

#[tauri::command]
async fn delete_history_item(gid: String, state: State<'_, AppState>) -> Result<(), String> {
    {
        let mut history = state.history.lock().unwrap();
        history.retain(|h| h.gid != gid);
        save_history(&state.config_dir, &history)?;
    }
    // Also remove from aria2c's session memory so the next poll doesn't re-add it
    if let Ok(client) = state.client() {
        let _ = client.remove_stopped(&gid).await;
    }
    Ok(())
}

#[tauri::command]
async fn clear_history(state: State<'_, AppState>) -> Result<(), String> {
    {
        let mut history = state.history.lock().unwrap();
        history.clear();
        save_history(&state.config_dir, &history)?;
    }
    if let Ok(client) = state.client() {
        let _ = client.purge_stopped().await;
    }
    Ok(())
}

#[tauri::command]
async fn add_download(
    url: String,
    custom_dir: Option<String>,
    file_name: Option<String>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err("URL cannot be empty".into());
    }
    state
        .client()?
        .add_download(trimmed, custom_dir, file_name)
        .await
}

#[tauri::command]
async fn get_downloads(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<DownloadLists, String> {
    let client = state.client()?;

    let mut lists = client.get_all_downloads().await?;
    process_stopped(&app, &state, client, &mut lists).await;
    Ok(lists)
}

#[tauri::command]
async fn get_global_stat(state: State<'_, AppState>) -> Result<GlobalStat, String> {
    state.client()?.get_global_stat().await
}

#[tauri::command]
async fn pause_download(gid: String, state: State<'_, AppState>) -> Result<(), String> {
    state.client()?.pause(&gid).await
}

#[tauri::command]
async fn resume_download(gid: String, state: State<'_, AppState>) -> Result<(), String> {
    state.client()?.resume(&gid).await
}

#[tauri::command]
async fn stop_download(gid: String, state: State<'_, AppState>) -> Result<(), String> {
    state.client()?.stop(&gid).await
}

#[tauri::command]
async fn pause_all(state: State<'_, AppState>) -> Result<(), String> {
    state.client()?.pause_all().await
}

#[tauri::command]
async fn resume_all(state: State<'_, AppState>) -> Result<(), String> {
    state.client()?.resume_all().await
}

#[tauri::command]
fn inspect_torrent(bytes: Vec<u8>) -> Result<aria::TorrentPreview, String> {
    if bytes.is_empty() {
        return Err("Torrent file is empty".into());
    }
    aria::inspect_torrent(&bytes)
}

#[tauri::command]
async fn add_torrent(
    bytes: Vec<u8>,
    custom_dir: Option<String>,
    select_files: Option<Vec<usize>>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    if bytes.is_empty() {
        return Err("Torrent file is empty".into());
    }
    if matches!(select_files.as_deref(), Some([])) {
        return Err("Select at least one file from the torrent".into());
    }
    state
        .client()?
        .add_torrent(&bytes, custom_dir.as_deref(), select_files.as_deref())
        .await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Keep single-instance first so relaunching focuses the hidden window
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let config_dir = app
                .path()
                .config_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join("argon");

            let default_download_dir = app
                .path()
                .download_dir()
                .unwrap_or_else(|_| PathBuf::from("./downloads"));

            let config = load_or_create_config(&config_dir, default_download_dir.clone());
            let history = load_history(&config_dir);
            let client = AriaClient::new(app.handle(), config, &config_dir);

            app.manage(AppState {
                client,
                config_dir,
                default_download_dir,
                history: Mutex::new(history),
            });

            // Build system tray menu
            let show_i = MenuItem::with_id(app, "show", "Show Argon", true, None::<&str>)?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let pause_i = MenuItem::with_id(app, "pause_all", "Pause All", true, None::<&str>)?;
            let resume_i = MenuItem::with_id(app, "resume_all", "Resume All", true, None::<&str>)?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit Argon", true, None::<&str>)?;
            let menu =
                Menu::with_items(app, &[&show_i, &sep1, &pause_i, &resume_i, &sep2, &quit_i])?;

            let tray = TrayIconBuilder::new()
                .tooltip("Argon")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main_window(app),
                    "pause_all" => {
                        let handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            if let Ok(c) = handle.state::<AppState>().client() {
                                let _ = c.pause_all().await;
                            }
                        });
                    }
                    "resume_all" => {
                        let handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            if let Ok(c) = handle.state::<AppState>().client() {
                                let _ = c.resume_all().await;
                            }
                        });
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });

            let tray_icon =
                tauri::image::Image::from_bytes(include_bytes!("../../static/tray.png"))?;
            tray.icon(tray_icon).build(app)?;

            let bg_handle = app.handle().clone();
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    let visible = bg_handle
                        .get_webview_window("main")
                        .and_then(|w| w.is_visible().ok())
                        .unwrap_or(true);
                    if visible {
                        continue;
                    }
                    let state = bg_handle.state::<AppState>();
                    if let Ok(client) = state.client()
                        && let Ok(mut lists) =
                            tauri::async_runtime::block_on(client.get_all_downloads())
                    {
                        tauri::async_runtime::block_on(process_stopped(
                            &bg_handle, &state, client, &mut lists,
                        ));
                    }
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            reveal_in_folder,
            open_file,
            check_engine,
            get_theme,
            get_settings,
            save_settings,
            get_history,
            delete_history_item,
            clear_history,
            add_download,
            add_torrent,
            inspect_torrent,
            resume_with_new_url,
            get_downloads,
            get_global_stat,
            pause_download,
            resume_download,
            stop_download,
            pause_all,
            resume_all,
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event
                && let Ok(client) = app.state::<AppState>().client()
            {
                client.kill_sidecar();
            }
        });
}
