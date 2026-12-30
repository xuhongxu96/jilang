// Resolves a node's `animate:` list: ordinary presets become per-node frame
// windows; `crop` and `morph` entries become chained keyframes instead.

import { PRESETS } from "../../engine/animations";
import { Curve, curveSegments, parseCurve } from "../../engine/curves";
import {
  CropKeyframe,
  Keyframe,
  MorphKeyframe,
  RawAnimation,
  Rect,
  ResolvedAnimation,
} from "../types";
import { ResolveContext } from "./context";
import { NodeWork, TriggerResolver } from "./node-windows";

const FULL_FRAME: Rect = [0, 0, 1, 1];
const KEYFRAME_PRESETS = new Set(["crop", "morph"]);

const durationFrames = (ctx: ResolveContext, anim: RawAnimation): number =>
  Math.max(
    1,
    ctx.toFrames(anim.duration ?? PRESETS[anim.preset].defaultDuration),
  );

// Node-local start frame; starting before the node appears clamps to 0.
const localStart = (
  ctx: ResolveContext,
  whenAbs: number,
  atAbs: number,
  path: string,
  preset: string,
  owner: string,
): number => {
  const start = whenAbs - atAbs;
  if (start < 0) {
    ctx.warn(
      `${path} (${preset}): starts ${-start} frames before its ${owner} appears — clamped to the ${owner} start`,
    );
  }
  return Math.max(0, start);
};

export const resolveAnimations = (
  ctx: ResolveContext,
  resolveTrigger: TriggerResolver,
  work: NodeWork,
  window: { at: number; until: number },
  staggerOffset: number,
): ResolvedAnimation[] =>
  (work.raw.animate ?? []).flatMap((anim, idx) => {
    if (KEYFRAME_PRESETS.has(anim.preset)) {
      return [];
    }
    const path = `${work.path}.animate[${idx}]`;
    const def = PRESETS[anim.preset];
    const durationInFrames = durationFrames(ctx, anim);
    let whenAbs: number;
    if (anim.when) {
      whenAbs = resolveTrigger(anim.when, work.sceneIndex, path);
    } else if (def.kind === "exit") {
      whenAbs = window.until - durationInFrames;
    } else {
      whenAbs = window.at + staggerOffset;
      if (staggerOffset > 0 && whenAbs >= window.until) {
        ctx.warn(
          `${path} (${anim.preset}): staggered start lands past the node window`,
        );
      }
    }
    return [
      {
        preset: anim.preset,
        startFrame: localStart(
          ctx,
          whenAbs,
          window.at,
          path,
          anim.preset,
          "node",
        ),
        durationInFrames,
        easing: anim.easing ?? def.defaultEasing,
        direction: anim.direction ?? def.defaultDirection,
        ...(anim.options ? { options: anim.options } : {}),
      },
    ];
  });

// Chains the entries of one keyframe preset in time order: each segment starts
// from the value the previous one settled on.
const chainKeyframes = <T>(
  ctx: ResolveContext,
  resolveTrigger: TriggerResolver,
  work: NodeWork,
  atAbs: number,
  { preset, owner }: { preset: "crop" | "morph"; owner: string },
  initial: T,
  targetOf: (anim: RawAnimation, path: string) => T,
): Keyframe<T>[] => {
  const segments = (work.raw.animate ?? []).flatMap((anim, idx) => {
    if (anim.preset !== preset) {
      return [];
    }
    const path = `${work.path}.animate[${idx}]`;
    const to = targetOf(anim, path);
    const whenAbs = anim.when
      ? resolveTrigger(anim.when, work.sceneIndex, path)
      : atAbs;
    return [
      {
        to,
        startFrame: localStart(ctx, whenAbs, atAbs, path, preset, owner),
        durationInFrames: durationFrames(ctx, anim),
        easing: anim.easing ?? PRESETS[preset].defaultEasing,
      },
    ];
  });
  segments.sort((a, b) => a.startFrame - b.startFrame);
  let from = initial;
  return segments.map((segment) => {
    const keyframe = { ...segment, from };
    from = segment.to;
    return keyframe;
  });
};

const usesPreset = (work: NodeWork, preset: string): boolean =>
  (work.raw.animate ?? []).some((anim) => anim.preset === preset);

// `crop`: an image focus-zoom, starting from the static `crop` rect.
export const resolveCropKeyframes = (
  ctx: ResolveContext,
  resolveTrigger: TriggerResolver,
  work: NodeWork,
  atAbs: number,
  staticCrop: Rect | undefined,
): CropKeyframe[] | undefined => {
  if (!usesPreset(work, "crop")) {
    return undefined;
  }
  if (work.raw.type !== "image") {
    ctx.fail(`${work.path}: the "crop" animation is only valid on image nodes`);
  }
  return chainKeyframes(
    ctx,
    resolveTrigger,
    work,
    atAbs,
    { preset: "crop", owner: "image" },
    staticCrop ?? FULL_FRAME,
    (anim) => anim.to as Rect,
  );
};

// `morph`: a path that bends from its `d` into each `path:` in turn.
export const resolveMorphKeyframes = (
  ctx: ResolveContext,
  resolveTrigger: TriggerResolver,
  work: NodeWork,
  atAbs: number,
  d: unknown,
): MorphKeyframe[] | undefined => {
  if (!usesPreset(work, "morph")) {
    return undefined;
  }
  if (work.raw.type !== "shape" || typeof d !== "string") {
    return ctx.fail(
      `${work.path}: the "morph" animation is only valid on shape nodes with shape: path`,
    );
  }
  const curveAt = (value: string, path: string): Curve =>
    parseCurve(value) ??
    ctx.fail(
      `${path}: morphing needs a single absolute cubic stroke ("M x y C …")`,
    );
  const base = curveAt(d, `${work.path}.d`);
  return chainKeyframes(
    ctx,
    resolveTrigger,
    work,
    atAbs,
    { preset: "morph", owner: "line" },
    base,
    (anim, path) => {
      const to = curveAt(anim.path as string, `${path}.path`);
      if (to.length !== base.length) {
        ctx.fail(
          `${path}: "path" has ${curveSegments(to)} cubic segment(s) but the line has ${curveSegments(base)} — both curves need the same number`,
        );
      }
      return to;
    },
  );
};
