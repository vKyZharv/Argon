<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import "./argon.css";

  interface AriaFile {
    path: string;
  }

  interface BitTorrentInfo {
    name: string;
  }

  interface BitTorrentMeta {
    info?: BitTorrentInfo | null;
  }

  interface Download {
    gid: string;
    status: string;
    completedLength: string;
    totalLength: string;
    downloadSpeed: string;
    uploadSpeed?: string;
    connections?: string;
    numSeeders?: string;
    errorMessage: string;
    files: AriaFile[];
    followedBy?: string[];
    bittorrent?: BitTorrentMeta | null;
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

  interface UnifiedTask {
    gid: string;
    kind: "running" | "queued" | "history";
    name: string;
    status: string;
    completedLength: string;
    totalLength: string;
    downloadSpeed?: string;
    uploadSpeed?: string;
    connections?: string;
    numSeeders?: string;
    isTorrent?: boolean;
    eta?: string;
    errorMessage: string;
    path: string;
    url?: string;
    finishedAt?: number;
    rawHistory?: HistoryEntry;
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
  type Tab = "all" | "running" | "queued" | "history" | "settings";

  let activeTab = $state<Tab>("all");
  let search = $state("");
  let selectedGid = $state<string | null>(null);
  let showModal = $state(false);
  let connected = $state(true);
  let error = $state("");

  // Modal fields
  let urlsInput = $state("");
  let customDir = $state("");
  let fileName = $state("");
  let selectedTorrents = $state<File[]>([]);
  let isDragging = $state(false);
  let fileInputEl = $state<HTMLInputElement | null>(null);
  let submitting = $state(false);
  let refreshTarget = $state<HistoryEntry | null>(null);
  let refreshUrlInput = $state("");
  let refreshing = $state(false);

  // Settings state
  let settingsForm = $state<AppConfig | null>(null);
  let availableThemes = $state<string[]>(["default"]);
  let configPath = $state("");
  let rpcSecretInput = $state("");
  let savingSettings = $state(false);
  let settingsNotice = $state("");

  let copiedField = $state<"" | "url" | "secret">("");
  let showSecret = $state(false);

  const isMagnet = (s: string) => s.trim().toLowerCase().startsWith("magnet:");

  const urlLines = $derived(
    urlsInput
      .split("\n")
      .map((u) => u.trim())
      .filter(Boolean)
  );
  const disableRename = $derived(
    urlLines.length > 1 ||
      urlLines.some(isMagnet) ||
      selectedTorrents.length > 0
  );
  const canSubmit = $derived(urlLines.length > 0 || selectedTorrents.length > 0);

  const rpcEndpoint = $derived.by(() => {
    if (!settingsForm) return "";
    const host = settingsForm.rpc.host.trim().replace(/\/+$/, "");
    const base = /^https?:\/\//i.test(host) ? host : `http://${host}`;
    return `${base}:${settingsForm.rpc.port}/jsonrpc`;
  });

  async function copyText(text: string, field: "url" | "secret") {
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      copiedField = field;
      setTimeout(() => {
        if (copiedField === field) copiedField = "";
      }, 1500);
    } catch (err) {
      error = String(err);
    }
  }

  function regenerateSecret() {
    rpcSecretInput = crypto.randomUUID().replaceAll("-", "");
    settingsNotice = "New secret generated — click Save Settings and restart Argon.";
  }

  let lists = $state<DownloadLists>({ running: [], queued: [], stopped: [] });
  let history = $state<HistoryEntry[]>([]);
  let stats = $state<GlobalStat>({
    downloadSpeed: "0",
    numActive: "0",
    numWaiting: "0",
    numStopped: "0",
  });

  const totalUploadSpeed = $derived(
    lists.running.reduce((sum, d) => sum + (Number(d.uploadSpeed) || 0), 0)
  );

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

  const allTasks = $derived.by<UnifiedTask[]>(() => {
    const seen = new Set<string>();
    const items: UnifiedTask[] = [];

    for (const d of lists.running) {
      seen.add(d.gid);
      items.push({
        gid: d.gid,
        kind: "running",
        name: getFileName(d),
        status: d.status,
        completedLength: d.completedLength,
        totalLength: d.totalLength,
        downloadSpeed: d.downloadSpeed,
        uploadSpeed: d.uploadSpeed,
        connections: d.connections,
        numSeeders: d.numSeeders,
        isTorrent: isTorrent(d),
        eta: formatEta(d),
        errorMessage: d.errorMessage,
        path: d.files?.[0]?.path ?? "",
      });
    }

    for (const d of lists.queued) {
      if (seen.has(d.gid)) continue;
      seen.add(d.gid);
      items.push({
        gid: d.gid,
        kind: "queued",
        name: getFileName(d),
        status: d.status,
        completedLength: d.completedLength,
        totalLength: d.totalLength,
        connections: d.connections,
        numSeeders: d.numSeeders,
        isTorrent: isTorrent(d),
        errorMessage: d.errorMessage,
        path: d.files?.[0]?.path ?? "",
      });
    }

    for (const h of history) {
      if (seen.has(h.gid)) continue;
      seen.add(h.gid);
      items.push({
        gid: h.gid,
        kind: "history",
        name: h.name,
        status: h.status,
        completedLength: h.completedLength,
        totalLength: h.totalLength,
        errorMessage: h.errorMessage,
        path: h.path,
        url: h.url,
        finishedAt: h.finishedAt,
        rawHistory: h,
      });
    }

    return items;
  });

  const filteredAll = $derived.by(() => {
    const q = search.trim().toLowerCase();
    if (!q) return allTasks;
    return allTasks.filter(
      (t) =>
        t.name.toLowerCase().includes(q) ||
        t.gid.toLowerCase().includes(q) ||
        (t.url?.toLowerCase().includes(q) ?? false)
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
    showSecret = false;
    if (tab === "settings") loadSettings();
  }

  function closeModal() {
    showModal = false;
    selectedTorrents = [];
    isDragging = false;
  }

  function queueTorrents(fileList: FileList | null) {
    if (!fileList) return;
    const valid = Array.from(fileList).filter((f) =>
      f.name.toLowerCase().endsWith(".torrent")
    );
    if (valid.length === 0) return;

    const existing = new Set(selectedTorrents.map((f) => `${f.name}:${f.size}`));
    const fresh = valid.filter((f) => !existing.has(`${f.name}:${f.size}`));
    if (fresh.length > 0) {
      selectedTorrents = [...selectedTorrents, ...fresh];
    }
  }

  function removeTorrent(index: number) {
    selectedTorrents = selectedTorrents.filter((_, i) => i !== index);
  }

  function handleDrop(e: DragEvent) {
    e.preventDefault();
    isDragging = false;
    queueTorrents(e.dataTransfer?.files ?? null);
  }

  async function handleAdd(e: SubmitEvent) {
    e.preventDefault();
    if (!canSubmit || submitting) return;

    submitting = true;
    error = "";
    const dir = customDir.trim() || null;
    try {
      for (const file of selectedTorrents) {
        const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
        await invoke("add_torrent", { bytes, customDir: dir });
      }

      for (const u of urlLines) {
        const rename =
          !disableRename && !isMagnet(u) ? fileName.trim() || null : null;
        await invoke("add_download", {
          url: u,
          customDir: dir,
          fileName: rename,
        });
      }

      urlsInput = "";
      fileName = "";
      closeModal();
      if (activeTab !== "all") activeTab = "running";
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
      if (activeTab !== "all") activeTab = "running";
      await refresh();
    } catch (err) {
      error = String(err);
    }
  }

  async function handleRefreshLink(e: SubmitEvent) {
    e.preventDefault();
    if (!refreshTarget || !refreshUrlInput.trim() || refreshing) return;

    refreshing = true;
    error = "";
    try {
      await invoke("resume_with_new_url", {
        newUrl: refreshUrlInput.trim(),
        existingFilePath: refreshTarget.path,
      });
      refreshTarget = null;
      refreshUrlInput = "";
      if (activeTab !== "all") activeTab = "running";
      await refresh();
    } catch (err) {
      error = String(err);
    } finally {
      refreshing = false;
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

  function isTorrent(d: Download): boolean {
    const path = d.files?.[0]?.path ?? "";
    return Boolean(
      d.bittorrent ||
        path.startsWith("[METADATA]") ||
        Number(d.uploadSpeed || 0) > 0 ||
        Number(d.numSeeders || 0) > 0
    );
  }

  function getFileName(d: Download): string {
    const btName = d.bittorrent?.info?.name?.trim();
    if (btName) return btName;

    const path = d.files?.[0]?.path ?? "";
    if (!path) return `Task ${d.gid.slice(0, 8)}`;
    if (path.startsWith("[METADATA]")) {
      return `Fetching metadata… (${path.slice(10).trim() || d.gid.slice(0, 8)})`;
    }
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
    if (e.key === "Escape") {
      if (showModal) closeModal();
      if (refreshTarget) refreshTarget = null;
    }
  }

  function onContextMenu(e: MouseEvent) {
    const target = e.target as HTMLElement | null;
    if (target?.closest("input, textarea")) return;
    e.preventDefault();
  }
</script>

<svelte:window onkeydown={onKeydown} oncontextmenu={onContextMenu} />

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
      <button class:active={activeTab === "all"} onclick={() => openTab("all")}>
        <span class="nav-label">
          <svg viewBox="0 0 24 24" width="16" height="16" stroke="currentColor" stroke-width="2" fill="none">
            <path d="M4 6h16M4 12h16M4 18h16" />
          </svg>
          All
        </span>
        <span class="count">{allTasks.length}</span>
      </button>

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
        {activeTab === "all"
          ? "All Downloads"
          : activeTab === "running"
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

        {#if activeTab === "all"}
          <button class="tool-btn" onclick={() => runCmd("pause_all")}>Pause All</button>
          <button class="tool-btn" onclick={() => runCmd("resume_all")}>Resume All</button>
        {:else if activeTab === "running"}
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
                <span>RPC URL (for browser extensions)</span>
                <div class="input-row">
                  <input type="text" value={rpcEndpoint} readonly />
                  <button type="button" class="tool-btn" onclick={() => copyText(rpcEndpoint, "url")}>
                    {copiedField === "url" ? "Copied" : "Copy"}
                  </button>
                </div>
              </label>

              <label>
                <span>RPC Secret</span>
                <div class="input-row">
                  <input
                    type={showSecret ? "text" : "password"}
                    bind:value={rpcSecretInput}
                    placeholder="Optional token"
                  />
                  <button
                    type="button"
                    class="tool-btn"
                    onclick={() => (showSecret = !showSecret)}
                  >
                    {showSecret ? "Hide" : "Show"}
                  </button>
                  <button
                    type="button"
                    class="tool-btn"
                    disabled={!rpcSecretInput.trim()}
                    onclick={() => copyText(rpcSecretInput.trim(), "secret")}
                  >
                    {copiedField === "secret" ? "Copied" : "Copy"}
                  </button>
                  <button type="button" class="tool-btn" onclick={regenerateSecret}>
                    Regenerate
                  </button>
                </div>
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
      {:else if activeTab === "all"}
        {#if filteredAll.length === 0}
          <div class="empty-state">
            <svg viewBox="0 0 24 24" width="42" height="42" stroke="currentColor" stroke-width="1.3" fill="none">
              <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M7 10l5 5 5-5M12 15V3" />
            </svg>
            <p>No downloads yet</p>
            <button class="ghost-btn" onclick={() => (showModal = true)}>Add a download</button>
          </div>
        {:else}
          <div class="task-list">
            {#each filteredAll as item (item.gid)}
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
                    {#if item.kind === "running"}
                      <button class="icon-btn" title="Pause" onclick={() => runCmd("pause_download", { gid: item.gid })}>
                        <svg viewBox="0 0 24 24" width="15" height="15" fill="currentColor"><path d="M6 5h4v14H6zm8 0h4v14h-4z" /></svg>
                      </button>
                      <button class="icon-btn danger" title="Stop" onclick={() => runCmd("stop_download", { gid: item.gid })}>
                        <svg viewBox="0 0 24 24" width="15" height="15" fill="currentColor"><rect x="6" y="6" width="12" height="12" rx="1.5" /></svg>
                      </button>
                    {:else if item.kind === "queued"}
                      <button class="icon-btn" title="Resume" onclick={() => runCmd("resume_download", { gid: item.gid })}>
                        <svg viewBox="0 0 24 24" width="15" height="15" fill="currentColor"><path d="M8 5v14l11-7z" /></svg>
                      </button>
                      <button class="icon-btn danger" title="Remove" onclick={() => runCmd("stop_download", { gid: item.gid })}>
                        <svg viewBox="0 0 24 24" width="15" height="15" stroke="currentColor" stroke-width="2" fill="none"><path d="M18 6 6 18M6 6l12 12" /></svg>
                      </button>
                    {:else}
                      {#if item.path}
                        <button class="icon-btn" title="Open file" onclick={() => runCmd("open_file", { path: item.path })}>
                          <svg viewBox="0 0 24 24" width="15" height="15" stroke="currentColor" stroke-width="2" fill="none">
                            <path d="M14 3h7v7M10 14 21 3M21 14v5a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5" />
                          </svg>
                        </button>
                        <button class="icon-btn" title="Reveal in folder" onclick={() => runCmd("reveal_in_folder", { path: item.path })}>
                          <svg viewBox="0 0 24 24" width="15" height="15" stroke="currentColor" stroke-width="2" fill="none">
                            <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z" />
                          </svg>
                        </button>
                      {/if}
                      {#if item.status !== "complete" && item.path && item.rawHistory}
                        <button
                          class="icon-btn"
                          title="Resume with new link"
                          onclick={() => {
                            refreshTarget = item.rawHistory ?? null;
                            refreshUrlInput = "";
                          }}
                        >
                          <svg viewBox="0 0 24 24" width="15" height="15" stroke="currentColor" stroke-width="2" fill="none">
                            <path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71" />
                            <path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71" />
                          </svg>
                        </button>
                      {/if}
                      {#if item.url}
                        <button class="icon-btn" title="Download again" onclick={() => redownload(item.url!)}>
                          <svg viewBox="0 0 24 24" width="15" height="15" stroke="currentColor" stroke-width="2" fill="none">
                            <path d="M3 12a9 9 0 1 0 3-6.7L3 8m0-5v5h5" />
                          </svg>
                        </button>
                      {/if}
                      <button class="icon-btn danger" title="Delete from history" onclick={() => runCmd("delete_history_item", { gid: item.gid })}>
                        <svg viewBox="0 0 24 24" width="15" height="15" stroke="currentColor" stroke-width="2" fill="none">
                          <path d="M18 6 6 18M6 6l12 12" />
                        </svg>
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
                    {#if item.kind === "running"}
                      <span>↓ {formatBytes(item.downloadSpeed ?? 0)}/s</span>
                      {#if item.isTorrent}
                        <span>↑ {formatBytes(item.uploadSpeed ?? 0)}/s</span>
                        <span>{item.numSeeders ?? "0"} seed · {item.connections ?? "0"} peer</span>
                      {/if}
                      <span>ETA {item.eta}</span>
                    {:else if item.errorMessage}
                      <span class="err-inline">{item.errorMessage}</span>
                    {:else if item.finishedAt}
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
                    {#if item.status !== "complete" && item.path}
                      <button
                        class="icon-btn"
                        title="Resume with new link"
                        onclick={() => {
                          refreshTarget = item;
                          refreshUrlInput = "";
                        }}
                      >
                        <svg viewBox="0 0 24 24" width="15" height="15" stroke="currentColor" stroke-width="2" fill="none">
                          <path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71" />
                          <path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71" />
                        </svg>
                      </button>
                    {/if}
                    {#if item.url}
                      <button class="icon-btn" title="Download again" onclick={() => redownload(item.url)}>
                        <svg viewBox="0 0 24 24" width="15" height="15" stroke="currentColor" stroke-width="2" fill="none">
                          <path d="M3 12a9 9 0 1 0 3-6.7L3 8m0-5v5h5" />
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
                    {#if isTorrent(item)}
                      <span>↑ {formatBytes(item.uploadSpeed ?? 0)}/s</span>
                      <span>{item.numSeeders ?? "0"} seed · {item.connections ?? "0"} peer</span>
                    {/if}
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
        {#if totalUploadSpeed > 0}
          <span class="speed-pill">↑ {formatBytes(totalUploadSpeed)}/s</span>
        {/if}
        <span class="speed-pill">↓ {formatBytes(stats.downloadSpeed)}/s</span>
      </div>
    </footer>
  </div>
</div>

<!-- Add Download Modal -->
{#if showModal}
  <div
    class="backdrop"
    role="presentation"
    onclick={(e) => {
      if (e.target === e.currentTarget) closeModal();
    }}
  >
    <div class="modal" role="dialog" aria-modal="true" tabindex="-1">
      <div class="modal-head">
        <h2>New Download Task</h2>
        <button class="icon-btn" onclick={closeModal}>✕</button>
      </div>

      <form onsubmit={handleAdd}>
        <label>
          <span>Download URLs / Magnet Links (one per line)</span>
          <textarea
            rows="4"
            placeholder="https://example.com/archive.zip&#10;magnet:?xt=urn:btih:..."
            bind:value={urlsInput}
          ></textarea>
        </label>

        <div
          class="dropzone"
          class:dragging={isDragging}
          role="button"
          tabindex="0"
          ondragover={(e) => {
            e.preventDefault();
            isDragging = true;
          }}
          ondragleave={() => (isDragging = false)}
          ondrop={handleDrop}
          onclick={() => fileInputEl?.click()}
          onkeydown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              fileInputEl?.click();
            }
          }}
        >
          <input
            bind:this={fileInputEl}
            type="file"
            accept=".torrent,application/x-bittorrent"
            multiple
            hidden
            onchange={(e) => {
              queueTorrents((e.currentTarget as HTMLInputElement).files);
              (e.currentTarget as HTMLInputElement).value = "";
            }}
          />
          <span>Drop .torrent files here or click to browse</span>
        </div>

        {#if selectedTorrents.length > 0}
          <div class="torrent-chips">
            {#each selectedTorrents as file, i (`${file.name}:${file.size}`)}
              <span class="chip">
                {file.name}
                <button type="button" onclick={() => removeTorrent(i)}>×</button>
              </span>
            {/each}
          </div>
        {/if}

        <div class="field-row">
          <label>
            <span>Save Directory (optional)</span>
            <input type="text" placeholder="Default download folder" bind:value={customDir} />
          </label>
          <label>
            <span>Rename File (single URL)</span>
            <input
              type="text"
              placeholder={disableRename ? "Disabled for batch, magnet, or .torrent" : "Keep original name"}
              bind:value={fileName}
              disabled={disableRename}
            />
          </label>
        </div>

        <div class="modal-actions">
          <button type="button" class="tool-btn" onclick={closeModal}>Cancel</button>
          <button type="submit" class="primary-btn" disabled={submitting || !canSubmit}>
            {submitting ? "Queueing..." : "Start Download"}
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}

<!-- Resume With New Link Modal -->
{#if refreshTarget}
  <div
    class="backdrop"
    role="presentation"
    onclick={(e) => {
      if (e.target === e.currentTarget) refreshTarget = null;
    }}
  >
    <div class="modal" role="dialog" aria-modal="true" tabindex="-1">
      <div class="modal-head">
        <h2>Resume with New Link</h2>
        <button class="icon-btn" onclick={() => (refreshTarget = null)}>✕</button>
      </div>

      <form onsubmit={handleRefreshLink}>
        <label>
          <span>Target File</span>
          <input type="text" value={refreshTarget.path} disabled />
        </label>

        <label>
          <span>Fresh Download URL</span>
          <input
            type="url"
            placeholder="https://..."
            bind:value={refreshUrlInput}
            required
          />
        </label>

        <div class="modal-actions">
          <button type="button" class="tool-btn" onclick={() => (refreshTarget = null)}>Cancel</button>
          <button type="submit" class="primary-btn" disabled={refreshing || !refreshUrlInput.trim()}>
            {refreshing ? "Resuming..." : "Resume Download"}
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}
