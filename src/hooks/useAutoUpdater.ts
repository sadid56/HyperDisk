import { useState, useEffect, useCallback, useRef } from "react";
import { check, Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { openUrl } from "@tauri-apps/plugin-opener";
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { showToast } from "../providers/ToastProvider";

const GITHUB_RELEASES_API = "https://api.github.com/repos/sadid56/HyperDisk/releases?per_page=10";
const GITHUB_RELEASES_LATEST_URL = "https://github.com/sadid56/HyperDisk/releases/latest";

export interface UpdateInfo {
  version: string;
  date?: string;
  body?: string;
  releaseUrl?: string;
  canAutoInstall: boolean;
  directDownloadUrl?: string;
  assetName?: string;
}

interface GitHubAsset {
  name: string;
  browser_download_url: string;
  size?: number;
}

function detectPlatformFamily(): "windows" | "macos" | "linux" {
  const ua = `${navigator.userAgent} ${navigator.platform}`.toLowerCase();
  if (ua.includes("win")) return "windows";
  if (ua.includes("mac")) return "macos";
  return "linux";
}

function detectIsArm64(): boolean {
  const ua = `${navigator.userAgent} ${navigator.platform}`.toLowerCase();
  return ua.includes("arm64") || ua.includes("aarch64");
}

function pickPlatformReleaseAsset(
  assets: GitHubAsset[] | undefined,
  preferredFormat?: string | null,
): GitHubAsset | null {
  if (!Array.isArray(assets) || assets.length === 0) return null;
  const os = detectPlatformFamily();
  const isArm64 = detectIsArm64();
  const pref = preferredFormat?.toLowerCase() ?? null;

  const scoreAsset = (name: string): number => {
    const lower = name.toLowerCase();
    if (lower.endsWith(".sig") || lower.endsWith(".json") || lower.endsWith(".sha256")) {
      return -1;
    }

    let archBonus = 0;
    const mentionsArm = lower.includes("arm64") || lower.includes("aarch64");
    const mentionsX64 = lower.includes("x64") || lower.includes("x86_64") || lower.includes("amd64");
    if (isArm64) {
      if (mentionsArm) archBonus = 20;
      else if (mentionsX64) archBonus = -10;
    } else {
      if (mentionsX64) archBonus = 20;
      else if (mentionsArm) archBonus = -10;
    }

    if (os === "windows") {
      if (pref === "msi") {
        if (lower.endsWith(".msi")) return 120 + archBonus;
        if (lower.endsWith(".exe")) return 90 + archBonus;
        return -1;
      }
      if (lower.endsWith(".exe")) return 120 + archBonus;
      if (lower.endsWith(".msi")) return 90 + archBonus;
      return -1;
    }

    if (os === "macos") {
      if (lower.endsWith(".app.tar.gz") || lower.endsWith(".tar.gz")) return 120 + archBonus;
      if (lower.endsWith(".dmg")) return 90 + archBonus;
      return -1;
    }

    if (pref === "deb") {
      if (lower.endsWith(".deb")) return 120 + archBonus;
      if (lower.endsWith(".appimage")) return 100 + archBonus;
      if (lower.endsWith(".rpm")) return 75 + archBonus;
      return -1;
    }
    if (pref === "rpm") {
      if (lower.endsWith(".rpm")) return 120 + archBonus;
      if (lower.endsWith(".appimage")) return 100 + archBonus;
      if (lower.endsWith(".deb")) return 75 + archBonus;
      return -1;
    }

    // Default / AppImage on Linux
    if (lower.endsWith(".appimage")) return 120 + archBonus;
    if (lower.endsWith(".deb")) return 85 + archBonus;
    if (lower.endsWith(".rpm")) return 75 + archBonus;
    return -1;
  };

  let best: GitHubAsset | null = null;
  let bestScore = 0;
  for (const asset of assets) {
    const score = scoreAsset(asset.name || "");
    if (score > bestScore && asset.browser_download_url) {
      bestScore = score;
      best = asset;
    }
  }
  return best;
}

import tauriConfig from "../../core/tauri.conf.json";

const signedUpdatesEnabled = Boolean(tauriConfig.plugins.updater.pubkey);
const normalizeVersion = (v: string): string => v.trim().replace(/^v/i, "");

// Helper function to compare semantic versions (e.g., 2.10.1 > 2.2.0)
const isNewerVersion = (current: string, latest: string): boolean => {
  const cleanCurrent = normalizeVersion(current).split(".").map((n) => parseInt(n, 10) || 0);
  const cleanLatest = normalizeVersion(latest).split(".").map((n) => parseInt(n, 10) || 0);
  for (let i = 0; i < Math.max(cleanCurrent.length, cleanLatest.length); i++) {
    const c = cleanCurrent[i] || 0;
    const l = cleanLatest[i] || 0;
    if (l > c) return true;
    if (c > l) return false;
  }
  return false;
};

export function useAutoUpdater() {
  const [checking, setChecking] = useState(false);
  const [updateAvailable, setUpdateAvailable] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [installing, setInstalling] = useState(false);
  const [progressPercent, setProgressPercent] = useState(0);
  const [showModal, setShowModal] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [readyToRestart, setReadyToRestart] = useState(false);

  // Keep a reference to the Tauri Update object or downloaded direct installer path
  const updateRef = useRef<Update | null>(null);
  const downloadedInstallerPathRef = useRef<string | null>(null);

  const checkForUpdates = useCallback(async (isManual = false) => {
    setChecking(true);
    setError(null);
    setReadyToRestart(false);
    try {
      const rawCurrentVersion = await getVersion();
      const currentVersion = normalizeVersion(rawCurrentVersion);

      // Skip automatic startup popup on unversioned local dev builds (0.0.0)
      if (currentVersion === "0.0.0" && !isManual) {
        setChecking(false);
        return false;
      }

      const preferredFormat = await invoke<string>("get_preferred_update_format").catch(() => null);

      // 1. Check recent GitHub releases for the newest version that includes an asset for this OS
      let gitHubLatestVersion: string | null = null;
      let gitHubReleaseData: any = null;
      let matchedAsset: GitHubAsset | null = null;
      let gitHubCheckSucceeded = false;
      try {
        const res = await fetch(GITHUB_RELEASES_API, {
          headers: { Accept: "application/vnd.github+json" },
        });
        if (res.ok) {
          gitHubCheckSucceeded = true;
          const releases = await res.json();
          if (Array.isArray(releases)) {
            for (const rel of releases) {
              if (!rel || rel.draft || rel.prerelease || !rel.tag_name) continue;
              const ver = normalizeVersion(String(rel.tag_name));
              if (!isNewerVersion(currentVersion, ver)) continue;
              const asset = pickPlatformReleaseAsset(rel.assets, preferredFormat);
              if (!asset) continue;
              if (!gitHubLatestVersion || isNewerVersion(gitHubLatestVersion, ver)) {
                gitHubLatestVersion = ver;
                gitHubReleaseData = rel;
                matchedAsset = asset;
              }
            }
          }
        }
      } catch (e) {
        console.warn("Failed to check GitHub releases API, falling back:", e);
      }

      if (gitHubCheckSucceeded && !gitHubLatestVersion) {
        updateRef.current = null;
        setUpdateInfo(null);
        setUpdateAvailable(false);
        if (isManual) {
          showToast({
            message: "App is Up to Date",
            description: `You are running the latest version available for your OS (v${currentVersion}).`,
            type: "success",
          });
        }
        setChecking(false);
        return false;
      }

      if (gitHubLatestVersion && matchedAsset) {
        // A newer release for this OS exists: check if signed Tauri update manifest (latest.json) is available
        try {
          const updateResult = signedUpdatesEnabled ? await check() : null;
          if (updateResult && normalizeVersion(updateResult.version) === gitHubLatestVersion) {
            const version = normalizeVersion(updateResult.version);
            updateRef.current = updateResult;
            setUpdateInfo({
              version,
              date: updateResult.date || gitHubReleaseData?.published_at,
              body: updateResult.body || gitHubReleaseData?.body,
              releaseUrl: gitHubReleaseData?.html_url || GITHUB_RELEASES_LATEST_URL,
              canAutoInstall: true,
            });
            setUpdateAvailable(true);
            const skippedVersion = localStorage.getItem("hyperdisk_skipped_version");
            if (isManual || skippedVersion !== version) {
              setShowModal(true);
            }
            setChecking(false);
            return true;
          }
        } catch (e) {
          console.warn("Signed updater manifest unavailable, falling back to release link:", e);
        }

        // Direct platform installer asset download & apply
        updateRef.current = null;
        downloadedInstallerPathRef.current = null;
        setUpdateInfo({
          version: gitHubLatestVersion,
          date: gitHubReleaseData?.published_at,
          body: gitHubReleaseData?.body || "A new release is available on GitHub.",
          releaseUrl: gitHubReleaseData?.html_url || GITHUB_RELEASES_LATEST_URL,
          canAutoInstall: true,
          directDownloadUrl: matchedAsset.browser_download_url,
          assetName: matchedAsset.name,
        });
        setUpdateAvailable(true);
        const skippedVersion = localStorage.getItem("hyperdisk_skipped_version");
        if (isManual || skippedVersion !== gitHubLatestVersion) {
          setShowModal(true);
        }
        setChecking(false);
        return true;
      }

      if (!signedUpdatesEnabled) throw new Error("Could not reach the release service.");
      // 2. Fallback to standard Tauri updater check if GitHub API request did not return a release
      const updateResult = signedUpdatesEnabled ? await check() : null;
      if (updateResult) {
        const version = normalizeVersion(updateResult.version);
        updateRef.current = updateResult;
        setUpdateInfo({
          version,
          date: updateResult.date,
          body: updateResult.body,
          releaseUrl: GITHUB_RELEASES_LATEST_URL,
          canAutoInstall: true,
        });
        setUpdateAvailable(true);
        const skippedVersion = localStorage.getItem("hyperdisk_skipped_version");
        if (isManual || skippedVersion !== version) {
          setShowModal(true);
        }
        setChecking(false);
        return true;
      }

      updateRef.current = null;
      setUpdateInfo(null);
      setUpdateAvailable(false);
      if (isManual) {
        showToast({
          message: "App is Up to Date",
          description: `You are running the latest version of HyperDisk (v${currentVersion}).`,
          type: "success",
        });
      }
      setChecking(false);
      return false;
    } catch (err: any) {
      console.error("Update check failed:", err);
      const errMsg = err?.message || err?.toString() || "Unable to reach update server.";
      setError(errMsg);
      setChecking(false);
      if (isManual) {
        showToast({
          message: "Update Check Failed",
          description: errMsg,
          type: "error",
        });
      }
      return false;
    }
  }, []);

  const openReleasePage = useCallback(async () => {
    const targetUrl = updateInfo?.releaseUrl || GITHUB_RELEASES_LATEST_URL;
    try {
      await openUrl(targetUrl);
    } catch (err) {
      console.error("Failed to open release page:", err);
      window.open(targetUrl, "_blank", "noopener,noreferrer");
    }
  }, [updateInfo]);

  const startUpdate = useCallback(async () => {
    const recordHistory = (ver: string) => {
      const historyJson = localStorage.getItem("hyperdisk_update_history") || "[]";
      try {
        const history = JSON.parse(historyJson);
        history.push({
          version: normalizeVersion(ver),
          installedAt: new Date().toISOString(),
        });
        localStorage.setItem("hyperdisk_update_history", JSON.stringify(history));
      } catch {
        // Ignore history recording failures
      }
    };

    if (!updateRef.current && !updateInfo?.directDownloadUrl) {
      setError(
        "No compatible installer asset was found for this platform in the release."
      );
      return;
    }

    setInstalling(true);
    setProgressPercent(0);
    setError(null);
    setReadyToRestart(false);
    downloadedInstallerPathRef.current = null;

    if (updateRef.current) {
      try {
        let downloaded = 0;
        let total = 0;

        await updateRef.current.downloadAndInstall((event) => {
          switch (event.event) {
            case "Started":
              total = event.data.contentLength || 0;
              break;
            case "Progress":
              downloaded += event.data.chunkLength;
              if (total > 0) {
                const percent = Math.round((downloaded / total) * 100);
                setProgressPercent(percent);
              }
              break;
            case "Finished":
              setProgressPercent(100);
              recordHistory(updateRef.current?.version || updateInfo?.version || "");
              setInstalling(false);
              setReadyToRestart(true);
              break;
          }
        });
      } catch (err: any) {
        console.error("Download/install failed:", err);
        setError(err?.toString() || "Failed to download and install update");
        setInstalling(false);
        setReadyToRestart(false);
        showToast({
          message: "Installation Failed",
          description: err?.toString() || "Failed to apply update.",
          type: "error",
        });
      }
      return;
    }

    // Direct in-app download with real progress events
    let unlisten: (() => void) | null = null;
    try {
      unlisten = await listen<{ downloaded: number; total: number; percent: number }>(
        "update-download-progress",
        (event) => {
          setProgressPercent(event.payload.percent);
        }
      );

      const savedPath = await invoke<string>("download_release_update", {
        url: updateInfo!.directDownloadUrl,
        fileName: updateInfo!.assetName || `HyperDisk-v${updateInfo!.version}`,
      });

      downloadedInstallerPathRef.current = savedPath;
      setProgressPercent(100);
      recordHistory(updateInfo?.version || "");
      setInstalling(false);
      setReadyToRestart(true);
    } catch (err: any) {
      console.error("Direct update download failed:", err);
      setError(err?.toString() || "Failed to download update package");
      setInstalling(false);
      setReadyToRestart(false);
      showToast({
        message: "Download Failed",
        description: err?.toString() || "Failed to download update package.",
        type: "error",
      });
    } finally {
      if (unlisten) unlisten();
    }
  }, [updateInfo]);

  const performRestart = useCallback(async () => {
    showToast({
      message: "Restarting HyperDisk",
      description: "Applying update and relaunching...",
      type: "success",
      duration: 2000,
    });

    const installerPath = downloadedInstallerPathRef.current;
    setTimeout(async () => {
      try {
        if (installerPath) {
          await invoke("apply_downloaded_update_and_restart", { installerPath });
        } else {
          await relaunch();
        }
      } catch (err: any) {
        console.error("Failed to apply update and restart:", err);
        showToast({
          message: "Restart Failed",
          description: err?.toString() || "Could not launch the updated version.",
          type: "error",
        });
      }
    }, 800);
  }, []);

  const skipUpdate = useCallback(() => {
    if (updateInfo) {
      localStorage.setItem("hyperdisk_skipped_version", updateInfo.version);
    }
    setShowModal(false);
  }, [updateInfo]);

  // Run automatically on startup
  useEffect(() => {
    checkForUpdates(false);
  }, [checkForUpdates]);

  return {
    checking,
    updateAvailable,
    updateInfo,
    installing,
    progressPercent,
    showModal,
    setShowModal,
    error,
    readyToRestart,
    checkForUpdates,
    startUpdate,
    openReleasePage,
    performRestart,
    skipUpdate,
  };
}
