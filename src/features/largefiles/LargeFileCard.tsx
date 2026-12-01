import React from "react";
import { File, Film, Archive, Package, Image as ImageIcon, Music, FileText, ExternalLink, Trash2 } from "lucide-react";
import { formatBytes } from "../../utils/formatters";
import { shortenPath } from "../../utils/pathUtils";
import { LargeFile } from "../../types";
import { Card } from "../../components/ui/Card";
import { Button } from "../../components/ui/Button";

interface LargeFileCardProps {
  file: LargeFile;
  onDeleteClick: (path: string) => void;
  onRevealClick: (path: string) => void;
}

function getLargeFileIcon(fileType: string) {
  switch (fileType) {
    case "Video":
      return { Icon: Film, color: "text-purple-400" };
    case "Archive":
      return { Icon: Archive, color: "text-amber-400" };
    case "Installer":
      return { Icon: Package, color: "text-accent" };
    case "Image":
      return { Icon: ImageIcon, color: "text-pink-400" };
    case "Audio":
      return { Icon: Music, color: "text-emerald-400" };
    case "Document":
      return { Icon: FileText, color: "text-blue-400" };
    default:
      return { Icon: File, color: "text-text-secondary" };
  }
}

export const LargeFileCard: React.FC<LargeFileCardProps> = ({
  file,
  onDeleteClick,
  onRevealClick,
}) => {
  const { Icon, color } = getLargeFileIcon(file.file_type);
  const displayPath = shortenPath(file.path);

  return (
    <Card
      variant='default'
      padding='sm'
      className='flex items-center justify-between gap-4 transition-all duration-150 hover:border-border-strong'
    >
      <div className='flex items-center gap-3 min-w-0'>
        <div className={`w-10 h-10 rounded-lg bg-surface-subtle border border-surface-border flex items-center justify-center shrink-0 ${color}`}>
          <Icon className='w-5 h-5' />
        </div>
        <div className='min-w-0'>
          <div className='flex items-center gap-2'>
            <h4 className='text-sm font-semibold text-text-primary truncate'>{file.name}</h4>
            <span className='px-1.5 py-0.5 rounded bg-surface-subtle border border-surface-border text-[9px] font-bold text-text-secondary uppercase font-mono shrink-0'>
              {file.file_type}
            </span>
          </div>
          <p className='text-[11px] text-text-muted font-mono truncate mt-0.5' title={file.path}>
            {displayPath}
          </p>
        </div>
      </div>

      <div className='flex items-center gap-2.5 shrink-0'>
        <span className='text-sm font-semibold text-text-primary font-mono min-w-20 text-right mr-1'>
          {formatBytes(file.size)}
        </span>
        <Button
          variant='outline'
          size='icon-sm'
          onClick={() => onRevealClick(file.path)}
          title='Show in Finder / File Manager'
          aria-label='Show in File Manager'
        >
          <ExternalLink className='w-3.5 h-3.5' />
        </Button>
        <Button
          variant='outline'
          onClick={() => onDeleteClick(file.path)}
          leftIcon={<Trash2 className='w-3.5 h-3.5' />}
          className='text-xs h-8 border-danger/30 text-danger hover:bg-danger/10 hover:border-danger/50'
        >
          Trash
        </Button>
      </div>
    </Card>
  );
};
