// `at:` / `until:` / `when:` / `endAt:` values → tagged RawTrigger unions.

import { z } from "zod";
import { RawTrigger } from "../types";
import { zDuration } from "./duration";

export const zTrigger: z.ZodType<RawTrigger, unknown> = z.union([
  zDuration.transform((seconds): RawTrigger => ({ kind: "time", seconds })),
  z
    .strictObject({ global: zDuration })
    .transform(
      ({ global }): RawTrigger => ({ kind: "global", seconds: global }),
    ),
  z
    .strictObject({
      word: z.string().min(1),
      in: z.string().optional(),
      sentence: z.number().int().min(1).optional(),
      sentenceId: z.string().min(1).optional(),
      occurrence: z.number().int().min(1).default(1),
      edge: z.enum(["start", "end"]).default("start"),
      offset: zDuration.default(0),
    })
    .refine((v) => v.sentence === undefined || v.sentenceId === undefined, {
      message: 'use either "sentence" or "sentenceId", not both',
    })
    .transform(
      (v): RawTrigger => ({
        kind: "word",
        word: v.word,
        track: v.in,
        sentence: v.sentence,
        sentenceId: v.sentenceId,
        occurrence: v.occurrence,
        edge: v.edge,
        offsetSeconds: v.offset,
      }),
    ),
  z
    .strictObject({
      signal: z.string().min(1),
      offset: zDuration.default(0),
    })
    .transform(
      (v): RawTrigger => ({
        kind: "signal",
        signal: v.signal,
        offsetSeconds: v.offset,
      }),
    ),
  // Named marker supplied in the caption sidecar JSON.
  // Each marker is unique, so no `occurrence` count is needed.
  z
    .strictObject({
      marker: z.string().min(1),
      in: z.string().optional(),
      offset: zDuration.default(0),
    })
    .transform(
      (v): RawTrigger => ({
        kind: "marker",
        marker: v.marker,
        track: v.in,
        offsetSeconds: v.offset,
      }),
    ),
]);
