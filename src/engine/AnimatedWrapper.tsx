// Decorator pattern: takes the resolved animations of a node and decorates
// the node's base style with the current frame's animation values. No extra
// DOM wrapper is introduced — the merged style is handed to the component
// via a render prop, so flex/absolute layouts keep working.

import React from "react";
import {
  Easing,
  interpolate,
  spring,
  useCurrentFrame,
  useVideoConfig,
} from "remotion";
import { ResolvedAnimation, StyleMap } from "../dsl/types";
import { PRESETS } from "./animations";
import { EASING_CURVES } from "./easing-curves";

const animationProgress = (
  anim: ResolvedAnimation,
  frame: number,
  fps: number,
): number => {
  if (anim.easing === "bouncy") {
    return spring({
      frame: Math.max(0, frame - anim.startFrame),
      fps,
      durationInFrames: anim.durationInFrames,
      config: { damping: 10.5, stiffness: 160, mass: 0.6 },
    });
  }
  return interpolate(
    frame,
    [anim.startFrame, anim.startFrame + anim.durationInFrames],
    [0, 1],
    {
      extrapolateLeft: "clamp",
      extrapolateRight: "clamp",
      easing: EASING_CURVES[anim.easing] ?? Easing.linear,
    },
  );
};

const useAnimationStyle = (
  animations: ResolvedAnimation[],
): React.CSSProperties => {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();

  if (animations.length === 0) {
    return {};
  }

  const distance = Math.min(width, height) * 0.3;
  let opacity = 1;
  let scale = 1;
  let translateX = 0;
  let translateY = 0;
  let rotate = 0;
  let draw = 1;

  for (const anim of animations) {
    const def = PRESETS[anim.preset];
    if (!def) {
      continue;
    }
    const t = animationProgress(anim, frame, fps);
    const v = def.apply(t, {
      direction: anim.direction ?? def.defaultDirection,
      distance,
      options: anim.options ?? {},
    });
    opacity *= v.opacity ?? 1;
    scale *= v.scale ?? 1;
    translateX += v.translateX ?? 0;
    translateY += v.translateY ?? 0;
    rotate += v.rotate ?? 0;
    draw *= v.draw ?? 1;
  }

  const style: React.CSSProperties = {};
  if (opacity !== 1) {
    style.opacity = opacity;
  }
  if (scale !== 1 || translateX !== 0 || translateY !== 0 || rotate !== 0) {
    style.transform = `translate(${translateX}px, ${translateY}px) scale(${scale}) rotate(${rotate}deg)`;
  }
  if (draw !== 1) {
    (style as React.CSSProperties & Record<"--draw", number>)["--draw"] = draw;
  }
  return style;
};

// Progress of `drawOn`/`drawOff` for components that need the number itself
// rather than the CSS variable; fully drawn when nothing animates it.
export const drawProgress = (style: React.CSSProperties): number => {
  const draw = (style as Record<string, unknown>)["--draw"];
  return typeof draw === "number" ? draw : 1;
};

export const AnimatedWrapper: React.FC<{
  animations: ResolvedAnimation[];
  css: StyleMap;
  children: (style: React.CSSProperties) => React.ReactNode;
}> = ({ animations, css, children }) => {
  const animStyle = useAnimationStyle(animations);
  const base = css as React.CSSProperties;
  const merged: React.CSSProperties = { ...base, ...animStyle };
  if (base.transform && animStyle.transform) {
    merged.transform = `${base.transform} ${animStyle.transform}`;
  }
  return <>{children(merged)}</>;
};
