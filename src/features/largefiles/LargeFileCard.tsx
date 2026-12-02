import React from "react";
import {
  File,
  Film,
  Archive,
  Package,
  Image as ImageIcon,
  Music,
  FileText,
} from "lucide-react";
import { formatBytes } from "../../utils/formatters";
import { LargeFile } from "../../types";
import { Card } from "../../components/ui/Card";
import { TreeRowActions } from "../../components/common/ExpandableTreeDrawer";

interface LargeFileCardProps {
  file: LargeFile;
  onDeleteClick: (path: string) => void;
  onRevealClick: (path: string) => void;
  onCopyPath: (path: string) => void;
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

export const LargeFileCard = React.memo(function LargeFileCard({
  file,
  onDeleteClick,
  onRevealClick,
  onCopyPath,
}: LargeFileCardProps) {
  const { Icon, color } = getLargeFileIcon(file.file_type);

  return (
    <Card
      variant="default"
      padding="none"
      className="group p-3.5 flex items-center justify-between gap-4 hover:border-border-strong transition-colors"
    >
      <div className="flex items-center gap-3 min-w-0 flex-1">
        <div
          className={`w-9 h-9 rounded-lg bg-surface-subtle border border-surface-border flex items-center justify-center shrink-0 ${color}`}
        >
          <Icon className="w-4 h-4" />
        </div>

        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2 flex-wrap">
            <h4 className="text-sm font-semibold text-text-primary truncate max-w-[300px]">
              {file.name}
            </h4>
            <span className="px-1.5 py-0.5 rounded text-[10px] font-medium bg-surface-subtle border border-surface-border text-text-secondary shrink-0">
              {file.file_type}
            </span>
          </div>

          <p
            className="text-[11px] text-text-muted font-mono truncate mt-0.5"
            title={file.path}
          >
            {file.path}
          </p>
        </div>
      </div>

      <div className="flex items-center gap-3 shrink-0">
        <span className="text-sm font-semibold font-mono text-text-primary tabular-nums">
          {formatBytes(file.size)}
        </span>

        <TreeRowActions
          path={file.path}
          onCopyPath={onCopyPath}
          onRevealPath={onRevealClick}
          onDelete={() => onDeleteClick(file.path)}
          deleteTitle="Move file to Trash"
          deleteAriaLabel={`Move ${file.name} to Trash`}
        />
      </div>
    </Card>
  );
});
