<script lang="ts">
  import type { HistoryEntry, UnifiedTask } from "#lib/types";
  import { formatBytes, formatDate, getPercent } from "#lib/utils";

  interface Props {
    item: UnifiedTask;
    expanded: boolean;
    onToggle: () => void;
    onCmd: (cmd: string, args?: Record<string, unknown>) => void;
    onRedownload: (url: string) => void;
    onRefreshLink: (entry: HistoryEntry) => void;
  }

  let {
    item,
    expanded,
    onToggle,
    onCmd,
    onRedownload,
    onRefreshLink,
  }: Props = $props();

  const pct = $derived(getPercent(item.completedLength, item.totalLength));
</script>

<div
  class="task-card"
  class:selected={expanded}
  role="button"
  tabindex="0"
  onclick={onToggle}
  onkeydown={(e) => e.key === "Enter" && onToggle()}
>
  <div class="task-top">
    <div class="task-info">
      <span class="task-name" title={item.name}>{item.name}</span>
      <span class="pill {item.status}">{item.status}</span>
    </div>

    <div class="task-actions" role="presentation" onclick={(e) => e.stopPropagation()}>
      {#if item.kind === "running"}
        <button class="icon-btn" title="Pause" onclick={() => onCmd("pause_download", { gid: item.gid })}>
          <svg viewBox="0 0 24 24" width="15" height="15" fill="currentColor">
            <path d="M6 5h4v14H6zm8 0h4v14h-4z" />
          </svg>
        </button>
        <button class="icon-btn danger" title="Stop" onclick={() => onCmd("stop_download", { gid: item.gid })}>
          <svg viewBox="0 0 24 24" width="15" height="15" fill="currentColor">
            <rect x="6" y="6" width="12" height="12" rx="1.5" />
          </svg>
        </button>
      {:else if item.kind === "queued"}
        <button class="icon-btn" title="Resume" onclick={() => onCmd("resume_download", { gid: item.gid })}>
          <svg viewBox="0 0 24 24" width="15" height="15" fill="currentColor">
            <path d="M8 5v14l11-7z" />
          </svg>
        </button>
        <button class="icon-btn danger" title="Remove" onclick={() => onCmd("stop_download", { gid: item.gid })}>
          <svg viewBox="0 0 24 24" width="15" height="15" stroke="currentColor" stroke-width="2" fill="none">
            <path d="M18 6 6 18M6 6l12 12" />
          </svg>
        </button>
      {:else}
        {#if item.path}
          <button class="icon-btn" title="Open file" onclick={() => onCmd("open_file", { path: item.path })}>
            <svg viewBox="0 0 24 24" width="15" height="15" stroke="currentColor" stroke-width="2" fill="none">
              <path d="M14 3h7v7M10 14 21 3M21 14v5a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5" />
            </svg>
          </button>
          <button class="icon-btn" title="Reveal in folder" onclick={() => onCmd("reveal_in_folder", { path: item.path })}>
            <svg viewBox="0 0 24 24" width="15" height="15" stroke="currentColor" stroke-width="2" fill="none">
              <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z" />
            </svg>
          </button>
        {/if}
        {#if item.status !== "complete" && item.path && item.rawHistory}
          <button class="icon-btn" title="Resume with new link" onclick={() => onRefreshLink(item.rawHistory!)}>
            <svg viewBox="0 0 24 24" width="15" height="15" stroke="currentColor" stroke-width="2" fill="none">
              <path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71" />
              <path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71" />
            </svg>
          </button>
        {/if}
        {#if item.url}
          <button class="icon-btn" title="Download again" onclick={() => onRedownload(item.url!)}>
            <svg viewBox="0 0 24 24" width="15" height="15" stroke="currentColor" stroke-width="2" fill="none">
              <path d="M3 12a9 9 0 1 0 3-6.7L3 8m0-5v5h5" />
            </svg>
          </button>
        {/if}
        <button class="icon-btn danger" title="Delete from history" onclick={() => onCmd("delete_history_item", { gid: item.gid })}>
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
      <div>
        <strong>Path:</strong>
        {item.path || (item.kind === "history" ? "Unavailable" : "Not assigned yet")}
      </div>
      {#if item.url}
        <div><strong>URL:</strong> {item.url}</div>
      {/if}
    </div>
  {/if}
</div>
