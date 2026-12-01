import { useState, useEffect, useCallback, useRef } from "react";
import { check, Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { openUrl } from "@tauri-apps/plugin-opener";
import { getVersion } from "@tauri-apps/api/app";
import { showToast } from "../providers/ToastProvider";

const GITHUB_RELEASES_LATEST_API = "https://api.github.com/repos/sadid56/HyperDisk/releases/latest";
const GITHUB_RELEASES_LATEST_URL = "https://github.com/sadid56/HyperDisk/releases/latest";

export interface UpdateInfo {
  version: string;
  date?: string;
  body?: string;
  releaseUrl?: string;
  canAutoInstall: boolean;
}

import tauriConfig from "../../src-tauri/tauri.conf.json";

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

  // Keep a reference to the Tauri Update object
  const updateRef = useRef<Update | null>(null);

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

      // 1. Check latest release via GitHub API
      let gitHubLatestVersion: string | null = null;
      let gitHubReleaseData: any = null;
      try {
        const res = await fetch(GITHUB_RELEASES_LATEST_API, {
          headers: { Accept: "application/vnd.github+json" },
        });
        if (res.ok) {
          gitHubReleaseData = await res.json();
          if (gitHubReleaseData?.tag_name) {
            gitHubLatestVersion = normalizeVersion(String(gitHubReleaseData.tag_name));
          }
        }
      } catch (e) {
        console.warn("Failed to check GitHub releases API, falling back:", e);
      }

      if (gitHubLatestVersion) {
        if (!isNewerVersion(currentVersion, gitHubLatestVersion)) {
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
        }

        // A newer release exists: check if signed Tauri update manifest (latest.json) is available
        try {
          const updateResult = signedUpdatesEnabled ? await check() : null;
          if (updateResult) {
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

        // Fallback: newer release exists on GitHub, but signed latest.json is unavailable
        updateRef.current = null;
        setUpdateInfo({
          version: gitHubLatestVersion,
          date: gitHubReleaseData?.published_at,
          body: gitHubReleaseData?.body || "A new release is available on GitHub.",
          releaseUrl: gitHubReleaseData?.html_url || GITHUB_RELEASES_LATEST_URL,
          canAutoInstall: false,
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
    if (!updateRef.current) {
      setError(
        "This release does not include a signed auto-update package. Please download the latest installer directly from GitHub."
      );
      return;
    }

    setInstalling(true);
    setProgressPercent(0);
    setError(null);
    setReadyToRestart(false);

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

            const historyJson = localStorage.getItem("hyperdisk_update_history") || "[]";
            try {
              const history = JSON.parse(historyJson);
              history.push({
                version: normalizeVersion(updateRef.current?.version || ""),
                installedAt: new Date().toISOString(),
              });
              localStorage.setItem("hyperdisk_update_history", JSON.stringify(history));
            } catch {
              // Ignore history recording failures
            }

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
  }, []);

  const performRestart = useCallback(async () => {
    showToast({
      message: "Restarting HyperDisk",
      description: "Applying update and relaunching...",
      type: "success",
      duration: 2000,
    });

    setTimeout(async () => {
      await relaunch();
    }, 1000);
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
