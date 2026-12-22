import type { Download, HistoryEntry, UnifiedTask } from "./types";

export function isMagnet(raw: string): boolean {
  return raw.trim().toLowerCase().startsWith("magnet:");
}

export function isTorrent(d: Download): boolean {
  const path = d.files?.[0]?.path ?? "";
  return Boolean(
    d.bittorrent ||
      d.infoHash ||
      path.startsWith("[METADATA]") ||
      Number(d.uploadSpeed || 0) > 0 ||
      Number(d.numSeeders || 0) > 0
  );
}

export function getFileName(d: Download): string {
  const btName = d.bittorrent?.info?.name?.trim();
  if (btName) return btName;

  const path = d.files?.[0]?.path ?? "";
  if (!path) return `Task ${d.gid.slice(0, 8)}`;
  if (path.startsWith("[METADATA]")) {
    return `Fetching metadata… (${path.slice(10).trim() || d.gid.slice(0, 8)})`;
  }
  return path.split(/[\\/]/).pop() || d.gid;
}

export function getFileBadge(name: string, torrent = false): string {
  if (torrent) return "Torrent";
  const match = name.toLowerCase().match(/\.([a-z0-9]{1,4})$/);
  if (!match) return "FILE";
  const ext = match[1];
  if (ext === "xz" || ext === "gz" || ext === "bz2") return "TAR";
  return ext.toUpperCase();
}

export function getPercent(doneRaw: string | number, totalRaw: string | number): number {
  const done = Number(doneRaw) || 0;
  const total = Number(totalRaw) || 0;
  return total > 0 ? Math.min(100, (done / total) * 100) : 0;
}

export function formatBytes(raw: string | number): string {
  const bytes = Number(raw) || 0;
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 ** 2) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 ** 3) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
  return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
}

export function getEtaSeconds(d: Download): number {
  const speed = Number(d.downloadSpeed) || 0;
  const rem = (Number(d.totalLength) || 0) - (Number(d.completedLength) || 0);
  if (speed <= 0 || rem <= 0) return Number.POSITIVE_INFINITY;
  return Math.floor(rem / speed);
}

export function formatEta(d: Download): string {
  const sec = getEtaSeconds(d);
  if (!Number.isFinite(sec)) return "--";
  if (sec < 60) return `${sec}s`;
  const min = Math.floor(sec / 60);
  if (min < 60) return `${min}m ${sec % 60}s`;
  return `${Math.floor(min / 60)}h ${min % 60}m`;
}

export function formatDate(ts: number): string {
  if (!ts) return "";
  return new Date(ts * 1000).toLocaleString(undefined, {
    day: "2-digit",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function formatTimeAgo(ts: number): string {
  if (!ts) return "";
  const diff = Math.max(0, Math.floor(Date.now() / 1000 - ts));
  if (diff < 60) return "just now";
  const mins = Math.floor(diff / 60);
  if (mins < 60) return `${mins}m ago`;
  const hrs = Math.floor(mins / 60);
  if (hrs < 24) return `${hrs}h ago`;
  const days = Math.floor(hrs / 24);
  if (days === 1) return "yesterday";
  return `${days}d ago`;
}

export function formatRatio(uploadedRaw?: string, completedRaw?: string): string | null {
  if (uploadedRaw == null) return null;
  const completed = Number(completedRaw) || 0;
  if (completed <= 0) return "0.00";
  return ((Number(uploadedRaw) || 0) / completed).toFixed(2);
}

export function downloadToTask(d: Download, kind: "running" | "queued"): UnifiedTask {
  return {
    gid: d.gid,
    kind,
    name: getFileName(d),
    status: d.status,
    completedLength: d.completedLength,
    totalLength: d.totalLength,
    downloadSpeed: kind === "running" ? d.downloadSpeed : undefined,
    uploadSpeed: kind === "running" ? d.uploadSpeed : undefined,
    uploadedLength: d.uploadedLength,
    connections: d.connections,
    numSeeders: d.numSeeders,
    infoHash: d.infoHash,
    isTorrent: isTorrent(d),
    eta: kind === "running" ? formatEta(d) : undefined,
    etaSeconds: kind === "running" ? getEtaSeconds(d) : Number.POSITIVE_INFINITY,
    errorMessage: d.errorMessage,
    path: d.files?.[0]?.path ?? "",
    files: d.files ?? [],
  };
}

export function historyToTask(h: HistoryEntry): UnifiedTask {
  return {
    gid: h.gid,
    kind: "history",
    name: h.name,
    status: h.status,
    completedLength: h.completedLength,
    totalLength: h.totalLength,
    isTorrent: Boolean(h.url && isMagnet(h.url)),
    etaSeconds: Number.POSITIVE_INFINITY,
    errorMessage: h.errorMessage,
    path: h.path,
    files: h.path
      ? [{ path: h.path, length: h.totalLength, completedLength: h.completedLength, selected: "true" }]
      : [],
    url: h.url,
    finishedAt: h.finishedAt,
    rawHistory: h,
  };
}
