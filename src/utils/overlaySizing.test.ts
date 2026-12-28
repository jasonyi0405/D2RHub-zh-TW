import { calculateMiniOverlayResizeBounds } from "./overlaySizing";

const MINIMUM = { width: 220, height: 28 };

function assertEqual(actual: unknown, expected: unknown, message: string) {
  if (JSON.stringify(actual) !== JSON.stringify(expected)) {
    throw new Error(`FAIL: ${message}\nexpected=${JSON.stringify(expected)}\nactual=${JSON.stringify(actual)}`);
  }
  console.log(`PASS: ${message}`);
}

assertEqual(
  calculateMiniOverlayResizeBounds({ width: 240, height: 48 }, "s", 0, -10, MINIMUM),
  { width: 240, height: 38, offsetX: 0, offsetY: 0 },
  "custom south resizing remains continuous without a layout threshold",
);
assertEqual(
  calculateMiniOverlayResizeBounds({ width: 240, height: 48 }, "s", 0, -30, MINIMUM),
  { width: 240, height: 28, offsetX: 0, offsetY: 0 },
  "custom south resizing clamps at the content-height minimum",
);
assertEqual(
  calculateMiniOverlayResizeBounds({ width: 240, height: 39 }, "n", 0, 20, MINIMUM),
  { width: 240, height: 28, offsetX: 0, offsetY: 11 },
  "custom north resizing keeps the bottom edge anchored",
);
assertEqual(
  calculateMiniOverlayResizeBounds({ width: 240, height: 39 }, "w", 50, 0, MINIMUM),
  { width: 220, height: 39, offsetX: 20, offsetY: 0 },
  "custom west resizing clamps width and keeps the right edge anchored",
);
assertEqual(
  calculateMiniOverlayResizeBounds({ width: 240, height: 39 }, "se", 30, 5, MINIMUM),
  { width: 270, height: 44, offsetX: 0, offsetY: 0 },
  "custom corner resizing updates both dimensions",
);
