import { Easing, interpolate, spring } from "remotion";
import { Keyframe } from "../dsl/types";
import { EASING_CURVES } from "./easing-curves";

// Eased 0 → 1 progress of one resolved keyframe segment, in node-local frames.
const keyframeProgress = (
  kf: Omit<Keyframe<unknown>, "from" | "to">,
  frame: number,
  fps: number,
): number => {
  if (kf.easing === "bouncy") {
    return spring({
      frame: Math.max(0, frame - kf.startFrame),
      fps,
      durationInFrames: kf.durationInFrames,
      config: { damping: 12, stiffness: 140, mass: 0.7 },
    });
  }
  return interpolate(
    frame,
    [kf.startFrame, kf.startFrame + kf.durationInFrames],
    [0, 1],
    {
      extrapolateLeft: "clamp",
      extrapolateRight: "clamp",
      easing: EASING_CURVES[kf.easing] ?? Easing.linear,
    },
  );
};

const mix = <T extends number[]>(a: T, b: T, t: number): T =>
  a.map((v, i) => v + (b[i] - v) * t) as T;

// Current value of a keyframe chain (image crop rect, morphing curve). Only
// the last segment that has started matters: its `from` already equals the
// settled value of every earlier one. Before the first, its `from` shows.
export const keyframeValue = <T extends number[]>(
  keyframes: Keyframe<T>[],
  frame: number,
  fps: number,
): T => {
  const active =
    keyframes.findLast((kf) => frame >= kf.startFrame) ?? keyframes[0];
  return mix(active.from, active.to, keyframeProgress(active, frame, fps));
};
