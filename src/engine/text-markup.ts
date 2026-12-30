// Inline text markup: {汉字|pīn yīn} ruby runs, plus `accent` spans in captions.

// A run of text, optionally annotated with ruby (e.g. pinyin), one syllable
// per character. Produced from either the `ruby:` array form (whole text)
// or inline `{汉字|pīn yīn}` markup in mixed-language strings. A syllable
// written as `_` (or an empty string in the array form) is a placeholder for
// a character with no annotation — e.g. erhua, where huìr sits on 会 and 儿
// stays bare: {会儿|huìr _}.
export interface TextSegment {
  text: string;
  ruby?: string[];
}

export const parseInlineSegments = (
  text: string,
): { segments: TextSegment[] } | { error: string } => {
  const segments: TextSegment[] = [];
  let plain = "";
  let i = 0;
  while (i < text.length) {
    if (text[i] !== "{") {
      plain += text[i];
      i++;
      continue;
    }
    const close = text.indexOf("}", i + 1);
    if (close === -1) {
      return { error: `unclosed "{" — write ruby runs as {汉字|pīn yīn}` };
    }
    const body = text.slice(i + 1, close);
    const pipe = body.indexOf("|");
    if (pipe === -1) {
      return {
        error: `segment "{${body}}" is missing "|" — write {汉字|pīn yīn}`,
      };
    }
    const chars = body.slice(0, pipe);
    const syllables = body
      .slice(pipe + 1)
      .trim()
      .split(/\s+/)
      .filter(Boolean)
      .map((s) => (s === "_" ? "" : s));
    const charCount = Array.from(chars).length;
    if (charCount === 0) {
      return { error: `segment "{${body}}" has no characters before "|"` };
    }
    if (syllables.length !== charCount) {
      return {
        error: `segment "{${body}}" has ${syllables.length} syllable(s) but ${charCount} character(s) — use "_" for a character with no ruby (e.g. {会儿|huìr _})`,
      };
    }
    if (plain !== "") {
      segments.push({ text: plain });
      plain = "";
    }
    segments.push({ text: chars, ruby: syllables });
    i = close + 1;
  }
  if (plain !== "") {
    segments.push({ text: plain });
  }
  return { segments };
};

// A caption-markup segment: like TextSegment (optional per-character ruby) but
// also carries an `accent` flag for keyword highlighting. Produced from the
// bilingual caption `line`/`to` strings, which add backtick-wrapped accent
// spans (`like this`) on top of the {汉字|pīn yīn} ruby markup.
export interface CaptionSegment extends TextSegment {
  accent?: boolean;
}

// Parse a bilingual-caption string: backticks toggle an accent (keyword) span,
// and {汉字|pīn yīn} inside either an accent or plain run annotates ruby. The
// two markups compose: `{农夫|nóng fū}` is an accented, ruby-annotated run.
export const parseCaptionMarkup = (
  text: string,
): { segments: CaptionSegment[] } | { error: string } => {
  const chunks = text.split("`");
  if (chunks.length % 2 === 0) {
    return { error: "unbalanced backtick — write accent spans as `like this`" };
  }
  const segments: CaptionSegment[] = [];
  for (let c = 0; c < chunks.length; c++) {
    if (chunks[c] === "") {
      continue;
    }
    const parsed = parseInlineSegments(chunks[c]);
    if ("error" in parsed) {
      return parsed;
    }
    const accent = c % 2 === 1;
    for (const seg of parsed.segments) {
      segments.push(accent ? { ...seg, accent: true } : seg);
    }
  }
  return { segments };
};
