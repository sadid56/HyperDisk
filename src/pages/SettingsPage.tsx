import React, { useState, useEffect, useCallback } from 'react';
import { useNavigate } from 'react-router-dom';
import { invoke } from "@tauri-apps/api/core";
import { getVersion } from '@tauri-apps/api/app';
import { Settings, ShieldAlert, RotateCcw, BellRing, ExternalLink } from "lucide-react";
import { Button } from "../components/ui/Button";
import { Card } from "../components/ui/Card";
import { Switch } from "../components/ui/Switch";
import { PageHeader } from "../components/common/PageHeader";
import { useFullDiskAccess } from "../hooks/useFullDiskAccess";
import { isMacPlatform } from "../utils/pathUtils";
import { showToast } from "../providers/ToastProvider";

interface SettingsPageProps {
  onBackToAnalyzer: () => void;
  updater: {
    checking: boolean;
    updateAvailable: boolean;
    updateInfo: { version: string; date?: string; body?: string; releaseUrl?: string; canAutoInstall: boolean } | null;
    installing: boolean;
    progressPercent: number;
    readyToRestart: boolean;
    error: string | null;
    checkForUpdates: (isManual: boolean) => Promise<boolean>;
    startUpdate: () => Promise<void>;
    openReleasePage: () => Promise<void>;
    performRestart: () => Promise<void>;
  };
}
export const SettingsPage: React.FC<SettingsPageProps> = React.memo(({ updater }) => {
  const navigate = useNavigate();
  const [appVersion, setAppVersion] = useState<string>("");
  const { hasFDA, checkFDA, requestFDA } = useFullDiskAccess();
  const [fdaDismissed, setFdaDismissed] = useState<boolean>(false);
  const isMac = isMacPlatform();

  // Background Tasks States
  const [autoStart, setAutoStart] = useState<boolean>(false);
  const [systemTray, setSystemTray] = useState<boolean>(true);
  const [diskMonitor, setDiskMonitor] = useState<boolean>(true);

  // Sync background settings to Tauri backend
  const applySettings = useCallback(async (auto: boolean, tray: boolean, disk: boolean) => {
    try {
      await invoke("apply_background_settings", {
        settings: {
          auto_start: auto,
          system_tray: tray,
          disk_monitor: disk,
        }
      });
    } catch (err) {
      console.error("Failed to apply settings to backend:", err);
    }
  }, []);

  const handleToggleAutoStart = useCallback(() => {
    const val = !autoStart;
    setAutoStart(val);
    localStorage.setItem("hyperdisk_auto_start", String(val));
    applySettings(val, systemTray, diskMonitor);
    showToast({
      message: val ? "Startup Enabled" : "Startup Disabled",
      description: val 
        ? "HyperDisk will now start automatically when you boot your system." 
        : "HyperDisk will no longer start on boot.",
      type: "success",
    });
  }, [autoStart, systemTray, diskMonitor, applySettings]);

  const handleToggleSystemTray = useCallback(() => {
    const val = !systemTray;
    setSystemTray(val);
    localStorage.setItem("hyperdisk_system_tray", String(val));
    applySettings(autoStart, val, diskMonitor);
    showToast({
      message: val ? "Minimize to Tray Active" : "Minimize to Tray Inactive",
      description: val 
        ? "Closing the app will now keep it running in the background system tray." 
        : "Closing the app will quit the application completely.",
      type: "success",
    });
  }, [autoStart, systemTray, diskMonitor, applySettings]);

  const handleToggleDiskMonitor = useCallback(() => {
    const val = !diskMonitor;
    setDiskMonitor(val);
    localStorage.setItem("hyperdisk_disk_monitor", String(val));
    applySettings(autoStart, systemTray, val);
    showToast({
      message: val ? "Storage Alerts Enabled" : "Storage Alerts Disabled",
      description: val 
        ? "You will receive system notifications when disk space drops below 10% or 5 GB." 
        : "Disk space monitoring alerts are now disabled.",
      type: "success",
    });
  }, [autoStart, systemTray, diskMonitor, applySettings]);

  useEffect(() => {
    setFdaDismissed(localStorage.getItem("hyperdisk_fda_dismissed") === "true");
  }, []);

  const handleResetFdaPrompt = useCallback(() => {
    localStorage.removeItem("hyperdisk_fda_dismissed");
    setFdaDismissed(false);
    showToast({
      message: "Prompt Reset",
      description: "You will be prompted for Full Disk Access again on next startup if it remains disabled.",
      type: "success",
    });
  }, []);

  const handleCheckStatus = useCallback(async () => {
    const allowed = await checkFDA();
    if (allowed) {
      showToast({
        message: "Access Granted",
        description: "Full Disk Access is successfully enabled. HyperDisk can scan all files at maximum speed.",
        type: "success",
      });
    } else {
      showToast({
        message: "Status Checked",
        description: "Full Disk Access is not yet enabled. Please enable it in macOS System Settings.",
        type: "warning",
      });
    }
  }, [checkFDA]);

  useEffect(() => {
    const fetchVersion = async () => {
      try {
        const ver = await getVersion();
        setAppVersion(ver);
      } catch (err) {
        console.warn("Failed to fetch version:", err);
      }
    };
    fetchVersion();
  }, []);

  useEffect(() => {
    setAutoStart(localStorage.getItem("hyperdisk_auto_start") === "true");
    setSystemTray(localStorage.getItem("hyperdisk_system_tray") !== "false");
    setDiskMonitor(localStorage.getItem("hyperdisk_disk_monitor") !== "false");
  }, []);

  const toggleItems = [
    {
      title: "Run on System Startup",
      description: "Automatically launch HyperDisk in the background when you turn on your system.",
      checked: autoStart,
      onToggle: handleToggleAutoStart,
    },
    {
      title: "Keep Running in System Tray",
      description: "Minimize HyperDisk to your system tray icon when closing the window so background checks remain active.",
      checked: systemTray,
      onToggle: handleToggleSystemTray,
    },
    {
      title: "Low Disk Space Alerts",
      description: "Monitor primary disk storage and send a desktop alert if free space falls below 10% or 5 GB.",
      checked: diskMonitor,
      onToggle: handleToggleDiskMonitor,
    },
  ];

  return (
    <div className='flex-1 overflow-y-auto bg-background p-6 select-none scrollbar-none animate-in fade-in duration-300'>
      <div className='max-w-5xl mx-auto space-y-6'>
        <PageHeader
          title='Settings & Configuration'
          subtitle='Manage permissions, background monitoring, and application updates'
          onBack={() => navigate("/")}
        />

        {isMac && (
          <Card className='space-y-4'>
            <div className='flex items-center gap-2.5 border-b border-surface-border pb-3'>
              <div className='w-8 h-8 rounded-lg bg-surface-subtle border border-surface-border flex items-center justify-center text-accent'>
                <ShieldAlert className='w-4 h-4' />
              </div>
              <div>
                <h2 className='text-sm font-semibold text-text-primary'>System Permissions (macOS)</h2>
                <p className='text-xs text-text-secondary'>Manage Full Disk Access and startup prompt behavior</p>
              </div>
            </div>

            <div className='grid grid-cols-1 md:grid-cols-2 gap-4'>
              {/* Status Section */}
              <div className='p-4 bg-surface-subtle border border-surface-border rounded-xl flex flex-col justify-between gap-4'>
                <div>
                  <div className='flex items-center justify-between gap-2'>
                    <h3 className='font-semibold text-xs text-text-primary'>Full Disk Access Status</h3>
                    <span
                      className={`inline-flex items-center gap-1.5 text-[11px] font-medium px-2 py-0.5 rounded-full border ${
                        hasFDA
                          ? "bg-success/10 border-success/20 text-success"
                          : "bg-warning/10 border-warning/20 text-warning"
                      }`}
                    >
                      <span className={`w-1.5 h-1.5 rounded-full ${hasFDA ? "bg-success" : "bg-warning"}`} />
                      {hasFDA ? "Granted" : "Required"}
                    </span>
                  </div>
                  <p className='text-xs text-text-secondary mt-2 leading-relaxed'>
                    Full Disk Access enables fast, complete scans of all folders on your drive without permission prompts.
                  </p>
                </div>
                <div className='flex items-center gap-2.5'>
                  {!hasFDA && (
                    <Button
                      variant='primary'
                      size='sm'
                      onClick={requestFDA}
                      className='text-xs bg-accent-emphasis hover:opacity-90 text-white border-none'
                    >
                      Grant Access
                    </Button>
                  )}
                  <Button variant='outline' size='sm' onClick={handleCheckStatus} className='text-xs'>
                    Check Status
                  </Button>
                </div>
              </div>

              {/* Prompt Config Section */}
              <div className='p-4 bg-surface-subtle border border-surface-border rounded-xl flex flex-col justify-between gap-4'>
                <div>
                  <div className='flex items-center justify-between gap-2'>
                    <h3 className='font-semibold text-xs text-text-primary'>Startup Prompt</h3>
                    <span className='text-[11px] font-medium text-text-muted'>
                      {fdaDismissed ? "Dismissed" : "Active"}
                    </span>
                  </div>
                  <p className='text-xs text-text-secondary mt-2 leading-relaxed'>
                    Manage whether HyperDisk prompts you on launch if Full Disk Access is not granted.
                  </p>
                </div>
                <div>
                  <Button variant='outline' size='sm' disabled={!fdaDismissed} onClick={handleResetFdaPrompt} className='text-xs'>
                    Reset Startup Prompt
                  </Button>
                </div>
              </div>
            </div>
          </Card>
        )}

        <Card className='space-y-3'>
          <div className='flex items-center gap-2.5 border-b border-surface-border pb-3'>
            <div className='w-8 h-8 rounded-lg bg-surface-subtle border border-surface-border flex items-center justify-center text-accent'>
              <BellRing className='w-4 h-4' />
            </div>
            <div>
              <h2 className='text-sm font-semibold text-text-primary'>Background Services & Alerts</h2>
              <p className='text-xs text-text-secondary'>Configure startup behavior, tray persistence, and real-time alerts</p>
            </div>
          </div>

          <div className='divide-y divide-surface-border'>
            {toggleItems.map((item) => (
              <div key={item.title} className='flex items-center justify-between py-3.5 gap-4'>
                <div className='space-y-0.5'>
                  <h3 className='font-semibold text-xs text-text-primary'>{item.title}</h3>
                  <p className='text-xs text-text-secondary leading-relaxed'>{item.description}</p>
                </div>
                <Switch
                  checked={item.checked}
                  onChange={item.onToggle}
                  ariaLabel={item.title}
                />
              </div>
            ))}
          </div>
        </Card>

        <Card className='space-y-4'>
          <div className='flex items-center gap-2.5 border-b border-surface-border pb-3'>
            <div className='w-8 h-8 rounded-lg bg-surface-subtle border border-surface-border flex items-center justify-center text-accent'>
              <Settings className='w-4 h-4' />
            </div>
            <div>
              <h2 className='text-sm font-semibold text-text-primary'>System & Updates</h2>
              <p className='text-xs text-text-secondary'>Check for new releases and manage application updates</p>
            </div>
          </div>

          <div className='p-4 bg-surface-subtle border border-surface-border rounded-xl space-y-4'>
            <div className='flex items-center justify-between gap-4'>
              <div>
                <div className='flex items-center gap-2'>
                  <h3 className='font-semibold text-xs text-text-primary'>HyperDisk</h3>
                  {appVersion && (
                    <span className='text-[11px] font-mono px-1.5 py-0.5 rounded bg-surface border border-surface-border text-text-secondary'>
                      {appVersion === "0.0.0" ? "dev" : `v${appVersion}`}
                    </span>
                  )}
                </div>
                <p className='text-xs text-text-secondary mt-1'>Manage software updates and installation parameters</p>
              </div>
              <Button
                variant='outline'
                size='sm'
                onClick={() => updater.checkForUpdates(true)}
                isLoading={updater.checking}
                disabled={updater.installing}
                className='text-xs shrink-0'
              >
                Check for Updates
              </Button>
            </div>

            {updater.error && !updater.updateAvailable && (
              <div className='p-3 rounded-xl bg-danger/10 border border-danger/30 text-xs text-danger'>
                {updater.error}
              </div>
            )}

            {updater.updateAvailable && updater.updateInfo && (
              <div
                className={`p-4 rounded-xl space-y-3 animate-in slide-in-from-top-4 duration-250 ${
                  updater.readyToRestart
                    ? "bg-success/10 border border-success/30"
                    : updater.error
                      ? "bg-danger/10 border border-danger/30"
                      : "bg-accent-soft border border-accent/30"
                }`}
              >
                <div className='flex items-start justify-between'>
                  <div>
                    <h4 className='font-semibold text-xs text-text-primary'>
                      {updater.readyToRestart
                        ? `Update v${updater.updateInfo.version} Ready`
                        : updater.error
                          ? "Update Failed"
                          : `New Release Available (v${updater.updateInfo.version})`}
                    </h4>
                    <p className='text-[11px] text-text-secondary mt-0.5'>
                      {updater.readyToRestart
                        ? "Restart HyperDisk to apply the update"
                        : updater.error
                          ? updater.error
                          : `Released on: ${updater.updateInfo.date ? new Date(updater.updateInfo.date).toLocaleDateString() : "N/A"}`}
                    </p>
                  </div>
                  <span
                    className={`px-2 py-0.5 rounded-full text-[10px] font-semibold text-white uppercase tracking-wider ${
                      updater.readyToRestart ? "bg-success" : updater.error ? "bg-danger" : "bg-accent-emphasis"
                    }`}
                  >
                    {updater.readyToRestart ? "Ready" : updater.error ? "Error" : "New"}
                  </span>
                </div>

                {!updater.readyToRestart && !updater.error && updater.updateInfo.body && (
                  <div className='text-xs text-text-secondary bg-surface border border-surface-border p-3 rounded-lg max-h-24 overflow-y-auto leading-relaxed whitespace-pre-wrap select-text scrollbar-thin scrollbar-thumb-surface-border font-mono'>
                    {updater.updateInfo.body}
                  </div>
                )}

                {updater.readyToRestart ? (
                  <Button
                    variant='primary'
                    size='sm'
                    fullWidth
                    onClick={updater.performRestart}
                    leftIcon={<RotateCcw className='w-3 h-3' />}
                    className='text-xs bg-success hover:opacity-90 text-white border-none'
                  >
                    Restart Now
                  </Button>
                ) : updater.error ? (
                  <Button variant='primary' size='sm' fullWidth onClick={updater.startUpdate} leftIcon={<RotateCcw className='w-3 h-3' />} className='text-xs'>
                    Try Again
                  </Button>
                ) : updater.installing ? (
                  <div className='space-y-1.5 pt-1'>
                    <div className='flex items-center justify-between text-xs font-medium'>
                      <span className='text-accent'>Installing Update...</span>
                      <span className='text-text-secondary font-mono'>{updater.progressPercent}%</span>
                    </div>
                    <div className='w-full h-1.5 bg-track rounded-full overflow-hidden'>
                      <div
                        className='h-full bg-accent-emphasis rounded-full transition-all duration-300'
                        style={{ width: `${updater.progressPercent}%` }}
                      />
                    </div>
                  </div>
                ) : updater.updateInfo.canAutoInstall ? (
                  <Button
                    variant='primary'
                    size='sm'
                    fullWidth
                    onClick={updater.startUpdate}
                    className='text-xs bg-accent-emphasis hover:opacity-90 text-white border-none'
                  >
                    Update Now
                  </Button>
                ) : (
                  <Button
                    variant='primary'
                    size='sm'
                    fullWidth
                    onClick={updater.openReleasePage}
                    leftIcon={<ExternalLink className='w-3.5 h-3.5' />}
                    className='text-xs bg-accent-emphasis hover:opacity-90 text-white border-none'
                  >
                    Download from GitHub
                  </Button>
                )}
              </div>
            )}
          </div>
        </Card>
      </div>
    </div>
  );
});
