mod aria;

use aria::{
    list_themes, load_history, load_or_create_config, load_theme, save_config, save_history,
    AriaClient, Config, Download, DownloadLists, GlobalStat, HistoryEntry, ThemeConfig,
};
use serde::Serialize;
use std::{path::{PathBuf, Path}, sync::Mutex};
use tauri::{Manager, State};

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

impl AppState {
    fn client(&self) -> Result<&AriaClient, String> {
        self.client.as_ref().map_err(|e| e.clone())
    }

    fn record_stopped(&self, stopped: &[Download]) {
        if stopped.is_empty() {
            return;
        }
        let mut history = self.history.lock().unwrap();
        let mut changed = false;

        for dl in stopped {
            let entry = HistoryEntry::from_download(dl);
            if let Some(existing) = history.iter_mut().find(|h| h.gid == entry.gid) {
                if existing.status != entry.status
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
                }
            } else {
                history.insert(0, entry);
                changed = true;
            }
        }

        if changed {
            history.truncate(500); // keep the latest 500 downloads
            let _ = save_history(&self.config_dir, &history);
        }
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
    let config_path = state.config_dir.join("config.toml").to_string_lossy().into_owned();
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
async fn get_downloads(state: State<'_, AppState>) -> Result<DownloadLists, String> {
    let lists = state.client()?.get_all_downloads().await?;
    state.record_stopped(&lists.stopped);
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_shell::init())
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
            Ok(())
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
            if let tauri::RunEvent::Exit = event {
                if let Ok(client) = app.state::<AppState>().client() {
                    client.kill_sidecar();
                }
            }
        });
}
