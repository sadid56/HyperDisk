import React, { useState, useEffect, useRef, useMemo, useCallback } from "react";
import { Search, X, CornerDownLeft, ArrowUp, ArrowDown } from "lucide-react";
import { FileNode } from "../../types";
import { formatBytes, getFileCategory, truncate } from "../../utils/formatters";
import { Button } from "../ui/Button";
import { getFullPath, getPathDirname } from "../../utils/pathUtils";
import { useSystemSearch } from "../../hooks/useSystemSearch";
import { useOutsideClick } from "../../hooks/useOutsideClick";

interface SearchModalProps {
  isOpen: boolean;
  onClose: () => void;
  flatNodes: FileNode[];
  onNavigate: (nodeId: number) => void;
  onSelectNode: (node: FileNode) => void;
  onScanPath?: (path: string) => void;
}

const MAX_SEARCH_RESULTS = 20;
const FOCUS_DELAY_MS = 50;

const SearchSkeleton = () => (
  <div className='space-y-2 py-1 animate-pulse'>
    {Array.from({ length: 4 }).map((_, i) => (
      <div key={i} className='flex items-center justify-between p-2.5 rounded-lg border border-surface-border bg-surface-subtle h-12'>
        <div className='flex items-center gap-3 flex-1'>
          <div className='w-8 h-8 rounded-lg bg-track shrink-0' />
          <div className='space-y-1.5 flex-1 min-w-0'>
            <div className='h-3 w-1/3 bg-track rounded' />
            <div className='h-2 w-1/2 bg-track/60 rounded' />
          </div>
        </div>
        <div className='w-12 h-3 bg-track rounded' />
      </div>
    ))}
  </div>
);

SearchSkeleton.displayName = "SearchSkeleton";

interface RankedEntry {
  node: FileNode;
  rank: number;
  size: number;
}

const compareEntries = (a: RankedEntry, b: RankedEntry) => a.rank - b.rank || b.size - a.size;

const topMatches = (flatNodes: FileNode[], q: string): FileNode[] => {
  const buffer: RankedEntry[] = [];

  for (let i = 0; i < flatNodes.length; i++) {
    const node = flatNodes[i];
    if (!node || !node.name) continue;
    const lower = node.name.toLowerCase();
    if (!lower.includes(q)) continue;

    const rank = lower === q ? 0 : lower.startsWith(q) ? 1 : 2;
    const entry: RankedEntry = { node, rank, size: node.size };

    if (buffer.length < MAX_SEARCH_RESULTS) {
      buffer.push(entry);
      if (buffer.length === MAX_SEARCH_RESULTS) buffer.sort(compareEntries);
    } else if (compareEntries(entry, buffer[MAX_SEARCH_RESULTS - 1]) < 0) {
      let lo = 0;
      let hi = MAX_SEARCH_RESULTS - 1;
      while (lo < hi) {
        const mid = (lo + hi) >>> 1;
        if (compareEntries(buffer[mid], entry) <= 0) lo = mid + 1;
        else hi = mid;
      }
      buffer.splice(lo, 0, entry);
      buffer.length = MAX_SEARCH_RESULTS;
    }
  }

  if (buffer.length < MAX_SEARCH_RESULTS) buffer.sort(compareEntries);
  return buffer.map((e) => e.node);
};

export const SearchModal: React.FC<SearchModalProps> = React.memo(
  ({ isOpen, onClose, flatNodes, onNavigate, onSelectNode, onScanPath }) => {
    const [query, setQuery] = useState("");
    const [selectedIndex, setSelectedIndex] = useState(0);
    const inputRef = useRef<HTMLInputElement | null>(null);
    const modalRef = useRef<HTMLDivElement | null>(null);

    useOutsideClick(modalRef, onClose, isOpen);

    const indexedMode = flatNodes.length > 0;

    const { systemResults, searchingSystem } = useSystemSearch(query, isOpen, indexedMode);

    const inMemoryResults = useMemo(() => {
      if (!indexedMode || !query.trim()) return [];
      return topMatches(flatNodes, query.toLowerCase().trim());
    }, [flatNodes, query, indexedMode]);

    const activeResults = indexedMode ? inMemoryResults : systemResults;

    const safeSelectedIndex = activeResults.length === 0 ? -1 : Math.max(0, Math.min(selectedIndex, activeResults.length - 1));

    const handleSelectResult = useCallback(
      (node: FileNode) => {
        if (indexedMode) {
          onSelectNode(node);
          if (node.isDirectory) onNavigate(node.id);
          else if (node.parentId !== null) onNavigate(node.parentId);
        } else if (onScanPath) {
          if (node.isDirectory) {
            onScanPath(node.path);
          } else {
            const parentDir = getPathDirname(node.path);
            onScanPath(parentDir || node.path);
          }
        }
        onClose();
      },
      [indexedMode, onSelectNode, onNavigate, onScanPath, onClose],
    );

    const keyboardRef = useRef({
      isOpen,
      activeResults,
      safeSelectedIndex,
      onClose,
      handleSelectResult,
    });
    keyboardRef.current = {
      isOpen,
      activeResults,
      safeSelectedIndex,
      onClose,
      handleSelectResult,
    };

    useEffect(() => {
      if (!isOpen) return;

      const listener = (e: KeyboardEvent) => {
        const s = keyboardRef.current;
        if (!s.isOpen) return;

        if (e.key === "Escape") {
          e.preventDefault();
          s.onClose();
        } else if (e.key === "ArrowDown") {
          if (s.activeResults.length === 0) return;
          e.preventDefault();
          setSelectedIndex((prev) => (prev + 1) % s.activeResults.length);
        } else if (e.key === "ArrowUp") {
          if (s.activeResults.length === 0) return;
          e.preventDefault();
          setSelectedIndex((prev) => (prev - 1 + s.activeResults.length) % s.activeResults.length);
        } else if (e.key === "Enter") {
          const node = s.activeResults[s.safeSelectedIndex];
          if (node) {
            e.preventDefault();
            s.handleSelectResult(node);
          }
        }
      };

      window.addEventListener("keydown", listener);
      return () => window.removeEventListener("keydown", listener);
    }, [isOpen]);

    useEffect(() => {
      setSelectedIndex(0);
    }, [query]);

    useEffect(() => {
      if (!isOpen) {
        setQuery("");
        return;
      }
      const t = setTimeout(() => inputRef.current?.focus(), FOCUS_DELAY_MS);
      return () => clearTimeout(t);
    }, [isOpen]);

    if (!isOpen) return null;

    return (
      <div
        className='fixed inset-0 z-50 flex items-start justify-center pt-16 sm:pt-24 px-4 bg-background/80 backdrop-blur-md animate-in fade-in duration-150'
        role='dialog'
        aria-modal='true'
        aria-label='Storage search'
      >
        <div
          ref={modalRef}
          className='w-full max-w-2xl bg-surface border border-surface-border rounded-2xl shadow-2xl overflow-hidden flex flex-col max-h-[80vh]'
        >
          <div className='relative border-b border-surface-border p-4 flex items-center gap-3'>
            <Search className='w-5 h-5 shrink-0' aria-hidden='true' />
            <input
              ref={inputRef}
              type='text'
              placeholder={
                indexedMode ? "Type to search indexed storage..." : "Type to search system paths (Downloads, Docs, Desktop, Projects)..."
              }
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              className='w-full bg-transparent text-sm text-text-primary placeholder:text-text-muted focus:outline-none font-medium'
              aria-label='Search query'
            />
            {query && (
              <Button variant='ghost' size='icon-sm' onClick={() => setQuery("")} aria-label='Clear search'>
                <X className='w-4 h-4' />
              </Button>
            )}
            <span className='px-2 py-0.5 rounded text-[10px] font-mono bg-surface-subtle border border-surface-border text-text-secondary'>
              ESC
            </span>
          </div>

          <div className='flex-1 overflow-y-auto p-2 space-y-1.5 scrollbar-none'>
            {query.trim() === "" ? (
              <div className='p-8 text-center text-text-muted text-xs space-y-1'>
                <p className='font-semibold text-text-secondary'>Global Storage Search</p>
                <p>
                  {indexedMode
                    ? "Search across current indexed directory."
                    : "Search system directories (Downloads, Documents, Desktop, etc.)."}
                </p>
              </div>
            ) : searchingSystem ? (
              <SearchSkeleton />
            ) : activeResults.length === 0 ? (
              <div className='p-8 text-center text-text-muted text-xs'>No matching files or folders found for &quot;{query}&quot;</div>
            ) : (
              activeResults.map((node, index) => {
                const category = getFileCategory(node.name, node.isDirectory);
                const Icon = category.Icon;
                const isSelected = index === safeSelectedIndex;
                const pathText = indexedMode ? getFullPath(node.id, flatNodes) : node.path;

                return (
                  <button
                    key={node.id}
                    type='button'
                    onClick={() => handleSelectResult(node)}
                    onMouseEnter={() => setSelectedIndex(index)}
                    className={`w-full text-left rounded-lg flex items-center gap-3 p-2.5 transition-colors cursor-pointer text-xs border ${
                      isSelected
                        ? "bg-surface-hover text-text-primary border-border-strong shadow-sm"
                        : "bg-surface-subtle text-text-secondary border-surface-border hover:bg-surface-hover hover:text-text-primary hover:border-border-strong"
                    }`}
                  >
                    <Icon className={`w-4 h-4 shrink-0 ${category.color}`} aria-hidden='true' />

                    <div className='flex-1 min-w-0'>
                      <div className='flex items-center gap-2'>
                        <span className='font-semibold text-text-primary truncate' title={node.name}>
                          {node.name}
                        </span>
                        <span
                          className={`px-1.5 py-0.5 rounded text-[9px] font-bold ${category.color} bg-surface border border-surface-border`}
                        >
                          {category.label}
                        </span>
                      </div>
                      <p className='text-[10px] font-mono text-text-muted truncate mt-0.5' title={pathText}>
                        {truncate(pathText, 70)}
                      </p>
                    </div>

                    <div className='flex items-center gap-3 shrink-0'>
                      {node.size > 0 && <span className='font-mono text-xs text-text-secondary'>{formatBytes(node.size)}</span>}
                      {isSelected && <CornerDownLeft className='w-3.5 h-3.5 text-text-secondary' aria-hidden='true' />}
                    </div>
                  </button>
                );
              })
            )}
          </div>

          <div className='px-4 py-2 bg-surface-subtle border-t border-surface-border flex items-center justify-between text-[11px] text-text-secondary'>
            <span>
              {searchingSystem ? "Searching system..." : activeResults.length > 0 ? `Showing ${activeResults.length} matches` : "Ready"}
            </span>
            <div className='flex items-center gap-3'>
              <span className='inline-flex items-center gap-1'>
                <kbd className='inline-flex items-center gap-0.5 px-1 py-0.5 rounded bg-surface border border-surface-border'>
                  <ArrowUp className='w-3 h-3' aria-hidden='true' />
                  <ArrowDown className='w-3 h-3' aria-hidden='true' />
                </kbd>
                <span>Navigate</span>
              </span>
              <span className='inline-flex items-center gap-1'>
                <kbd className='inline-flex items-center px-1 py-0.5 rounded bg-surface border border-surface-border'>
                  <CornerDownLeft className='w-3 h-3' aria-hidden='true' />
                </kbd>
                <span>Select</span>
              </span>
            </div>
          </div>
        </div>
      </div>
    );
  },
);

SearchModal.displayName = "SearchModal";
