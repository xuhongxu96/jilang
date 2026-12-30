// The non-spring easing curves, shared by every animated value (node
// animations in AnimatedWrapper and image focus-zoom in media.tsx) so the
// in/out family is defined exactly once. "bouncy" is a spring and is handled
// at the call sites (it needs frame/fps), so it is not in this map.

import { Easing } from "remotion";

export const EASING_CURVES: Record<string, (t: number) => number> = {
  linear: Easing.linear,
  in: Easing.in(Easing.cubic), // accelerate from rest
  out: Easing.out(Easing.cubic), // decelerate to rest
  inOut: Easing.inOut(Easing.cubic), // accelerate then decelerate
  // Back-compat alias: a strong, pleasant decelerate (the original "smooth").
  smooth: Easing.bezier(0.16, 1, 0.3, 1),
};
