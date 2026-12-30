// Texts, cards and pictures getting in each other's way.

import { SceneContext, TRANSITION_SECONDS } from "../context";
import { area, boundingBox, distance, intersects } from "../geometry";

const COLLISION_PX = -12;
const TIGHT_PX = 4;
const CARD_PADDING_PX = 28;

const normalized = (label: string) =>
  label
    .normalize("NFD")
    .replace(/[^\p{L}\p{N}]/gu, "")
    .toLowerCase();

// Different texts printed on top of, or almost touching, each other.
export const checkTextDistance = (ctx: SceneContext): void => {
  const texts = ctx.model.leaves.filter(
    ({ kind, placed, label }) =>
      kind === "text" && placed && /[\p{L}\p{N}]/u.test(label),
  );
  const reported = new Set<string>();
  texts.forEach((a, i) => {
    for (const b of texts.slice(i + 1)) {
      if (b.start >= a.end) {
        break;
      }
      const together = Math.min(a.end, b.end) - b.start;
      if (
        together <= TRANSITION_SECONDS * ctx.fps ||
        normalized(a.label) === normalized(b.label)
      ) {
        continue;
      }
      const gap = distance(a.boxes, b.boxes);
      const key = [a.label, b.label].sort().join("|");
      if (gap >= TIGHT_PX || reported.has(key)) {
        continue;
      }
      reported.add(key);
      const pair = `"${a.label}" and "${b.label}"`;
      if (gap < COLLISION_PX) {
        ctx.error(
          b.start,
          "collide",
          `${pair} overlap by ${Math.round(-gap)}px`,
        );
      } else {
        ctx.warn(b.start, "tight", `${pair} are almost touching`);
      }
    }
  });
};

// Text runs over, or touches, the edge of the paper card it sits on.
export const checkSpill = (ctx: SceneContext): void => {
  const reported = new Set<string>();
  for (const leaf of ctx.model.leaves) {
    if (leaf.kind !== "text" || !leaf.placed) {
      continue;
    }
    const [left, top, right, bottom] = boundingBox(leaf.boxes);
    const x = (left + right) / 2;
    const y = (top + bottom) / 2;
    const card = ctx.model.cards.find(
      ({ start, end, box }) =>
        start < leaf.end &&
        end > leaf.start &&
        x > box[0] &&
        x < box[2] &&
        y > box[1] &&
        y < box[3],
    );
    if (!card) {
      continue;
    }
    const room = Math.min(
      left - card.box[0],
      top - card.box[1],
      card.box[2] - right,
      card.box[3] - bottom,
    );
    const key = `${leaf.label}|${Math.round(top)}`;
    if (room >= CARD_PADDING_PX || reported.has(key)) {
      continue;
    }
    reported.add(key);
    if (room < 0) {
      ctx.error(
        leaf.start,
        "spill",
        `"${leaf.label}" runs ${Math.round(-room)}px over the edge of its card`,
      );
    } else {
      ctx.warn(
        leaf.start,
        "spill",
        `"${leaf.label}" is ${Math.round(room)}px from the edge of its card`,
      );
    }
  }
};

// A full-screen picture is shifted, leaving a strip of background.
export const checkEdges = (ctx: SceneContext): void => {
  for (const { frame, label, left, top } of ctx.model.edgeGaps) {
    ctx.error(
      frame,
      "edge",
      `full-screen "${label}" does not reach the frame edges (left ${left}, top ${top})`,
    );
  }
};

// One spot is ringed and enlarged at the same time.
export const checkDoubleEmphasis = (ctx: SceneContext): void => {
  const { rings, pulses } = ctx.model;
  for (const ring of rings) {
    const isDoubled = pulses.some(
      ({ at, box }) =>
        at >= ring.start - ctx.fps &&
        at < ring.end &&
        intersects([box], [ring.box]) &&
        area(box) < 4 * area(ring.box),
    );
    if (isDoubled) {
      ctx.warn(
        ring.start,
        "double",
        "the same spot is both ringed and enlarged; keep one",
      );
    }
  }
};
