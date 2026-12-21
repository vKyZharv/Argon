export interface AriaFile {
  path: string;
}

export interface BitTorrentInfo {
  name: string;
}

export interface BitTorrentMeta {
  info?: BitTorrentInfo | null;
}

export interface Download {
  gid: string;
  status: string;
  completedLength: string;
  totalLength: string;
  downloadSpeed: string;
  uploadSpeed?: string;
  connections?: string;
  numSeeders?: string;
  errorMessage: string;
  files: AriaFile[];
  followedBy?: string[];
  bittorrent?: BitTorrentMeta | null;
}

export interface DownloadLists {
  running: Download[];
  queued: Download[];
  stopped: Download[];
}

export interface GlobalStat {
  downloadSpeed: string;
  numActive: string;
  numWaiting: string;
  numStopped: string;
}

export interface HistoryEntry {
  gid: string;
  name: string;
  path: string;
  url: string;
  status: string;
  totalLength: string;
  completedLength: string;
  errorMessage: string;
  finishedAt: number;
}

export interface UnifiedTask {
  gid: string;
  kind: "running" | "queued" | "history";
  name: string;
  status: string;
  completedLength: string;
  totalLength: string;
  downloadSpeed?: string;
  uploadSpeed?: string;
  connections?: string;
  numSeeders?: string;
  isTorrent?: boolean;
  eta?: string;
  errorMessage: string;
  path: string;
  url?: string;
  finishedAt?: number;
  rawHistory?: HistoryEntry;
}

export interface RpcConfig {
  host: string;
  port: number;
  secret: string | null;
}

export interface AppConfig {
  download_directory: string;
  max_concurrent_downloads: number;
  max_connections: number;
  splits: number;
  max_download_limit: string;
  theme: string;
  rpc: RpcConfig;
}

export interface SettingsPayload {
  config: AppConfig;
  themes: string[];
  configPath: string;
}

export interface TorrentFileEntry {
  index: number;
  path: string;
  length: number;
}

export interface TorrentPreview {
  name: string;
  totalLength: number;
  files: TorrentFileEntry[];
}

export interface QueuedTorrent {
  id: string;
  fileName: string;
  bytes: number[];
  preview: TorrentPreview;
  selected: number[];
}

export type ThemeConfig = Record<string, string>;
export type Tab = "all" | "running" | "queued" | "history" | "settings";
