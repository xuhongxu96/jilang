// What is said when: one line per spoken sentence, for finding a place in a
// video. Works without a caption track, since it reads the recordings' texts.

import { CaptionWithSentence } from "./caption-sidecar";
import { groupSentences, SentenceRange } from "./sentences";
import { RawTrack } from "./types";

export interface TranscriptLine {
  frame: number;
  text: string;
}

const bySentence = (captions: CaptionWithSentence[]): SentenceRange[] => {
  // Flat sidecars do not say where sentences end.
  if (captions.some(({ sentence }) => sentence === undefined)) {
    return groupSentences(captions);
  }
  const ranges: SentenceRange[] = [];
  captions.forEach(({ sentence }, i) => {
    if (i === 0 || sentence !== captions[i - 1].sentence) {
      ranges.push({ start: i, end: i + 1 });
    } else {
      ranges[ranges.length - 1].end = i + 1;
    }
  });
  return ranges;
};

export const transcriptLines = (
  tracks: RawTrack[],
  captionsByTrack: Record<string, CaptionWithSentence[]>,
  fps: number,
  durationInFrames: number,
): TranscriptLine[] =>
  tracks
    .flatMap((track) => {
      const captions =
        track.type === "audio" ? captionsByTrack[track.id] : undefined;
      if (track.type !== "audio" || !captions) {
        return [];
      }
      return bySentence(captions).map(({ start, end }) => {
        const seconds = track.offset + captions[start].startMs / 1000;
        const tokens = captions.slice(start, end);
        return {
          frame: Math.floor(seconds * fps),
          text: tokens
            .map(({ text }) => text)
            .join("")
            .trim(),
        };
      });
    })
    .filter(({ frame, text }) => text && frame >= 0 && frame < durationInFrames)
    .sort((a, b) => a.frame - b.frame);
