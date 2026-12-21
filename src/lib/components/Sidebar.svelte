<script lang="ts">
  import type { Tab } from "#lib/types";

  interface Props {
    activeTab: Tab;
    counts: { all: number; running: number; queued: number; history: number };
    onTab: (tab: Tab) => void;
    onNewTask: () => void;
  }

  let { activeTab, counts, onTab, onNewTask }: Props = $props();
</script>

<aside class="sidebar">
  <div class="brand">
    <svg class="logo-svg" viewBox="0 0 32 32" width="30" height="30" aria-hidden="true">
      <rect x="2" y="2" width="28" height="28" rx="6" fill="var(--bg, #14100c)" stroke="var(--accent, #f2b729)" stroke-width="2.5" />
      <text x="16" y="21.5" text-anchor="middle" fill="var(--accent, #f2b729)" font-size="14" font-weight="800" font-family="inherit">Ar</text>
    </svg>
    <span>Argon</span>
  </div>

  <button class="new-btn" onclick={onNewTask}>
    <svg viewBox="0 0 24 24" width="16" height="16" stroke="currentColor" stroke-width="2.2" fill="none">
      <path d="M12 5v14M5 12h14" />
    </svg>
    New Task
  </button>

  <nav>
    <button class:active={activeTab === "all"} onclick={() => onTab("all")}>
      <span class="nav-label">
        <svg viewBox="0 0 24 24" width="16" height="16" stroke="currentColor" stroke-width="2" fill="none">
          <path d="M4 6h16M4 12h16M4 18h16" />
        </svg>
        All
      </span>
      <span class="count">{counts.all}</span>
    </button>

    <button class:active={activeTab === "running"} onclick={() => onTab("running")}>
      <span class="nav-label">
        <svg viewBox="0 0 24 24" width="16" height="16" stroke="currentColor" stroke-width="2" fill="none">
          <path d="M12 3v12m0 0 4-4m-4 4-4-4M4 19h16" />
        </svg>
        Downloading
      </span>
      <span class="count">{counts.running}</span>
    </button>

    <button class:active={activeTab === "queued"} onclick={() => onTab("queued")}>
      <span class="nav-label">
        <svg viewBox="0 0 24 24" width="16" height="16" stroke="currentColor" stroke-width="2" fill="none">
          <circle cx="12" cy="12" r="9" />
          <path d="M12 7v5l3 2" />
        </svg>
        Waiting
      </span>
      <span class="count">{counts.queued}</span>
    </button>

    <button class:active={activeTab === "history"} onclick={() => onTab("history")}>
      <span class="nav-label">
        <svg viewBox="0 0 24 24" width="16" height="16" stroke="currentColor" stroke-width="2" fill="none">
          <path d="M3 12a9 9 0 1 0 3-6.7L3 8m0-5v5h5" />
          <path d="M12 7v5l3 2" />
        </svg>
        History
      </span>
      <span class="count">{counts.history}</span>
    </button>
  </nav>

  <div class="sidebar-bottom">
    <button
      class="nav-settings"
      class:active={activeTab === "settings"}
      onclick={() => onTab("settings")}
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
