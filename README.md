# Argon

![Argon banner](static/banner.png)

Argon is a desktop download manager built with Tauri v2, Svelte 5, and aria2c. It gives you a straightforward interface for managing HTTP/HTTPS downloads, queues, history, and aria2c settings without relying on the command line.

## Features

- **Task management**: Separate views for active downloads, waiting/paused tasks, and permanent download history.
- **Batch downloading**: Paste multiple URLs (one per line) in the New Task modal, with optional custom save directories and single-file renaming.
- **Download controls**: Pause, resume, stop, pause all, resume all, and re-download entries directly from history.
- **Session and history persistence**: Unfinished tasks are saved via `aria2.session` across restarts. Finished and failed tasks are archived locally in `history.json` (up to 500 entries).
- **Native file actions**: Open downloaded files or reveal them in your file manager # Argon

Argon is a desktop download manager built with Tauri v2, Svelte 5, and aria2c. It gives you a straightforward interface for managing HTTP/HTTPS downloads, queues, history, and aria2c settings without relying on the command line.

## Features

- **Task management**: Unified **All** view alongside dedicated tabs for active downloads, waiting/paused tasks, and permanent download history, with live filtering and expandable task details.
- **Batch downloading**: Paste multiple URLs (one per line) in the New Task modal, with optional custom save directories and single-file renaming.
- **Download controls**: Pause, resume, stop, pause all, resume all, and re-download entries directly from history.
- **Resume with a new link**: Replace expired or broken download links on incomplete tasks in place using existing `.aria2` control files.
- **Session and history persistence**: Unfinished tasks are saved via `aria2.session` across restarts. Finished and failed tasks are archived locally in `history.json` (up to 500 entries).
- **System tray and notifications**: Closing the window minimizes Argon to the system tray instead of killing active transfers. Single-instance handling focuses the running window on relaunch, and background polling triggers native OS notifications when downloads finish or fail.
- **Browser extension integration**: Generates a 32-character RPC secret on first launch, enables CORS (`--rpc-allow-origin-all`) on localhost, and exposes copyable RPC URL and secret controls in Settings for extensions like Aria2 Explorer.
- **Native file actions**: Open downloaded files or reveal them in your file manager directly from the All and History tabs.
- **Live settings**: Change default download location, max concurrent downloads, connections per server, file splits, and global speed limits from the Settings tab. Changes apply immediately via `aria2.changeGlobalOption` (RPC changes require a restart).
- **Bundled aria2c sidecar**: Runs a bundled `aria2c` binary managed by the app, with automatic fallback to a system-installed `aria2c` if the sidecar is not present.
- **Custom TOML themes**: Switch themes from the Settings menu or drop your own `.toml` color files into the themes directory.
- **Live status bar**: Displays RPC connection status, active/waiting counts, and total download speed.

## Stack

- **Backend**: Rust, Tauri v2 (`tray-icon`), `reqwest`, `uuid`, `tauri-plugin-shell`, `tauri-plugin-opener`, `tauri-plugin-notification`, `tauri-plugin-single-instance`
- **Frontend**: Svelte 5, TypeScript, Vite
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

To create a custom theme, copy `default.toml` to a new file (for example `nord.toml`) inside `~/.config/argon/themes/`, edit the hex values, and select it from the Settings tab.

### Browser Extension Setup

While Argon is open or running in the tray, you can hand off browser downloads using an extension such as **Aria2 Explorer**:

1. Open **Settings → RPC Engine** in Argon.
2. Copy the **RPC URL** (default `[http://127.0.0.1:6800/jsonrpc](http://127.0.0.1:6800/jsonrpc)`) and **RPC Secret** into the extension's RPC server settings.
3. Enable auto-capture in the extension (and fallback to normal browser downloads when Aria2 is disconnected).

If you regenerate the RPC secret in Argon, save your settings and restart Argon before updating the extension.

## Building from Source

### Prerequisites

- [Rust](https://rustup.rs/) and Cargo
- [Node.js](https://nodejs.org/) and npm
- [Tauri v2 system dependencies](https://v2.tauri.app/start/prerequisites/) for your OS
- `aria2` installed on your machine

*(Linux/GNOME note: displaying the system tray icon on GNOME requires the AppIndicator and KStatusNotifierItem Support extension. KDE, XFCE, and Waybar/Hyprland work out of the box.)*

### Setup

1. Clone the repository and install frontend dependencies:

```bash
git clone https://github.com/<your-username>/<your-repo>.git
cd <your-repo>
npm install
```

2. Set up the `aria2c` sidecar binary (Linux/macOS):

```bash
mkdir -p src-tauri/binaries
TRIPLE=$(rustc -Vv | grep '^host:' | awk '{print $2}')
cp "$(which aria2c)" "src-tauri/binaries/aria2c-$TRIPLE"
chmod +x "src-tauri/binaries/aria2c-$TRIPLE"
```

*(On Windows, place `aria2c.exe` in `src-tauri/binaries/aria2c-x86_64-pc-windows-msvc.exe`. If you skip this step, Argon will fall back to using `aria2c` from your system PATH.)*

3. Run in development mode:

```bash
cargo tauri dev
```

4. Build a production bundle:

```bash
cargo tauri build
```

## Things to Come

- Native folder picker dialog in Settings and the New Task modal
- BitTorrent and magnet link support (`.torrent` drag-and-drop, peer count, upload stats)
- Live download speed graph in the sidebar
- Per-task advanced options (custom headers, cookies, proxy, and checksum verification)
- Keyboard shortcuts (`Ctrl+N`, `Ctrl+F`, `Ctrl+,`) and optional clipboard URL detection
- Automatic theme reloading when `.toml` files are edited
- Persistent window size and position across restarts

## License

TBD 
