// Content that comes or goes too fast to take in.

import { SceneContext } from "../context";
import { intersects } from "../geometry";
import { Leaf } from "../scene-model";

const READING_SECONDS = 2.4;
const SWEEP_SECONDS = 0.6;

// A line of text is on screen too briefly to read.
export const checkShortText = (ctx: SceneContext): void => {
  for (const { kind, label, start, end } of ctx.model.leaves) {
    const words = label.match(/[\p{L}’']+/gu)?.length ?? 0;
    const seconds = (end - start) / ctx.fps;
    if (kind === "text" && words >= 3 && seconds < 0.8 + 0.25 * words) {
      ctx.warn(
        start,
        "short",
        `"${label}" is visible for only ${seconds.toFixed(1)}s`,
      );
    }
  }
};

// Items that build up one by one and are gone before they can be read.
export const checkRushed = (ctx: SceneContext): void => {
  const texts = ctx.model.leaves.filter(
    ({ kind, label, path }) =>
      kind === "text" &&
      /\p{L}/u.test(label) &&
      label.trim().length > 1 &&
      path.length > 1,
  );
  // The same words shown again in place (a spoken-word highlight) are not new.
  const isRepeat = (leaf: Leaf) =>
    texts.some(
      (other) =>
        other !== leaf &&
        other.label === leaf.label &&
        other.start < leaf.end &&
        other.end > leaf.start - 4 &&
        (other.start < leaf.start || other.end > leaf.end) &&
        intersects(other.boxes, leaf.boxes),
    );
  const brief = texts.filter(
    (leaf) =>
      leaf.end - leaf.start < READING_SECONDS * ctx.fps && !isRepeat(leaf),
  );
  const leavingTogether = Map.groupBy(
    brief,
    ({ path, end }) => `${path[0]}:${Math.round(end / 6)}`,
  );
  for (const leaves of leavingTogether.values()) {
    const labels = [...new Set(leaves.map(({ label }) => label.trim()))];
    if (labels.length < 3) {
      continue;
    }
    const start = Math.min(...leaves.map((leaf) => leaf.start));
    const end = Math.max(...leaves.map((leaf) => leaf.end));
    ctx.warn(
      start,
      "rushed",
      `${labels.map((label) => `"${label}"`).join(", ")} appear only ${((end - start) / ctx.fps).toFixed(1)}s before they leave`,
    );
  }
};

// Small dots that sweep one item after another too fast to follow.
export const checkSweep = (ctx: SceneContext): void => {
  const starts = ctx.model.dots.map(({ start }) => start).sort((a, b) => a - b);
  let first = 0;
  while (first < starts.length) {
    let next = first + 1;
    while (
      next < starts.length &&
      starts[next] > starts[next - 1] &&
      starts[next] - starts[next - 1] < SWEEP_SECONDS * ctx.fps
    ) {
      next++;
    }
    if (next - first >= 3) {
      ctx.warn(
        starts[first],
        "sweep",
        `${next - first} dots run one after another, under ${SWEEP_SECONDS}s each — move them together, slower`,
      );
    }
    first = next;
  }
};
