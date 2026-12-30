// Pass-1 validation: the structural envelope of the YAML document. Durations
// are normalized to seconds and triggers to tagged unions here; type-specific
// node props are validated in pass 2 (see parse.ts).

import { z } from "zod";
import { zScene } from "./scene";
import { zStyleClass, zStyleMap } from "./style";
import { zTrack } from "./track";

const zFontSpec = z.union([
  z.strictObject({
    google: z.string().min(1),
    weights: z
      .array(z.union([z.number().int(), z.string()]))
      .transform((ws) => ws.map(String))
      .optional(),
  }),
  // A local font file. Several aliases may share one CSS `family` with
  // different `weight`s, so `weight: 900` picks the right face instead of a
  // synthesized bold.
  z.strictObject({
    file: z.string().min(1),
    family: z.string().min(1).optional(),
    weight: z
      .union([z.number().int(), z.string()])
      .transform((w) => String(w))
      .optional(),
    style: z.enum(["normal", "italic"]).optional(),
  }),
]);

const FORMAT_PRESETS = {
  vertical: { width: 1080, height: 1920 },
  landscape: { width: 1920, height: 1080 },
  square: { width: 1080, height: 1080 },
} as const;

const zFormat = z.union([
  z
    .enum(["vertical", "landscape", "square"])
    .transform((k) => ({ ...FORMAT_PRESETS[k] })),
  z.strictObject({
    width: z.number().int().positive(),
    height: z.number().int().positive(),
  }),
]);

export const zSpec = z.strictObject({
  id: z.string().min(1).optional(),
  title: z.string().optional(),
  format: zFormat.default({ ...FORMAT_PRESETS.vertical }),
  fps: z.number().int().min(1).max(120).default(30),
  // Estimated text overflow fails the video by default; false reports it as
  // a warning instead (e.g. for finished videos that predate the check).
  strictLayout: z.boolean().default(true),
  // Effective values are written here by parseSpec before validation;
  // declarations themselves are checked in params.ts (pre-substitution).
  params: z
    .record(z.string(), z.union([z.string(), z.number(), z.boolean()]))
    .default({}),
  fonts: z.record(z.string(), zFontSpec).default({}),
  styles: z.record(z.string(), zStyleClass).default({}),
  defaults: zStyleMap.default({}),
  tracks: z.array(zTrack).default([]),
  scenes: z.array(zScene).min(1, "at least one scene is required"),
});
