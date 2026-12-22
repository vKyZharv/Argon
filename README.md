# Argon

![Argon banner](static/banner.png)

Argon is a desktop download manager built with Tauri v2, Svelte 5, and `aria2c`. It provides a straightforward interface for managing HTTP/HTTPS downloads, BitTorrent and magnet links, queues, history, and `aria2c` settings without relying on the command line.

## Features

- **Master-detail interface**: A slim unified command bar (without redundant title text), a filter sidebar (**All**, **Downloading**, **Waiting**, **Completed**, **Torrents**) with a live **Global Throughput** sparkline graph, stacked two-line task rows with progress bars, and an elevated right-side detail card showing a circular progress ring, transfer stats, save path, file list, and quick actions.
- **BitTorrent and magnet support**: Runs `aria2c` with DHT, PEX, and `--bt-save-metadata` enabled. Drag and drop `.torrent` files in the New Task modal to inspect contents via a custom Rust bencode parser and choose which files to download before queuing.
- **Clean magnet metadata handling**: Temporary `[METADATA]` stub tasks that spawn follow-up downloads (`followedBy`) are filtered out of history, cleared from `aria2c` stopped memory, and suppressed from duplicate notifications.
- **Batch downloading**: Paste multiple URLs or magnet links (one per line) in the New Task modal, with optional custom save directories and single-file renaming (automatically disabled for batch, magnet, or `.torrent` tasks).
- **Download controls and keyboard shortcuts**: Pause, resume, stop/remove, pause all, resume all, and re-download entries directly from history. Supports `Ctrl+K` (search), `Ctrl+N` (new task), and `Escape` (close modals or the detail card).
- **Resume with a new link**: Replace expired or broken download links on incomplete tasks in place using existing `.aria2` control files.
- **Session and history persistence**: Unfinished tasks are saved via `aria2.session` across restarts. Finished and failed tasks are archived locally in `history.json` (up to 500 entries).
- **System tray and notifications**: Closing the window minimizes Argon to the system tray instead of stopping active transfers. Single-instance handling focuses the running window on relaunch, and background polling triggers native OS notifications when downloads finish or fail.
- **Browser extension integration**: Generates a 32-character RPC secret on first launch, enables CORS (`--rpc-allow-origin-all`) on localhost, and exposes copyable RPC URL and secret controls (with show/hide and regenerate) in Settings for extensions like Aria2 Explorer.
- **Native file actions**: Open downloaded files or reveal them in your file manager directly from task rows or the detail card.
- **Live settings**: Change the default download location, max concurrent downloads, connections per server, file splits, and global speed limits from Settings. Changes apply immediately via `aria2.changeGlobalOption` (RPC changes require a restart).
- **Bundled `aria2c` sidecar**: Runs a bundled `aria2c` binary managed by the app, with automatic fallback to a system-installed `aria2c` if the sidecar is not present.
- **Custom TOML themes**: Uses a 10-key dark palette (`bg`, `surface`, `card`, `border`, `text`, `muted`, `accent`, `success`, `warning`, `danger`) with CSS `color-mix()` translucent tints. Switch between bundled themes or drop custom `.toml` files into the themes directory.
- **Live status bar**: Displays RPC connection status, total download count, and live download/upload speeds.

## Stack

- **Backend**: Rust, Tauri v2 (`tray-icon`), `reqwest`, `uuid`, `tauri-plugin-shell`, `tauri-plugin-opener`, `tauri-plugin-notification`, `tauri-plugin-single-instance`, custom Rust bencode parser
- **Frontend**: Svelte 5, TypeScript, Vite (modular components under `src/lib/`)
- **Download engine**: `aria2c` over JSON-RPC

## Configuration and Themes

On first launch, Argon creates its configuration directory at `~/.config/argon/`:

```text
~/.config/argon/
├── config.toml       # Download limits, paths, active theme, and RPC settings
├── history.json      # Permanent download history
├── aria2.session     # Saved active/paused queue state
├── aria2.log         # aria2c daemon logs
└── themes/
    └── default.toml  # Default color palette
```

To create a custom theme, copy `default.toml` to a new file (for example `nord.toml` or `lappland.toml`) inside `~/.config/argon/themes/`, edit the 10 hex values, select it in Settings, and save (or click **Reload Theme** after tweaking an active file).

### Browser Extension Setup

While Argon is open or running in the tray, you can hand off browser downloads using an extension such as **Aria2 Explorer**:

1. Open **Settings → RPC Engine** in Argon.
2. Copy the **RPC URL** (default `http://127.0.0.1:6800/jsonrpc`) and **RPC Secret** into the extension's RPC server settings.
3. Enable auto-capture in the extension (and fallback to normal browser downloads when Aria2 is disconnected).

If you regenerate the RPC secret in Argon, save your settings and restart Argon before updating the extension.

## Building from Source

### Prerequisites

- [Rust](https://rustup.rs/) and Cargo
- [Node.js](https://nodejs.org/) and npm
- [Tauri v2 system dependencies](https://v2.tauri.app/start/prerequisites/) for your OS
- `aria2` installed on your machine

*(Linux/GNOME note: displaying the system tray icon on GNOME requires the AppIndicator and KStatusNotifierItem Support extension. KDE, XFCE, and Waybar/Hyprland typically work out of the box.)*

### Setup

1. Clone the repository and install frontend dependencies:

```bash
git clone [https://github.com/KyZhar/argon-gui.git](https://github.com/KyZhar/argon-gui.git)
cd argon-gui
npm install
```

2. Set up the `aria2c` sidecar binary (Linux/macOS):

```bash
mkdir -p src-tauri/binaries
TRIPLE=$(rustc -Vv | grep '^host:' | awk '{print $2}')
cp "$(which aria2c)" "src-tauri/binaries/aria2c-$TRIPLE"
chmod +x "src-tauri/binaries/aria2c-$TRIPLE"
```

*(On Windows, place `aria2c.exe` in `src-tauri/binaries/aria2c-x86_64-pc-windows-msvc.exe`. If you skip this step, Argon falls back to using `aria2c` from your system PATH.)*

3. Run in development mode:

```bash
cargo tauri dev
```

4. Build a production bundle:

```bash
cargo tauri build
```

## Things to Come

- **Extended torrent telemetry**: Expose `uploadLength` (ratio), `infoHash`, per-file progress/skip states, and an individual peer list (`aria2.getPeers`) in the detail card
- **Seeding and upload controls**: Configurable `seed_ratio` and global upload speed limits in Settings (replacing hardcoded `--seed-ratio=0.0`)
- **Magnet file selection**: Pre-fetch magnet metadata (`bt-metadata-only=true`) for per-file checklists and live file toggling on paused torrents
- **Native folder picker**: `tauri-plugin-dialog` browse buttons in Settings and the New Task modal
- **Per-task advanced options**: Custom headers, cookies, proxy, and checksum verification
- **Extra shortcuts and clipboard detection**: `Ctrl+,` for Settings and optional clipboard URL detection
- **Automatic theme reloading**: Watch `~/.config/argon/themes/` for edits without clicking **Reload Theme**
- **Window state persistence**: Remember window size and position across restarts
