// Durations: 1.5 | "1.5" | "1.5s" | "500ms" → seconds.

import { z } from "zod";

const DURATION_RE = /^(-?\d+(?:\.\d+)?)\s*(ms|s)?$/;

const parseDurationValue = (value: string | number): number | null => {
  if (typeof value === "number") {
    return Number.isFinite(value) ? value : null;
  }
  const match = DURATION_RE.exec(value.trim());
  if (!match) {
    return null;
  }
  const amount = parseFloat(match[1]);
  return match[2] === "ms" ? amount / 1000 : amount;
};

export const zDuration = z
  .union([z.number(), z.string()])
  .transform((value, ctx) => {
    const seconds = parseDurationValue(value);
    if (seconds === null) {
      ctx.addIssue({
        code: "custom",
        message: `invalid duration "${value}" — use seconds (1.5, "1.5s") or milliseconds ("500ms")`,
      });
      return z.NEVER;
    }
    return seconds;
  });
