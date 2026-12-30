// Strategy pattern: animation presets are pure functions from progress
// (0..1, possibly overshooting 1 for springy easings) to a small set of
// composable visual values. They are referenced by *name* in the resolved
// spec so that everything stays JSON-serializable.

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

interface AnimValues {
  opacity?: number;
  scale?: number;
  translateX?: number;
  translateY?: number;
  rotate?: number; // degrees
  draw?: number;
}

interface PresetContext {
  direction: DirectionName;
  // How far slide presets travel, in px (derived from the video dimensions).
  distance: number;
  // Per-entry numeric knobs from the YAML `options:` map (e.g. shake x/y).
  options: Record<string, number>;
}

type PresetKind = "enter" | "exit" | "emphasis";

export interface PresetDef {
  kind: PresetKind;
  defaultDuration: number; // seconds
  defaultEasing: EasingName;
  defaultDirection: DirectionName;
  apply: (t: number, ctx: PresetContext) => AnimValues;
}

const clamp01 = (v: number) => Math.min(1, Math.max(0, v));

// Deterministic pseudo-random in [0, 1) from a continuous input — a pure hash
// (no per-frame state), so the `shake` preset jitters reproducibly per frame.
const noise = (x: number) => {
  const s = Math.sin(x * 127.1) * 43758.5453;
  return s - Math.floor(s);
};

// Unit vector pointing *from* the given direction toward the center.
const vec = (direction: DirectionName): [number, number] => {
  switch (direction) {
    case "left":
      return [-1, 0];
    case "right":
      return [1, 0];
    case "up":
      return [0, -1];
    case "down":
      return [0, 1];
  }
};

export const PRESETS: Record<string, PresetDef> = {
  fadeIn: {
    kind: "enter",
    defaultDuration: 0.4,
    defaultEasing: "smooth",
    defaultDirection: "up",
    apply: (t) => ({ opacity: clamp01(t) }),
  },
  fadeOut: {
    kind: "exit",
    defaultDuration: 0.4,
    defaultEasing: "smooth",
    defaultDirection: "up",
    apply: (t) => ({ opacity: 1 - clamp01(t) }),
  },
  popIn: {
    kind: "enter",
    defaultDuration: 0.5,
    defaultEasing: "bouncy",
    defaultDirection: "up",
    // Scale may overshoot 1 with the bouncy easing — that's the point.
    apply: (t) => ({ scale: Math.max(0, t), opacity: clamp01(t / 0.3) }),
  },
  slideIn: {
    kind: "enter",
    defaultDuration: 0.5,
    defaultEasing: "smooth",
    defaultDirection: "right",
    // `options.distance` overrides the travel in px (default 30% of the
    // smaller video side).
    apply: (t, { direction, distance, options }) => {
      const [x, y] = vec(direction);
      const remaining = (1 - t) * (options.distance ?? distance);
      return {
        translateX: x * remaining,
        translateY: y * remaining,
        opacity: clamp01(t / 0.5),
      };
    },
  },
  slideOut: {
    kind: "exit",
    defaultDuration: 0.5,
    defaultEasing: "smooth",
    defaultDirection: "left",
    apply: (t, { direction, distance, options }) => {
      const [x, y] = vec(direction);
      const d = options.distance ?? distance;
      return {
        translateX: x * t * d,
        translateY: y * t * d,
        opacity: 1 - clamp01((t - 0.4) / 0.6),
      };
    },
  },
  pulse: {
    kind: "emphasis",
    defaultDuration: 0.6,
    defaultEasing: "linear",
    defaultDirection: "up",
    // `options.amount` sets the peak scale gain (default 0.12).
    apply: (t, { options }) => ({
      scale: 1 + (options.amount ?? 0.12) * Math.sin(Math.PI * clamp01(t)),
    }),
  },
  wiggle: {
    kind: "emphasis",
    defaultDuration: 0.6,
    defaultEasing: "linear",
    defaultDirection: "up",
    // `options.amount` sets the peak rotation in degrees (default 6).
    apply: (t, { options }) => {
      const p = clamp01(t);
      return {
        rotate: Math.sin(p * Math.PI * 4) * (options.amount ?? 6) * (1 - p),
      };
    },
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
    apply: (t, { options }) => ({
      translateX: (options.x ?? 0) * t,
      translateY: (options.y ?? 0) * t,
      rotate: (options.rotate ?? 0) * t,
      scale: 1 + ((options.scale ?? 1) - 1) * t,
    }),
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
    apply: (t, { distance, options }) => {
      const p = clamp01(t);
      const envelope = Math.sin(Math.PI * p); // 0 → 1 → 0
      const defAmp = distance * 0.045;
      const x = options.x ?? defAmp;
      const y = options.y ?? defAmp;
      const rot = options.rotate ?? 1.4;
      const scaleAmt = options.scale ?? 0.03;
      const freq = options.freq ?? 91;
      return {
        translateX: (noise(p * freq + 0.13) * 2 - 1) * x * envelope,
        translateY: (noise(p * freq + 19.7) * 2 - 1) * y * envelope,
        rotate: (noise(p * freq + 47.3) * 2 - 1) * rot * envelope,
        scale: 1 + scaleAmt * envelope,
      };
    },
  },
  drawOn: {
    kind: "enter",
    defaultDuration: 0.8,
    defaultEasing: "linear",
    defaultDirection: "right",
    apply: (t) => ({ draw: clamp01(t) }),
  },
  // Exit counterpart of drawOn: the stroke (or painted image) retracts back
  // along its path.
  drawOff: {
    kind: "exit",
    defaultDuration: 0.5,
    defaultEasing: "linear",
    defaultDirection: "right",
    apply: (t) => ({ draw: 1 - clamp01(t) }),
  },
  // `shape: path`-only: bends the line into `path:`. Like `crop`, it carries no
  // generic transform — the resolver chains these entries into keyframes that
  // the <shape> blends — so apply() is a no-op.
  morph: {
    kind: "enter",
    defaultDuration: 0.8,
    defaultEasing: "inOut",
    defaultDirection: "right",
    apply: () => ({}),
  },
  // image-only focus-zoom: glides the visible crop rect to `to:`. It carries no
  // generic transform (the resolver turns these entries into image crop
  // keyframes and the <image> interpolates them), so apply() is a no-op.
  crop: {
    kind: "enter",
    defaultDuration: 1.2,
    defaultEasing: "out",
    defaultDirection: "right",
    apply: () => ({}),
  },
};

export const PRESET_NAMES = Object.keys(PRESETS) as [string, ...string[]];
