import React from "react";
import { Card } from "../../components/ui/Card";
import { Skeleton } from "../../components/ui/Skeleton";

const APPS_SKELETON_ITEMS = [
  { nameWidth: 160, metaWidth: 280, sizeWidth: 66, subSizeWidth: 96, hasCleanData: true },
  { nameWidth: 135, metaWidth: 240, sizeWidth: 60, subSizeWidth: 88, hasCleanData: true },
  { nameWidth: 185, metaWidth: 310, sizeWidth: 70, subSizeWidth: 0, hasCleanData: false },
  { nameWidth: 145, metaWidth: 255, sizeWidth: 62, subSizeWidth: 92, hasCleanData: true },
  { nameWidth: 170, metaWidth: 295, sizeWidth: 68, subSizeWidth: 84, hasCleanData: false },
  { nameWidth: 125, metaWidth: 225, sizeWidth: 58, subSizeWidth: 80, hasCleanData: true },
];

export const AppsHeaderStatsSkeleton: React.FC = () => (
  <div className='flex items-center gap-2.5 shrink-0'>
    <div className='rounded-lg bg-surface border border-surface-border px-3 py-1.5 flex items-center gap-2'>
      <Skeleton width={32} height={12} rounded='sm' />
      <Skeleton width={18} height={12} rounded='sm' delayMs={50} />
    </div>
    <div className='rounded-lg bg-surface border border-surface-border px-3 py-1.5 flex items-center gap-2'>
      <Skeleton width={48} height={12} rounded='sm' delayMs={80} />
      <Skeleton width={16} height={12} rounded='sm' delayMs={120} />
    </div>
    <div className='rounded-lg bg-surface border border-surface-border px-3 py-1.5 flex items-center gap-2'>
      <Skeleton width={54} height={12} rounded='sm' delayMs={140} />
      <Skeleton width={52} height={12} rounded='sm' delayMs={180} />
    </div>
  </div>
);

export const AppsListSkeleton: React.FC = () => (
  <div className='space-y-3'>
    {APPS_SKELETON_ITEMS.map((item, idx) => {
      const delay = idx * 65;
      return (
        <Card key={idx} variant='default' padding='sm' className='space-y-2.5'>
          <div className='flex items-center justify-between gap-4'>
            <div className='flex items-center gap-3 min-w-0 flex-1'>
              <Skeleton width={36} height={36} rounded='lg' className='shrink-0' delayMs={delay} />
              <div className='min-w-0 flex-1 space-y-2'>
                <div className='flex items-center gap-2'>
                  <Skeleton width={item.nameWidth} height={14} rounded='sm' delayMs={delay + 40} />
                  <Skeleton width={92} height={12} rounded='sm' delayMs={delay + 80} />
                </div>
                <Skeleton
                  height={10}
                  rounded='sm'
                  style={{ width: item.metaWidth, maxWidth: "100%" }}
                  delayMs={delay + 120}
                />
              </div>
            </div>

            <div className='flex items-center gap-2.5 shrink-0'>
              <div className='flex flex-col items-end space-y-1 mr-1'>
                <Skeleton width={item.sizeWidth} height={14} rounded='sm' delayMs={delay + 60} />
                {item.subSizeWidth > 0 && (
                  <Skeleton width={item.subSizeWidth} height={10} rounded='sm' delayMs={delay + 100} />
                )}
              </div>
              <Skeleton width={32} height={32} rounded='lg' delayMs={delay + 90} />
              {item.hasCleanData && <Skeleton width={82} height={32} rounded='lg' delayMs={delay + 120} />}
              <Skeleton width={88} height={32} rounded='lg' delayMs={delay + 150} />
            </div>
          </div>
        </Card>
      );
    })}
  </div>
);
