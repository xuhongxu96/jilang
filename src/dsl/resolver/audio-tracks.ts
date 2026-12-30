// Audio tracks: playback windows plus fades and speech ducking, flattened into
// sparse volume points the composition interpolates.

import {
  compactVolumePoints,
  interpolateVolume,
  VolumePoint,
} from "../../engine/volume";
import { RawAudioTrack, ResolvedAudioTrack } from "../types";
import { ResolveContext } from "./context";
import { Speech } from "./speech";

const clamp = (value: number, max: number) => Math.max(0, Math.min(max, value));

// Spoken stretches (seconds); pauses too short to un-duck in are bridged.
const speechIntervals = (
  speech: Speech,
  duck: NonNullable<RawAudioTrack["duck"]>,
): Array<[number, number]> => {
  const threshold = Math.max(duck.gap, duck.attack + duck.release);
  const intervals: Array<[number, number]> = [];
  for (const caption of speech.captionsByTrack[duck.under]) {
    const start = caption.startMs / 1000;
    const end = caption.endMs / 1000;
    const last = intervals.at(-1);
    if (last && start - last[1] < threshold) {
      last[1] = Math.max(last[1], end);
    } else {
      intervals.push([start, end]);
    }
  }
  return intervals;
};

const buildVolumePoints = (
  ctx: ResolveContext,
  speech: Speech,
  track: RawAudioTrack,
  startFrame: number,
  durationInFrames: number,
): VolumePoint[] | undefined => {
  const { duck, volume } = track;
  if (track.fadeIn <= 0 && track.fadeOut <= 0 && !duck) {
    return undefined;
  }

  const points: VolumePoint[] = [
    { frame: 0, volume },
    { frame: durationInFrames, volume },
  ];
  if (duck) {
    // Caption times are absolute; volume points are window-relative.
    const point = (seconds: number, level: number): VolumePoint => ({
      frame: clamp(ctx.toFrames(seconds) - startFrame, durationInFrames),
      volume: level,
    });
    const ducked = volume * duck.to;
    for (const [start, end] of speechIntervals(speech, duck)) {
      points.push(
        point(start - duck.attack, volume),
        point(start, ducked),
        point(end, ducked),
        point(end + duck.release, volume),
      );
    }
  }
  const duckCurve = compactVolumePoints(points);

  const fadeIn = ctx.toFrames(track.fadeIn);
  const fadeOut = ctx.toFrames(track.fadeOut);
  const fadeFactor = (frame: number): number => {
    let factor = 1;
    if (fadeIn > 0 && frame < fadeIn) {
      factor *= frame / fadeIn;
    }
    if (fadeOut > 0 && frame > durationInFrames - fadeOut) {
      factor *= (durationInFrames - frame) / fadeOut;
    }
    return clamp(factor, 1);
  };

  const frames = new Set(duckCurve.map((p) => p.frame));
  if (track.fadeIn > 0) {
    frames.add(clamp(fadeIn, durationInFrames));
  }
  if (track.fadeOut > 0) {
    frames.add(clamp(durationInFrames - fadeOut, durationInFrames));
  }
  return [...frames]
    .sort((a, b) => a - b)
    .map((frame) => ({
      frame,
      volume: interpolateVolume(duckCurve, frame) * fadeFactor(frame),
    }));
};

export const resolveAudioTrack = (
  ctx: ResolveContext,
  speech: Speech,
  track: RawAudioTrack,
  mediaSeconds: number | undefined,
  totalFrames: number,
): ResolvedAudioTrack => {
  const startFrame = ctx.toFrames(track.offset + (track.from ?? 0));
  const endFrame =
    track.to === undefined
      ? totalFrames
      : Math.min(ctx.toFrames(track.offset + track.to), totalFrames);
  const windowFrames = endFrame - startFrame;
  // Looped tracks fill the window; others stop when their clip ends.
  const durationInFrames =
    track.loop || mediaSeconds === undefined
      ? windowFrames
      : Math.min(Math.ceil(mediaSeconds * ctx.spec.fps), windowFrames);
  const volumePoints = buildVolumePoints(
    ctx,
    speech,
    track,
    startFrame,
    durationInFrames,
  );
  return {
    kind: "audio",
    id: track.id,
    src: track.src,
    volume: track.volume,
    loop: track.loop,
    startFrame,
    durationInFrames,
    ...(volumePoints ? { volumePoints } : {}),
  };
};
