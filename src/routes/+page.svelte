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
  import { downloadToTask, formatBytes, historyToTask, isMagnet } from "#lib/utils";
  import TopBar from "#lib/components/TopBar.svelte";
  import Sidebar from "#lib/components/Sidebar.svelte";
  import TaskList from "#lib/components/TaskList.svelte";
  import InspectorPanel from "#lib/components/InspectorPanel.svelte";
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
  let globalSpeedSamples = $state<number[]>([]);
  let peakSpeeds = $state<Record<string, number>>({});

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

  const torrentTasks = $derived(
    allTasks.filter((t) => t.isTorrent || (t.url ? isMagnet(t.url) : false))
  );

  const displayedTasks = $derived.by<UnifiedTask[]>(() => {
    const base =
      activeTab === "all"
        ? allTasks
        : activeTab === "running"
          ? runningTasks
          : activeTab === "queued"
            ? queuedTasks
            : activeTab === "torrents"
              ? torrentTasks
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

  const selectedTask = $derived(
    activeTab !== "settings" && selectedGid
      ? allTasks.find((t) => t.gid === selectedGid) ?? null
      : null
  );

  const counts = $derived({
    all: allTasks.length,
    running: runningTasks.length,
    queued: queuedTasks.length,
    history: historyTasks.length,
    torrents: torrentTasks.length,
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

      globalSpeedSamples = [...globalSpeedSamples, Number(st.downloadSpeed) || 0].slice(-60);

      const nextPeaks = { ...peakSpeeds };
      for (const d of dl.running) {
        const cur = Number(d.downloadSpeed) || 0;
        if (cur > (nextPeaks[d.gid] ?? 0)) nextPeaks[d.gid] = cur;
      }
      peakSpeeds = nextPeaks;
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
    if (tab === "settings") selectedGid = null;
  }

  async function runCmd(cmd: string, args: Record<string, unknown> = {}) {
    try {
      await invoke(cmd, args);
      if (cmd === "delete_history_item" && args.gid === selectedGid) {
        selectedGid = null;
      }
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
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "n") {
      e.preventDefault();
      showModal = true;
      return;
    }
    if (e.key === "Escape") {
      if (showModal) showModal = false;
      else if (refreshTarget) refreshTarget = null;
      else if (selectedGid) selectedGid = null;
    }
  }

  function onContextMenu(e: MouseEvent) {
    const target = e.target as HTMLElement | null;
    if (target?.closest("input, textarea")) return;
    e.preventDefault();
  }
</script>

<svelte:window onkeydown={onKeydown} oncontextmenu={onContextMenu} />

<div class="app-shell">
  <TopBar
    {activeTab}
    bind:search
    downloadSpeed={stats.downloadSpeed}
    onTab={openTab}
    onCmd={(cmd) => runCmd(cmd)}
    onNewTask={() => (showModal = true)}
  />

  {#if error}
    <div class="alert">{error}</div>
  {/if}

  <div class="workspace-grid" class:with-detail={Boolean(selectedTask)}>
    <Sidebar
      {activeTab}
      {counts}
      downSpeed={stats.downloadSpeed}
      upSpeed={totalUploadSpeed}
      samples={globalSpeedSamples}
      onTab={openTab}
    />

    <main class="center-pane">
      {#if activeTab === "settings"}
        <div class="settings-wrap">
          <div class="settings-head">
            <div>
              <h1>Settings</h1>
              <p class="settings-sub">Configure downloads, appearance, and local aria2c RPC.</p>
            </div>
            <button type="button" class="tool-btn" onclick={loadTheme}>Reload Theme</button>
          </div>
          <SettingsView onThemeChanged={loadTheme} onError={(msg) => (error = msg)} />
        </div>
      {:else}
        <TaskList
          tasks={displayedTasks}
          {activeTab}
          {selectedGid}
          onSelect={(gid) => (selectedGid = selectedGid === gid ? null : gid)}
          onCmd={runCmd}
          onNewTask={() => (showModal = true)}
        />
      {/if}
    </main>

    {#if selectedTask}
      <InspectorPanel
        item={selectedTask}
        peakSpeed={peakSpeeds[selectedTask.gid] ?? 0}
        onClose={() => (selectedGid = null)}
        onCmd={runCmd}
        onRedownload={redownload}
        onRefreshLink={(entry) => (refreshTarget = entry)}
      />
    {/if}
  </div>

  <footer class="statusbar">
    <span class="dot" class:online={connected}></span>
    <span>{connected ? "Connected" : "Disconnected"}</span>
    <span class="sep">·</span>
    <span>aria2c RPC</span>
    <span class="sep">·</span>
    <span>{allTasks.length} downloads</span>
    <span class="sep">·</span>
    <span>↓ {formatBytes(stats.downloadSpeed)}/s</span>
    <span class="sep">·</span>
    <span>↑ {formatBytes(totalUploadSpeed)}/s</span>
  </footer>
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
