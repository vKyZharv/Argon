<script lang="ts">
  import type { HistoryEntry, UnifiedTask } from "#lib/types";
  import { formatBytes, formatRatio, getFileBadge, getPercent } from "#lib/utils";

  interface Props {
    item: UnifiedTask;
    peakSpeed: number;
    onClose: () => void;
    onCmd: (cmd: string, args?: Record<string, unknown>) => void;
    onRedownload: (url: string) => void;
    onRefreshLink: (entry: HistoryEntry) => void;
  }

  let { item, peakSpeed, onClose, onCmd, onRedownload, onRefreshLink }: Props = $props();

  let copiedHash = $state(false);

  const pct = $derived(getPercent(item.completedLength, item.totalLength));
  const badge = $derived(getFileBadge(item.name, item.isTorrent));
  const remainingBytes = $derived(
    Math.max(0, (Number(item.totalLength) || 0) - (Number(item.completedLength) || 0))
  );
  const ratio = $derived(formatRatio(item.uploadedLength, item.completedLength));
  const selectedFileCount = $derived(item.files.filter((f) => f.selected !== "false").length);

  // Ring geometry
  const R = 48;
  const CIRC = 2 * Math.PI * R;
  const dashOffset = $derived(CIRC * (1 - pct / 100));

  function statusText(status: string): string {
    if (status === "active") return "Downloading";
    if (status === "complete") return "Completed";
    if (status === "paused") return "Paused";
    if (status === "waiting") return "Waiting";
    if (status === "error") return "Failed";
    return status;
  }

  function fileBase(path: string): string {
    return path.split(/[\\/]/).pop() || path || "Unnamed file";
  }

  async function copyHash() {
    if (!item.infoHash) return;
    try {
      await navigator.clipboard.writeText(item.infoHash);
      copiedHash = true;
      setTimeout(() => (copiedHash = false), 1400);
    } catch {
      // Ignore clipboard failures
    }
  }
</script>

<aside class="detail-pane" aria-label="Task details">
  <div class="detail-card">
    <div class="detail-head">
      <div class="detail-title-wrap">
        <h2 class="detail-title" title={item.name}>{item.name}</h2>
        <div class="detail-tags">
          <span class="dl-badge">{badge}</span>
          <span class="status-dot {item.status}"></span>
          <span class="detail-status-text">{statusText(item.status)}</span>
        </div>
      </div>
      <button type="button" class="detail-close" title="Close details" onclick={onClose}>×</button>
    </div>

    <div class="ring-wrap">
      <svg class="ring-svg" viewBox="0 0 116 116" aria-hidden="true">
        <circle
          cx="58"
          cy="58"
          r={R}
          fill="none"
          stroke="color-mix(in srgb, var(--text) 10%, transparent)"
          stroke-width="7"
        />
        {#if pct > 0}
          <circle
            cx="58"
            cy="58"
            r={R}
            fill="none"
            stroke={item.status === "error" ? "var(--danger)" : "var(--accent)"}
            stroke-width="7"
            stroke-linecap="round"
            stroke-dasharray={CIRC}
            stroke-dashoffset={dashOffset}
            transform="rotate(-90 58 58)"
          />
        {/if}
        <text
          x="58"
          y="63"
          text-anchor="middle"
          fill={item.status === "error" ? "var(--danger)" : "var(--accent)"}
          font-size="22"
          font-weight="700"
        >{Math.round(pct)}%</text>
      </svg>
      <div class="ring-sub">
        {statusText(item.status)}
        {#if item.kind === "running"}
          · {formatBytes(item.downloadSpeed ?? 0)}/s
        {:else if item.status === "complete"}
          · {formatBytes(item.totalLength || item.completedLength)}
        {/if}
      </div>
    </div>

    <div class="stat-grid">
      <div class="stat-tile">
        <span class="stat-k">Down</span>
        <span class="stat-v">{item.kind === "running" ? `${formatBytes(item.downloadSpeed ?? 0)}/s` : "--"}</span>
        <span class="stat-s">Peak: {formatBytes(peakSpeed)}/s</span>
      </div>

      <div class="stat-tile">
        <span class="stat-k">Up</span>
        <span class="stat-v">{item.isTorrent && item.kind === "running" ? `${formatBytes(item.uploadSpeed ?? 0)}/s` : "--"}</span>
        <span class="stat-s">
          {item.uploadedLength != null
            ? `Sent: ${formatBytes(item.uploadedLength)}`
            : item.isTorrent
              ? "BitTorrent"
              : "Direct HTTP"}
        </span>
      </div>

      <div class="stat-tile">
        <span class="stat-k">{item.isTorrent ? (ratio != null ? "Ratio" : "Seeds") : "Connections"}</span>
        <span class="stat-v">
          {#if item.isTorrent && ratio != null}
            {ratio}
          {:else if item.isTorrent}
            {item.numSeeders ?? "0"} / {item.connections ?? "0"}
          {:else}
            {item.connections ?? "0"}
          {/if}
        </span>
        <span class="stat-s">
          {#if item.isTorrent}
            Seeds: {item.numSeeders ?? "0"} · Peers: {item.connections ?? "0"}
          {:else}
            Active links
          {/if}
        </span>
      </div>

      <div class="stat-tile">
        <span class="stat-k">ETA</span>
        <span class="stat-v">
          {item.kind === "running" ? item.eta ?? "--" : item.status === "complete" ? "Done" : "--"}
        </span>
        <span class="stat-s">{formatBytes(remainingBytes)} remaining</span>
      </div>
    </div>

    {#if item.errorMessage}
      <div class="detail-err">{item.errorMessage}</div>
    {/if}

    <div class="detail-meta-list">
      <div class="detail-meta-row">
        <span class="meta-k">Save Path</span>
        <span class="meta-v mono" title={item.path}>{item.path || "Not assigned yet"}</span>
      </div>

      {#if item.infoHash}
        <div class="detail-meta-row">
          <span class="meta-k">Info Hash</span>
          <div class="hash-wrap">
            <span class="meta-v mono" title={item.infoHash}>{item.infoHash}</span>
            <button type="button" class="mini-icon-btn" title="Copy info hash" onclick={copyHash}>
              {#if copiedHash}
                ✓
              {:else}
                <svg viewBox="0 0 24 24" width="13" height="13" stroke="currentColor" stroke-width="2" fill="none">
                  <rect x="9" y="9" width="11" height="11" rx="2" />
                  <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
                </svg>
              {/if}
            </button>
          </div>
        </div>
      {:else if item.url}
        <div class="detail-meta-row">
          <span class="meta-k">Source</span>
          <span class="meta-v mono" title={item.url}>{item.url}</span>
        </div>
      {/if}
    </div>

    <div class="detail-files">
      <div class="detail-files-head">
        <span>Files ({selectedFileCount}{item.files.length > 0 && selectedFileCount !== item.files.length ? `/${item.files.length}` : ""})</span>
      </div>
      {#if item.files.length === 0}
        <p class="detail-empty">No files reported yet.</p>
      {:else}
        <div class="detail-file-list">
          {#each item.files as f, idx (`${f.path}:${idx}`)}
            {@const skipped = f.selected === "false"}
            <div class="detail-file-row" class:skipped>
              <span class="check-box" class:checked={!skipped}>{skipped ? "" : "✓"}</span>
              <span class="detail-file-name" title={f.path}>{fileBase(f.path)}</span>
              <span class="detail-file-size">
                {#if skipped}
                  Skip
                {:else if f.length}
                  {formatBytes(f.length)}
                {/if}
              </span>
            </div>
          {/each}
        </div>
      {/if}
    </div>

    <div class="detail-actions">
      {#if item.kind === "running"}
        <button type="button" class="tool-btn" onclick={() => onCmd("pause_download", { gid: item.gid })}>Pause</button>
      {:else if item.kind === "queued"}
        <button type="button" class="tool-btn" onclick={() => onCmd("resume_download", { gid: item.gid })}>Resume</button>
      {:else if item.path}
        <button type="button" class="tool-btn" onclick={() => onCmd("open_file", { path: item.path })}>Open</button>
      {/if}

      {#if item.path}
        <button type="button" class="tool-btn" onclick={() => onCmd("reveal_in_folder", { path: item.path })}>Folder</button>
      {/if}

      {#if item.kind === "history" && item.status !== "complete" && item.path && item.rawHistory}
        <button type="button" class="tool-btn" onclick={() => onRefreshLink(item.rawHistory!)}>New Link</button>
      {:else if item.kind === "history" && item.url}
        <button type="button" class="tool-btn" onclick={() => onRedownload(item.url!)}>Retry</button>
      {/if}

      <button
        type="button"
        class="tool-btn danger-outline"
        onclick={() =>
          item.kind === "history"
            ? onCmd("delete_history_item", { gid: item.gid })
            : onCmd("stop_download", { gid: item.gid })}
      >
        {item.kind === "history" ? "Delete" : "Remove"}
      </button>
    </div>
  </div>
</aside>
