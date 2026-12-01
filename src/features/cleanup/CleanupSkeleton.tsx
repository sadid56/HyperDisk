import React from "react";
import { Card } from "../../components/ui/Card";
import { Skeleton } from "../../components/ui/Skeleton";

const LIST_SKELETON_ITEMS = [
  { titleWidth: 180, descWidth: 320, sizeWidth: 68 },
  { titleWidth: 145, descWidth: 280, sizeWidth: 62 },
  { titleWidth: 165, descWidth: 350, sizeWidth: 72 },
  { titleWidth: 135, descWidth: 260, sizeWidth: 64 },
  { titleWidth: 155, descWidth: 300, sizeWidth: 70 },
];

const DETAILS_SKELETON_ITEMS = [
  { nameWidth: 180, pathWidth: 280, sizeWidth: 58 },
  { nameWidth: 150, pathWidth: 250, sizeWidth: 52 },
  { nameWidth: 210, pathWidth: 310, sizeWidth: 64 },
  { nameWidth: 140, pathWidth: 230, sizeWidth: 48 },
  { nameWidth: 170, pathWidth: 270, sizeWidth: 56 },
];

export const CleanupHeaderStatsSkeleton: React.FC = () => (
  <div className='flex items-center gap-3 shrink-0'>
    <div className='rounded-lg bg-surface border border-surface-border px-3 py-1.5 flex items-center gap-2'>
      <Skeleton width={36} height={12} rounded='sm' />
      <Skeleton width={20} height={12} rounded='sm' delayMs={60} />
    </div>
    <div className='rounded-lg bg-surface border border-surface-border px-3 py-1.5 flex items-center gap-2'>
      <Skeleton width={68} height={12} rounded='sm' delayMs={100} />
      <Skeleton width={56} height={12} rounded='sm' delayMs={160} />
    </div>
  </div>
);

export const CleanupListSkeleton: React.FC = () => (
  <div className='space-y-3'>
    {LIST_SKELETON_ITEMS.map((item, idx) => {
      const delay = idx * 70;
      return (
        <Card
          key={idx}
          variant='default'
          padding='sm'
          className='flex items-center justify-between gap-4'
        >
          <div className='flex items-center gap-3.5 min-w-0 flex-1'>
            <Skeleton width={40} height={40} rounded='lg' className='shrink-0' delayMs={delay} />
            <div className='min-w-0 flex-1 space-y-2'>
              <div className='flex items-center gap-2'>
                <Skeleton width={item.titleWidth} height={14} rounded='sm' delayMs={delay + 40} />
                <Skeleton width={44} height={16} rounded='sm' delayMs={delay + 80} />
              </div>
              <Skeleton
                height={11}
                rounded='sm'
                className='max-w-105'
                style={{ width: item.descWidth, maxWidth: "100%" }}
                delayMs={delay + 120}
              />
            </div>
          </div>

          <div className='flex items-center gap-6 shrink-0'>
            <Skeleton width={item.sizeWidth} height={14} rounded='sm' delayMs={delay + 60} />
            <div className='flex items-center gap-2'>
              <Skeleton width={64} height={32} rounded='lg' delayMs={delay + 100} />
              <Skeleton width={78} height={32} rounded='lg' delayMs={delay + 140} />
            </div>
          </div>
        </Card>
      );
    })}
  </div>
);

export const CleanupDetailsSkeleton: React.FC = () => (
  <div className='space-y-2 py-2'>
    {DETAILS_SKELETON_ITEMS.map((item, idx) => {
      const delay = idx * 60;
      return (
        <div
          key={idx}
          className='flex items-center justify-between p-3 rounded-xl border border-surface-border bg-surface-subtle gap-4'
        >
          <div className='min-w-0 flex-1 flex items-center gap-3'>
            <Skeleton width={32} height={32} rounded='lg' className='shrink-0' delayMs={delay} />
            <div className='min-w-0 flex-1 space-y-1.5'>
              <Skeleton width={item.nameWidth} height={12} rounded='sm' delayMs={delay + 40} />
              <Skeleton
                height={10}
                rounded='sm'
                style={{ width: item.pathWidth, maxWidth: "100%" }}
                delayMs={delay + 80}
              />
            </div>
          </div>

          <div className='flex items-center gap-4 shrink-0'>
            <Skeleton width={item.sizeWidth} height={12} rounded='sm' delayMs={delay + 60} />
            <Skeleton width={28} height={28} rounded='lg' delayMs={delay + 100} />
          </div>
        </div>
      );
    })}
  </div>
);
