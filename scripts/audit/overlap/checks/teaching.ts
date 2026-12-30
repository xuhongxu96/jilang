// The recording and what the learner sees while listening to it.

import type { CaptionWithSentence } from "../../../../src/dsl/caption-sidecar";
import { SceneContext } from "../context";

const LEARNERS_TURN = /\byour turn\b|\byou try\b|\brepeat after me\b/i;
const CHINESE_OR_PINYIN = /[\u3400-\u9fff]|[āáǎàōóǒòēéěèīíǐìūúǔùǖǘǚǜ]/;

// Silence during which nothing tells the viewer what to do.
export const checkIdle = (ctx: SceneContext): void => {
  for (const captions of ctx.tracks) {
    captions.slice(1).forEach((next, i) => {
      const from = ctx.frameOf(captions[i].endMs);
      const to = ctx.frameOf(next.startMs);
      const isSilence = next.startMs - captions[i].endMs >= 3000;
      if (!isSilence || from < 0 || to > ctx.scene.durationInFrames) {
        return;
      }
      const isExplained = ctx.model.leaves.some(
        ({ start, isProgressBar, kind, label }) =>
          start >= from - 5 &&
          start < from + 1.5 * ctx.fps &&
          (isProgressBar || (kind === "text" && label.trim().length > 3)),
      );
      if (!isExplained) {
        ctx.warn(
          from,
          "idle",
          `${((to - from) / ctx.fps).toFixed(1)}s of silence with nothing telling the viewer what it is for`,
        );
      }
    });
  }
};

const sentencesOf = (captions: CaptionWithSentence[]) =>
  [...Map.groupBy(captions, ({ sentence }) => sentence)]
    .filter(([sentence]) => sentence !== undefined)
    .map(([, tokens]) => ({
      text: tokens.map((token) => token.text.trim()).join(" "),
      startMs: tokens[0].startMs,
      endMs: tokens[tokens.length - 1].endMs,
    }));

// Learners repeat what they have just heard, so a demo must come first.
export const checkDemoFirst = (ctx: SceneContext): void => {
  for (const captions of ctx.tracks) {
    const sentences = sentencesOf(captions);
    sentences.slice(1, -1).forEach((sentence, i) => {
      const before = sentences[i];
      const next = sentences[i + 2];
      const frame = ctx.frameOf(sentence.startMs);
      if (
        next.startMs - sentence.endMs >= 2000 &&
        LEARNERS_TURN.test(sentence.text) &&
        !CHINESE_OR_PINYIN.test(before.text) &&
        frame >= 0 &&
        frame < ctx.scene.durationInFrames
      ) {
        ctx.warn(
          frame,
          "no-demo",
          `"${sentence.text}" comes right after "${before.text}" — play a demo first`,
        );
      }
    });
  }
};

// A Chinese word is never spoken although the others on its page are.
export const checkUnspokenWords = (ctx: SceneContext): void => {
  const spoken = ctx.tracks.flat().flatMap(({ text, startMs }) =>
    (text.match(/\p{Script=Han}/gu) ?? []).map((char) => ({
      char,
      frame: (startMs / 1000) * ctx.fps - ctx.scene.from,
    })),
  );
  if (spoken.length === 0) {
    return;
  }
  const isHeard = (word: string, start: number, end: number) =>
    spoken
      .filter(({ frame }) => frame >= start - ctx.fps && frame <= end + ctx.fps)
      .map(({ char }) => char)
      .join("")
      .includes(word);

  const pages = new Map<
    string,
    Map<string, { start: number; heard: boolean }>
  >();
  for (const { kind, label, path, start, end } of ctx.model.leaves) {
    const word =
      kind === "text" ? label.match(/\p{Script=Han}/gu)?.join("") : undefined;
    if (!word || word.length > 12) {
      continue;
    }
    const key = path.slice(0, 2).join(".");
    const words = pages.get(key) ?? new Map();
    const known = words.get(word);
    words.set(word, {
      start: known?.start ?? start, // leaves are in order of appearance
      heard: known?.heard || isHeard(word, start, end),
    });
    pages.set(key, words);
  }
  for (const words of pages.values()) {
    const silent = [...words].filter(([, { heard }]) => !heard);
    // Only an odd one out is a mistake; a mostly silent page is intended.
    if (words.size - silent.length < 2 * silent.length + 1) {
      continue;
    }
    for (const [word, { start }] of silent) {
      ctx.warn(
        start,
        "silent",
        `"${word}" is never spoken although the other words on the page are`,
      );
    }
  }
};
