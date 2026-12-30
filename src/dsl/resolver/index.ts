// The heart of the engine. Runs inside calculateMetadata and turns a validated
// RawSpec plus caption/duration data into a fully resolved, plain-JSON
// ResolvedVideo. Everything time-related becomes integer frames here, so the
// composition renders purely synchronously. Stages, in order:
//
//   speech (tracks + captions) → timeline (scenes + transitions)
//   → node windows (triggers + signals) → node tree (styles + animations)
//   → audio and caption tracks

import type { Caption } from "@remotion/captions";
import { mergeStyles, pickInherited } from "../../engine/styles";
import {
  RawSpec,
  ResolvedNode,
  ResolvedScene,
  ResolvedVideo,
  StyleMap,
} from "../types";
import { resolveAudioTrack } from "./audio-tracks";
import { resolveCaptionTrack } from "./caption-track";
import { createContext } from "./context";
import { contentWidth } from "./layout-bounds";
import { resolveNodeWindows } from "./node-windows";
import { createNodeBuilder } from "./nodes";
import { collectSpeech } from "./speech";
import { resolveTimeline } from "./timeline";

const SCENE_DEFAULTS: StyleMap = {
  display: "flex",
  flexDirection: "column",
  alignItems: "center",
  justifyContent: "center",
  gap: 48,
  padding: 80,
  background: "white",
};

export interface ResolverInput {
  spec: RawSpec;
  fileName: string;
  // media track id → word-level captions (sibling .json of the track's src)
  captionsByTrack: Record<string, Caption[]>;
  // media track id → duration in seconds
  mediaDurations: Record<string, number>;
  // lottie src → animation JSON, embedded in the node's props so the
  // component never fetches
  lottieDataBySrc?: Record<string, unknown>;
}

export const resolveVideo = ({
  spec,
  fileName,
  captionsByTrack,
  mediaDurations,
  lottieDataBySrc = {},
}: ResolverInput): ResolvedVideo => {
  const ctx = createContext(spec, fileName);
  const speech = collectSpeech(ctx, captionsByTrack);
  const spans = resolveTimeline(ctx, speech, mediaDurations);
  const totalFrames = spans[spans.length - 1].end;
  const { sceneWork, resolveTrigger } = resolveNodeWindows(ctx, speech, spans);
  const buildNode = createNodeBuilder(
    ctx,
    speech,
    resolveTrigger,
    lottieDataBySrc,
  );

  const scenes = spec.scenes.map((scene, i): ResolvedScene => {
    const span = spans[i];
    const style = mergeStyles(
      SCENE_DEFAULTS,
      spec.defaults,
      ctx.classStyle(scene.class, span.path),
      scene.style,
    );
    const { css } = ctx.css(style, span.path);
    const frame = {
      kind: "scene" as const,
      at: span.start,
      until: span.sequenceEnd,
      inherited: pickInherited(style),
      staggerOffset: 0,
      availableWidth: contentWidth(spec.format.width, css),
    };
    return {
      id: scene.id ?? `scene-${i + 1}`,
      from: span.start,
      durationInFrames: span.sequenceEnd - span.start,
      css,
      children: sceneWork[i]
        .map((work) => buildNode(work, frame))
        .filter((node): node is ResolvedNode => node !== null),
      transitionAfter: span.transition,
    };
  });

  return {
    title: spec.title ?? fileName,
    width: spec.format.width,
    height: spec.format.height,
    fps: spec.fps,
    durationInFrames: totalFrames,
    fonts: ctx.fonts,
    tracks: [
      ...speech.audioTracks.map((track) =>
        resolveAudioTrack(
          ctx,
          speech,
          track,
          mediaDurations[track.id],
          totalFrames,
        ),
      ),
      ...speech.captionTracks.map((track) =>
        resolveCaptionTrack(ctx, speech, track, totalFrames),
      ),
    ],
    scenes,
    warnings: ctx.warnings,
  };
};
