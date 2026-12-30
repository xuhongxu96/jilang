// Scene boundaries and transitions, in absolute frames.
//
// Convention: the incoming scene starts exactly at its declared boundary; the
// outgoing scene overstays by the transition duration. That keeps every
// word-anchored time frame-exact across cuts.

import { RawScene, ResolvedTransition } from "../types";
import { ResolveContext } from "./context";
import { Speech } from "./speech";
import { resolveMarkerTrigger, resolveWordTrigger } from "./speech-triggers";

export interface SceneSpan {
  path: string;
  start: number;
  end: number;
  // `end` plus the overstay of the outgoing transition.
  sequenceEnd: number;
  transition?: ResolvedTransition;
}

// When the last non-looping audio or caption ends, in seconds.
const speechEnd = (
  speech: Speech,
  mediaDurations: Record<string, number>,
): number | undefined => {
  const mediaEnds = speech.audioTracks
    .filter((t) => !t.loop && mediaDurations[t.id] !== undefined)
    .map((t) => t.offset + mediaDurations[t.id]);
  const captionEnds = Object.values(speech.captionsByTrack).map(
    (captions) => (captions.at(-1)?.endMs ?? 0) / 1000,
  );
  const ends = [...mediaEnds, ...captionEnds];
  return ends.length > 0 ? Math.max(...ends) : undefined;
};

const sceneEnd = (
  ctx: ResolveContext,
  speech: Speech,
  scene: RawScene,
  path: string,
  start: number,
  isLast: boolean,
  tracksEnd: number | undefined,
): number => {
  const { duration, endAt } = scene;
  if (typeof duration === "number") {
    return start + ctx.toFrames(duration);
  }
  if (endAt !== undefined && endAt !== "auto") {
    switch (endAt.kind) {
      case "word":
        return resolveWordTrigger(ctx, speech, endAt, `${path}.endAt`);
      case "marker":
        return resolveMarkerTrigger(ctx, speech, endAt, `${path}.endAt`);
      case "signal":
        return ctx.fail(
          `${path}.endAt: signal triggers cannot define scene boundaries — use a time ("12.5s"), a word trigger, or "auto"`,
        );
      default: // time & global are both absolute here
        return ctx.toFrames(endAt.seconds);
    }
  }
  const isAuto = duration !== undefined || endAt === "auto" || isLast;
  if (!isAuto) {
    ctx.fail(
      `${path}: needs "duration:" or "endAt:" (only the last scene may omit them to run until the tracks end)`,
    );
  }
  if (tracksEnd === undefined) {
    ctx.fail(
      `${path}: "auto" needs at least one audio track to derive the end time`,
    );
  }
  const offset = typeof duration === "object" ? duration.offsetSeconds : 0;
  return Math.ceil((tracksEnd + offset) * ctx.spec.fps);
};

const resolveTransition = (
  ctx: ResolveContext,
  scene: RawScene,
  span: SceneSpan,
  next: SceneSpan | undefined,
): ResolvedTransition | undefined => {
  if (!scene.transition) {
    return undefined;
  }
  if (!next) {
    ctx.warn(`${span.path}: transition on the last scene is ignored`);
    return undefined;
  }
  const durationInFrames = ctx.toFrames(scene.transition.duration);
  if (durationInFrames < 1) {
    return undefined;
  }
  const length = span.end - span.start;
  const nextLength = next.end - next.start;
  if (durationInFrames >= length || durationInFrames >= nextLength) {
    ctx.fail(
      `${span.path}.transition: ${durationInFrames} frames is too long — transitions must be shorter than both adjacent scenes (${length} and ${nextLength} frames)`,
    );
  }
  return {
    type: scene.transition.type,
    durationInFrames,
    direction: scene.transition.direction,
  };
};

export const resolveTimeline = (
  ctx: ResolveContext,
  speech: Speech,
  mediaDurations: Record<string, number>,
): SceneSpan[] => {
  const { scenes } = ctx.spec;
  const tracksEnd = speechEnd(speech, mediaDurations);
  let start = 0;
  const spans = scenes.map((scene, i): SceneSpan => {
    const path = `scenes[${i}]${scene.id ? ` (${scene.id})` : ""}`;
    const isLast = i === scenes.length - 1;
    const end = sceneEnd(ctx, speech, scene, path, start, isLast, tracksEnd);
    if (end <= start) {
      ctx.fail(
        `${path}: ends at frame ${end}, which is not after its start (frame ${start}) — scene boundaries must be strictly increasing`,
      );
    }
    const span = { path, start, end, sequenceEnd: end };
    start = end;
    return span;
  });
  return spans.map((span, i) => {
    const transition = resolveTransition(ctx, scenes[i], span, spans[i + 1]);
    return {
      ...span,
      transition,
      sequenceEnd: span.end + (transition?.durationInFrames ?? 0),
    };
  });
};
