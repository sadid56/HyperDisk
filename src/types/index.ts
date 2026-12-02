export interface FileNode {
  id: number;
  name: string;
  path: string;
  isDirectory?: boolean;
  isSymlink?: boolean;
  size: number;
  childIds: number[];
  parentId: number | null;
  createdAt?: number;
}

export interface Slice {
  node: FileNode;
  depth: number;
  startAngle: number;
  endAngle: number;
  innerRadius: number;
  outerRadius: number;
  color?: string;
}

export interface DiskSpaceInfo {
  total: number;
  available: number;
}

export interface SystemDrive {
  is_system: boolean;
  name: string;
  mount_point: string;
  total_space: number;
  available_space: number;
  file_system: string;
  is_removable: boolean;
  is_read_only: boolean;
  smart_status: string;
}

export interface UserFolder {
  name: string;
  path: string;
  exists: boolean;
  size?: number;
}

export interface DirectoryEntry {
  name: string;
  path: string;
  isDirectory: boolean;
  size: number;
}

export interface PagedCleanupDetails {
  items: DirectoryEntry[];
  total: number;
  hasMore: boolean;
}

export interface ProgressPayload {
  scanId?: string;
  path: string;
  count: number;
}

export interface ScanDeltaPayload {
  scanId: string;
  added: FileNode[];
  updated: FileNode[];
  path: string;
  count: number;
  done: boolean;
}

export interface ScanCompletePayload {
  scanId: string;
  count: number;
  totalNodes: number;
  skipped: number;
}

export interface ScanErrorPayload {
  scanId: string;
  message: string;
}

export interface ToastMessage {
  id: string;
  title: string;
  message: string;
  type?: 'success' | 'error' | 'info';
}

export interface LargeFile {
  name: string;
  path: string;
  size: number;
  file_type: string;
}

export interface CleanupSuggestion {
  id: string;
  title: string;
  desc: string;
  size: number;
  safety?: "safe" | "review";
}

export interface CleanupResult {
  deletedCount: number;
  skippedCount: number;
  freedBytes: number;
}

export interface DuplicateGroup {
  name: string;
  size: number;
  count: number;
  total_waste: number;
  paths: string[];
}

export interface AppLeftover {
  path: string;
  kind: string;
  size: number;
}

export interface InstalledApp {
  name: string;
  path: string;
  bundleId: string;
  appSize: number;
  leftovers: AppLeftover[];
  leftoverSize: number;
  isOrphan: boolean;
  canUninstall: boolean;
  isSystemApp: boolean;
  safety: "safe" | "caution" | "risk";
  safetyReason: string;
  iconDataUrl?: string | null;
}

export interface RemoveSafetyReport {
  blocked: boolean;
  blockReasons: string[];
  warnings: string[];
  runningProcesses: string[];
}

export interface DevBloatItem {
  name: string;
  projectName: string;
  path: string;
  kind: string;
  size: number;
  daysOld: number;
}
