import React from "react";
import { ShieldAlert } from "lucide-react";
import { Button } from "../ui/Button";
import { useFullDiskAccess } from "../../hooks/useFullDiskAccess";
import { isMacPlatform } from "../../utils/pathUtils";
import { showToast } from "../../providers/ToastProvider";

interface FdaNoticeBannerProps {
  message?: string;
}

export const FdaNoticeBanner: React.FC<FdaNoticeBannerProps> = ({
  message = "Full Disk Access is disabled. Enable it in System Settings so HyperDisk can inspect protected macOS folders (Downloads, Documents, Trash, Caches).",
}) => {
  const { hasFDA, checkFDA, requestFDA } = useFullDiskAccess();

  if (!isMacPlatform() || hasFDA) {
    return null;
  }

  return (
    <div className='rounded-xl border border-warning/30 bg-warning/10 p-3.5 flex flex-col sm:flex-row sm:items-center justify-between gap-3'>
      <div className='flex items-start gap-2.5 min-w-0'>
        <ShieldAlert className='w-4 h-4 text-warning shrink-0 mt-0.5' />
        <p className='text-xs text-text-secondary leading-relaxed'>{message}</p>
      </div>
      <div className='flex items-center gap-2 shrink-0'>
        <Button
          variant='outline'
          size='sm'
          onClick={async () => {
            const granted = await checkFDA();
            if (granted) {
              showToast({
                message: "Access Granted",
                description: "Full Disk Access is now active.",
                type: "success",
              });
            }
          }}
          className='h-7 text-[11px]'
        >
          Recheck
        </Button>
        <Button
          variant='primary'
          size='sm'
          onClick={requestFDA}
          className='h-7 text-[11px]'
        >
          Grant Access
        </Button>
      </div>
    </div>
  );
};
