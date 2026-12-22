<script lang="ts">
  import type { Tab, UnifiedTask } from "#lib/types";
  import { formatBytes, formatTimeAgo, getFileBadge, getPercent } from "#lib/utils";

  interface Props {
    tasks: UnifiedTask[];
    activeTab: Tab;
    selectedGid: string | null;
    onSelect: (gid: string) => void;
    onCmd: (cmd: string, args?: Record<string, unknown>) => void;
    onNewTask: () => void;
  }

  let { tasks, activeTab, selectedGid, onSelect, onCmd, onNewTask }: Props = $props();

  function subtitle(item: UnifiedTask): string {
    if (item.kind === "running") {
      const base = `${formatBytes(item.completedLength)} of ${formatBytes(item.totalLength)} · ↓ ${formatBytes(item.downloadSpeed ?? 0)}/s`;
      return item.eta && item.eta !== "--" ? `${base} · ${item.eta} remaining` : base;
    }
    if (item.kind === "queued") {
      const lead = item.status === "paused" ? "Paused" : "Waiting";
      return `${lead} · ${formatBytes(item.completedLength)} of ${formatBytes(item.totalLength)} · Queued`;
    }
    if (item.status === "complete") {
      const sz = formatBytes(Number(item.totalLength) > 0 ? item.totalLength : item.completedLength);
      const ago = item.finishedAt ? ` · Finished ${formatTimeAgo(item.finishedAt)}` : "";
      return `Completed · ${sz}${ago}`;
    }
    if (item.status === "error") {
      return `Failed · ${item.errorMessage || "Download error"}`;
    }
    return `${item.status} · ${formatBytes(item.completedLength)} of ${formatBytes(item.totalLength)}`;
  }

  function rightReadout(item: UnifiedTask, pct: number): string {
    if (item.kind === "queued" && item.status === "waiting") return "Waiting";
    if (item.status === "error") return "Failed";
    return `${Math.round(pct)}%`;
  }
</script>

<div class="list-wrap">
  {#if activeTab === "history" && tasks.length > 0}
    <div class="list-subhead">
      <span>{tasks.length} completed / stopped</span>
      <button type="button" class="text-link danger" onclick={() => onCmd("clear_history")}>
        Clear History
      </button>
    </div>
  {/if}

  {#if tasks.length === 0}
    <div class="empty-state">
      <svg viewBox="0 0 24 24" width="38" height="38" stroke="currentColor" stroke-width="1.4" fill="none">
        <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M7 10l5 5 5-5M12 15V3" />
      </svg>
      <p>
        {activeTab === "all"
          ? "No downloads yet"
          : activeTab === "history"
            ? "No completed downloads yet"
            : activeTab === "torrents"
              ? "No torrent tasks yet"
              : `No ${activeTab === "running" ? "active" : "waiting"} tasks`}
      </p>
      {#if activeTab !== "history"}
        <button type="button" class="tool-btn" onclick={onNewTask}>Add a download</button>
      {/if}
    </div>
  {:else}
    <div class="row-stack">
      {#each tasks as item (item.gid)}
        {@const pct = getPercent(item.completedLength, item.totalLength)}
        {@const selected = selectedGid === item.gid}
        {@const badge = getFileBadge(item.name, item.isTorrent)}
        <div
          class="dl-row"
          class:selected
          class:is-done={item.status === "complete"}
          class:is-err={item.status === "error"}
          role="button"
          tabindex="0"
          onclick={() => onSelect(item.gid)}
          onkeydown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              onSelect(item.gid);
            }
          }}
        >
          <div class="dl-row-top">
            <div class="dl-icon" class:active={item.kind === "running"} class:bt={item.isTorrent}>
              {#if item.isTorrent}
                <svg viewBox="0 0 24 24" width="18" height="18" stroke="currentColor" stroke-width="1.7" fill="none">
                  <rect x="4" y="6" width="16" height="12" rx="2.2" />
                  <path d="m10 9.5 5 2.5-5 2.5z" />
                </svg>
              {:else if badge === "ISO"}
                <svg viewBox="0 0 24 24" width="18" height="18" stroke="currentColor" stroke-width="1.7" fill="none">
                  <circle cx="12" cy="12" r="8.5" />
                  <circle cx="12" cy="12" r="2.2" />
                  <path d="M9.5 7.5a5.2 5.2 0 0 1 6 1.2" />
                </svg>
              {:else if badge === "ZIP" || badge === "TAR" || badge === "RAR" || badge === "7Z"}
                <svg viewBox="0 0 24 24" width="18" height="18" stroke="currentColor" stroke-width="1.7" fill="none">
                  <path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z" />
                  <path d="M14 3v5h5M10 11v6M10 11h2M10 13.5h2M10 16h2" />
                </svg>
              {:else}
                <svg viewBox="0 0 24 24" width="18" height="18" stroke="currentColor" stroke-width="1.7" fill="none">
                  <path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z" />
                  <path d="M14 3v5h5" />
                </svg>
              {/if}
            </div>

            <div class="dl-meta">
              <div class="dl-title-line">
                <span class="dl-name" title={item.name}>{item.name}</span>
                <span class="dl-badge">{badge}</span>
              </div>
              <div class="dl-sub">{subtitle(item)}</div>
            </div>

            <div class="dl-right">
              <span class="dl-pct" class:err={item.status === "error"}>
                {rightReadout(item, pct)}
              </span>

              <div class="dl-quick" role="presentation" onclick={(e) => e.stopPropagation()}>
                {#if item.kind === "running"}
                  <button type="button" class="icon-btn" title="Pause" onclick={() => onCmd("pause_download", { gid: item.gid })}>
                    <svg viewBox="0 0 24 24" width="14" height="14" stroke="currentColor" stroke-width="2" fill="none">
                      <rect x="6" y="5" width="4" height="14" rx="1" />
                      <rect x="14" y="5" width="4" height="14" rx="1" />
                    </svg>
                  </button>
                {:else if item.kind === "queued"}
                  <button type="button" class="icon-btn" title="Resume" onclick={() => onCmd("resume_download", { gid: item.gid })}>
                    <svg viewBox="0 0 24 24" width="14" height="14" stroke="currentColor" stroke-width="2" fill="none">
                      <path d="M7 5v14l11-7z" />
                    </svg>
                  </button>
                {:else if item.path}
                  <button type="button" class="icon-btn" title="Reveal in folder" onclick={() => onCmd("reveal_in_folder", { path: item.path })}>
                    <svg viewBox="0 0 24 24" width="14" height="14" stroke="currentColor" stroke-width="1.9" fill="none">
                      <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z" />
                    </svg>
                  </button>
                {/if}
              </div>
            </div>
          </div>

          <div class="dl-bar-track">
            <div
              class="dl-bar-fill {item.status}"
              style="width: {pct.toFixed(1)}%"
            ></div>
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>
