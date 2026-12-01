import React from "react";
import { formatBytes } from "../../utils/formatters";
import { Card } from "../../components/ui/Card";
import { Button } from "../../components/ui/Button";
import { CleanupSuggestion } from "../../types";

interface CleanupItemCardProps {
  item: CleanupSuggestion;
  cleaningId: string | null;
  onOpenDetails: (id: string, title: string) => void;
  onCleanClick: (id: string, title: string) => void;
  getIcon: (id: string) => { icon: React.ComponentType<any>; color: string };
}

export const CleanupItemCard: React.FC<CleanupItemCardProps> = ({
  item,
  cleaningId,
  onOpenDetails,
  onCleanClick,
  getIcon,
}) => {
  const config = getIcon(item.id);
  const Icon = config.icon;

  return (
    <Card
      variant='default'
      padding='sm'
      className='flex items-center justify-between gap-4 hover:border-border-strong transition-colors duration-150'
    >
      <div className='flex items-center gap-3.5 min-w-0'>
        <div className={`w-10 h-10 rounded-lg border flex items-center justify-center shrink-0 ${config.color}`}>
          <Icon className='w-5 h-5' />
        </div>
        <div className='min-w-0 space-y-0.5'>
          <div className='flex items-center gap-2'>
            <h4 className='text-sm font-semibold text-text-primary truncate'>{item.title}</h4>
            <span
              className={`px-1.5 py-0.5 rounded text-[10px] font-medium uppercase tracking-wider shrink-0 border ${
                item.safety === "review"
                  ? "bg-warning/10 border-warning/20 text-warning"
                  : "bg-success/10 border-success/20 text-success"
              }`}
            >
              {item.safety === "review" ? "Review" : "Safe"}
            </span>
          </div>
          <p className='text-xs text-text-secondary truncate max-w-112.5'>{item.desc}</p>
        </div>
      </div>

      <div className='flex items-center gap-6 shrink-0'>
        <span className='text-sm font-semibold text-text-primary font-mono'>{formatBytes(item.size)}</span>
        <div className='flex items-center gap-2'>
          <Button
            variant='outline'
            disabled={cleaningId !== null}
            onClick={() => onOpenDetails(item.id, item.title)}
            className='text-xs h-8 font-semibold'
          >
            Details
          </Button>
          <Button
            variant='outline'
            disabled={cleaningId !== null}
            onClick={() => onCleanClick(item.id, item.title)}
            className='text-xs h-8 border-danger/30 text-danger hover:bg-danger/10 hover:border-danger/50 font-semibold'
          >
            {cleaningId === item.id ? "Cleaning..." : "Clean Up"}
          </Button>
        </div>
      </div>
    </Card>
  );
};
