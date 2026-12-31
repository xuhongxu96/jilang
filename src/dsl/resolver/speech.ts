// The spoken side of a video: validates the media tracks and exposes their
// word-level captions on the global timeline. Word triggers, markers, karaoke,
// ducking and the caption tracks all read from here, so they cannot drift.

import type { Caption } from "../caption-sidecar";
import type { CaptionWithSentence } from "../caption-sidecar";
import { RawAudioTrack, RawCaptionsTrack } from "../types";
import { ResolveContext } from "./context";

export interface Speech {
  audioTracks: RawAudioTrack[];
  captionTracks: RawCaptionsTrack[];
  // Audio track id → captions, shifted by the track's `offset:`.
  captionsByTrack: Record<string, CaptionWithSentence[]>;
  // Captions of `trackId`, or of the only captioned track when omitted.
  // `subject` opens the error message, e.g. "word triggers need".
  captionsFor: (
    trackId: string | undefined,
    path: string,
    subject: string,
  ) => { trackId: string; captions: CaptionWithSentence[] };
}

const validateAudioTrack = (
  ctx: ResolveContext,
  track: RawAudioTrack,
  path: string,
): void => {
  const nonNegative: Array<[string, number | undefined]> = [
    ["fadeIn", track.fadeIn],
    ["fadeOut", track.fadeOut],
    ["offset", track.offset],
    ["from", track.from],
  ];
  for (const [key, value] of nonNegative) {
    if (value !== undefined && value < 0) {
      ctx.fail(`${path}.${key}: must be non-negative`);
    }
  }
  if (
    track.from !== undefined &&
    track.to !== undefined &&
    track.to <= track.from
  ) {
    ctx.fail(`${path}.to (${track.to}s) must be after from (${track.from}s)`);
  }
  for (const key of ["attack", "release", "gap"] as const) {
    if (track.duck && track.duck[key] < 0) {
      ctx.fail(`${path}.duck.${key}: must be non-negative`);
    }
  }
};

const shiftCaptions = (captions: Caption[], offsetSeconds: number) =>
  offsetSeconds === 0
    ? captions
    : captions.map((caption) => ({
        ...caption,
        startMs: caption.startMs + offsetSeconds * 1000,
        endMs: caption.endMs + offsetSeconds * 1000,
      }));

export const collectSpeech = (
  ctx: ResolveContext,
  rawCaptionsByTrack: Record<string, Caption[]>,
): Speech => {
  const { tracks } = ctx.spec;
  const audioTracks = tracks.filter((t) => t.type === "audio");
  const captionTracks = tracks.filter((t) => t.type === "captions");

  const offsets = new Map<string, number>();
  audioTracks.forEach((track, i) => {
    if (offsets.has(track.id)) {
      ctx.fail(`tracks: duplicate track id "${track.id}"`);
    }
    validateAudioTrack(ctx, track, `tracks[${i}]`);
    offsets.set(track.id, track.offset);
  });

  const captionsByTrack = Object.fromEntries(
    Object.entries(rawCaptionsByTrack).map(([id, captions]) => [
      id,
      shiftCaptions(captions, offsets.get(id) ?? 0),
    ]),
  );

  for (const track of captionTracks) {
    if (!offsets.has(track.of)) {
      ctx.fail(
        `tracks: captions track refers to unknown track "${track.of}" (known: ${[...offsets.keys()].join(", ") || "none"})`,
      );
    }
    if (!captionsByTrack[track.of]) {
      ctx.fail(
        `tracks: no caption file found for track "${track.of}" — expected a transcript .json with the same name next to its media file`,
      );
    }
  }
  audioTracks.forEach((track, i) => {
    if (!track.duck) {
      return;
    }
    const { under } = track.duck;
    const path = `tracks[${i}].duck.under`;
    if (under === track.id) {
      ctx.fail(`${path}: cannot duck a track under itself`);
    }
    if (!offsets.has(under)) {
      ctx.fail(`${path}: unknown track "${under}"`);
    }
    if (!captionsByTrack[under]) {
      ctx.fail(`${path}: track "${under}" has no sibling transcript JSON`);
    }
  });

  const captionedIds = audioTracks
    .map((track) => track.id)
    .filter((id) => captionsByTrack[id]);
  const onlyCaptioned = captionedIds.length === 1 ? captionedIds[0] : undefined;

  return {
    audioTracks,
    captionTracks,
    captionsByTrack,
    captionsFor: (requested, path, subject) => {
      const trackId = requested ?? onlyCaptioned;
      if (!trackId) {
        ctx.fail(
          `${path}: ${subject} 'in: <trackId>' when ${captionedIds.length === 0 ? "no" : "more than one"} captioned track exists`,
        );
      }
      const captions = captionsByTrack[trackId];
      if (!captions) {
        ctx.fail(`${path}: track "${trackId}" has no captions`);
      }
      return { trackId, captions };
    },
  };
};
