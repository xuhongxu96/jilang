// Text normalization shared by word triggers, karaoke and captions: matching
// ignores punctuation, spacing and case, because ASR tokens may merge words or
// carry punctuation the YAML author did not write.

const ALNUM = /[\p{L}\p{N}]/u;

export const isAlnum = (char: string): boolean => ALNUM.test(char);

export const normalizeText = (text: string): string =>
  text.replace(/[^\p{L}\p{N}]/gu, "").toLocaleLowerCase();

export interface NormalizedChars {
  norm: string;
  // For each normalized character, where it came from in the original text.
  positions: Array<{ charIndex: number; char: string }>;
}

export const normalizeChars = (text: string): NormalizedChars => {
  const positions: NormalizedChars["positions"] = [];
  let norm = "";
  Array.from(text).forEach((char, charIndex) => {
    if (isAlnum(char)) {
      norm += char.toLocaleLowerCase();
      positions.push({ charIndex, char });
    }
  });
  return { norm, positions };
};

// Whole tokens starting at `start` that line up with a prefix of `target`.
// Empty tokens (pure punctuation) are skipped inside a run.
export const matchTokenPrefix = (
  tokenNorms: string[],
  target: string,
  start: number,
): { tokens: number[]; length: number } => {
  const tokens: number[] = [];
  let length = 0;
  for (let i = start; i < tokenNorms.length && length < target.length; i++) {
    const token = tokenNorms[i];
    if (token.length === 0) {
      continue;
    }
    if (!target.startsWith(token, length)) {
      break;
    }
    length += token.length;
    tokens.push(i);
  }
  return { tokens, length };
};

// The first contiguous run of whole tokens (at or after `fromIndex`) whose
// concatenation equals `target`, as token indexes; null when there is none.
export const findTokenRun = (
  tokenNorms: string[],
  target: string,
  fromIndex: number,
): number[] | null => {
  for (let start = fromIndex; start < tokenNorms.length; start++) {
    const { tokens, length } = matchTokenPrefix(tokenNorms, target, start);
    if (length === target.length && tokens.length > 0) {
      return tokens;
    }
  }
  return null;
};
