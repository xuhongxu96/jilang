// The animation presets: what kind they are and their defaults. The motion
// itself is in native/core/src/animate.rs.

import { DirectionName, EasingName } from "../dsl/types";

// Allowed `easing:` values (validated by schema.ts and the image-crop schema).
// `in`/`out`/`inOut` are the cubic family; `smooth` is a back-compat decelerate;
// `bouncy` is a spring. Keep in sync with EasingName in dsl/types.ts.
export const EASING_NAMES = [
  "linear",
  "in",
  "out",
  "inOut",
  "smooth",
  "bouncy",
] as const satisfies readonly EasingName[];

type PresetKind = "enter" | "exit" | "emphasis";

interface PresetDef {
  kind: PresetKind;
  defaultDuration: number; // seconds
  defaultEasing: EasingName;
  defaultDirection: DirectionName;
}

export const PRESETS: Record<string, PresetDef> = {
  fadeIn: {
    kind: "enter",
    defaultDuration: 0.4,
    defaultEasing: "smooth",
    defaultDirection: "up",
  },
  fadeOut: {
    kind: "exit",
    defaultDuration: 0.4,
    defaultEasing: "smooth",
    defaultDirection: "up",
  },
  popIn: {
    kind: "enter",
    defaultDuration: 0.5,
    defaultEasing: "bouncy",
    defaultDirection: "up",
    // Scale may overshoot 1 with the bouncy easing — that's the point.
  },
  slideIn: {
    kind: "enter",
    defaultDuration: 0.5,
    defaultEasing: "smooth",
    defaultDirection: "right",
    // `options.distance` overrides the travel in px (default 30% of the
    // smaller video side).
  },
  slideOut: {
    kind: "exit",
    defaultDuration: 0.5,
    defaultEasing: "smooth",
    defaultDirection: "left",
  },
  pulse: {
    kind: "emphasis",
    defaultDuration: 0.6,
    defaultEasing: "linear",
    defaultDirection: "up",
    // `options.amount` sets the peak scale gain (default 0.12).
  },
  wiggle: {
    kind: "emphasis",
    defaultDuration: 0.6,
    defaultEasing: "linear",
    defaultDirection: "up",
    // `options.amount` sets the peak rotation in degrees (default 6).
  },
  // Glide to an offset / scale / rotation and stay there. Every value is
  // relative to the node's own layout and defaults to "no change", so several
  // entries chain (offsets add up, scales multiply): a lens can visit one
  // object after another, and a picture can drift slowly while it is explained.
  // A child given the opposite x / y stays put inside a moving, clipped parent.
  move: {
    kind: "emphasis",
    defaultDuration: 0.8,
    defaultEasing: "inOut",
    defaultDirection: "right",
  },
  // Noisy random jitter — an earthquake/impact shake. Pseudo-random translate +
  // rotate per frame under a sin ramp-in/out envelope, plus a tiny punch-in
  // scale that both adds weight and hides the edges as the box jitters.
  // Tunable per entry via `options:`:
  //   x / y  — max horizontal / vertical displacement, px (offset ranges ±this;
  //            default ~4.5% of the smaller video side)
  //   rotate — max rotation, degrees (default 1.4)
  //   scale  — punch-in scale added at the peak (default 0.03; set 0 to disable)
  //   freq   — jitter frequency, noise samples across the duration (default 91)
  shake: {
    kind: "emphasis",
    defaultDuration: 0.8,
    defaultEasing: "linear",
    defaultDirection: "up",
  },
  drawOn: {
    kind: "enter",
    defaultDuration: 0.8,
    defaultEasing: "linear",
    defaultDirection: "right",
  },
  // Exit counterpart of drawOn: the stroke (or painted image) retracts back
  // along its path.
  drawOff: {
    kind: "exit",
    defaultDuration: 0.5,
    defaultEasing: "linear",
    defaultDirection: "right",
  },
  // `shape: path`-only: bends the line into `path:`. Like `crop`, it carries no
  // generic transform: the resolver chains these entries into keyframes that
  // the shape blends.
  morph: {
    kind: "enter",
    defaultDuration: 0.8,
    defaultEasing: "inOut",
    defaultDirection: "right",
  },
  // image-only focus-zoom: glides the visible crop rect to `to:`. It carries no
  // generic transform: the resolver turns these entries into keyframes of the
  // image's crop.
  crop: {
    kind: "enter",
    defaultDuration: 1.2,
    defaultEasing: "out",
    defaultDirection: "right",
  },
};

export const PRESET_NAMES = Object.keys(PRESETS) as [string, ...string[]];
