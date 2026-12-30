// A captions track: paginate the transcript, drop muted pages, convert to
// frames, bridge short gaps and resolve the track's style.

import { mergeStyles, pickInherited } from "../../engine/styles";
import {
  RawCaptionsTrack,
  ResolvedCaptionPage,
  ResolvedCaptionsTrack,
  StyleMap,
} from "../types";
import { paginateBilingual } from "./bilingual-pages";
import { CaptionPageDraft, paginate } from "./caption-pages";
import { ResolveContext } from "./context";
import { Speech } from "./speech";
import { normalizeText } from "../text-match";

const CAPTION_DEFAULTS: StyleMap = {
  fontSize: 105,
  weight: 700,
  color: "white",
  stroke: "12 black",
  bottom: 340,
  height: 170,
  fitWidth: 0.9,
  highlightColor: "#39E508",
};

// Pages suppressed by `mute:` because their line is already shown on screen. A
// phrase must hit exactly one page unless `occurrences` says which.
const mutedPages = (
  ctx: ResolveContext,
  track: RawCaptionsTrack,
  pages: CaptionPageDraft[],
  trackPath: string,
): Set<number> => {
  const muted = new Set<number>();
  const pageNorms = pages.map((page) => normalizeText(page.text));
  (track.mute ?? []).forEach((entry, i) => {
    const phrase = typeof entry === "string" ? { text: entry } : entry;
    const path = `${trackPath}: mute[${i}] "${phrase.text}"`;
    const norm = normalizeText(phrase.text);
    if (!norm) {
      ctx.fail(`${path} has no alphanumeric characters to match`);
    }
    const matches = pageNorms.flatMap((page, pi) =>
      (phrase.whole ? page === norm : page.includes(norm)) ? [pi] : [],
    );
    if (matches.length === 0) {
      ctx.warn(`${path} matched no caption page`);
      return;
    }
    if (!phrase.occurrences && matches.length > 1) {
      ctx.fail(
        `${path} matches ${matches.length} caption pages — disambiguate with { text: "${phrase.text}", occurrences: [...] } (1-based, transcript order)`,
      );
    }
    for (const occurrence of phrase.occurrences ?? [1]) {
      if (occurrence > matches.length) {
        ctx.fail(
          `${path} occurrence ${occurrence} requested, but only ${matches.length} caption page(s) match`,
        );
      }
      muted.add(matches[occurrence - 1]);
    }
  });
  return muted;
};

// Keeps a page up across short gaps until the next one, unless a muted page
// sits between them.
const bridgeGaps = (
  pages: Array<{ index: number; page: ResolvedCaptionPage }>,
  maxGap: number,
): void => {
  for (const { page } of pages) {
    page.heldOpen = false;
  }
  for (let i = 0; i + 1 < pages.length; i++) {
    const { page, index } = pages[i];
    const next = pages[i + 1];
    const gap = next.page.from - (page.from + page.durationInFrames);
    if (next.index === index + 1 && gap >= 0 && gap <= maxGap) {
      page.durationInFrames += gap;
      page.heldOpen = true;
      next.page.continued = true;
    }
  }
};

export const resolveCaptionTrack = (
  ctx: ResolveContext,
  speech: Speech,
  track: RawCaptionsTrack,
  totalFrames: number,
): ResolvedCaptionsTrack => {
  const trackPath = `tracks (captions of "${track.of}")`;
  const captions = speech.captionsByTrack[track.of];
  const drafts = track.translate?.length
    ? paginateBilingual(ctx, track, captions, trackPath)
    : paginate(captions, track);
  const muted = mutedPages(ctx, track, drafts, trackPath);

  const pages = drafts.flatMap(({ endMs, ...draft }, index) => {
    const from = ctx.toFrames(draft.startMs / 1000);
    const next = drafts[index + 1];
    const end = Math.min(
      ctx.toFrames(endMs / 1000),
      next ? ctx.toFrames(next.startMs / 1000) : totalFrames,
      totalFrames,
    );
    if (muted.has(index) || end <= from) {
      return [];
    }
    const page: ResolvedCaptionPage = {
      ...draft,
      from,
      durationInFrames: end - from,
    };
    return [{ index, page }];
  });
  const bridgeFrames = ctx.toFrames(track.bridge ?? 0);
  if (bridgeFrames > 0) {
    bridgeGaps(pages, bridgeFrames);
  }

  const { css, componentProps } = ctx.css(
    mergeStyles(
      CAPTION_DEFAULTS,
      pickInherited(ctx.spec.defaults),
      ctx.classStyle(track.class, trackPath),
      track.style,
    ),
    trackPath,
  );
  const tokenColors =
    track.colors &&
    Object.fromEntries(
      Object.entries(track.colors).map(([word, color]) => [
        normalizeText(word),
        color,
      ]),
    );
  return {
    kind: "captions",
    id: track.id ?? `captions-${track.of}`,
    pages: pages.map(({ page }) => page),
    css,
    props: { ...componentProps, ...(tokenColors ? { tokenColors } : {}) },
  };
};
