import React from "react";
import { ShieldAlert } from "lucide-react";
import { Button } from "../ui/Button";
import { showToast } from "../../providers/ToastProvider";

interface FdaOnboardingScreenProps {
  onCheckStatus: () => Promise<boolean>;
  onOpenSettings: () => void;
  onSkip: () => void;
}

export const FdaOnboardingScreen: React.FC<FdaOnboardingScreenProps> = ({
  onCheckStatus,
  onOpenSettings,
  onSkip,
}) => {
  return (
    <div className='fixed inset-0 z-50 flex items-center justify-center bg-background select-none font-sans p-6'>
      <div data-tauri-drag-region className='fixed inset-x-0 top-0 h-9' />
      <div className='w-full max-w-lg bg-surface border border-surface-border rounded-xl p-6 space-y-5 animate-in zoom-in-95 duration-200'>
        <div className='flex items-start gap-3.5'>
          <div className='w-9 h-9 rounded-lg bg-accent-soft border border-accent/20 text-accent flex items-center justify-center shrink-0 mt-0.5'>
            <ShieldAlert className='w-4.5 h-4.5' />
          </div>
          <div className='space-y-1'>
            <h1 className='text-base font-semibold tracking-tight text-text-primary'>
              Full Disk Access Required
            </h1>
            <p className='text-xs text-text-secondary leading-relaxed'>
              Grant Full Disk Access so HyperDisk can scan protected macOS folders accurately without repeated permission prompts.
            </p>
          </div>
        </div>

        <div className='p-4 bg-surface-subtle border border-surface-border rounded-lg space-y-2.5'>
          <p className='text-[11px] font-semibold text-text-secondary uppercase tracking-wider'>
            Setup Steps
          </p>
          <ol className='space-y-2 text-xs text-text-secondary'>
            <li className='flex items-baseline gap-2.5'>
              <span className='text-[11px] font-mono text-accent font-semibold'>1.</span>
              <span>
                Click <strong className='text-text-primary font-medium'>Open System Settings</strong> below.
              </span>
            </li>
            <li className='flex items-baseline gap-2.5'>
              <span className='text-[11px] font-mono text-accent font-semibold'>2.</span>
              <span>
                Find <strong className='text-text-primary font-medium'>HyperDisk</strong> and toggle the switch <strong className='text-success font-medium'>ON</strong>.
              </span>
            </li>
            <li className='flex items-baseline gap-2.5'>
              <span className='text-[11px] font-mono text-accent font-semibold'>3.</span>
              <span>
                Return here and click <strong className='text-text-primary font-medium'>Check Status</strong> to continue.
              </span>
            </li>
          </ol>
          <p className='text-[11px] text-text-muted pt-1 border-t border-surface-border/60'>
            Updated from an earlier version? If HyperDisk is already listed, remove it (&minus;) and re-add <span className='font-mono text-text-secondary'>/Applications/HyperDisk.app</span> (+), then choose Quit &amp; Reopen when macOS prompts.
          </p>
        </div>

        <div className='flex flex-col-reverse sm:flex-row sm:items-center justify-between gap-2.5 pt-1'>
          <Button
            variant='ghost'
            size='sm'
            onClick={onSkip}
            className='text-xs text-text-muted'
          >
            Skip for now
          </Button>

          <div className='flex items-center gap-2.5'>
            <Button
              variant='outline'
              size='sm'
              onClick={async () => {
                const granted = await onCheckStatus();
                if (granted) {
                  showToast({
                    message: "Access Granted",
                    description: "Full Disk Access enabled successfully!",
                    type: "success",
                  });
                } else {
                  showToast({
                    message: "Access Denied",
                    description: "Please make sure to toggle HyperDisk ON in macOS System Settings.",
                    type: "warning",
                  });
                }
              }}
              className='text-xs'
            >
              Check Status
            </Button>

            <Button
              variant='primary'
              size='sm'
              onClick={onOpenSettings}
              className='text-xs bg-accent-emphasis hover:opacity-90 text-white border-none'
            >
              Open System Settings
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
};
