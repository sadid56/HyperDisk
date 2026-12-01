import {
  Folder,
  Image,
  Film,
  Archive,
  Code2,
  FileText,
  Music,
  File,
  LucideIcon,
} from 'lucide-react';

export function formatBytes(bytes: number): string {
  if (bytes <= 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB', 'TB', 'PB'];
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(1000)), units.length - 1);
  const value = bytes / Math.pow(1000, i);
  const decimals = i === 0 ? 0 : i >= 3 ? 2 : 1;
  return `${value.toFixed(decimals)} ${units[i]}`;
}

export function formatDate(timestamp?: number): string {
  if (!timestamp) return '';
  const date = new Date(timestamp * 1000);
  return date.toLocaleDateString(undefined, {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
  });
}

export function truncate(str: string, n: number): string {
  return str.length > n ? str.slice(0, n - 1) + '…' : str;
}

export interface FileCategoryInfo {
  Icon: LucideIcon;
  label: string;
  color: string;
}

export function getFileCategory(name: string, isDirectory?: boolean): FileCategoryInfo {
  if (isDirectory) return { Icon: Folder, label: "Folder", color: "text-amber-400" };

  const ext = name.split(".").pop()?.toLowerCase();
  switch (ext) {
    case "png":
    case "jpg":
    case "jpeg":
    case "webp":
    case "gif":
    case "svg":
    case "ico":
      return { Icon: Image, label: "Image", color: "text-pink-400" };
    case "mp4":
    case "mkv":
    case "mov":
    case "avi":
    case "webm":
      return { Icon: Film, label: "Video", color: "text-purple-400" };
    case "zip":
    case "tar":
    case "gz":
    case "rar":
    case "7z":
    case "dmg":
    case "iso":
      return { Icon: Archive, label: "Archive", color: "text-red-400" };
    case "js":
    case "ts":
    case "tsx":
    case "jsx":
    case "html":
    case "css":
    case "json":
    case "py":
    case "go":
    case "rs":
    case "cpp":
    case "c":
    case "java":
    case "sh":
      return { Icon: Code2, label: "Code", color: "text-blue-400" };
    case "pdf":
    case "doc":
    case "docx":
    case "txt":
    case "md":
    case "csv":
    case "xlsx":
      return { Icon: FileText, label: "Document", color: "text-emerald-400" };
    case "mp3":
    case "wav":
    case "flac":
    case "m4a":
    case "ogg":
      return { Icon: Music, label: "Audio", color: "text-teal-400" };
    default:
      return { Icon: File, label: "File", color: "text-slate-400" };
  }
}

const SUNBURST_SPECTRUM_HUES = [198, 154, 34, 336, 264, 14, 174, 222, 84, 294, 46, 352];

function hashString(str: string): number {
  let hash = 0;
  for (let i = 0; i < str.length; i++) {
    hash = (hash << 5) - hash + str.charCodeAt(i);
    hash |= 0;
  }
  return Math.abs(hash);
}

function getSemanticFileHue(name: string): number | null {
  const bucket = getStorageBucket(name, false);
  switch (bucket) {
    case "apps":
      return 222;
    case "docs":
      return 154;
    case "media": {
      const { label } = getFileCategory(name, false);
      if (label === "Video") return 268;
      if (label === "Audio") return 174;
      return 334;
    }
    case "dev":
      return 198;
    default: {
      const { label } = getFileCategory(name, false);
      if (label === "Archive") return 14;
      return null;
    }
  }
}

export function getNodeHueAndColor(
  name: string,
  depth: number,
  isDirectory = true,
  siblingIndex?: number,
  parentHue?: number,
): { hue: number; color: string } {
  const hash = hashString(name);

  let hue: number;
  if (depth > 0 && parentHue !== undefined) {
    const step = siblingIndex !== undefined ? ((siblingIndex % 6) - 2.5) * 8 : ((hash % 18) - 9);
    hue = (parentHue + step + 360) % 360;
  } else if (!isDirectory) {
    const semantic = getSemanticFileHue(name);
    const baseHue = semantic ?? SUNBURST_SPECTRUM_HUES[hash % SUNBURST_SPECTRUM_HUES.length];
    const jitter = ((hash >> 3) % 14) - 7;
    hue = (baseHue + jitter + 360) % 360;
  } else {
    const paletteIdx =
      siblingIndex !== undefined ? siblingIndex % SUNBURST_SPECTRUM_HUES.length : hash % SUNBURST_SPECTRUM_HUES.length;
    const baseHue = SUNBURST_SPECTRUM_HUES[paletteIdx];
    const jitter = siblingIndex !== undefined ? ((hash % 9) - 4) : ((hash >> 3) % 16) - 8;
    hue = (baseHue + jitter + 360) % 360;
  }

  const saturation = Math.max(76 - depth * 6, 52);
  const lightness = Math.min(54 + depth * 6, 66);
  return {
    hue,
    color: `hsl(${Math.round(hue)}, ${saturation}%, ${lightness}%)`,
  };
}

export function getNodeColor(name: string, depth: number): string {
  return getNodeHueAndColor(name, depth).color;
}

export type StorageBucket = "apps" | "docs" | "media" | "dev" | "system";

const APP_EXTS = new Set(["app", "exe", "dmg", "pkg", "msi", "deb", "rpm", "apk", "jar", "appimage"]);
const EXTRA_DOC_EXTS = new Set(["xls", "ppt", "pptx", "epub", "pages", "key", "numbers", "odt", "ods", "odp"]);
const EXTRA_MEDIA_EXTS = new Set(["heic", "tiff", "psd", "ai", "flv", "m4v", "3gp", "aac", "wma"]);
const EXTRA_DEV_EXTS = new Set(["h", "hpp", "yaml", "yml", "toml", "swift", "kt", "php", "rb", "sql", "cs", "scala", "pl", "pm", "r", "dart"]);

export function getStorageBucket(name: string, isDirectory?: boolean): StorageBucket {
  if (isDirectory) return "system";
  const ext = name.includes(".") ? name.split(".").pop()?.toLowerCase() ?? "" : "";
  if (APP_EXTS.has(ext)) return "apps";

  const { label } = getFileCategory(name, false);
  if (label === "Image" || label === "Video" || label === "Audio" || EXTRA_MEDIA_EXTS.has(ext)) {
    return "media";
  }
  if (label === "Document" || EXTRA_DOC_EXTS.has(ext)) {
    return "docs";
  }
  if (label === "Code" || EXTRA_DEV_EXTS.has(ext)) {
    return "dev";
  }
  return "system";
}
