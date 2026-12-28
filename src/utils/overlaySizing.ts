export interface OverlaySize {
  width: number;
  height: number;
}

export type MiniOverlayResizeEdge = "n" | "s" | "e" | "w" | "ne" | "nw" | "se" | "sw";

export interface MiniOverlayResizeBounds extends OverlaySize {
  offsetX: number;
  offsetY: number;
}

export function calculateMiniOverlayResizeBounds(
  startSize: OverlaySize,
  edge: MiniOverlayResizeEdge,
  deltaX: number,
  deltaY: number,
  minimum: OverlaySize,
): MiniOverlayResizeBounds {
  const resizeWest = edge.includes("w");
  const resizeEast = edge.includes("e");
  const resizeNorth = edge.includes("n");
  const resizeSouth = edge.includes("s");

  const requestedWidth = resizeWest
    ? startSize.width - deltaX
    : resizeEast
      ? startSize.width + deltaX
      : startSize.width;
  const requestedHeight = resizeNorth
    ? startSize.height - deltaY
    : resizeSouth
      ? startSize.height + deltaY
      : startSize.height;
  const normalized = {
    width: Math.max(minimum.width, Math.round(requestedWidth)),
    height: Math.max(minimum.height, Math.round(requestedHeight)),
  };

  return {
    ...normalized,
    offsetX: resizeWest ? startSize.width - normalized.width : 0,
    offsetY: resizeNorth ? startSize.height - normalized.height : 0,
  };
}
