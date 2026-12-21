<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import "./argon.css";
  import type {
    DownloadLists,
    GlobalStat,
    HistoryEntry,
    Tab,
    ThemeConfig,
    UnifiedTask,
  } from "#lib/types";
  import { downloadToTask, formatBytes, historyToTask } from "#lib/utils";
  import Sidebar from "#lib/components/Sidebar.svelte";
  import TaskCard from "#lib/components/TaskCard.svelte";
  import SettingsView from "#lib/components/SettingsView.svelte";
  import AddDownloadModal from "#lib/components/AddDownloadModal.svelte";
  import RefreshLinkModal from "#lib/components/RefreshLinkModal.svelte";

  let activeTab = $state<Tab>("all");
  let search = $state("");
  let selectedGid = $state<string | null>(null);
  let showModal = $state(false);
  let customDir = $state("");
  let refreshTarget = $state<HistoryEntry | null>(null);
  let connected = $state(true);
  let error = $state("");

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

  const runningTasks = $derived(lists.running.map((d) => downloadToTask(d, "running")));
  const queuedTasks = $derived(lists.queued.map((d) => downloadToTask(d, "queued")));
  const historyTasks = $derived(history.map(historyToTask));

  const allTasks = $derived.by<UnifiedTask[]>(() => {
    const seen = new Set<string>();
    const items: UnifiedTask[] = [];
    for (const item of [...runningTasks, ...queuedTasks, ...historyTasks]) {
      if (seen.has(item.gid)) continue;
      seen.add(item.gid);
      items.push(item);
    }
    return items;
  });

  const displayedTasks = $derived.by<UnifiedTask[]>(() => {
    const base =
      activeTab === "all"
        ? allTasks
        : activeTab === "running"
          ? runningTasks
          : activeTab === "queued"
            ? queuedTasks
            : historyTasks;

    const q = search.trim().toLowerCase();
    if (!q) return base;
    return base.filter(
      (t) =>
        t.name.toLowerCase().includes(q) ||
        t.gid.toLowerCase().includes(q) ||
        (t.url?.toLowerCase().includes(q) ?? false)
    );
  });

  const counts = $derived({
    all: allTasks.length,
    running: lists.running.length,
    queued: lists.queued.length,
    history: history.length,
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
    try {
      history = await invoke<HistoryEntry[]>("get_history");
    } catch {
      // Keep last known history
    }
  }

  $effect(() => {
    void loadTheme();
    void refresh();
    const timer = setInterval(refresh, 1000);
    return () => clearInterval(timer);
  });

  function openTab(tab: Tab) {
    activeTab = tab;
    selectedGid = null;
  }

  async function runCmd(cmd: string, args: Record<string, unknown> = {}) {
    try {
      await invoke(cmd, args);
      await refresh();
    } catch (err) {
      error = String(err);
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

  async function onTaskAdded() {
    showModal = false;
    if (activeTab !== "all") activeTab = "running";
    await refresh();
  }

  async function onLinkResumed() {
    refreshTarget = null;
    if (activeTab !== "all") activeTab = "running";
    await refresh();
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      if (showModal) showModal = false;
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
  <Sidebar {activeTab} {counts} onTab={openTab} onNewTask={() => (showModal = true)} />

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
        <SettingsView onThemeChanged={loadTheme} onError={(msg) => (error = msg)} />
      {:else if displayedTasks.length === 0}
        <div class="empty-state">
          <svg viewBox="0 0 24 24" width="42" height="42" stroke="currentColor" stroke-width="1.3" fill="none">
            {#if activeTab === "history"}
              <path d="M3 12a9 9 0 1 0 3-6.7L3 8m0-5v5h5M12 7v5l3 2" />
            {:else}
              <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M7 10l5 5 5-5M12 15V3" />
            {/if}
          </svg>
          <p>
            {activeTab === "all"
              ? "No downloads yet"
              : activeTab === "history"
                ? "No download history yet"
                : `No ${activeTab} tasks`}
          </p>
          {#if activeTab !== "history"}
            <button class="ghost-btn" onclick={() => (showModal = true)}>Add a download</button>
          {/if}
        </div>
      {:else}
        <div class="task-list">
          {#each displayedTasks as item (item.gid)}
            <TaskCard
              {item}
              expanded={selectedGid === item.gid}
              onToggle={() => (selectedGid = selectedGid === item.gid ? null : item.gid)}
              onCmd={runCmd}
              onRedownload={redownload}
              onRefreshLink={(entry) => (refreshTarget = entry)}
            />
          {/each}
        </div>
      {/if}
    </main>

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

{#if showModal}
  <AddDownloadModal
    bind:customDir
    onClose={() => (showModal = false)}
    onAdded={onTaskAdded}
  />
{/if}

{#if refreshTarget}
  <RefreshLinkModal
    target={refreshTarget}
    onClose={() => (refreshTarget = null)}
    onResumed={onLinkResumed}
  />
{/if}
