// Splits a caption token stream into pages, in milliseconds. The caption track
// (caption-track.ts) turns these drafts into frame-exact pages.

import type { CaptionWithSentence } from "../caption-sidecar";
import {
  groupSentences,
  SentenceRange,
  sentenceSpan,
  sentenceText,
} from "../sentences";
import { ResolvedCaptionPage, ResolvedCaptionToken } from "../types";

export type CaptionPageDraft = Pick<
  ResolvedCaptionPage,
  "startMs" | "text" | "tokens" | "glyphs" | "translation"
> & { endMs: number };

export interface PageOptions {
  maxWords?: number;
  balance?: boolean;
}

export const toCaptionToken = (
  caption: CaptionWithSentence,
): ResolvedCaptionToken => ({
  text: caption.text,
  fromMs: caption.startMs,
  toMs: caption.endMs,
});

const draftPage = (
  captions: CaptionWithSentence[],
  range: SentenceRange,
): CaptionPageDraft => ({
  ...sentenceSpan(captions, range),
  text: sentenceText(captions, range),
  tokens: captions.slice(range.start, range.end).map(toCaptionToken),
});

const splitAt = (range: SentenceRange, breaks: number[]): SentenceRange[] => {
  const edges = [range.start, ...breaks, range.end];
  return edges.slice(1).map((end, i) => ({ start: edges[i], end }));
};

// --- filled pages: every page takes up to maxWords Latin/digit words ---------

const isLatinWord = (text: string) => /[\p{Script=Latin}\p{N}]/u.test(text);

const filledChunks = (
  captions: CaptionWithSentence[],
  range: SentenceRange,
  maxWords: number,
): SentenceRange[] => {
  const breaks: number[] = [];
  let words = 0;
  for (let i = range.start; i < range.end; i++) {
    if (!isLatinWord(captions[i].text)) {
      continue;
    }
    if (words === maxWords) {
      breaks.push(i);
      words = 0;
    }
    words++;
  }
  return splitAt(range, breaks);
};

// --- balanced pages: even chunks that prefer to break at punctuation ---------

const LEADING_PUNCT = /^\s*([,;:—–，；：]+)\s*/;
const BREAK_SEARCH_WORDS = 3;
const NO_PUNCT_PENALTY = 4;

const isWord = (text: string) =>
  /[\p{Script=Latin}\p{N}\p{Script=Han}]/u.test(text);

// ceil(words / maxWords) pages; each break lands on punctuation within a few
// words of the even split point when there is one. Han characters are words.
const balancedChunks = (
  captions: CaptionWithSentence[],
  range: SentenceRange,
  maxWords: number,
): SentenceRange[] => {
  const words: number[] = [];
  for (let i = range.start; i < range.end; i++) {
    if (isWord(captions[i].text)) {
      words.push(i);
    }
  }
  const pageCount = Math.ceil(words.length / maxWords);
  const breaks: number[] = [];
  for (let page = 1; page < pageCount; page++) {
    const ideal = Math.round((words.length * page) / pageCount);
    const first = Math.max(1, ideal - BREAK_SEARCH_WORDS);
    const last = Math.min(words.length - 1, ideal + BREAK_SEARCH_WORDS);
    let best = ideal;
    let bestScore = Infinity;
    for (let w = first; w <= last; w++) {
      // Tokens carry their leading punctuation (", and"), so a clause boundary
      // shows up at the start of the word that follows it.
      const atClause = LEADING_PUNCT.test(captions[words[w]].text);
      const score = Math.abs(w - ideal) + (atClause ? 0 : NO_PUNCT_PENALTY);
      if (score < bestScore) {
        bestScore = score;
        best = w;
      }
    }
    const at = words[best];
    if (at > (breaks.at(-1) ?? range.start)) {
      breaks.push(at);
    }
  }
  return splitAt(range, breaks);
};

// The transcript's own sentences when the sidecar has them (a pause inside a
// sentence starts no new page), otherwise the punctuation/gap heuristic.
const transcriptSentences = (
  captions: CaptionWithSentence[],
): SentenceRange[] => {
  if (captions.some((c) => c.sentence === undefined)) {
    return groupSentences(captions);
  }
  if (captions.length === 0) {
    return [];
  }
  const breaks = captions.flatMap((c, i) =>
    i > 0 && c.sentence !== captions[i - 1].sentence ? [i] : [],
  );
  return splitAt({ start: 0, end: captions.length }, breaks);
};

// Moves a page's leading punctuation to the end of the previous page, so no
// line starts with a comma.
const hoistLeadingPunctuation = (pages: CaptionPageDraft[]): void => {
  pages.forEach((page, i) => {
    const first = page.tokens[0];
    const match = LEADING_PUNCT.exec(first.text);
    if (i > 0 && match) {
      first.text = first.text.slice(match[0].length);
      const previous = pages[i - 1].tokens;
      previous[previous.length - 1].text += match[1];
    }
  });
  for (const page of pages) {
    page.text = page.tokens
      .map((token) => token.text)
      .join("")
      .trim();
  }
};

export const paginate = (
  captions: CaptionWithSentence[],
  { maxWords, balance }: PageOptions,
): CaptionPageDraft[] => {
  if (!maxWords) {
    return groupSentences(captions).map((range) => draftPage(captions, range));
  }
  if (!balance) {
    return groupSentences(captions)
      .flatMap((range) => filledChunks(captions, range, maxWords))
      .map((range) => draftPage(captions, range));
  }
  const pages = transcriptSentences(captions)
    .flatMap((range) => balancedChunks(captions, range, maxWords))
    .map((range) => draftPage(captions, range));
  hoistLeadingPunctuation(pages);
  return pages;
};
