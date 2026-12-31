// Aligns a text node with the spoken captions, producing the character ranges
// the text component highlights as they are said.

import type { Caption } from "../caption-sidecar";
import { KaraokeRange, RawNode } from "../types";
import { ResolveContext } from "./context";
import { Speech } from "./speech";
import {
  findTokenRun,
  matchTokenPrefix,
  normalizeChars,
  NormalizedChars,
} from "../text-match";

interface KaraokeOptions {
  in?: string;
  occurrence?: number;
  text?: string;
}

const nthTokenRun = (
  tokenNorms: string[],
  target: string,
  occurrence: number,
): { run: number[] | null; seen: number } => {
  let seen = 0;
  let from = 0;
  for (;;) {
    const run = findTokenRun(tokenNorms, target, from);
    if (!run) {
      return { run: null, seen };
    }
    seen++;
    if (seen === occurrence) {
      return { run, seen };
    }
    from = run[0] + 1;
  }
};

// Explains a failed match by the longest prefix that did line up.
const describeMismatch = (
  text: string,
  target: NormalizedChars,
  tokenNorms: string[],
  captions: Caption[],
): string => {
  let best = { start: 0, last: 0, length: 0 };
  tokenNorms.forEach((_, start) => {
    const { tokens, length } = matchTokenPrefix(tokenNorms, target.norm, start);
    if (length > best.length) {
      best = { start, last: tokens[tokens.length - 1], length };
    }
  });
  const matched = target.positions
    .slice(0, best.length)
    .map((p) => p.char)
    .join("");
  const expected = target.positions[best.length]?.char ?? "(end)";
  const continued = captions[best.last + 1]?.text.trim() || "(end)";
  return `karaoke text "${text}" matched "${matched}" from token ${best.start + 1} up to token ${best.last + 1}, then expected "${expected}" but the captions continue "${continued}"`;
};

// Ranges must tile the displayed text: punctuation between two spoken ranges
// belongs to the earlier one, and the outer ranges reach both ends.
const closeGaps = (ranges: KaraokeRange[], textLength: number): void => {
  ranges[0].fromChar = 0;
  for (let i = 1; i < ranges.length; i++) {
    ranges[i - 1].toChar = Math.max(ranges[i - 1].toChar, ranges[i].fromChar);
  }
  ranges[ranges.length - 1].toChar = textLength;
};

export const resolveKaraoke = (
  ctx: ResolveContext,
  speech: Speech,
  raw: RawNode,
  props: Record<string, unknown>,
  atAbs: number,
  nodePath: string,
): KaraokeRange[] | undefined => {
  if (!props.karaoke) {
    return undefined;
  }
  const path = `${nodePath}.karaoke`;
  const options: KaraokeOptions =
    typeof props.karaoke === "object" ? props.karaoke : {};
  const occurrence = options.occurrence ?? 1;
  const { trackId, captions } = speech.captionsFor(
    options.in,
    path,
    "karaoke needs",
  );

  // `karaoke.text` may name a longer spoken phrase the node shows a part of.
  const displayText = String(props.text ?? raw.text ?? "");
  const text = options.text ?? displayText;
  const spoken = normalizeChars(text);
  const displayed = normalizeChars(displayText);
  if (!spoken.norm || !displayed.norm) {
    ctx.fail(`${path}: text has no alphanumeric characters to match`);
  }
  const displayStart = spoken.norm.indexOf(displayed.norm);
  if (displayStart < 0) {
    ctx.fail(`${path}.text: must contain the displayed text`);
  }

  const tokenNorms = captions.map((c) => normalizeChars(c.text).norm);
  const { run, seen } = nthTokenRun(tokenNorms, spoken.norm, occurrence);
  if (!run) {
    return ctx.fail(
      seen > 0
        ? `${path}: occurrence ${occurrence} requested, but only ${seen} match(es) found in track "${trackId}"`
        : `${path}: ${describeMismatch(text, spoken, tokenNorms, captions)}`,
    );
  }

  const nodeStartMs = (atAbs / ctx.spec.fps) * 1000;
  const ranges: KaraokeRange[] = [];
  let normPos = 0;
  for (const tokenIndex of run) {
    const from = Math.max(0, normPos - displayStart);
    normPos += tokenNorms[tokenIndex].length;
    const to = Math.min(displayed.norm.length, normPos - displayStart);
    if (from < to) {
      const caption = captions[tokenIndex];
      ranges.push({
        fromChar: displayed.positions[from].charIndex,
        toChar: displayed.positions[to - 1].charIndex + 1,
        startMs: caption.startMs - nodeStartMs,
        endMs: caption.endMs - nodeStartMs,
      });
    }
  }
  closeGaps(ranges, Array.from(displayText).length);
  if (captions[run[0]].startMs < nodeStartMs) {
    ctx.warn(`${path}: speech starts before the node appears`);
  }
  return ranges;
};
