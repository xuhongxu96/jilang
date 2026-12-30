// Caption sentence grouping used by the renderer.
// Ranges are [start, end) token indexes over the flat Caption[] sidecar.

export type CaptionToken = {
  text: string;
  startMs: number;
  endMs: number;
};

export type SentenceRange = { start: number; end: number };

const GAP_MS = 600;
/** Max sentence width, counting a CJK/fullwidth char as 2. */
export const MAX_SENTENCE_WIDTH = 40;

const STRONG_END = /[.?!。？！…]$/;
const WEAK_END = /[,，、;；:：)）\]】》〉"」』]$/;
const OPEN_START = /^[(（[【《〈"「『]/;

// CJK ideographs, kana, hangul, and fullwidth forms render double-width.
const WIDE_CHAR = /[⺀-鿿가-힣豈-﫿︰-﹏＀-｠￠-￦]/;

export const textWidth = (text: string): number => {
  let width = 0;
  for (const ch of text) {
    width += WIDE_CHAR.test(ch) ? 2 : 1;
  }
  return width;
};

const rangeWidth = (
  tokens: CaptionToken[],
  start: number,
  end: number,
): number =>
  textWidth(
    tokens
      .slice(start, end)
      .map((t) => t.text)
      .join("")
      .trim(),
  );

const refine = (
  tokens: CaptionToken[],
  ranges: SentenceRange[],
  start: number,
  end: number,
): void => {
  if (
    end - start <= 1 ||
    rangeWidth(tokens, start, end) <= MAX_SENTENCE_WIDTH
  ) {
    ranges.push({ start, end });
    return;
  }
  const target = rangeWidth(tokens, start, end) / 2;
  const balanceOf = (cut: number): number =>
    Math.abs(rangeWidth(tokens, start, cut) - target);

  let best = -1;
  let bestBalance = Infinity;
  for (let cut = start + 1; cut < end; cut++) {
    const isWeak =
      WEAK_END.test(tokens[cut - 1].text.trimEnd()) ||
      OPEN_START.test(tokens[cut].text.trimStart());
    if (isWeak && balanceOf(cut) < bestBalance) {
      best = cut;
      bestBalance = balanceOf(cut);
    }
  }
  if (best === -1) {
    let bestGap = -1;
    for (let cut = start + 1; cut < end; cut++) {
      const gap = tokens[cut].startMs - tokens[cut - 1].endMs;
      const balance = balanceOf(cut);
      if (gap > bestGap || (gap === bestGap && balance < bestBalance)) {
        best = cut;
        bestGap = gap;
        bestBalance = balance;
      }
    }
  }
  refine(tokens, ranges, start, best);
  refine(tokens, ranges, best, end);
};

export const groupSentences = (tokens: CaptionToken[]): SentenceRange[] => {
  const ranges: SentenceRange[] = [];
  let start = 0;
  for (let i = 0; i < tokens.length; i++) {
    const isLast = i === tokens.length - 1;
    const endsSentence = STRONG_END.test(tokens[i].text.trimEnd());
    const bigGap = !isLast && tokens[i + 1].startMs - tokens[i].endMs > GAP_MS;
    if (isLast || endsSentence || bigGap) {
      refine(tokens, ranges, start, i + 1);
      start = i + 1;
    }
  }
  return ranges;
};

export const sentenceSpan = (
  tokens: CaptionToken[],
  range: SentenceRange,
): { startMs: number; endMs: number } => ({
  startMs: tokens[range.start].startMs,
  endMs: tokens[range.end - 1].endMs,
});

export const sentenceText = (
  tokens: CaptionToken[],
  range: SentenceRange,
): string =>
  tokens
    .slice(range.start, range.end)
    .map((t) => t.text)
    .join("")
    .trim();
