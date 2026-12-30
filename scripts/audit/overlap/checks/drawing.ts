// Lines, pitch curves and progress bars that draw themselves.

import { SceneContext } from "../context";

// A pitch line starts drawing before the previous one is complete.
export const checkDrawOrder = (ctx: SceneContext): void => {
  const lines = ctx.model.leaves
    .flatMap(({ pitch, end }) => (pitch ? [{ pitch, end }] : []))
    .sort((a, b) => a.pitch.start - b.pitch.start);
  lines.forEach(({ pitch, end }, i) => {
    const next = lines
      .slice(i + 1)
      .find((line) => line.pitch.start > pitch.start);
    if (next && next.pitch.start < Math.min(pitch.end, end)) {
      ctx.error(
        next.pitch.start,
        "order",
        `next pitch line starts ${pitch.end - next.pitch.start} frames before the previous one is complete`,
      );
    }
  });
};

// A line is removed before it has finished, or a progress bar without resting
// at its end.
export const checkCutOff = (ctx: SceneContext): void => {
  for (const { drawEnd, end, isProgressBar } of ctx.model.leaves) {
    if (drawEnd === undefined) {
      continue;
    }
    if (drawEnd > end) {
      ctx.error(
        end,
        "cut-off",
        `line disappears ${drawEnd - end} frames before it is fully drawn`,
      );
    } else if (isProgressBar && end - drawEnd < 4) {
      ctx.error(
        end,
        "cut-off",
        `progress bar leaves only ${end - drawEnd} frames after it fills up`,
      );
    }
  }
};

// Explanations must draw while they are spoken. A line drawn after a Chinese
// demo, or beside a "your turn" bar, is the learner's silent follow-along.
export const checkLatePitch = (ctx: SceneContext): void => {
  const { leaves } = ctx.model;
  const toMs = (frame: number) => ((ctx.scene.from + frame) / ctx.fps) * 1000;
  const isStatement = (text: string) =>
    /^[\x20-\x7e’“”]+$/.test(text) && !text.endsWith("?");

  for (const captions of ctx.tracks) {
    for (const { pitch } of leaves) {
      if (!pitch) {
        continue;
      }
      const start = toMs(pitch.start);
      const end = toMs(pitch.end);
      const index = captions.filter(({ startMs }) => startMs <= start).length;
      const spoken = captions[index - 1];
      const next = captions[index];
      if (!spoken || !next || !isStatement(spoken.text.trim())) {
        continue;
      }
      const isDrawnInSilence =
        start >= spoken.endMs - 100 &&
        next.startMs - start >= 150 &&
        end >= spoken.endMs + 800 &&
        next.startMs >= end - 200;
      const spokenEnd = ctx.frameOf(spoken.endMs);
      const isLearnersTurn = leaves.some(
        (leaf) =>
          leaf.isProgressBar &&
          !leaf.pitch &&
          leaf.start < pitch.end &&
          leaf.end > spokenEnd,
      );
      if (isDrawnInSilence && !isLearnersTurn) {
        ctx.warn(
          pitch.start,
          "late",
          `a pitch line is drawn after "${spoken.text.trim()}" has been said — draw it while the sentence is spoken`,
        );
      }
    }
  }
};
