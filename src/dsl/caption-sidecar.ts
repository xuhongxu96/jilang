// One spoken token.
export interface Caption {
  text: string;
  startMs: number;
  endMs: number;
  timestampMs: number | null;
  confidence: number | null;
}

export type CaptionWithSentence = Caption & {
  sentenceId?: string;
  sentence?: number; // 1-based
  markers?: string[];
};

const finiteNumber = (value: unknown): value is number =>
  typeof value === "number" && Number.isFinite(value);

// Accepts sentence transcripts and a flat Caption[]. Sentence
// membership stays on each flattened token for sentence-scoped triggers.
export const parseCaptionSidecar = (
  value: unknown,
): CaptionWithSentence[] | null => {
  if (Array.isArray(value)) return value as CaptionWithSentence[];
  if (value === null || typeof value !== "object") return null;
  const sentences = (value as { sentences?: unknown }).sentences;
  if (!Array.isArray(sentences)) return null;

  const captions: CaptionWithSentence[] = [];
  for (
    let sentenceIndex = 0;
    sentenceIndex < sentences.length;
    sentenceIndex++
  ) {
    const sentence = sentences[sentenceIndex] as Record<string, unknown>;
    if (
      sentence === null ||
      typeof sentence !== "object" ||
      typeof sentence.id !== "string" ||
      typeof sentence.text !== "string" ||
      !Array.isArray(sentence.characters)
    )
      return null;
    let textCursor = 0;
    for (
      let tokenIndex = 0;
      tokenIndex < sentence.characters.length;
      tokenIndex++
    ) {
      const rawToken = sentence.characters[tokenIndex];
      const token = rawToken as Record<string, unknown>;
      if (
        token === null ||
        typeof token !== "object" ||
        typeof token.text !== "string" ||
        !finiteNumber(token.startMs) ||
        !finiteNumber(token.endMs)
      )
        return null;
      const tokenAt = sentence.text.indexOf(token.text, textCursor);
      const prefix =
        tokenAt >= 0 ? sentence.text.slice(textCursor, tokenAt) : "";
      textCursor = tokenAt >= 0 ? tokenAt + token.text.length : textCursor;
      const suffix =
        tokenIndex === sentence.characters.length - 1
          ? sentence.text.slice(textCursor)
          : "";
      captions.push({
        text: `${prefix}${token.text}${suffix}`,
        startMs: token.startMs,
        endMs: token.endMs,
        timestampMs: token.startMs,
        confidence: null,
        sentenceId: sentence.id,
        sentence: sentenceIndex + 1,
      });
    }
  }
  return captions;
};
