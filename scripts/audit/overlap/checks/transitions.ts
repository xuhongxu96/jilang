// Pages and pictures handing over to one another.

import { SceneContext, TRANSITION_SECONDS } from "../context";
import { intersects } from "../geometry";
import { Leaf } from "../scene-model";

const FULLY_OPAQUE = 0.9;

// Frames for which `under` shows through while `over` is already visible.
const framesShowingThrough = (under: Leaf, over: Leaf): number => {
  // A picture that has fully covered the previous one hides it: a clean cut.
  const canCover = under.kind === "image" && over.kind === "image";
  let frames = 0;
  for (let frame = over.start; frame < under.end; frame++) {
    if (!canCover || over.opacityAt(frame) < FULLY_OPAQUE) {
      frames++;
    }
  }
  return frames;
};

// Two strokes that merely join end to end are one drawing.
const joinsEndToEnd = (a: Leaf, b: Leaf) =>
  a.kind === "line" &&
  b.kind === "line" &&
  a.boxes.filter((box) => intersects([box], b.boxes)).length < 3;

// The subtrees in which two leaves differ, so one pair of pages is reported
// once rather than once per child.
const branchPair = (a: Leaf, b: Leaf): string => {
  let common = 0;
  while (common < a.path.length && a.path[common] === b.path[common]) {
    common++;
  }
  return `${a.path.slice(0, common + 1)}|${b.path.slice(0, common + 1)}`;
};

// Outgoing content is still visible while intersecting content has appeared.
export const checkOverlap = (ctx: SceneContext): void => {
  const { leaves } = ctx.model;
  const reported = new Set<string>();
  leaves.forEach((a, i) => {
    for (const b of leaves.slice(i + 1)) {
      if (b.start >= a.end) {
        break;
      }
      const isHandover =
        a.start < b.start &&
        a.end < b.end &&
        a.end - b.start <= TRANSITION_SECONDS * ctx.fps;
      const isHighlightLayer = a.kind === "text" && a.label === b.label;
      if (
        !isHandover ||
        isHighlightLayer ||
        !intersects(a.boxes, b.boxes) ||
        joinsEndToEnd(a, b)
      ) {
        continue;
      }
      const frames = framesShowingThrough(a, b);
      const key = branchPair(a, b);
      if (frames === 0 || reported.has(key)) {
        continue;
      }
      reported.add(key);
      ctx.error(
        b.start,
        "overlap",
        `"${a.label}" still visible for ${frames} frames under "${b.label}"`,
      );
    }
  });
};

// Two top-level pages of a scene are visible together.
export const checkHandoff = (ctx: SceneContext): void => {
  const pages = new Map<number, { start: number; end: number }>();
  for (const { path, start, end } of ctx.model.leaves) {
    if (path.length > 1) {
      const page = pages.get(path[0]) ?? { start, end };
      pages.set(path[0], {
        start: Math.min(page.start, start),
        end: Math.max(page.end, end),
      });
    }
  }
  const ordered = [...pages.values()].sort((a, b) => a.start - b.start);
  ordered.slice(1).forEach((next, i) => {
    const frames = ordered[i].end - next.start;
    if (frames > 0 && frames <= TRANSITION_SECONDS * ctx.fps) {
      ctx.error(
        next.start,
        "handoff",
        `next page appears ${frames} frames before the previous one has left`,
      );
    }
  });
};

// The same picture fades out and straight back in.
export const checkFlash = (ctx: SceneContext): void => {
  const pictures = ctx.model.leaves.filter(
    ({ kind, label }) =>
      kind === "image" && !label.endsWith(".svg") && !label.startsWith("chip-"),
  );
  const isSameSpot = (a: Leaf, b: Leaf) =>
    a.boxes[0].every((edge, i) => Math.abs(edge - b.boxes[0][i]) < 40);
  for (const a of pictures) {
    const again = pictures.find(
      (b) =>
        b !== a &&
        b.label === a.label &&
        b.start >= a.end - 2 &&
        b.start - a.end < 0.5 * ctx.fps &&
        isSameSpot(a, b),
    );
    if (again) {
      ctx.error(
        a.end,
        "flash",
        `${a.label} fades out and back in within ${again.start - a.end} frames`,
      );
    }
  }
};

// Nothing but the background is on screen.
export const checkBlank = (ctx: SceneContext): void => {
  const { leaves } = ctx.model;
  if (leaves.length === 0) {
    return;
  }
  let covered = 0;
  const starts = [...leaves, { start: ctx.scene.durationInFrames, end: 0 }];
  for (const { start, end } of starts) {
    const gap = start - covered;
    if (gap > 1.2 * ctx.fps) {
      ctx.error(
        covered,
        "blank",
        `empty screen for ${(gap / ctx.fps).toFixed(1)}s`,
      );
    }
    covered = Math.max(covered, end);
  }
};
