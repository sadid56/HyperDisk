import React from "react";
import { Card } from "../../components/ui/Card";
import { Skeleton } from "../../components/ui/Skeleton";

const LIST_SKELETON_ITEMS = [
  { titleWidth: 180, descWidth: 320, sizeWidth: 64 },
  { titleWidth: 145, descWidth: 280, sizeWidth: 58 },
  { titleWidth: 165, descWidth: 340, sizeWidth: 68 },
  { titleWidth: 135, descWidth: 260, sizeWidth: 60 },
  { titleWidth: 155, descWidth: 300, sizeWidth: 64 },
];

export const CleanupListSkeleton: React.FC = () => (
  <div className='space-y-2.5'>
    {LIST_SKELETON_ITEMS.map((item, idx) => {
      const delay = idx * 65;
      return (
        <Card key={idx} variant='default' padding='none' className='p-3.5'>
          <div className='flex items-center justify-between gap-4'>
            <div className='flex items-center gap-3 min-w-0 flex-1'>
              <Skeleton width={16} height={16} rounded='sm' className='shrink-0' delayMs={delay} />
              <Skeleton width={36} height={36} rounded='lg' className='shrink-0' delayMs={delay} />
              <div className='min-w-0 flex-1 space-y-2'>
                <div className='flex items-center gap-2'>
                  <Skeleton width={item.titleWidth} height={14} rounded='sm' delayMs={delay + 35} />
                  <Skeleton width={40} height={16} rounded='sm' delayMs={delay + 65} />
                </div>
                <Skeleton
                  height={11}
                  rounded='sm'
                  style={{ width: item.descWidth, maxWidth: "100%" }}
                  delayMs={delay + 95}
                />
              </div>
            </div>

            <div className='flex items-center gap-3 shrink-0'>
              <Skeleton width={item.sizeWidth} height={14} rounded='sm' delayMs={delay + 55} />
              <Skeleton width={32} height={32} rounded='lg' delayMs={delay + 85} />
            </div>
          </div>
        </Card>
      );
    })}
  </div>
);
