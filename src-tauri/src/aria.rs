use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::ErrorKind,
    net::TcpStream,
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, RwLock},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::AppHandle;
use tauri_plugin_shell::{ShellExt, process::CommandChild};
use uuid::Uuid;

// --- Config & Themes ---

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BitTorrentInfo {
    #[serde(default)]
    pub name: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TorrentFileEntry {
    pub index: usize, // 1-based for aria2 select-file
    pub path: String,
    pub length: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TorrentPreview {
    pub name: String,
    pub total_length: u64,
    pub files: Vec<TorrentFileEntry>,
}

enum BVal {
    Int(i64),
    Bytes(Vec<u8>),
    List(Vec<BVal>),
    Dict(BTreeMap<Vec<u8>, BVal>),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BitTorrentMeta {
    #[serde(default)]
    pub info: Option<BitTorrentInfo>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(default)]
pub struct Config {
    pub download_directory: String,
    pub max_concurrent_downloads: u8,
    pub max_connections: u8,
    pub splits: u8,
    pub max_download_limit: String, // "0" = unlimited, e.g. "2M", "500K"
    pub theme: String,
    pub rpc: RpcConfig,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(default)]
pub struct RpcConfig {
    pub host: String,
    pub port: u16,
    pub secret: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(default)]
pub struct ThemeConfig {
    pub bg: String,
    pub surface: String,
    pub card: String,
    pub border: String,
    pub text: String,
    pub muted: String,
    pub accent: String,
    pub success: String,
    pub warning: String,
    pub danger: String,
}

impl Config {
    pub fn with_default_dir(download_dir: PathBuf) -> Self {
        Self {
            download_directory: download_dir.to_string_lossy().into_owned(),
            max_concurrent_downloads: 5,
            max_connections: 4,
            splits: 4,
            max_download_limit: "0".into(),
            theme: "default".into(),
            rpc: RpcConfig::default(),
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::with_default_dir(PathBuf::from("./downloads"))
    }
}

impl Default for RpcConfig {
    fn default() -> Self {
        Self {
            host: "http://127.0.0.1".into(),
            port: 6800,
            secret: Some(Uuid::new_v4().simple().to_string()),
        }
    }
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            bg: "#14100c".into(),
            surface: "#1c1611".into(),
            card: "#241c15".into(),
            border: "#362a1e".into(),
            text: "#f4ebd9".into(),
            muted: "#a8977e".into(),
            accent: "#f2b729".into(),
            success: "#52c47a".into(),
            warning: "#f97316".into(),
            danger: "#ef5350".into(),
        }
    }
}

fn parse_bencode(data: &[u8], pos: &mut usize) -> Result<BVal, String> {
    let &b = data.get(*pos).ok_or("Unexpected end of torrent data")?;
    match b {
        b'i' => {
            *pos += 1;
            let end = data[*pos..]
                .iter()
                .position(|&c| c == b'e')
                .ok_or("Unterminated bencode integer")?;
            let s = std::str::from_utf8(&data[*pos..*pos + end])
                .map_err(|_| "Invalid integer encoding")?;
            let val = s.parse::<i64>().map_err(|_| "Invalid bencode integer")?;
            *pos += end + 1;
            Ok(BVal::Int(val))
        }
        b'l' => {
            *pos += 1;
            let mut items = Vec::new();
            while *pos < data.len() && data[*pos] != b'e' {
                items.push(parse_bencode(data, pos)?);
            }
            if data.get(*pos) != Some(&b'e') {
                return Err("Unterminated bencode list".into());
            }
            *pos += 1;
            Ok(BVal::List(items))
        }
        b'd' => {
            *pos += 1;
            let mut map = BTreeMap::new();
            while *pos < data.len() && data[*pos] != b'e' {
                let key = match parse_bencode(data, pos)? {
                    BVal::Bytes(k) => k,
                    _ => return Err("Dictionary key must be bytes".into()),
                };
                let val = parse_bencode(data, pos)?;
                map.insert(key, val);
            }
            if data.get(*pos) != Some(&b'e') {
                return Err("Unterminated bencode dict".into());
            }
            *pos += 1;
            Ok(BVal::Dict(map))
        }
        b'0'..=b'9' => {
            let colon = data[*pos..]
                .iter()
                .position(|&c| c == b':')
                .ok_or("Missing colon in bencode string")?;
            let len_str = std::str::from_utf8(&data[*pos..*pos + colon])
                .map_err(|_| "Invalid string length")?;
            let len = len_str
                .parse::<usize>()
                .map_err(|_| "Invalid bencode string length")?;
            let start = *pos + colon + 1;
            let end = start.checked_add(len).ok_or("String length overflow")?;
            if end > data.len() {
                return Err("Unexpected EOF in bencode string".into());
            }
            *pos = end;
            Ok(BVal::Bytes(data[start..end].to_vec()))
        }
        _ => Err(format!("Invalid bencode token at byte {pos}")),
    }
}

pub fn inspect_torrent(bytes: &[u8]) -> Result<TorrentPreview, String> {
    let mut pos = 0;
    let root = parse_bencode(bytes, &mut pos)?;
    let root_dict = match root {
        BVal::Dict(d) => d,
        _ => return Err("Invalid torrent: root is not a dictionary".into()),
    };
    let info = match root_dict.get(b"info".as_slice()) {
        Some(BVal::Dict(d)) => d,
        _ => return Err("Invalid torrent: missing info dictionary".into()),
    };

    let get_str = |map: &BTreeMap<Vec<u8>, BVal>, utf8: &[u8], raw: &[u8]| {
        map.get(utf8)
            .or_else(|| map.get(raw))
            .and_then(|v| match v {
                BVal::Bytes(b) => Some(String::from_utf8_lossy(b).into_owned()),
                _ => None,
            })
    };

    let name = get_str(info, b"name.utf-8", b"name")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unnamed torrent".into());

    let mut files = Vec::new();
    let mut total_length: u64 = 0;

    if let Some(BVal::List(entries)) = info.get(b"files".as_slice()) {
        for (idx, entry) in entries.iter().enumerate() {
            let dict = match entry {
                BVal::Dict(d) => d,
                _ => continue,
            };
            let length = match dict.get(b"length".as_slice()) {
                Some(BVal::Int(n)) if *n >= 0 => *n as u64,
                _ => 0,
            };
            let parts = dict
                .get(b"path.utf-8".as_slice())
                .or_else(|| dict.get(b"path".as_slice()))
                .and_then(|v| match v {
                    BVal::List(l) => Some(
                        l.iter()
                            .filter_map(|p| match p {
                                BVal::Bytes(b) => Some(String::from_utf8_lossy(b).into_owned()),
                                _ => None,
                            })
                            .collect::<Vec<_>>(),
                    ),
                    _ => None,
                })
                .unwrap_or_default();

            let path = if parts.is_empty() {
                format!("file_{}", idx + 1)
            } else {
                parts.join("/")
            };

            total_length = total_length.saturating_add(length);
            files.push(TorrentFileEntry {
                index: idx + 1,
                path,
                length,
            });
        }
    } else if let Some(BVal::Int(len)) = info.get(b"length".as_slice()) {
        let length = (*len).max(0) as u64;
        total_length = length;
        files.push(TorrentFileEntry {
            index: 1,
            path: name.clone(),
            length,
        });
    }

    if files.is_empty() {
        return Err("Torrent contains no downloadable files".into());
    }

    Ok(TorrentPreview {
        name,
        total_length,
        files,
    })
}

pub fn expand_dir(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("~/")
        && let Ok(home) = std::env::var("HOME")
    {
        return PathBuf::from(home).join(rest);
    }
    let p = PathBuf::from(trimmed);
    if p.is_absolute() {
        p
    } else {
        std::env::current_dir().unwrap_or_default().join(p)
    }
}

pub fn load_or_create_config(config_dir: &Path, default_download_dir: PathBuf) -> Config {
    let config_path = config_dir.join("config.toml");
    let themes_dir = config_dir.join("themes");
    let default_theme_path = themes_dir.join("default.toml");

    if !default_theme_path.exists() {
        let _ = fs::create_dir_all(&themes_dir);
        if let Ok(raw) = toml::to_string_pretty(&ThemeConfig::default()) {
            let _ = fs::write(&default_theme_path, raw);
        }
    }

    if let Ok(raw) = fs::read_to_string(&config_path)
        && let Ok(cfg) = toml::from_str(&raw)
    {
        return cfg;
    }

    let cfg = Config::with_default_dir(default_download_dir);
    let _ = save_config(config_dir, &cfg);
    cfg
}

pub fn save_config(config_dir: &Path, cfg: &Config) -> Result<(), String> {
    fs::create_dir_all(config_dir).map_err(|e| format!("Failed to create config dir: {e}"))?;
    let serialized =
        toml::to_string_pretty(cfg).map_err(|e| format!("Failed to serialize config: {e}"))?;
    fs::write(config_dir.join("config.toml"), serialized)
        .map_err(|e| format!("Failed to write config.toml: {e}"))
}

pub fn load_theme(config_dir: &Path, theme_name: &str) -> ThemeConfig {
    let path = config_dir.join("themes").join(format!("{theme_name}.toml"));
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| toml::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn list_themes(config_dir: &Path) -> Vec<String> {
    let mut names = Vec::new();
    if let Ok(entries) = fs::read_dir(config_dir.join("themes")) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("toml")
                && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
            {
                names.push(stem.to_string());
            }
        }
    }
    if names.is_empty() {
        names.push("default".into());
    }
    names.sort();
    names
}

// --- Permanent History ---

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub gid: String,
    pub name: String,
    pub path: String,
    pub url: String,
    pub status: String,
    pub total_length: String,
    pub completed_length: String,
    pub error_message: String,
    pub finished_at: u64,
}

impl HistoryEntry {
    pub fn from_download(d: &Download) -> Self {
        let file = d.files.first();
        let path = file.map(|f| f.path.clone()).unwrap_or_default();
        let url = file
            .and_then(|f| f.uris.first())
            .map(|u| u.uri.clone())
            .unwrap_or_default();
        let _name = Path::new(&path)
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| !n.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("Task {}", &d.gid[..d.gid.len().min(8)]));

        let finished_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|dur| dur.as_secs())
            .unwrap_or(0);

        let name = d
            .bittorrent
            .as_ref()
            .and_then(|bt| bt.info.as_ref())
            .map(|i| i.name.as_str())
            .filter(|n| !n.is_empty())
            .map(String::from)
            .or_else(|| {
                Path::new(&path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .filter(|n| !n.is_empty())
                    .map(String::from)
            })
            .unwrap_or_else(|| format!("Task {}", &d.gid[..d.gid.len().min(8)]));

        Self {
            gid: d.gid.clone(),
            name,
            path,
            url,
            status: d.status.clone(),
            total_length: d.total_length.clone(),
            completed_length: d.completed_length.clone(),
            error_message: d.error_message.clone(),
            finished_at,
        }
    }
}

pub fn load_history(config_dir: &Path) -> Vec<HistoryEntry> {
    fs::read_to_string(config_dir.join("history.json"))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_history(config_dir: &Path, items: &[HistoryEntry]) -> Result<(), String> {
    fs::create_dir_all(config_dir).map_err(|e| e.to_string())?;
    let raw = serde_json::to_string_pretty(items).map_err(|e| e.to_string())?;
    fs::write(config_dir.join("history.json"), raw).map_err(|e| e.to_string())
}

// --- RPC Models ---

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct GlobalStat {
    pub download_speed: String,
    pub num_active: String,
    pub num_waiting: String,
    pub num_stopped: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct AriaUri {
    #[serde(default)]
    pub uri: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct AriaFile {
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub uris: Vec<AriaUri>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    pub gid: String,
    pub status: String,
    pub completed_length: String,
    pub total_length: String,
    pub download_speed: String,
    #[serde(default)]
    pub upload_speed: String,
    #[serde(default)]
    pub connections: String,
    #[serde(default)]
    pub num_seeders: String,
    #[serde(default)]
    pub error_message: String,
    #[serde(default)]
    pub files: Vec<AriaFile>,
    #[serde(default)]
    pub followed_by: Vec<String>,
    #[serde(default)]
    pub bittorrent: Option<BitTorrentMeta>,
}
impl Download {
    pub fn is_magnet_metadata(&self) -> bool {
        !self.followed_by.is_empty()
    }
}

#[derive(Serialize, Debug, Clone)]
pub struct DownloadLists {
    pub running: Vec<Download>,
    pub queued: Vec<Download>,
    pub stopped: Vec<Download>,
}

// --- Aria2 Client ---

pub struct AriaClient {
    http: Client,
    config: RwLock<Config>,
    sidecar: Mutex<Option<CommandChild>>,
}

impl AriaClient {
    pub fn new(app: &AppHandle, config: Config, config_dir: &Path) -> Result<Self, String> {
        let sidecar = ensure_daemon(app, &config, config_dir)?;
        Ok(Self {
            http: Client::new(),
            config: RwLock::new(config),
            sidecar: Mutex::new(sidecar),
        })
    }
    pub async fn add_torrent(
        &self,
        torrent_bytes: &[u8],
        custom_dir: Option<&str>,
        select_files: Option<&[usize]>,
    ) -> Result<String, String> {
        let cfg = self.current_config();
        let target = custom_dir
            .filter(|d| !d.trim().is_empty())
            .map(String::from)
            .unwrap_or_else(|| cfg.download_directory.clone());

        let abs_dir = expand_dir(&target);
        fs::create_dir_all(&abs_dir).map_err(|e| e.to_string())?;

        let mut opts = serde_json::Map::new();
        opts.insert("dir".into(), json!(abs_dir.to_string_lossy()));

        if let Some(indices) = select_files.filter(|list| !list.is_empty()) {
            let mut sorted = indices.to_vec();
            sorted.sort_unstable();
            sorted.dedup();
            let spec = sorted
                .iter()
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(",");
            opts.insert("select-file".into(), json!(spec));
        }

        let res = self
            .rpc(
                "aria2.addTorrent",
                vec![
                    json!(BASE64.encode(torrent_bytes)),
                    json!([]),
                    Value::Object(opts),
                ],
            )
            .await?;

        res.as_str()
            .map(String::from)
            .ok_or_else(|| "Unexpected response from aria2.addTorrent".into())
    }

    pub async fn resume_with_new_url(
        &self,
        new_url: &str,
        existing_file_path: &str,
    ) -> Result<String, String> {
        let path = Path::new(existing_file_path);
        let dir = path
            .parent()
            .ok_or("Invalid file path")?
            .to_string_lossy()
            .into_owned();
        let file_name = path
            .file_name()
            .ok_or("Invalid file name")?
            .to_string_lossy()
            .into_owned();

        let cfg = self.current_config();
        let options = json!({
        "dir": dir,
        "out": file_name,
        "continue": "true",
        "auto-file-renaming": "false",
        "max-connection-per-server": cfg.max_connections.to_string(),
        "split": cfg.splits.to_string(),
        });

        let res = self
            .rpc("aria2.addUri", vec![json!([new_url]), options])
            .await?;
        Ok(res.as_str().unwrap_or_default().to_string())
    }

    pub fn kill_sidecar(&self) {
        if let Some(child) = self.sidecar.lock().unwrap().take() {
            let _ = child.kill();
        }
    }

    fn current_config(&self) -> Config {
        self.config.read().unwrap().clone()
    }

    async fn rpc(&self, method: &str, args: Vec<Value>) -> Result<Value, String> {
        let cfg = self.current_config();
        let endpoint = format!("{}:{}/jsonrpc", cfg.rpc.host, cfg.rpc.port);

        let mut params = Vec::new();
        if let Some(secret) = &cfg.rpc.secret
            && !secret.is_empty()
        {
            params.push(json!(format!("token:{secret}")));
        }
        params.extend(args);

        let payload = json!({
            "jsonrpc": "2.0",
            "id": "argon",
            "method": method,
            "params": params,
        });

        let res: Value = self
            .http
            .post(&endpoint)
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("Connection error: {e}"))?
            .json()
            .await
            .map_err(|e| format!("Invalid JSON response: {e}"))?;

        if let Some(err) = res.get("error") {
            return Err(format!("aria2 error: {err}"));
        }
        Ok(res["result"].clone())
    }

    pub async fn apply_live_config(&self, new_cfg: Config) -> Result<(), String> {
        let abs_dir = expand_dir(&new_cfg.download_directory);
        fs::create_dir_all(&abs_dir).map_err(|e| format!("Invalid download directory: {e}"))?;

        let limit = if new_cfg.max_download_limit.trim().is_empty() {
            "0".to_string()
        } else {
            new_cfg.max_download_limit.trim().to_string()
        };

        // Keep existing RPC credentials in memory until restart so the live connection stays valid
        {
            let mut guard = self.config.write().unwrap();
            let active_rpc = guard.rpc.clone();
            *guard = Config {
                rpc: active_rpc,
                ..new_cfg.clone()
            };
        }

        let options = json!({
            "dir": abs_dir.to_string_lossy(),
            "max-concurrent-downloads": new_cfg.max_concurrent_downloads.to_string(),
            "max-overall-download-limit": limit,
        });

        self.rpc("aria2.changeGlobalOption", vec![options]).await?;
        Ok(())
    }

    pub async fn add_download(
        &self,
        url: &str,
        custom_dir: Option<String>,
        file_name: Option<String>,
    ) -> Result<String, String> {
        let cfg = self.current_config();
        let target = custom_dir
            .filter(|d| !d.trim().is_empty())
            .unwrap_or_else(|| cfg.download_directory.clone());

        let abs_dir = expand_dir(&target);
        fs::create_dir_all(&abs_dir).map_err(|e| e.to_string())?;

        let mut options = serde_json::Map::new();
        options.insert("dir".into(), json!(abs_dir.to_string_lossy()));
        options.insert(
            "max-connection-per-server".into(),
            json!(cfg.max_connections.to_string()),
        );
        options.insert("split".into(), json!(cfg.splits.to_string()));

        if let Some(name) = file_name.filter(|n| !n.trim().is_empty()) {
            options.insert("out".into(), json!(name.trim()));
        }

        let res = self
            .rpc("aria2.addUri", vec![json!([url]), Value::Object(options)])
            .await?;
        Ok(res.as_str().unwrap_or_default().to_string())
    }

    pub async fn get_global_stat(&self) -> Result<GlobalStat, String> {
        let res = self.rpc("aria2.getGlobalStat", vec![]).await?;
        serde_json::from_value(res).map_err(|e| e.to_string())
    }

    pub async fn pause_all(&self) -> Result<(), String> {
        self.rpc("aria2.pauseAll", vec![]).await?;
        Ok(())
    }

    pub async fn resume_all(&self) -> Result<(), String> {
        self.rpc("aria2.unpauseAll", vec![]).await?;
        Ok(())
    }

    pub async fn purge_stopped(&self) -> Result<(), String> {
        self.rpc("aria2.purgeDownloadResult", vec![]).await?;
        Ok(())
    }

    async fn fetch_group(&self, method: &str) -> Result<Vec<Download>, String> {
        let keys = json!([
            "gid",
            "status",
            "completedLength",
            "totalLength",
            "downloadSpeed",
            "uploadSpeed",
            "connections",
            "numSeeders",
            "errorMessage",
            "files",
            "followedBy",
            "bittorrent"
        ]);

        let args = if method == "aria2.tellActive" {
            vec![keys]
        } else {
            vec![json!(0), json!(50), keys]
        };

        let res = self.rpc(method, args).await?;
        serde_json::from_value(res).map_err(|e| e.to_string())
    }

    pub async fn get_all_downloads(&self) -> Result<DownloadLists, String> {
        Ok(DownloadLists {
            running: self.fetch_group("aria2.tellActive").await?,
            queued: self.fetch_group("aria2.tellWaiting").await?,
            stopped: self.fetch_group("aria2.tellStopped").await?,
        })
    }

    pub async fn pause(&self, gid: &str) -> Result<(), String> {
        self.rpc("aria2.pause", vec![json!(gid)]).await?;
        Ok(())
    }

    pub async fn resume(&self, gid: &str) -> Result<(), String> {
        self.rpc("aria2.unpause", vec![json!(gid)]).await?;
        Ok(())
    }

    pub async fn stop(&self, gid: &str) -> Result<(), String> {
        self.rpc("aria2.forceRemove", vec![json!(gid)]).await?;
        Ok(())
    }

    pub async fn remove_stopped(&self, gid: &str) -> Result<(), String> {
        self.rpc("aria2.removeDownloadResult", vec![json!(gid)])
            .await?;
        Ok(())
    }
}

// --- Daemon Helpers ---

pub fn check_aria2_installed() -> Result<String, String> {
    match Command::new("aria2c").arg("--version").output() {
        Ok(out) if out.status.success() => {
            let first_line = String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .unwrap_or("aria2c")
                .to_string();
            Ok(first_line)
        }
        Ok(_) => Err("aria2c returned an error when checking version.".into()),
        Err(e) if e.kind() == ErrorKind::NotFound => Err(
            "aria2c is not installed or not in PATH. Install it (e.g. `pacman -S aria2`, `apt install aria2`, or `brew install aria2`)."
                .into(),
        ),
        Err(e) => Err(format!("Failed to check aria2c: {e}")),
    }
}

fn ensure_daemon(
    app: &AppHandle,
    config: &Config,
    config_dir: &Path,
) -> Result<Option<CommandChild>, String> {
    let addr = format!("127.0.0.1:{}", config.rpc.port);
    if TcpStream::connect(&addr).is_ok() {
        return Ok(None);
    }

    let _ = fs::create_dir_all(config_dir);
    let session_path = config_dir.join("aria2.session");
    if !session_path.exists() {
        let _ = fs::write(&session_path, "");
    }
    let log_path = config_dir.join("aria2.log");

    let mut args = vec![
        "--enable-rpc".to_string(),
        format!("--rpc-listen-port={}", config.rpc.port),
        "--disable-ipv6=true".to_string(),
        format!(
            "--max-concurrent-downloads={}",
            config.max_concurrent_downloads.clamp(1, 16)
        ),
        format!(
            "--max-overall-download-limit={}",
            if config.max_download_limit.trim().is_empty() {
                "0"
            } else {
                config.max_download_limit.trim()
            }
        ),
        format!("--input-file={}", session_path.display()),
        format!("--save-session={}", session_path.display()),
        "--save-session-interval=30".to_string(),
        format!("--log={}", log_path.display()),
        "--log-level=warn".to_string(),
    ];
    args.push("--rpc-listen-all=false".into());
    args.push("--rpc-allow-origin-all=true".into());
    args.push("--enable-dht=true".into());
    args.push("--enable-peer-exchange=true".into());
    args.push("--bt-save-metadata=true".into());
    args.push("--bt-load-saved-metadata=true".into());
    args.push("--follow-torrent=true".into());
    args.push("--seed-ratio=0.0".into());

    if let Some(secret) = &config.rpc.secret
        && !secret.is_empty()
    {
        args.push(format!("--rpc-secret={secret}"));
    }

    // Try bundled sidecar first; fall back to system aria2c if unavailable
    let sidecar_child = match app.shell().sidecar("aria2c") {
        Ok(cmd) => {
            let (mut rx, child) = cmd
                .args(&args)
                .spawn()
                .map_err(|e| format!("Failed to spawn bundled aria2c: {e}"))?;

            // Drain stdout/stderr pipe so the sidecar never blocks on full buffers
            tauri::async_runtime::spawn(async move { while rx.recv().await.is_some() {} });
            Some(child)
        }
        Err(_) => {
            check_aria2_installed()?;
            let mut cmd = Command::new("aria2c");
            cmd.args(&args).arg("-D");
            let output = cmd
                .output()
                .map_err(|e| format!("Failed to spawn system aria2c: {e}"))?;
            if !output.status.success() {
                return Err(format!(
                    "aria2c failed: {}",
                    String::from_utf8_lossy(&output.stderr)
                ));
            }
            None
        }
    };

    for _ in 0..20 {
        if TcpStream::connect(&addr).is_ok() {
            return Ok(sidecar_child);
        }
        thread::sleep(Duration::from_millis(100));
    }

    if let Some(child) = sidecar_child {
        let _ = child.kill();
    }
    Err(format!(
        "aria2c started but port never opened. Check {}",
        log_path.display()
    ))
}
