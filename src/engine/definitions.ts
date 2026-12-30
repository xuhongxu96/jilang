// The pure half of the registry: per-type prop schemas (pass-2 validation),
// default styles and child policy. No React imports — the DSL layer depends
// only on this half, so it stays importable outside the browser.

import { z } from "zod";
import { StyleMap } from "../dsl/types";
import { imageSchema, shapeSchema, textSchema } from "./prop-schemas";

export interface NodeDefinition {
  schema: z.ZodType;
  defaults: StyleMap;
  acceptsChildren: boolean;
}

const noProps = z.strictObject({});

const flexDefaults: StyleMap = {
  display: "flex",
  alignItems: "center",
  justifyContent: "center",
  // Containers are positioned so absolutely-placed children (e.g. a badge
  // pinned with `position: top-left`) anchor to their parent, not the scene.
  position: "relative",
};

export const definitions: Record<string, NodeDefinition> = {
  text: {
    schema: textSchema,
    defaults: {
      fontSize: 72,
      weight: 700,
      lineHeight: 1.25,
      align: "center",
      whiteSpace: "pre-wrap",
    },
    acceptsChildren: false,
  },
  box: {
    schema: noProps,
    defaults: { ...flexDefaults, flexDirection: "column", gap: 24 },
    acceptsChildren: true,
  },
  row: {
    schema: noProps,
    defaults: { ...flexDefaults, flexDirection: "row", gap: 32 },
    acceptsChildren: true,
  },
  column: {
    schema: noProps,
    defaults: { ...flexDefaults, flexDirection: "column", gap: 32 },
    acceptsChildren: true,
  },
  stack: {
    schema: noProps,
    defaults: { position: "relative" },
    acceptsChildren: true,
  },
  grid: {
    schema: z.strictObject({ columns: z.number().int().min(1).default(2) }),
    defaults: { display: "grid", gap: 32, width: "100%", position: "relative" },
    acceptsChildren: true,
  },
  badge: {
    schema: noProps,
    defaults: {
      ...flexDefaults,
      width: 88,
      height: 88,
      radius: 999,
      background: "#23283B",
      color: "white",
      fontSize: 44,
      weight: 900,
      shadow: "soft",
    },
    acceptsChildren: true,
  },
  card: {
    schema: noProps,
    defaults: {
      ...flexDefaults,
      flexDirection: "column",
      gap: 16,
      background: "white",
      radius: 32,
      padding: "40 56",
      shadow: "soft",
    },
    acceptsChildren: true,
  },
  banner: {
    schema: noProps,
    defaults: {
      ...flexDefaults,
      flexDirection: "row",
      gap: 16,
      background: "#111111",
      color: "white",
      radius: 28,
      padding: "24 44",
    },
    acceptsChildren: true,
  },
  shape: {
    schema: shapeSchema,
    defaults: { width: 240, height: 120 },
    acceptsChildren: false,
  },
  image: {
    schema: imageSchema,
    defaults: {},
    acceptsChildren: false,
  },
  lottie: {
    schema: z.strictObject({
      src: z
        .string()
        .min(1)
        .refine((s) => /\.json$/i.test(s.split(/[?#]/)[0]), {
          message: "lottie src must be a .json animation file",
        }),
      loop: z.boolean().default(true),
      playbackRate: z.number().positive().default(1),
      direction: z.enum(["forward", "backward"]).default("forward"),
    }),
    defaults: {},
    acceptsChildren: false,
  },
  video: {
    schema: z.strictObject({
      src: z.string().min(1),
      volume: z.number().min(0).max(2).default(1),
      muted: z.boolean().default(false),
      loop: z.boolean().default(false),
    }),
    defaults: { width: "100%", height: "100%", objectFit: "cover" },
    acceptsChildren: false,
  },
  audio: {
    schema: z.strictObject({
      src: z.string().min(1),
      volume: z.number().min(0).max(2).default(1),
      loop: z.boolean().default(false),
    }),
    defaults: {},
    acceptsChildren: false,
  },
};

export const KNOWN_TYPES = Object.keys(definitions).sort();
