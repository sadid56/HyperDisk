import React, { useEffect } from "react";
import {
  Download,
  X,
  ArrowUpCircle,
  RotateCcw,
  CheckCircle2,
  AlertTriangle,
  ExternalLink,
} from "lucide-react";
import { Button } from "../ui/Button";

interface UpdateModalProps {
  isOpen: boolean;
  version: string;
  body?: string;
  installing: boolean;
  progressPercent: number;
  readyToRestart: boolean;
  error: string | null;
  canAutoInstall?: boolean;
  onConfirm: () => Promise<void>;
  onDownload?: () => Promise<void>;
  onRestart: () => Promise<void>;
  onSkip: () => void;
  onRetry?: () => Promise<void>;
}

export const UpdateModal: React.FC<UpdateModalProps> = React.memo(
  ({
    isOpen,
    version,
    body,
    installing,
    progressPercent,
    readyToRestart,
    error,
    canAutoInstall = true,
    onConfirm,
    onDownload,
    onRestart,
    onSkip,
    onRetry,
  }) => {
    useEffect(() => {
      if (!isOpen || installing) return;
      const handleKeyDown = (e: KeyboardEvent) => {
        if (e.key === "Escape") onSkip();
      };
      window.addEventListener("keydown", handleKeyDown);
      return () => window.removeEventListener("keydown", handleKeyDown);
    }, [isOpen, installing, onSkip]);

    if (!isOpen) return null;

    const clampedProgress = Math.min(100, Math.max(0, Math.round(progressPercent)));

    const statusMeta = readyToRestart
      ? {
          icon: <CheckCircle2 className='w-4 h-4' />,
          tone: "bg-success/10 border-success/25 text-success",
          title: "Ready to Restart",
          subtitle: "Update installed. Restart HyperDisk to apply changes.",
        }
      : error
        ? {
            icon: <AlertTriangle className='w-4 h-4' />,
            tone: "bg-danger/10 border-danger/25 text-danger",
            title: "Update Failed",
            subtitle: "Could not complete the update process.",
          }
        : {
            icon: <ArrowUpCircle className='w-4 h-4' />,
            tone: "bg-accent-soft border-accent/25 text-accent",
            title: installing ? "Installing Update" : "Update Available",
            subtitle: installing
              ? "Downloading and verifying update package..."
              : "A new release of HyperDisk is ready.",
          };

    return (
      <div
        role='dialog'
        aria-modal='true'
        aria-labelledby='update-modal-title'
        className='fixed inset-0 z-50 flex items-center justify-center p-4 bg-background/80 backdrop-blur-sm select-none animate-in fade-in duration-150'
      >
        <div className='w-full max-w-md bg-surface border border-surface-border rounded-xl p-5 space-y-4 animate-in zoom-in-95 duration-150'>
          {/* Header */}
          <div className='flex items-start justify-between gap-3'>
            <div className='flex items-start gap-3 min-w-0'>
              <div
                className={`w-8 h-8 rounded-lg border flex items-center justify-center shrink-0 mt-0.5 ${statusMeta.tone}`}
              >
                {statusMeta.icon}
              </div>
              <div className='min-w-0'>
                <div className='flex items-center gap-2'>
                  <h2
                    id='update-modal-title'
                    className='text-sm font-semibold tracking-tight text-text-primary'
                  >
                    {statusMeta.title}
                  </h2>
                  {version && (
                    <span className='px-1.5 py-0.5 rounded bg-surface-subtle border border-surface-border text-[10px] font-mono text-text-secondary'>
                      v{version}
                    </span>
                  )}
                </div>
                <p className='text-xs text-text-secondary mt-0.5 leading-snug'>
                  {statusMeta.subtitle}
                </p>
              </div>
            </div>

            {!installing && (
              <Button
                variant='ghost'
                size='icon-sm'
                onClick={onSkip}
                aria-label='Close update dialog'
                className='text-text-muted hover:text-text-primary shrink-0'
              >
                <X className='w-3.5 h-3.5' />
              </Button>
            )}
          </div>

          {/* Body Content */}
          {error ? (
            <div className='p-3 rounded-lg bg-danger/10 border border-danger/25 text-xs text-danger leading-relaxed'>
              {error}
            </div>
          ) : readyToRestart ? (
            <div className='p-3 rounded-lg bg-success/10 border border-success/25 text-xs text-text-secondary leading-relaxed'>
              HyperDisk <span className='font-mono text-text-primary'>v{version}</span> is staged
              and ready. Restart now to finish updating.
            </div>
          ) : installing ? (
            <div className='p-3.5 rounded-lg bg-surface-subtle border border-surface-border space-y-2.5'>
              <div className='flex items-center justify-between text-xs'>
                <span className='text-text-secondary font-medium'>Progress</span>
                <span className='font-mono text-text-primary font-semibold tabular-nums'>
                  {clampedProgress}%
                </span>
              </div>
              <div className='w-full h-1.5 bg-track rounded-full overflow-hidden'>
                <div
                  className='h-full bg-accent rounded-full transition-all duration-300'
                  style={{ width: `${clampedProgress}%` }}
                />
              </div>
              <p className='text-[11px] text-text-muted'>
                Keep HyperDisk open until installation finishes.
              </p>
            </div>
          ) : (
            <div className='space-y-1.5'>
              <p className='text-[11px] font-medium text-text-secondary uppercase tracking-wider'>
                Release Notes
              </p>
              <div className='max-h-40 overflow-y-auto p-3 rounded-lg bg-surface-subtle border border-surface-border text-xs text-text-secondary leading-relaxed whitespace-pre-wrap select-text scrollbar-thin scrollbar-thumb-surface-border'>
                {body || "Stability improvements, performance optimizations, and bug fixes."}
              </div>
            </div>
          )}

          {/* Footer Actions */}
          {!installing && (
            <div className='flex items-center justify-end gap-2 pt-3 border-t border-surface-border'>
              {readyToRestart ? (
                <>
                  <Button variant='ghost' size='sm' onClick={onSkip} className='text-xs'>
                    Later
                  </Button>
                  <Button
                    variant='primary'
                    size='sm'
                    onClick={onRestart}
                    leftIcon={<RotateCcw className='w-3.5 h-3.5' />}
                    className='text-xs'
                  >
                    Restart Now
                  </Button>
                </>
              ) : error ? (
                <>
                  <Button variant='ghost' size='sm' onClick={onSkip} className='text-xs'>
                    Close
                  </Button>
                  {onRetry && (
                    <Button
                      variant='primary'
                      size='sm'
                      onClick={onRetry}
                      leftIcon={<RotateCcw className='w-3.5 h-3.5' />}
                      className='text-xs'
                    >
                      Retry
                    </Button>
                  )}
                </>
              ) : (
                <>
                  <Button variant='ghost' size='sm' onClick={onSkip} className='text-xs'>
                    Skip Version
                  </Button>
                  {!canAutoInstall && onDownload ? (
                    <Button
                      variant='primary'
                      size='sm'
                      onClick={onDownload}
                      leftIcon={<ExternalLink className='w-3.5 h-3.5' />}
                      className='text-xs'
                    >
                      Download Release
                    </Button>
                  ) : (
                    <Button
                      variant='primary'
                      size='sm'
                      onClick={onConfirm}
                      leftIcon={<Download className='w-3.5 h-3.5' />}
                      className='text-xs'
                    >
                      Update Now
                    </Button>
                  )}
                </>
              )}
            </div>
          )}
        </div>
      </div>
    );
  },
);

UpdateModal.displayName = "UpdateModal";
