import React, { useMemo } from "react";
import { SystemDrive, UserFolder } from "../types";
import { VolumeDetailsCard } from "../features/dashboard/VolumeDetailsCard";
import { TargetSelectorCard } from "../features/dashboard/TargetSelectorCard";

interface DashboardPageProps {
  drives: SystemDrive[];
  drivesLoading?: boolean;
  folders: UserFolder[];
  onScanPath: (path: string) => void;
  onNavigateTab: (tab: string) => void;
  onSelectFolder?: () => void;
}

export const DashboardPage: React.FC<DashboardPageProps> = React.memo(
  ({ drives, drivesLoading, folders, onScanPath, onNavigateTab, onSelectFolder }) => {
    const systemDrive = useMemo(() => {
      return drives.find((d) => d.is_system) || drives[0];
    }, [drives]);

    return (
      <div className='flex-1 overflow-y-auto p-6 select-none scrollbar-none animate-in fade-in duration-300'>
        <div className='max-w-4xl mx-auto space-y-6'>
          {/* Card 1: Volume Details */}
          {systemDrive && <VolumeDetailsCard systemDrive={systemDrive} isLoading={drivesLoading} onScanPath={onScanPath} />}

          {/* Card 2: Target Selector */}
          <TargetSelectorCard onScanPath={onScanPath} onSelectFolder={onSelectFolder} onNavigateTab={onNavigateTab} folders={folders} />
        </div>
      </div>
    );
  },
);

DashboardPage.displayName = "DashboardPage";
