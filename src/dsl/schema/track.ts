// Continuous tracks outside the scenes: audio beds/narration and captions.

import { z } from "zod";
import { zDuration } from "./duration";
import { zClassList, zStyleMap } from "./style";

export const zTrack = z.discriminatedUnion("type", [
  z.strictObject({
    type: z.literal("audio"),
    id: z.string().min(1),
    src: z.string().min(1),
    volume: z.number().min(0).max(2).default(1),
    loop: z.boolean().default(false),
    // Shift the track later on the timeline; sibling caption JSON timings are
    // shifted by the same amount for captions, word triggers, karaoke, and ducking.
    offset: zDuration.default(0),
    // Optional playback window (absolute seconds). Omit `from` to start at 0,
    // omit `to` to run to the end. Lets several tracks own different stretches
    // of the timeline; overlap their fades for a crossfade.
    from: zDuration.optional(),
    to: zDuration.optional(),
    fadeIn: zDuration.default(0),
    fadeOut: zDuration.default(0),
    duck: z
      .strictObject({
        under: z.string().min(1),
        // Ducked level as a fraction of this track's volume (0–1): 0.3 = duck
        // to 30% of the bed while the `under` track is speaking.
        to: z.number().min(0).max(1).default(0.3),
        attack: zDuration.default(0.3),
        release: zDuration.default(0.8),
        gap: zDuration.default(1),
      })
      .optional(),
  }),
  z.strictObject({
    type: z.literal("captions"),
    id: z.string().optional(),
    of: z.string().min(1),
    class: zClassList.optional(),
    style: zStyleMap.optional(),
    pageDuration: zDuration.default(1.2),
    maxWords: z.number().int().min(1).max(20).optional(),
    // With maxWords: split a long sentence into evenly sized pages, breaking
    // after punctuation (, ; : —) near each even split point when possible,
    // instead of filling every page to maxWords.
    balance: z.boolean().default(false),
    // Seconds: when the gap between two consecutive (unmuted, adjacent in the
    // transcript) pages is at most this long, the earlier page stays up until
    // the next one, and the text swaps without the box disappearing.
    bridge: zDuration.default(0),
    // Phrases whose caption page is suppressed — for lines already shown
    // on-screen. Matched against the normalized page text: a substring by
    // default, or the whole page with `whole: true`. A bare string must match
    // exactly one page; when a phrase matches several, the long form
    // { text, occurrences } picks which (1-based, transcript order) — one or
    // more at once.
    mute: z
      .array(
        z.union([
          z.string().min(1),
          z.strictObject({
            text: z.string().min(1),
            occurrences: z.array(z.number().int().min(1)).min(1).optional(),
            whole: z.boolean().optional(),
          }),
        ]),
      )
      .optional(),
    // Bilingual captions: map transcript sentences to a translation. Each entry
    // becomes one caption page; `line` is the spoken line annotated with
    // {汉字|pīn yīn} ruby and `accent` keyword spans, matched (by its plain
    // text) to a contiguous run of transcript tokens; `to` is the translation
    // shown below it (same markup). Entries are matched in transcript order
    // (forward cursor) — repeats just consume the next occurrence. Transcript
    // not covered by any entry still auto-paginates as a normal mono caption.
    translate: z
      .array(
        z.strictObject({
          line: z.string().min(1),
          to: z.string().min(1),
        }),
      )
      .optional(),
    // Keyword colours on mono pages: token text (alphanumeric, case-insensitive)
    // → CSS colour, e.g. { 不: "#2878B8", 没有: "#D97732" }.
    colors: z.record(z.string().min(1), z.string().min(1)).optional(),
  }),
]);
