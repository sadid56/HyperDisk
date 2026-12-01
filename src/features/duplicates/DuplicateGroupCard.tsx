import React from "react";
import { Copy, ExternalLink, Trash2 } from "lucide-react";
import { formatBytes } from "../../utils/formatters";
import { Card } from "../../components/ui/Card";
import { Button } from "../../components/ui/Button";
import { DuplicateGroup } from "../../types";

interface DuplicateGroupCardProps {
  group: DuplicateGroup;
  onDeleteClick: (path: string) => void;
  onRevealClick: (path: string) => void;
}

export const DuplicateGroupCard: React.FC<DuplicateGroupCardProps> = ({
  group,
  onDeleteClick,
  onRevealClick,
}) => {
  return (
    <Card variant='default' padding='md' className='space-y-4 hover:border-border-strong transition-colors duration-150'>
      <div className='flex items-center justify-between border-b border-surface-border pb-3'>
        <div className='flex items-center gap-3 min-w-0'>
          <div className='w-9 h-9 rounded-lg bg-surface-subtle border border-surface-border text-text-secondary flex items-center justify-center shrink-0'>
            <Copy className='w-4.5 h-4.5' />
          </div>
          <div className='min-w-0'>
            <h4 className='text-sm font-semibold text-text-primary truncate'>{group.name}</h4>
            <p className='text-[10px] text-text-secondary font-medium'>
              {group.count} identical copies • {formatBytes(group.size)} each
            </p>
          </div>
        </div>
        <div className='text-right shrink-0'>
          <p className='text-xs font-semibold text-danger font-mono'>Wasted: {formatBytes(group.total_waste)}</p>
        </div>
      </div>
      <div className='space-y-2'>
        {group.paths.map((path, pIdx) => (
          <div
            key={pIdx}
            className='flex items-center justify-between gap-3 text-[10px] bg-surface-subtle p-2.5 rounded-lg border border-surface-border'
          >
            <span className='font-mono text-text-secondary truncate max-w-125' title={path}>{path}</span>
            <div className='flex items-center gap-2 shrink-0'>
              <button
                type='button'
                onClick={() => onRevealClick(path)}
                title='Reveal in File Manager'
                className='p-1 rounded text-text-muted hover:text-text-primary hover:bg-surface-hover transition-colors cursor-pointer'
              >
                <ExternalLink className='w-3 h-3' />
              </button>
              {pIdx === 0 ? (
                <span className='px-1.5 py-0.5 rounded text-[8px] font-bold bg-success/10 text-success border border-success/20'>
                  KEEP
                </span>
              ) : (
                <Button
                  variant='outline'
                  onClick={() => onDeleteClick(path)}
                  leftIcon={<Trash2 className='w-3 h-3' />}
                  className='h-6 px-2 rounded text-[10px] border-danger/30 text-danger hover:bg-danger/10 hover:border-danger/50'
                >
                  Trash Copy
                </Button>
              )}
            </div>
          </div>
        ))}
      </div>
    </Card>
  );
};
