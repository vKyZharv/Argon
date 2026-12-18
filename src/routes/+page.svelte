<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import "./argon.css";

  interface AriaFile {
    path: string;
  }

  interface Download {
    gid: string;
    status: string;
    completedLength: string;
    totalLength: string;
    downloadSpeed: string;
    errorMessage: string;
    files: AriaFile[];
  }

  interface DownloadLists {
    running: Download[];
    queued: Download[];
    stopped: Download[];
  }

  interface GlobalStat {
    downloadSpeed: string;
    numActive: string;
    numWaiting: string;
    numStopped: string;
  }

  interface HistoryEntry {
    gid: string;
    name: string;
    path: string;
    url: string;
    status: string;
    totalLength: string;
    completedLength: string;
    errorMessage: string;
    finishedAt: number;
  }

  interface RpcConfig {
    host: string;
    port: number;
    secret: string | null;
  }

  interface AppConfig {
    download_directory: string;
    max_concurrent_downloads: number;
    max_connections: number;
    splits: number;
    max_download_limit: string;
    theme: string;
    rpc: RpcConfig;
  }

  interface SettingsPayload {
    config: AppConfig;
    themes: string[];
    configPath: string;
  }

  type ThemeConfig = Record<string, string>;
  type Tab = "running" | "queued" | "history" | "settings";

  let activeTab = $state<Tab>("running");
  let search = $state("");
  let selectedGid = $state<string | null>(null);
  let showModal = $state(false);
  let connected = $state(true);
  let error = $state("");

  // Modal fields
  let urlsInput = $state("");
  let customDir = $state("");
  let fileName = $state("");
  let submitting = $state(false);

  // Settings state
  let settingsForm = $state<AppConfig | null>(null);
  let availableThemes = $state<string[]>(["default"]);
  let configPath = $state("");
  let rpcSecretInput = $state("");
  let savingSettings = $state(false);
  let settingsNotice = $state("");

  let lists = $state<DownloadLists>({ running: [], queued: [], stopped: [] });
  let history = $state<HistoryEntry[]>([]);
  let stats = $state<GlobalStat>({
    downloadSpeed: "0",
    numActive: "0",
    numWaiting: "0",
    numStopped: "0",
  });

  const filteredDownloads = $derived.by(() => {
    if (activeTab !== "running" && activeTab !== "queued") return [];
    const base = lists[activeTab];
    const q = search.trim().toLowerCase();
    if (!q) return base;
    return base.filter(
      (d) =>
        getFileName(d).toLowerCase().includes(q) ||
        d.gid.toLowerCase().includes(q)
    );
  });

  const filteredHistory = $derived.by(() => {
    const q = search.trim().toLowerCase();
    if (!q) return history;
    return history.filter(
      (h) =>
        h.name.toLowerCase().includes(q) ||
        h.url.toLowerCase().includes(q) ||
        h.gid.toLowerCase().includes(q)
    );
  });

  async function loadTheme() {
    try {
      const theme = await invoke<ThemeConfig>("get_theme");
      const root = document.documentElement;
      for (const [key, val] of Object.entries(theme)) {
        root.style.setProperty(`--${key}`, val);
      }
    } catch (e) {
      console.error("Failed to load theme:", e);
    }
  }

  async function loadSettings() {
    try {
      const data = await invoke<SettingsPayload>("get_settings");
      settingsForm = data.config;
      availableThemes = data.themes;
      configPath = data.configPath;
      rpcSecretInput = data.config.rpc.secret ?? "";
      settingsNotice = "";
    } catch (e) {
      error = String(e);
    }
  }

  async function saveSettings(e: SubmitEvent) {
    e.preventDefault();
    if (!settingsForm || savingSettings) return;

    savingSettings = true;
    settingsNotice = "";
    error = "";
    try {
      const payload: AppConfig = {
        ...settingsForm,
        max_concurrent_downloads: Number(settingsForm.max_concurrent_downloads) || 5,
        max_connections: Number(settingsForm.max_connections) || 4,
        splits: Number(settingsForm.splits) || 4,
        rpc: {
          ...settingsForm.rpc,
          port: Number(settingsForm.rpc.port) || 6800,
          secret: rpcSecretInput.trim() || null,
        },
      };
      await invoke("save_settings", { config: payload });
      await loadTheme();
      settingsNotice = "Settings saved and applied.";
    } catch (err) {
      error = String(err);
    } finally {
      savingSettings = false;
    }
  }

  async function refreshHistory() {
    try {
      history = await invoke<HistoryEntry[]>("get_history");
    } catch {
      // Keep last known history
    }
  }

  async function refresh() {
    try {
      const [dl, st] = await Promise.all([
        invoke<DownloadLists>("get_downloads"),
        invoke<GlobalStat>("get_global_stat"),
      ]);
      lists = dl;
      stats = st;
      connected = true;
      error = "";
    } catch (e) {
      connected = false;
      error = String(e);
    }
    await refreshHistory();
  }

  $effect(() => {
    loadTheme();
    loadSettings();
    refresh();
    const timer = setInterval(refresh, 1000);
    return () => clearInterval(timer);
  });

  function openTab(tab: Tab) {
    activeTab = tab;
    selectedGid = null;
    if (tab === "settings") loadSettings();
  }

  async function handleAdd(e: SubmitEvent) {
    e.preventDefault();
    const urls = urlsInput
      .split("\n")
      .map((u) => u.trim())
      .filter(Boolean);
    if (urls.length === 0 || submitting) return;

    submitting = true;
    error = "";
    try {
      for (const u of urls) {
        await invoke("add_download", {
          url: u,
          customDir: customDir.trim() || null,
          fileName: urls.length === 1 ? fileName.trim() || null : null,
        });
      }
      urlsInput = "";
      fileName = "";
      showModal = false;
      activeTab = "running";
      await refresh();
    } catch (err) {
      error = String(err);
    } finally {
      submitting = false;
    }
  }

  async function redownload(url: string) {
    if (!url) return;
    try {
      await invoke("add_download", { url, customDir: null, fileName: null });
      activeTab = "running";
      await refresh();
    } catch (err) {
      error = String(err);
    }
  }

  async function runCmd(cmd: string, args: Record<string, unknown> = {}) {
    try {
      await invoke(cmd, args);
      await refresh();
    } catch (err) {
      error = String(err);
    }
  }

  function getFileName(d: Download): string {
    const path = d.files?.[0]?.path ?? "";
    if (!path) return `Task ${d.gid.slice(0, 8)}`;
    return path.split(/[\\/]/).pop() || d.gid;
  }

  function getPercent(doneRaw: string, totalRaw: string): number {
    const done = Number(doneRaw) || 0;
    const total = Number(totalRaw) || 0;
    return total > 0 ? Math.min(100, (done / total) * 100) : 0;
  }

  function formatBytes(raw: string | number): string {
    const bytes = Number(raw) || 0;
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 ** 2) return `${(bytes / 1024).toFixed(1)} KB`;
    if (bytes < 1024 ** 3) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
    return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
  }

  function formatEta(d: Download): string {
    const speed = Number(d.downloadSpeed) || 0;
    const rem = (Number(d.totalLength) || 0) - (Number(d.completedLength) || 0);
    if (speed <= 0 || rem <= 0) return "--";
    const sec = Math.floor(rem / speed);
    if (sec < 60) return `${sec}s`;
    const min = Math.floor(sec / 60);
    if (min < 60) return `${min}m ${sec % 60}s`;
    return `${Math.floor(min / 60)}h ${min % 60}m`;
  }

  function formatDate(ts: number): string {
    if (!ts) return "";
    return new Date(ts * 1000).toLocaleString(undefined, {
      day: "2-digit",
      month: "short",
      hour: "2-digit",
      minute: "2-digit",
    });
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key === "Escape" && showModal) showModal = false;
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="shell">
  <!-- Left Sidebar -->
  <aside class="sidebar">
    <div class="brand">
        <svg class="logo-svg" viewBox="0 0 32 32" width="30" height="30" aria-hidden="true">
          <rect x="2" y="2" width="28" height="28" rx="6" fill="var(--bg, #14100c)" stroke="var(--accent, #f2b729)" stroke-width="2.5" />
          <text x="16" y="21.5" text-anchor="middle" fill="var(--accent, #f2b729)" font-size="14" font-weight="800" font-family="inherit">Ar</text>
        </svg>
        <span>Argon</span>
    </div>

    <button class="new-btn" onclick={() => (showModal = true)}>
      <svg viewBox="0 0 24 24" width="16" height="16" stroke="currentColor" stroke-width="2.2" fill="none">
        <path d="M12 5v14M5 12h14" />
      </svg>
      New Task
    </button>

    <nav>
      <button class:active={activeTab === "running"} onclick={() => openTab("running")}>
        <span class="nav-label">
          <svg viewBox="0 0 24 24" width="16" height="16" stroke="currentColor" stroke-width="2" fill="none">
            <path d="M12 3v12m0 0 4-4m-4 4-4-4M4 19h16" />
          </svg>
          Downloading
        </span>
        <span class="count">{lists.running.length}</span>
      </button>

      <button class:active={activeTab === "queued"} onclick={() => openTab("queued")}>
        <span class="nav-label">
          <svg viewBox="0 0 24 24" width="16" height="16" stroke="currentColor" stroke-width="2" fill="none">
            <circle cx="12" cy="12" r="9" />
            <path d="M12 7v5l3 2" />
          </svg>
          Waiting
        </span>
        <span class="count">{lists.queued.length}</span>
      </button>

      <button class:active={activeTab === "history"} onclick={() => openTab("history")}>
        <span class="nav-label">
          <svg viewBox="0 0 24 24" width="16" height="16" stroke="currentColor" stroke-width="2" fill="none">
            <path d="M3 12a9 9 0 1 0 3-6.7L3 8m0-5v5h5" />
            <path d="M12 7v5l3 2" />
          </svg>
          History
        </span>
        <span class="count">{history.length}</span>
      </button>
    </nav>

    <div class="sidebar-bottom">
      <button
        class="nav-settings"
        class:active={activeTab === "settings"}
        onclick={() => openTab("settings")}
      >
        <span class="nav-label">
          <svg viewBox="0 0 24 24" width="16" height="16" stroke="currentColor" stroke-width="2" fill="none">
            <circle cx="12" cy="12" r="3" />
            <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" />
          </svg>
          Settings
        </span>
      </button>
    </div>
  </aside>

  <!-- Main Workspace -->
  <div class="workspace">
    <header class="toolbar">
      <h1 class="title">
        {activeTab === "running"
          ? "Downloading"
          : activeTab === "queued"
            ? "Waiting / Paused"
            : activeTab === "history"
              ? "Download History"
              : "Settings"}
      </h1>

      <div class="toolbar-right">
        {#if activeTab !== "settings"}
          <input
            class="search"
            type="search"
            placeholder="Filter tasks..."
            bind:value={search}
          />
        {/if}

        {#if activeTab === "running"}
          <button class="tool-btn" onclick={() => runCmd("pause_all")}>Pause All</button>
        {:else if activeTab === "queued"}
          <button class="tool-btn" onclick={() => runCmd("resume_all")}>Resume All</button>
        {:else if activeTab === "history"}
          <button
            class="tool-btn danger"
            disabled={history.length === 0}
            onclick={() => runCmd("clear_history")}
          >
            Clear History
          </button>
        {:else}
          <button class="tool-btn" onclick={loadTheme}>Reload Theme</button>
        {/if}
      </div>
    </header>

    {#if error}
      <div class="alert">{error}</div>
    {/if}

    <main class="content">
      {#if activeTab === "settings"}
        {#if settingsForm}
          <form class="settings-panel" onsubmit={saveSettings}>
            <section class="settings-card">
              <h3>Downloads & Concurrency</h3>

              <label>
                <span>Default Download Location</span>
                <input
                  type="text"
                  bind:value={settingsForm.download_directory}
                  placeholder="~/Downloads"
                  required
                />
              </label>

              <div class="settings-grid">
                <label>
                  <span>Max Concurrent Downloads (1–16)</span>
                  <input
                    type="number"
                    min="1"
                    max="16"
                    bind:value={settingsForm.max_concurrent_downloads}
                  />
                </label>

                <label>
                  <span>Max Connections / Server (1–16)</span>
                  <input
                    type="number"
                    min="1"
                    max="16"
                    bind:value={settingsForm.max_connections}
                  />
                </label>

                <label>
                  <span>Splits per File (1–16)</span>
                  <input
                    type="number"
                    min="1"
                    max="16"
                    bind:value={settingsForm.splits}
                  />
                </label>

                <label>
                  <span>Global Speed Limit (0 = unlimited)</span>
                  <input
                    type="text"
                    bind:value={settingsForm.max_download_limit}
                    placeholder="e.g. 0, 2M, 500K"
                  />
                </label>
              </div>
            </section>

            <section class="settings-card">
              <h3>Appearance</h3>
              <label>
                <span>Theme (~/.config/argon/themes/)</span>
                <select bind:value={settingsForm.theme}>
                  {#each availableThemes as name}
                    <option value={name}>{name}</option>
                  {/each}
                </select>
              </label>
            </section>

            <section class="settings-card">
              <h3>RPC Engine <span class="hint">(restart required for RPC changes)</span></h3>
              <div class="settings-grid">
                <label>
                  <span>RPC Host</span>
                  <input type="text" bind:value={settingsForm.rpc.host} />
                </label>
                <label>
                  <span>RPC Port</span>
                  <input type="number" min="1024" max="65535" bind:value={settingsForm.rpc.port} />
                </label>
              </div>
              <label>
                <span>RPC Secret</span>
                <input
                  type="password"
                  bind:value={rpcSecretInput}
                  placeholder="Optional token"
                />
              </label>
            </section>

            <div class="settings-footer">
              <span class="config-path" title={configPath}>Config: {configPath}</span>
              <div class="settings-actions">
                {#if settingsNotice}
                  <span class="save-ok">{settingsNotice}</span>
                {/if}
                <button type="submit" class="primary-btn" disabled={savingSettings}>
                  {savingSettings ? "Saving..." : "Save Settings"}
                </button>
              </div>
            </div>
          </form>
        {/if}
      {:else if activeTab === "history"}
        {#if filteredHistory.length === 0}
          <div class="empty-state">
            <svg viewBox="0 0 24 24" width="42" height="42" stroke="currentColor" stroke-width="1.3" fill="none">
              <path d="M3 12a9 9 0 1 0 3-6.7L3 8m0-5v5h5M12 7v5l3 2" />
            </svg>
            <p>No download history yet</p>
          </div>
        {:else}
          <div class="task-list">
            {#each filteredHistory as item (item.gid)}
              {@const pct = getPercent(item.completedLength, item.totalLength)}
              {@const expanded = selectedGid === item.gid}
              <div
                class="task-card"
                class:selected={expanded}
                role="button"
                tabindex="0"
                onclick={() => (selectedGid = expanded ? null : item.gid)}
                onkeydown={(e) => e.key === "Enter" && (selectedGid = expanded ? null : item.gid)}
              >
                <div class="task-top">
                  <div class="task-info">
                    <span class="task-name" title={item.name}>{item.name}</span>
                    <span class="pill {item.status}">{item.status}</span>
                  </div>

                  <div class="task-actions" role="presentation" onclick={(e) => e.stopPropagation()}>
                    {#if item.path}
                      <button
                        class="icon-btn"
                        title="Open file"
                        onclick={() => runCmd("open_file", { path: item.path })}
                        >
                      <svg viewBox="0 0 24 24" width="15" height="15" stroke="currentColor" stroke-width="2" fill="none">
                          <path d="M14 3h7v7M10 14 21 3M21 14v5a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5" />
                      </svg>
                      </button>
                      <button
                          class="icon-btn"
                          title="Reveal in folder"
                          onclick={() => runCmd("reveal_in_folder", { path: item.path })}
                      >
                          <svg viewBox="0 0 24 24" width="15" height="15" stroke="currentColor" stroke-width="2" fill="none">
                          <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z" />
                          </svg>
                      </button>
                    {/if}
                    <button
                      class="icon-btn danger"
                      title="Delete from history"
                      onclick={() => runCmd("delete_history_item", { gid: item.gid })}
                    >
                      <svg viewBox="0 0 24 24" width="15" height="15" stroke="currentColor" stroke-width="2" fill="none">
                        <path d="M18 6 6 18M6 6l12 12" />
                      </svg>
                    </button>
                  </div>
                </div>

                <div class="progress-track">
                  <div class="progress-bar {item.status}" style="width: {pct.toFixed(1)}%"></div>
                </div>

                <div class="task-meta">
                  <span>
                    {formatBytes(item.completedLength)} / {formatBytes(item.totalLength)}
                    ({pct.toFixed(1)}%)
                  </span>
                  <span class="meta-right">
                    {#if item.errorMessage}
                      <span class="err-inline">{item.errorMessage}</span>
                    {:else}
                      <span>{formatDate(item.finishedAt)}</span>
                    {/if}
                  </span>
                </div>

                {#if expanded}
                  <div class="task-details">
                    <div><strong>GID:</strong> {item.gid}</div>
                    <div><strong>Path:</strong> {item.path || "Unavailable"}</div>
                    {#if item.url}
                      <div><strong>URL:</strong> {item.url}</div>
                    {/if}
                  </div>
                {/if}
              </div>
            {/each}
          </div>
        {/if}
      {:else if filteredDownloads.length === 0}
        <div class="empty-state">
          <svg viewBox="0 0 24 24" width="42" height="42" stroke="currentColor" stroke-width="1.3" fill="none">
            <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M7 10l5 5 5-5M12 15V3" />
          </svg>
          <p>No {activeTab} tasks</p>
          <button class="ghost-btn" onclick={() => (showModal = true)}>Add a download</button>
        </div>
      {:else}
        <div class="task-list">
          {#each filteredDownloads as item (item.gid)}
            {@const pct = getPercent(item.completedLength, item.totalLength)}
            {@const expanded = selectedGid === item.gid}
            <div
              class="task-card"
              class:selected={expanded}
              role="button"
              tabindex="0"
              onclick={() => (selectedGid = expanded ? null : item.gid)}
              onkeydown={(e) => e.key === "Enter" && (selectedGid = expanded ? null : item.gid)}
            >
              <div class="task-top">
                <div class="task-info">
                  <span class="task-name" title={getFileName(item)}>{getFileName(item)}</span>
                  <span class="pill {item.status}">{item.status}</span>
                </div>

                <div class="task-actions" role="presentation" onclick={(e) => e.stopPropagation()}>
                  {#if activeTab === "running"}
                    <button class="icon-btn" title="Pause" onclick={() => runCmd("pause_download", { gid: item.gid })}>
                      <svg viewBox="0 0 24 24" width="15" height="15" fill="currentColor"><path d="M6 5h4v14H6zm8 0h4v14h-4z" /></svg>
                    </button>
                    <button class="icon-btn danger" title="Stop" onclick={() => runCmd("stop_download", { gid: item.gid })}>
                      <svg viewBox="0 0 24 24" width="15" height="15" fill="currentColor"><rect x="6" y="6" width="12" height="12" rx="1.5" /></svg>
                    </button>
                  {:else}
                    <button class="icon-btn" title="Resume" onclick={() => runCmd("resume_download", { gid: item.gid })}>
                      <svg viewBox="0 0 24 24" width="15" height="15" fill="currentColor"><path d="M8 5v14l11-7z" /></svg>
                    </button>
                    <button class="icon-btn danger" title="Remove" onclick={() => runCmd("stop_download", { gid: item.gid })}>
                      <svg viewBox="0 0 24 24" width="15" height="15" stroke="currentColor" stroke-width="2" fill="none"><path d="M18 6 6 18M6 6l12 12" /></svg>
                    </button>
                  {/if}
                </div>
              </div>

              <div class="progress-track">
                <div class="progress-bar {item.status}" style="width: {pct.toFixed(1)}%"></div>
              </div>

              <div class="task-meta">
                <span>
                  {formatBytes(item.completedLength)} / {formatBytes(item.totalLength)}
                  ({pct.toFixed(1)}%)
                </span>
                <span class="meta-right">
                  {#if activeTab === "running"}
                    <span>↓ {formatBytes(item.downloadSpeed)}/s</span>
                    <span>ETA {formatEta(item)}</span>
                  {:else if item.errorMessage}
                    <span class="err-inline">{item.errorMessage}</span>
                  {/if}
                </span>
              </div>

              {#if expanded}
                <div class="task-details">
                  <div><strong>GID:</strong> {item.gid}</div>
                  <div><strong>Path:</strong> {item.files?.[0]?.path || "Not assigned yet"}</div>
                </div>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </main>

    <!-- Bottom Status Bar -->
    <footer class="statusbar">
      <div class="status-left">
        <span class="dot" class:online={connected}></span>
        <span>{connected ? "aria2c RPC connected" : "Disconnected"}</span>
      </div>
      <div class="status-right">
        <span>Active: {stats.numActive}</span>
        <span>Waiting: {stats.numWaiting}</span>
        <span class="speed-pill">↓ {formatBytes(stats.downloadSpeed)}/s</span>
      </div>
    </footer>
  </div>
</div>

<!-- Add Download Modal -->
{#if showModal}
  <div class="backdrop" role="presentation" onclick={() => (showModal = false)}>
    <div class="modal" role="dialog" aria-modal="true" onclick={(e) => e.stopPropagation()}>
      <div class="modal-head">
        <h2>New Download Task</h2>
        <button class="icon-btn" onclick={() => (showModal = false)}>✕</button>
      </div>

      <form onsubmit={handleAdd}>
        <label>
          <span>Download URLs (one per line)</span>
          <textarea
            rows="4"
            placeholder="https://example.com/archive.zip"
            bind:value={urlsInput}
            required
          ></textarea>
        </label>

        <div class="field-row">
          <label>
            <span>Save Directory (optional)</span>
            <input type="text" placeholder="Default download folder" bind:value={customDir} />
          </label>
          <label>
            <span>Rename File (single URL)</span>
            <input type="text" placeholder="Keep original name" bind:value={fileName} />
          </label>
        </div>

        <div class="modal-actions">
          <button type="button" class="tool-btn" onclick={() => (showModal = false)}>Cancel</button>
          <button type="submit" class="primary-btn" disabled={submitting || !urlsInput.trim()}>
            {submitting ? "Queueing..." : "Start Download"}
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}
