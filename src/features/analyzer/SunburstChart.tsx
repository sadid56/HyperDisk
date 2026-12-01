import React, { useRef, useEffect, useLayoutEffect, useCallback, useState } from "react";
import { FileNode, Slice } from "../../types";
import { formatBytes, getNodeColor, getNodeHueAndColor } from "../../utils/formatters";

interface SunburstChartProps {
  flatNodes: FileNode[];
  currentId: number | null;
  hoveredNode: FileNode | null;
  isScanning: boolean;
  onHoverNode: (node: FileNode | null) => void;
  onNavigate: (nodeId: number) => void;
}

const GAP_ANGLE = 0.006;
const TWO_PI = Math.PI * 2;
const MAX_DEPTH = 2;

function fitTextToWidth(ctx: CanvasRenderingContext2D, text: string, maxWidth: number): string {
  if (maxWidth <= 0 || ctx.measureText(text).width <= maxWidth) return text;
  const ellipsis = "…";
  let lo = 0;
  let hi = text.length;
  while (lo < hi) {
    const mid = Math.ceil((lo + hi) / 2);
    if (ctx.measureText(text.slice(0, mid) + ellipsis).width <= maxWidth) {
      lo = mid;
    } else {
      hi = mid - 1;
    }
  }
  return lo > 0 ? text.slice(0, lo) + ellipsis : ellipsis;
}

export const SunburstChart: React.FC<SunburstChartProps> = React.memo(
  ({ flatNodes, currentId, hoveredNode, isScanning, onHoverNode, onNavigate }) => {
    const canvasRef = useRef<HTMLCanvasElement | null>(null);
    const containerRef = useRef<HTMLDivElement | null>(null);
    const slicesRef = useRef<Slice[]>([]);
    const lastRootIdRef = useRef<number | null>(null);
    const lastFlatNodesRef = useRef<FileNode[] | null>(null);
    const lastDimsKeyRef = useRef<string>("");
    const lastHoveredIdRef = useRef<number | null>(null);

    const [canvasVersion, setCanvasVersion] = useState(0);

    const rootNode = currentId !== null ? flatNodes[currentId] : null;

    const computeSlices = useCallback(
      (root: FileNode, innerRadius: number, maxRadius: number, depthLimit: number): Slice[] => {
        const rawSlices: Array<{
          node: FileNode;
          depth: number;
          startAngle: number;
          endAngle: number;
          color: string;
        }> = [];
        let maxSeenDepth = 1;

        function recurse(
          node: FileNode,
          depth: number,
          startAngle: number,
          endAngle: number,
          parentHue?: number,
        ) {
          if (depth >= depthLimit || node.size <= 0) return;

          const ids = node.childIds || [];
          const validChildren: FileNode[] = [];
          for (let i = 0; i < ids.length; i++) {
            const c = flatNodes[ids[i]];
            if (c && c.size > 0) validChildren.push(c);
          }
          if (validChildren.length === 0) return;

          let totalChildrenSize = 0;
          for (let i = 0; i < validChildren.length; i++) totalChildrenSize += validChildren[i].size;
          if (totalChildrenSize <= 0) return;

          if (depth + 1 > maxSeenDepth) {
            maxSeenDepth = depth + 1;
          }

          let current = startAngle;
          const totalSweep = endAngle - startAngle;

          for (let i = 0; i < validChildren.length; i++) {
            const child = validChildren[i];
            const fraction = child.size / totalChildrenSize;
            const sweep = totalSweep * fraction;
            const childEnd = current + sweep;
            const adjustedStart = current + GAP_ANGLE / 2;
            const adjustedEnd = childEnd - GAP_ANGLE / 2;

            const { hue, color } = getNodeHueAndColor(
              child.name,
              depth,
              Boolean(child.isDirectory),
              i,
              parentHue,
            );

            if (adjustedEnd > adjustedStart) {
              rawSlices.push({
                node: child,
                depth,
                startAngle: adjustedStart,
                endAngle: adjustedEnd,
                color,
              });
            }

            if (child.isDirectory && child.childIds && child.childIds.length > 0) {
              recurse(child, depth + 1, current, childEnd, hue);
            }
            current = childEnd;
          }
        }

        recurse(root, 0, 0, TWO_PI);

        const ringWidth = (maxRadius - innerRadius) / maxSeenDepth;
        return rawSlices.map((s) => {
          const rInner = innerRadius + s.depth * ringWidth;
          const rOuter = rInner + ringWidth - 3;
          return {
            node: s.node,
            depth: s.depth,
            startAngle: s.startAngle,
            endAngle: s.endAngle,
            innerRadius: rInner,
            outerRadius: rOuter,
            color: s.color,
          };
        });
      },
      [flatNodes],
    );

    const drawChart = useCallback(() => {
      const canvas = canvasRef.current;
      if (!canvas || !rootNode) return;
      const ctx = canvas.getContext("2d");
      if (!ctx) return;

      const dpr = window.devicePixelRatio || 1;
      const width = canvas.width / dpr;
      const height = canvas.height / dpr;
      if (width <= 0 || height <= 0) return;

      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, width, height);

      const cx = width / 2;
      const cy = height / 2;

      const style = getComputedStyle(document.documentElement);
      const accentColor = style.getPropertyValue("--accent-color").trim() || "#38bdf8";
      const textColor = style.getPropertyValue("--text-color").trim() || "#f8fafc";
      const surfaceColor = style.getPropertyValue("--surface-color").trim() || "#121217";

      const maxRadius = Math.min(width, height) * 0.43;
      const innerRadius = maxRadius * 0.27;

      const dimsKey = `${width}x${height}`;
      const cacheMiss =
        slicesRef.current.length === 0 ||
        lastRootIdRef.current !== rootNode.id ||
        lastFlatNodesRef.current !== flatNodes ||
        lastDimsKeyRef.current !== dimsKey;

      let slices = slicesRef.current;
      if (cacheMiss) {
        slices = computeSlices(rootNode, innerRadius, maxRadius, MAX_DEPTH);
        slicesRef.current = slices;
        lastRootIdRef.current = rootNode.id;
        lastFlatNodesRef.current = flatNodes;
        lastDimsKeyRef.current = dimsKey;
      }

      const validHover = hoveredNode && slices.some((s) => s.node.id === hoveredNode.id) ? hoveredNode : null;

      for (let i = 0; i < slices.length; i++) {
        const slice = slices[i];
        const isHovered = validHover !== null && validHover.id === slice.node.id;
        const outerR = isHovered ? slice.outerRadius + 6 : slice.outerRadius;

        ctx.save();
        ctx.beginPath();
        ctx.arc(cx, cy, outerR, slice.startAngle, slice.endAngle, false);
        ctx.arc(cx, cy, slice.innerRadius, slice.endAngle, slice.startAngle, true);
        ctx.closePath();

        ctx.fillStyle = slice.color || getNodeColor(slice.node.name, slice.depth);

        if (isHovered) {
          ctx.globalAlpha = 1;
          ctx.shadowColor = accentColor;
          ctx.shadowBlur = 14;
        } else if (validHover) {
          ctx.globalAlpha = 0.42;
          ctx.shadowBlur = 0;
        } else {
          ctx.globalAlpha = slice.depth === 0 ? 1 : slice.depth === 1 ? 0.82 : 0.66;
          ctx.shadowBlur = 0;
        }

        ctx.fill();

        if (isHovered) {
          ctx.strokeStyle = "#ffffff";
          ctx.lineWidth = 2;
        } else {
          ctx.strokeStyle = "rgba(9, 9, 11, 0.35)";
          ctx.lineWidth = 0.75;
        }
        ctx.stroke();
        ctx.restore();
      }

      ctx.beginPath();
      ctx.arc(cx, cy, innerRadius - 1.5, 0, TWO_PI);
      ctx.fillStyle = surfaceColor;
      ctx.fill();
      ctx.strokeStyle = "rgba(140, 140, 160, 0.25)";
      ctx.lineWidth = 1;
      ctx.stroke();

      const displayNode = validHover || rootNode;
      const showScanningCenter = isScanning && !validHover;
      const safeRadius = Math.max(12, innerRadius - 8);
      const sizeValSize = Math.round(Math.max(10, Math.min(13, innerRadius * 0.24)));

      ctx.textAlign = "center";
      ctx.textBaseline = "middle";

      const centerText = showScanningCenter
        ? displayNode.size > 0
          ? formatBytes(displayNode.size)
          : "Scanning"
        : formatBytes(displayNode.size);

      ctx.fillStyle = showScanningCenter ? accentColor : textColor;
      ctx.font = `600 ${sizeValSize}px Inter, sans-serif`;
      ctx.fillText(fitTextToWidth(ctx, centerText, safeRadius * 2), cx, cy);
    }, [rootNode, hoveredNode, flatNodes, isScanning, computeSlices]);

    const hasRootNode = Boolean(rootNode);

    useLayoutEffect(() => {
      const container = containerRef.current;
      const canvas = canvasRef.current;
      if (!container || !canvas) return;

      const updateSize = () => {
        const cs = getComputedStyle(container);
        const padX = (parseFloat(cs.paddingLeft) || 0) + (parseFloat(cs.paddingRight) || 0);
        const padY = (parseFloat(cs.paddingTop) || 0) + (parseFloat(cs.paddingBottom) || 0);
        const availW = Math.max(1, container.clientWidth - padX);
        const availH = Math.max(1, container.clientHeight - padY);
        const size = Math.floor(Math.min(availW, availH));
        const dpr = window.devicePixelRatio || 1;
        const pixelSize = Math.round(size * dpr);

        let changed = false;
        if (canvas.width !== pixelSize) {
          canvas.width = pixelSize;
          changed = true;
        }
        if (canvas.height !== pixelSize) {
          canvas.height = pixelSize;
          changed = true;
        }
        canvas.style.width = `${size}px`;
        canvas.style.height = `${size}px`;

        if (changed) setCanvasVersion((v) => v + 1);
      };

      updateSize();

      let ro: ResizeObserver | null = null;
      if (typeof ResizeObserver !== "undefined") {
        ro = new ResizeObserver(updateSize);
        ro.observe(container);
      }
      window.addEventListener("resize", updateSize);

      return () => {
        if (ro) ro.disconnect();
        window.removeEventListener("resize", updateSize);
      };
    }, [hasRootNode]);

    useEffect(() => {
      drawChart();
    }, [drawChart, canvasVersion]);

    const getSliceFromEvent = useCallback((e: React.MouseEvent<HTMLCanvasElement>): Slice | null => {
      const canvas = canvasRef.current;
      if (!canvas) return null;
      const rect = canvas.getBoundingClientRect();
      const x = e.clientX - rect.left;
      const y = e.clientY - rect.top;

      const cx = canvas.clientWidth / 2;
      const cy = canvas.clientHeight / 2;
      const dx = x - cx;
      const dy = y - cy;
      const radius = Math.sqrt(dx * dx + dy * dy);
      let angle = Math.atan2(dy, dx);
      if (angle < 0) angle += TWO_PI;

      const slices = slicesRef.current;
      for (let i = 0; i < slices.length; i++) {
        const s = slices[i];
        if (radius >= s.innerRadius && radius <= s.outerRadius && angle >= s.startAngle && angle <= s.endAngle) {
          return s;
        }
      }
      return null;
    }, []);

    const handleClick = useCallback(
      (e: React.MouseEvent<HTMLCanvasElement>) => {
        const hit = getSliceFromEvent(e);
        if (hit && hit.node.isDirectory) onNavigate(hit.node.id);
      },
      [getSliceFromEvent, onNavigate],
    );

    const handleMouseMove = useCallback(
      (e: React.MouseEvent<HTMLCanvasElement>) => {
        const hit = getSliceFromEvent(e);
        const nextId = hit ? hit.node.id : null;
        if (lastHoveredIdRef.current !== nextId) {
          lastHoveredIdRef.current = nextId;
          onHoverNode(hit ? hit.node : null);
        }
      },
      [getSliceFromEvent, onHoverNode],
    );

    const handleMouseLeave = useCallback(() => {
      if (lastHoveredIdRef.current !== null) {
        lastHoveredIdRef.current = null;
        onHoverNode(null);
      }
    }, [onHoverNode]);

    if (!rootNode) {
      return (
        <div className='w-full h-full flex items-center justify-center p-6 select-none'>
          <div className='relative' style={{ width: 240, height: 240 }}>
            <div
              className='absolute inset-0 rounded-full border-18 opacity-[0.08]'
              style={{ borderColor: "var(--accent-purple-color)" }}
            />
            <div
              className='absolute rounded-full border-14 opacity-[0.06]'
              style={{ inset: 26, borderColor: "var(--accent-purple-color)" }}
            />
            <div
              className='absolute rounded-full border-10 opacity-[0.04]'
              style={{ inset: 48, borderColor: "var(--accent-purple-color)" }}
            />
            <div
              className='absolute rounded-full flex flex-col items-center justify-center'
              style={{
                inset: 66,
                backgroundColor: "var(--surface-color)",
                border: "1px solid var(--surface-border-color)",
              }}
            >
              {isScanning ? (
                <span className='inline-flex items-center gap-1.5 text-[11px] font-semibold text-accent'>
                  <span className='w-1.5 h-1.5 rounded-full bg-accent animate-pulse' />
                  Scanning
                </span>
              ) : (
                <>
                  <div className='w-12 h-2.5 rounded bg-surface-border/40 mb-2' />
                  <div className='w-8 h-2 rounded bg-surface-border/30' />
                </>
              )}
            </div>
          </div>
        </div>
      );
    }

    return (
      <div ref={containerRef} className='w-full h-full min-w-0 min-h-0 overflow-hidden flex items-center justify-center relative p-4 select-none'>
        <canvas
          ref={canvasRef}
          onClick={handleClick}
          onMouseMove={handleMouseMove}
          onMouseLeave={handleMouseLeave}
          className='cursor-pointer transition-transform duration-200 hover:scale-[1.01]'
        />
      </div>
    );
  },
);

SunburstChart.displayName = "SunburstChart";
