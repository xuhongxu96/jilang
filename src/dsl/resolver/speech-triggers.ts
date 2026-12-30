// Word and marker triggers: when something is said, as an absolute frame.

import type { CaptionWithSentence } from "../caption-sidecar";
import { MarkerTrigger, WordTrigger } from "../types";
import { ResolveContext } from "./context";
import { Speech } from "./speech";
import { normalizeText } from "../text-match";

const sentenceLabel = (trigger: WordTrigger): string | undefined => {
  if (trigger.sentenceId !== undefined) {
    return `sentenceId "${trigger.sentenceId}"`;
  }
  return trigger.sentence === undefined
    ? undefined
    : `sentence ${trigger.sentence}`;
};

const inSentence = (caption: CaptionWithSentence, trigger: WordTrigger) =>
  trigger.sentenceId !== undefined
    ? caption.sentenceId === trigger.sentenceId
    : caption.sentence === trigger.sentence;

// Substring matching over the normalized caption stream, so a phrase may span
// several tokens or sit inside a merged one.
export const resolveWordTrigger = (
  ctx: ResolveContext,
  speech: Speech,
  trigger: WordTrigger,
  path: string,
): number => {
  const { trackId, captions: trackCaptions } = speech.captionsFor(
    trigger.track,
    path,
    "word triggers need",
  );
  const label = sentenceLabel(trigger);
  const captions = label
    ? trackCaptions.filter((caption) => inSentence(caption, trigger))
    : trackCaptions;
  if (label && captions.length === 0) {
    ctx.fail(
      `${path}: ${label} not found in track "${trackId}" (sentence-scoped triggers require a sentence transcript sidecar)`,
    );
  }

  const query = normalizeText(trigger.word);
  if (!query) {
    ctx.fail(
      `${path}: word trigger "${trigger.word}" has no alphanumeric characters to match`,
    );
  }

  let stream = "";
  const tokenEnds = captions.map((caption) => {
    stream += normalizeText(caption.text);
    return stream.length;
  });

  let found = 0;
  for (
    let at = stream.indexOf(query);
    at !== -1;
    at = stream.indexOf(query, at + 1)
  ) {
    found++;
    if (found === trigger.occurrence) {
      const ms =
        trigger.edge === "end"
          ? captions[tokenEnds.findIndex((end) => at + query.length <= end)]
              .endMs
          : captions[tokenEnds.findIndex((end) => at < end)].startMs;
      return ctx.toFrames(ms / 1000 + trigger.offsetSeconds);
    }
  }
  return ctx.fail(
    `${path}: word "${trigger.word}" occurrence ${trigger.occurrence} requested${label ? ` in ${label}` : ""}, but only ${found} match(es) found in track "${trackId}" (matching is substring-based on caption tokens)`,
  );
};

// Markers are named anchors in the caption sidecar; each name appears once.
export const resolveMarkerTrigger = (
  ctx: ResolveContext,
  speech: Speech,
  trigger: MarkerTrigger,
  path: string,
): number => {
  const { trackId, captions } = speech.captionsFor(
    trigger.track,
    path,
    "marker triggers need",
  );
  const caption = captions.find((c) => c.markers?.includes(trigger.marker));
  if (!caption) {
    return ctx.fail(
      `${path}: marker "${trigger.marker}" not found in track "${trackId}" captions`,
    );
  }
  return ctx.toFrames(caption.startMs / 1000 + trigger.offsetSeconds);
};
