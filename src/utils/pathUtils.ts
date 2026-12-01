import { FileNode } from "../types";

export function getFullPath(nodeId: number, flatNodes: FileNode[]): string {
  const node = flatNodes[nodeId];
  if (!node) return "";

  const trail: string[] = [];
  let curr: FileNode | null = node;

  while (curr) {
    if (curr.parentId == null) {
      // Root node holds the base absolute path
      trail.unshift(curr.path || "");
      break;
    } else {
      trail.unshift(curr.name);
    }
    curr = curr.parentId !== null && flatNodes[curr.parentId] ? flatNodes[curr.parentId] : null;
  }

  const basePath = trail[0];
  const relativeParts = trail.slice(1);
  if (!basePath) return relativeParts.join("/");

  // Determine if it's Windows or Unix path format from the base path
  const isWindows = basePath.includes("\\") || (basePath.length >= 2 && basePath[1] === ":");
  const separator = isWindows ? "\\" : "/";

  let fullPath = basePath;
  for (const part of relativeParts) {
    if (!fullPath.endsWith(separator)) {
      fullPath += separator;
    }
    fullPath += part;
  }
  return fullPath;
}

export function getPathBasename(fullPath: string): string {
  if (!fullPath) return "";
  const trimmed = fullPath.replace(/[\\/]+$/, "");
  if (!trimmed) return fullPath;
  const lastSep = Math.max(trimmed.lastIndexOf("/"), trimmed.lastIndexOf("\\"));
  return lastSep >= 0 ? trimmed.slice(lastSep + 1) : trimmed;
}

export function getPathDirname(fullPath: string): string | null {
  if (!fullPath) return null;
  const trimmed = fullPath.replace(/[\\/]+$/, "");
  const lastSep = Math.max(trimmed.lastIndexOf("/"), trimmed.lastIndexOf("\\"));
  if (lastSep <= 0) return null;
  const dir = trimmed.slice(0, lastSep);
  return /^[A-Za-z]:$/.test(dir) ? `${dir}\\` : dir;
}

export function shortenPath(fullPath: string): string {
  const unixMatch =
    fullPath.match(/^\/Users\/[^/]+(.*)$/) || fullPath.match(/^\/home\/[^/]+(.*)$/);
  if (unixMatch) return `~${unixMatch[1]}`;

  const winMatch = fullPath.match(/^[A-Za-z]:\\Users\\[^\\]+(.*)$/);
  if (winMatch) return `~${winMatch[1]}`;

  return fullPath;
}

export function isMacPlatform(): boolean {
  return typeof navigator !== "undefined" && navigator.userAgent.toLowerCase().includes("mac");
}
