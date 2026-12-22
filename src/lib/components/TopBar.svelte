<script lang="ts">
  import type { Tab } from "#lib/types";
  import { formatBytes } from "#lib/utils";

  interface Props {
    activeTab: Tab;
    search: string;
    downloadSpeed: string | number;
    onTab: (tab: Tab) => void;
    onCmd: (cmd: string) => void;
    onNewTask: () => void;
  }

  let {
    activeTab,
    search = $bindable(""),
    downloadSpeed,
    onTab,
    onCmd,
    onNewTask,
  }: Props = $props();

  let searchEl = $state<HTMLInputElement | null>(null);

  const viewLabels: Record<Tab, string> = {
    all: "All",
    running: "Downloading",
    queued: "Waiting",
    history: "Completed",
    torrents: "Torrents",
    settings: "Settings",
  };

  function onKeydown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      if (activeTab === "settings") onTab("all");
      requestAnimationFrame(() => {
        searchEl?.focus();
        searchEl?.select();
      });
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<header class="cmdbar">
  <div class="cmd-left">
    <svg viewBox="0 0 32 32" width="26" height="26" aria-hidden="true">
      <rect x="2" y="2" width="28" height="28" rx="6" fill="var(--accent)" />
      <text
        x="16"
        y="21.5"
        text-anchor="middle"
        fill="var(--bg)"
        font-size="14"
        font-weight="800"
        font-family="inherit"
      >Ar</text>
    </svg>
    <span class="cmd-view">{viewLabels[activeTab]}</span>
  </div>

  <div class="cmd-search-wrap">
    <svg class="cmd-search-icon" viewBox="0 0 24 24" width="14" height="14" stroke="currentColor" stroke-width="2" fill="none">
      <circle cx="11" cy="11" r="7" />
      <path d="m20 20-3.5-3.5" />
    </svg>
    <input
      bind:this={searchEl}
      class="cmd-search"
      type="search"
      placeholder="Search downloads..."
      disabled={activeTab === "settings"}
      bind:value={search}
    />
    {#if !search && activeTab !== "settings"}
      <kbd class="cmd-kbd">Ctrl+K</kbd>
    {/if}
  </div>

  <div class="cmd-right">
    <button type="button" class="cmd-btn" onclick={() => onCmd("pause_all")}>
      <svg viewBox="0 0 24 24" width="13" height="13" stroke="currentColor" stroke-width="2" fill="none">
        <rect x="6" y="5" width="4" height="14" rx="1" />
        <rect x="14" y="5" width="4" height="14" rx="1" />
      </svg>
      <span>Pause All</span>
    </button>

    <button type="button" class="cmd-btn" onclick={() => onCmd("resume_all")}>
      <svg viewBox="0 0 24 24" width="13" height="13" stroke="currentColor" stroke-width="2" fill="none">
        <path d="M7 5v14l11-7z" />
      </svg>
      <span>Resume All</span>
    </button>

    <div class="cmd-speed" title="Global download speed">
      ↓ {formatBytes(downloadSpeed)}/s
    </div>

    <button
      type="button"
      class="cmd-gear"
      class:active={activeTab === "settings"}
      title="Settings"
      aria-label="Settings"
      onclick={() => onTab(activeTab === "settings" ? "all" : "settings")}
    >
      <svg viewBox="0 0 24 24" width="15" height="15" stroke="currentColor" stroke-width="1.9" fill="none">
        <circle cx="12" cy="12" r="3" />
        <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" />
      </svg>
    </button>

    <button type="button" class="cmd-new" onclick={onNewTask}>
      <svg viewBox="0 0 24 24" width="14" height="14" stroke="currentColor" stroke-width="2.6" fill="none">
        <path d="M12 5v14M5 12h14" />
      </svg>
      <span>New</span>
    </button>
  </div>
</header>
