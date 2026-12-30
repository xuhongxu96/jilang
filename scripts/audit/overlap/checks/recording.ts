// Checks on the narration itself, independent of what is on screen.

import { execFileSync } from "node:child_process";
import type { CaptionWithSentence } from "../../../../src/dsl/caption-sidecar";
import { Report } from "../report";

const SAMPLE_RATE = 8000;
const WINDOW_MS = 10;
const WINDOW_SAMPLES = (SAMPLE_RATE * WINDOW_MS) / 1000;
const SILENCE_DB = -45;
const PAUSE_WINDOWS = 15;
const SINGLE_HAN = /^[\s\p{P}]*\p{Script=Han}[\s\p{P}]*$/u;

const decodePcm = (file: string): Buffer =>
  execFileSync(
    "ffmpeg",
    [
      "-v",
      "error",
      "-i",
      file,
      "-ac",
      "1",
      "-ar",
      `${SAMPLE_RATE}`,
      "-f",
      "s16le",
      "-",
    ],
    { maxBuffer: 1 << 30 },
  );

const isQuiet = (pcm: Buffer, window: number): boolean => {
  const first = window * WINDOW_SAMPLES;
  let energy = 0;
  for (let i = first; i < first + WINDOW_SAMPLES; i++) {
    if (i * 2 + 1 >= pcm.length) {
      return true;
    }
    energy += (pcm.readInt16LE(i * 2) / 32768) ** 2;
  }
  return 10 * Math.log10(energy / WINDOW_SAMPLES + 1e-12) < SILENCE_DB;
};

// When the voice resumes after a pause inside the caption, if there is one.
const resumesAtMs = (
  pcm: Buffer,
  { startMs, endMs }: CaptionWithSentence,
): number | null => {
  let heard = false;
  let quietRun = 0;
  const last = Math.floor(endMs / WINDOW_MS);
  for (let window = Math.floor(startMs / WINDOW_MS); window < last; window++) {
    if (isQuiet(pcm, window)) {
      quietRun++;
      continue;
    }
    if (heard && quietRun >= PAUSE_WINDOWS) {
      return window * WINDOW_MS;
    }
    heard = true;
    quietRun = 0;
  }
  return null;
};

// A single Mandarin syllable has no silence inside it: a caption that does was
// aligned to the wrong side of a pause, and whatever it triggers is off.
export const checkCaptionTiming = (
  audioFile: string,
  captions: CaptionWithSentence[],
  fps: number,
  report: Report,
): void => {
  const pcm = decodePcm(audioFile);
  const frameOf = (ms: number) => Math.round((ms / 1000) * fps);
  for (const caption of captions) {
    const resumes = SINGLE_HAN.test(caption.text)
      ? resumesAtMs(pcm, caption)
      : null;
    if (resumes !== null) {
      report.error(
        frameOf(caption.startMs),
        "timing",
        `"${caption.text.trim()}" is captioned across a pause (voice resumes at ${report.clock(frameOf(resumes))})`,
      );
    }
  }
};

// A question is followed by a second long silence although the viewer was
// given time to answer right before it.
export const checkRepeatedPause = (
  captions: CaptionWithSentence[],
  fps: number,
  report: Report,
): void => {
  let answeredAt = -Infinity; // when the last long silence ended
  captions.slice(1).forEach((next, i) => {
    const { text, endMs } = captions[i];
    const gap = next.startMs - endMs;
    if (gap >= 2000 && /[?？]\W*$/.test(text) && endMs - answeredAt < 5000) {
      report.warn(
        Math.round((endMs / 1000) * fps),
        "pause",
        `${(gap / 1000).toFixed(1)}s of silence after a question the viewer already had time to answer`,
      );
    }
    if (gap >= 4000) {
      answeredAt = next.startMs;
    }
  });
};
