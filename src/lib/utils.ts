import type { Download, HistoryEntry, UnifiedTask } from "./types";

export function isMagnet(raw: string): boolean {
  return raw.trim().toLowerCase().startsWith("magnet:");
}

export function isTorrent(d: Download): boolean {
  const path = d.files?.[0]?.path ?? "";
  return Boolean(
    d.bittorrent ||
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

export function getPercent(doneRaw: string, totalRaw: string): number {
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

export function formatEta(d: Download): string {
  const speed = Number(d.downloadSpeed) || 0;
  const rem = (Number(d.totalLength) || 0) - (Number(d.completedLength) || 0);
  if (speed <= 0 || rem <= 0) return "--";
  const sec = Math.floor(rem / speed);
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

export function downloadToTask(
  d: Download,
  kind: "running" | "queued"
): UnifiedTask {
  return {
    gid: d.gid,
    kind,
    name: getFileName(d),
    status: d.status,
    completedLength: d.completedLength,
    totalLength: d.totalLength,
    downloadSpeed: kind === "running" ? d.downloadSpeed : undefined,
    uploadSpeed: kind === "running" ? d.uploadSpeed : undefined,
    connections: d.connections,
    numSeeders: d.numSeeders,
    isTorrent: isTorrent(d),
    eta: kind === "running" ? formatEta(d) : undefined,
    errorMessage: d.errorMessage,
    path: d.files?.[0]?.path ?? "",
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
    errorMessage: h.errorMessage,
    path: h.path,
    url: h.url,
    finishedAt: h.finishedAt,
    rawHistory: h,
  };
}
