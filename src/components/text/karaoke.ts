// Per-character karaoke styling. The resolver aligned the text with the
// captions; these functions only map the current time onto character styles.

import type { CSSProperties } from "react";
import { KaraokeRange } from "../../dsl/types";

// Style of character `index` at `ms` (node-local), if it needs any.
export type CharStyle = (
  index: number,
  ms: number,
) => CSSProperties | undefined;

const isSpace = (char: string) => /^\s$/u.test(char);

const rangeOf = (ranges: KaraokeRange[], index: number) =>
  ranges.find((range) => index >= range.fromChar && index < range.toChar);

// Colours characters once spoken; `spotlight` only while being spoken.
const highlight = (
  ranges: KaraokeRange[],
  props: Record<string, unknown>,
): CharStyle => {
  const color = (props.highlightColor as string | undefined) ?? "#39E508";
  const fontWeight = props.highlightWeight as CSSProperties["fontWeight"];
  const spotlight = Boolean(props.karaokeSpotlight);
  return (index, ms) => {
    const range = rangeOf(ranges, index);
    const active =
      range && ms >= range.startMs && (!spotlight || ms < range.endMs);
    return active
      ? { color, ...(fontWeight ? { fontWeight } : {}) }
      : undefined;
  };
};

// Ripples each spoken token upward, its characters staggered across the
// token's own time window; optionally in rainbow colours.
const wave = (
  chars: string[],
  ranges: KaraokeRange[],
  props: Record<string, unknown>,
): CharStyle => {
  const height = Number(props.karaokeWaveHeight) || 18;
  const durationMs = Number(props.karaokeWaveDurationMs) || 320;
  const rainbow = Boolean(props.karaokeWaveRainbow);
  // Visible characters among chars[from, to).
  const countVisible = (from: number, to: number) =>
    chars.slice(from, to).filter((char) => !isSpace(char)).length;
  const total = Math.max(1, countVisible(0, chars.length));

  const offsetAt = (index: number, ms: number): number => {
    const range = rangeOf(ranges, index);
    if (!range) {
      return 0;
    }
    const rank = countVisible(range.fromChar, index);
    const count = Math.max(1, countVisible(range.fromChar, range.toChar));
    const tokenMs = Math.max(1, range.endMs - range.startMs);
    const charStart = range.startMs + tokenMs * (rank / count);
    const progress = (ms - charStart) / durationMs;
    return progress >= 0 && progress <= 1
      ? -height * Math.sin(Math.PI * progress)
      : 0;
  };

  return (index, ms) =>
    isSpace(chars[index])
      ? undefined
      : {
          display: "inline-block",
          transform: `translateY(${offsetAt(index, ms)}px)`,
          willChange: "transform",
          ...(rainbow
            ? {
                color: `hsl(${5 + (320 * countVisible(0, index + 1)) / total} 78% 50%)`,
              }
            : {}),
        };
};

export const karaokeStyle = (
  chars: string[],
  props: Record<string, unknown>,
): CharStyle => {
  const ranges = (props.karaokeRanges as KaraokeRange[] | undefined) ?? [];
  return props.karaokeWave
    ? wave(chars, ranges, props)
    : highlight(ranges, props);
};
