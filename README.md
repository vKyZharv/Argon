# Argon

Argon is a desktop download manager built with Tauri v2, Svelte 5, and aria2c. It gives you a straightforward interface for managing HTTP/HTTPS downloads, queues, history, and aria2c settings without relying on the command line.

## Features

- **Task management**: Separate views for active downloads, waiting/paused tasks, and permanent download history.
- **Batch downloading**: Paste multiple URLs (one per line) in the New Task modal, with optional custom save directories and single-file renaming.
- **Download controls**: Pause, resume, stop, pause all, resume all, and re-download entries directly from history.
- **Session and history persistence**: Unfinished tasks are saved via `aria2.session` across restarts. Finished and failed tasks are archived locally in `history.json` (up to 500 entries).
- **Native file actions**: Open downloaded files or reveal them in your file manager directly from the history tab.
- **Live settings**: Change default download location, max concurrent downloads, connections per server, file splits, and global speed limits from the Settings tab. Changes apply immediately via `aria2.changeGlobalOption`.
- **Bundled aria2c sidecar**: Runs a bundled `aria2c` binary managed by the app, with automatic fallback to a system-installed `aria2c` if the sidecar is not present.
- **Custom TOML themes**: Switch themes from the Settings menu or drop your own `.toml` color files into the themes directory.
- **Live status bar**: Displays RPC connection status, active/waiting counts, and total download speed.

## Stack

- **Backend**: Rust, Tauri v2, `reqwest`, `tauri-plugin-shell`, `tauri-plugin-opener`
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
    └── default.toml  # Default color palettesualstudio.com/items?itemName=svelte.svelte-vscode) + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer).
