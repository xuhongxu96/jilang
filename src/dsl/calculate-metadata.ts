// calculateMetadata for DSL compositions: loads and resolves the video in the
// browser. The composition receives the resolved spec as a plain-JSON prop and
// renders with no async work of its own.

import { ALL_FORMATS, Input, UrlSource } from "mediabunny";
import { CalculateMetadataFunction } from "remotion";
import { resolveAssetSrc } from "../engine/assets";
import { loadVideo, VideoSource } from "./load-video";
import { DslCompositionProps } from "./types";

const browserSource = (signal: AbortSignal): VideoSource => ({
  readText: async (src) => {
    const response = await fetch(resolveAssetSrc(src), { signal });
    return response.ok ? response.text() : null;
  },
  mediaDuration: async (src) => {
    try {
      const input = new Input({
        formats: ALL_FORMATS,
        source: new UrlSource(resolveAssetSrc(src), {
          getRetryDelay: () => null,
        }),
      });
      return await input.computeDuration();
    } catch (err) {
      throw new Error(
        `Could not read duration of "${src}": ${(err as Error).message}`,
      );
    }
  },
  warn: (message) => console.warn(`[jilang] ${message}`),
});

export const calculateDslMetadata: CalculateMetadataFunction<
  DslCompositionProps
> = async ({ props, abortSignal }) => {
  const { video } = await loadVideo(
    browserSource(abortSignal),
    props.yamlFile,
    props.params,
  );
  return {
    durationInFrames: video.durationInFrames,
    fps: video.fps,
    width: video.width,
    height: video.height,
    props: { ...props, spec: video },
  };
};
