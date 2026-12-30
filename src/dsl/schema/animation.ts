// Entries of a node's `animate:` list.

import { z } from "zod";
import { EASING_NAMES, PRESET_NAMES } from "../../engine/animations";
import { zDuration } from "./duration";
import { zRect } from "./rect";
import { zTrigger } from "./trigger";

const OPTION_PRESETS = new Set([
  "shake",
  "pulse",
  "wiggle",
  "slideIn",
  "slideOut",
  "move",
]);

export const zAnimation = z
  .strictObject({
    preset: z.enum(PRESET_NAMES),
    when: zTrigger.optional(),
    duration: zDuration.optional(),
    easing: z.enum(EASING_NAMES).optional(),
    direction: z.enum(["left", "right", "up", "down"]).optional(),
    // Only for `preset: crop` (image focus-zoom): the rectangle to glide to.
    to: zRect.optional(),
    // Only for `preset: morph` (shape paths): the curve to bend into.
    path: z.string().min(1).optional(),
    // Per-preset numeric knobs: `shake` (x / y / rotate / scale / freq),
    // `pulse` / `wiggle` (amount), `slideIn` / `slideOut` (distance, px) and
    // `move` (x / y px, scale, rotate degrees).
    options: z.record(z.string(), z.number()).optional(),
  })
  .superRefine((val, ctx) => {
    if (val.options !== undefined && !OPTION_PRESETS.has(val.preset)) {
      ctx.addIssue({
        code: "custom",
        message: `"options" is only valid on the ${[...OPTION_PRESETS].map((p) => `"${p}"`).join(", ")} animations, not "${val.preset}"`,
      });
    }
    if (val.preset === "crop" && val.to === undefined) {
      ctx.addIssue({
        code: "custom",
        message: '"crop" animation needs a "to" rectangle ([x, y, w, h])',
      });
    }
    if (val.preset !== "crop" && val.to !== undefined) {
      ctx.addIssue({
        code: "custom",
        message: `"to" is only valid on the "crop" animation, not "${val.preset}"`,
      });
    }
    if (val.preset === "morph" && val.path === undefined) {
      ctx.addIssue({
        code: "custom",
        message: '"morph" animation needs a "path" to bend into ("M x y C …")',
      });
    }
    if (val.preset !== "morph" && val.path !== undefined) {
      ctx.addIssue({
        code: "custom",
        message: `"path" is only valid on the "morph" animation, not "${val.preset}"`,
      });
    }
    if (val.preset === "crop" && val.direction !== undefined) {
      ctx.addIssue({
        code: "custom",
        message: '"direction" does not apply to the "crop" animation',
      });
    }
  });
