<script lang="ts">
  import type { Tab } from "#lib/types";
  import { formatBytes } from "#lib/utils";

  interface Props {
    activeTab: Tab;
    counts: {
      all: number;
      running: number;
      queued: number;
      history: number;
      torrents: number;
    };
    downSpeed: string | number;
    upSpeed: string | number;
    samples: number[];
    onTab: (tab: Tab) => void;
  }

  let { activeTab, counts, downSpeed, upSpeed, samples, onTab }: Props = $props();

  const W = 180;
  const H = 64;
  const PAD_TOP = 6;
  const PAD_BOT = 4;

  const spark = $derived.by(() => {
    const pts =
      samples.length >= 2
        ? samples
        : samples.length === 1
          ? [samples[0], samples[0]]
          : [0, 0];
    const maxVal = Math.max(...pts, 1024);
    const usableH = H - PAD_TOP - PAD_BOT;
    const coords = pts.map((v, i) => {
      const x = (i / Math.max(1, pts.length - 1)) * W;
      const y = PAD_TOP + usableH - (v / maxVal) * usableH;
      return { x, y };
    });
    const line = coords
      .map((p, i) => `${i === 0 ? "M" : "L"}${p.x.toFixed(1)},${p.y.toFixed(1)}`)
      .join(" ");
    const area = `${line} L${W},${H} L0,${H} Z`;
    return { line, area };
  });
</script>

<aside class="side-nav" aria-label="Filters">
  <nav class="filter-list">
    <button type="button" class="filter-btn" class:active={activeTab === "all"} onclick={() => onTab("all")}>
      <span class="filter-label">
        <svg viewBox="0 0 24 24" width="16" height="16" stroke="currentColor" stroke-width="1.8" fill="none">
          <rect x="4" y="4" width="6" height="6" rx="1.2" />
          <rect x="14" y="4" width="6" height="6" rx="1.2" />
          <rect x="4" y="14" width="6" height="6" rx="1.2" />
          <rect x="14" y="14" width="6" height="6" rx="1.2" />
        </svg>
        <span>All</span>
      </span>
      <span class="filter-badge">{counts.all}</span>
    </button>

    <button type="button" class="filter-btn" class:active={activeTab === "running"} onclick={() => onTab("running")}>
      <span class="filter-label">
        <svg viewBox="0 0 24 24" width="16" height="16" stroke="currentColor" stroke-width="1.8" fill="none">
          <path d="M12 4v11m0 0 4-4m-4 4-4-4M5 19h14" />
        </svg>
        <span>Downloading</span>
      </span>
      <span class="filter-badge">{counts.running}</span>
    </button>

    <button type="button" class="filter-btn" class:active={activeTab === "queued"} onclick={() => onTab("queued")}>
      <span class="filter-label">
        <svg viewBox="0 0 24 24" width="16" height="16" stroke="currentColor" stroke-width="1.8" fill="none">
          <circle cx="12" cy="12" r="8" />
          <path d="M12 8v4l2.8 2" />
        </svg>
        <span>Waiting</span>
      </span>
      <span class="filter-badge">{counts.queued}</span>
    </button>

    <button type="button" class="filter-btn" class:active={activeTab === "history"} onclick={() => onTab("history")}>
      <span class="filter-label">
        <svg viewBox="0 0 24 24" width="16" height="16" stroke="currentColor" stroke-width="1.8" fill="none">
          <circle cx="12" cy="12" r="8" />
          <path d="m8.8 12.2 2.2 2.2 4.5-4.6" />
        </svg>
        <span>Completed</span>
      </span>
      <span class="filter-badge">{counts.history}</span>
    </button>

    <button type="button" class="filter-btn" class:active={activeTab === "torrents"} onclick={() => onTab("torrents")}>
      <span class="filter-label">
        <svg viewBox="0 0 24 24" width="16" height="16" stroke="currentColor" stroke-width="1.8" fill="none">
          <circle cx="6" cy="12" r="2.2" />
          <circle cx="18" cy="6.5" r="2.2" />
          <circle cx="18" cy="17.5" r="2.2" />
          <path d="M8.1 11 15.9 7.5M8.1 13l7.8 3.5" />
        </svg>
        <span>Torrents</span>
      </span>
      <span class="filter-badge">{counts.torrents}</span>
    </button>
  </nav>

  <div class="throughput-card">
    <span class="tp-title">Global Throughput</span>
    <div class="tp-stats">
      <span>↓ {formatBytes(downSpeed)}/s</span>
      <span>↑ {formatBytes(upSpeed)}/s</span>
    </div>
    <svg class="tp-svg" viewBox="0 0 {W} {H}" preserveAspectRatio="none" aria-hidden="true">
      <defs>
        <linearGradient id="argon-global-spark" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stop-color="var(--accent)" stop-opacity="0.34" />
          <stop offset="100%" stop-color="var(--accent)" stop-opacity="0.02" />
        </linearGradient>
      </defs>
      <path d={spark.area} fill="url(#argon-global-spark)" />
      <path d={spark.line} fill="none" stroke="var(--accent)" stroke-width="1.8" stroke-linejoin="round" />
    </svg>
  </div>
</aside>
