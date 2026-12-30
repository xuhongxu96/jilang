// Scenes: boundaries, transition, style and children.

import { z } from "zod";
import { zDuration } from "./duration";
import { zNode } from "./node";
import { zClassList, zStyleMap } from "./style";
import { zTrigger } from "./trigger";

const zTransition = z.strictObject({
  type: z.enum(["fade", "slide", "wipe"]),
  duration: zDuration.default(0.4),
  direction: z.enum(["left", "right", "up", "down"]).optional(),
});

const zAutoDuration = z
  .string()
  .regex(/^auto\s*\+\s*(?:\d+(?:\.\d+)?)(?:ms|s)?$/)
  .transform((value, ctx) => {
    const match = /^auto\s*\+\s*(\d+(?:\.\d+)?)(ms|s)?$/.exec(value);
    if (!match) {
      ctx.addIssue({
        code: "custom",
        message: 'use "auto + 1s" (or another non-negative duration)',
      });
      return z.NEVER;
    }
    const amount = Number(match[1]);
    return {
      kind: "auto" as const,
      offsetSeconds: match[2] === "ms" ? amount / 1000 : amount,
    };
  });

export const zScene = z.strictObject({
  id: z
    .string()
    .regex(
      /^[A-Za-z][A-Za-z0-9_-]*$/,
      "scene ids must start with a letter and contain only letters, digits, - and _",
    )
    .optional(),
  duration: z.union([z.literal("auto"), zAutoDuration, zDuration]).optional(),
  endAt: z.union([z.literal("auto"), zTrigger]).optional(),
  transition: zTransition.optional(),
  class: zClassList.optional(),
  style: zStyleMap.optional(),
  children: z.array(zNode).default([]),
});
