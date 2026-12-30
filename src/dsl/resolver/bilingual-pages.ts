// Bilingual captions: each `translate:` entry's line is matched to the next
// contiguous run of transcript tokens and becomes one page with ruby/accent
// glyphs plus a translation. Speech no entry covers (e.g. an English summary)
// still paginates as ordinary pages.

import { CaptionSegment, parseCaptionMarkup } from "../../engine/text-markup";
import type { CaptionWithSentence } from "../caption-sidecar";
import { MAX_SENTENCE_WIDTH, textWidth } from "../sentences";
import { RawCaptionsTrack, ResolvedCaptionGlyph } from "../types";
import { CaptionPageDraft, paginate, toCaptionToken } from "./caption-pages";
import { ResolveContext } from "./context";
import { findTokenRun, isAlnum, normalizeChars } from "../text-match";

const parseMarkup = (
  ctx: ResolveContext,
  text: string,
  path: string,
): CaptionSegment[] => {
  const parsed = parseCaptionMarkup(text);
  if ("error" in parsed) {
    return ctx.fail(`${path}: ${parsed.error}`);
  }
  return parsed.segments;
};

// One glyph per displayed character, timed by the token that speaks it;
// punctuation and spaces share the preceding character's window.
const buildGlyphs = (
  segments: CaptionSegment[],
  spoken: CaptionWithSentence[],
): ResolvedCaptionGlyph[] => {
  const charTokens = spoken.flatMap((caption) =>
    Array.from<CaptionWithSentence>({
      length: normalizeChars(caption.text).norm.length,
    }).fill(caption),
  );
  let next = 0;
  let current = spoken[0];
  return segments.flatMap((segment) =>
    Array.from(segment.text).map((char, i) => {
      if (isAlnum(char)) {
        current = charTokens[next++] ?? current;
      }
      return {
        char,
        ...(segment.ruby?.[i] ? { ruby: segment.ruby[i] } : {}),
        ...(segment.accent ? { accent: true } : {}),
        fromMs: current.startMs,
        toMs: current.endMs,
      };
    }),
  );
};

export const paginateBilingual = (
  ctx: ResolveContext,
  track: RawCaptionsTrack,
  captions: CaptionWithSentence[],
  trackPath: string,
): CaptionPageDraft[] => {
  const tokenNorms = captions.map((c) => normalizeChars(c.text).norm);
  const pages: CaptionPageDraft[] = [];
  // A frame wider than tall fits a longer line at the same legible size.
  const { width, height } = ctx.spec.format;
  const maxWidth = Math.round(MAX_SENTENCE_WIDTH * Math.max(1, width / height));
  let cursor = 0; // first token not covered by a page yet

  const paginateUncovered = (end: number) =>
    end > cursor ? paginate(captions.slice(cursor, end), track) : [];

  (track.translate ?? []).forEach((entry, i) => {
    const path = `${trackPath}: translate[${i}]`;
    const segments = parseMarkup(ctx, entry.line, `${path}.line`);
    const line = segments.map((s) => s.text).join("");
    const lineNorm = normalizeChars(line).norm;
    if (!lineNorm) {
      ctx.fail(`${path}.line "${entry.line}" has no matchable characters`);
    }
    const run = findTokenRun(tokenNorms, lineNorm, cursor);
    if (!run) {
      return ctx.fail(
        `${path} line "${line}" not found in transcript after the previous entry — entries must be in transcript order`,
      );
    }
    const translation = parseMarkup(ctx, entry.to, `${path}.to`).map(
      ({ text, accent }) => ({ text, ...(accent ? { accent } : {}) }),
    );
    const lineWidth = textWidth(line);
    if (lineWidth > maxWidth) {
      ctx.warn(
        `${path} line is too long (width ${lineWidth} > ${maxWidth}) — split it into shorter entries so the caption stays legible`,
      );
    }

    const spoken = run.map((token) => captions[token]);
    pages.push(...paginateUncovered(run[0]), {
      startMs: spoken[0].startMs,
      endMs: spoken[spoken.length - 1].endMs,
      text: line,
      tokens: spoken.map(toCaptionToken),
      glyphs: buildGlyphs(segments, spoken),
      translation,
    });
    cursor = run[run.length - 1] + 1;
  });
  pages.push(...paginateUncovered(captions.length));
  return pages.sort((a, b) => a.startMs - b.startMs);
};
