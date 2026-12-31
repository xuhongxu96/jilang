// Loads everything a video YAML refers to and resolves it. Where files come
// from is injected: the scripts read them from disk, the tests from memory.

import { CaptionWithSentence, parseCaptionSidecar } from "./caption-sidecar";
import { listIncludes, parseSpec } from "./parse";
import { resolveVideo } from "./resolver";
import { TranscriptLine, transcriptLines } from "./transcript";
import { ParamMap, RawNode, RawSpec, ResolvedVideo } from "./types";

export interface VideoSource {
  // Content of a public-relative file (or URL); null when it does not exist.
  readText: (src: string) => Promise<string | null>;
  mediaDuration: (src: string) => Promise<number>;
  warn: (message: string) => void;
}

// Captions sit next to their media file: "voice.mp3" → "voice.json".
const siblingCaptionFile = (src: string): string =>
  src.replace(/\.[^./]+$/, ".json");

const parseJson = (text: string): unknown => {
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
};

const loadIncludes = async (
  source: VideoSource,
  yamlText: string,
  yamlFile: string,
): Promise<Record<string, string>> => {
  const files = listIncludes(yamlText, yamlFile);
  const entries = await Promise.all(
    files.map(async (file) => {
      const text = await source.readText(file);
      if (text === null) {
        throw new Error(`${yamlFile}: could not load include "${file}"`);
      }
      return [file, text];
    }),
  );
  return Object.fromEntries(entries);
};

const loadCaptions = async (
  source: VideoSource,
  spec: RawSpec,
  yamlFile: string,
): Promise<Record<string, CaptionWithSentence[]>> => {
  const captionsByTrack: Record<string, CaptionWithSentence[]> = {};
  for (const track of spec.tracks) {
    if (track.type !== "audio") {
      continue;
    }
    const text = await source.readText(siblingCaptionFile(track.src));
    if (text === null) {
      continue;
    }
    const captions = parseCaptionSidecar(parseJson(text));
    if (captions) {
      captionsByTrack[track.id] = captions;
    } else {
      source.warn(
        `${yamlFile}: sibling JSON for track "${track.id}" is neither a caption array nor a valid sentence transcript; skipping`,
      );
    }
  }
  return captionsByTrack;
};

const lottieSrcs = (nodes: RawNode[]): string[] =>
  nodes.flatMap((node) => [
    ...(node.type === "lottie" ? [String(node.src)] : []),
    ...lottieSrcs(node.children ?? []),
  ]);

const loadLotties = async (
  source: VideoSource,
  spec: RawSpec,
  yamlFile: string,
): Promise<Record<string, unknown>> => {
  const srcs = new Set(spec.scenes.flatMap((s) => lottieSrcs(s.children)));
  const dataBySrc: Record<string, unknown> = {};
  for (const src of srcs) {
    const text = await source.readText(src);
    if (text === null) {
      throw new Error(`${yamlFile}: could not load lottie animation "${src}"`);
    }
    const data = parseJson(text);
    if (data === null || typeof data !== "object" || Array.isArray(data)) {
      throw new Error(
        `${yamlFile}: lottie animation "${src}" is not a JSON object`,
      );
    }
    dataBySrc[src] = data;
  }
  return dataBySrc;
};

interface LoadedVideo {
  video: ResolvedVideo;
  captionsByTrack: Record<string, CaptionWithSentence[]>;
  transcript: TranscriptLine[];
}

export const loadVideo = async (
  source: VideoSource,
  yamlFile: string,
  params: ParamMap = {},
): Promise<LoadedVideo> => {
  const yamlText = await source.readText(yamlFile);
  if (yamlText === null) {
    throw new Error(`Could not load ${yamlFile}`);
  }
  const includeTexts = await loadIncludes(source, yamlText, yamlFile);
  const spec = parseSpec(yamlText, yamlFile, params, includeTexts);

  const mediaDurations: Record<string, number> = {};
  for (const track of spec.tracks) {
    if (track.type === "audio") {
      mediaDurations[track.id] = await source.mediaDuration(track.src);
    }
  }
  const captionsByTrack = await loadCaptions(source, spec, yamlFile);
  const video = resolveVideo({
    spec,
    fileName: yamlFile,
    captionsByTrack,
    mediaDurations,
    lottieDataBySrc: await loadLotties(source, spec, yamlFile),
  });
  for (const warning of video.warnings) {
    source.warn(`${yamlFile}: ${warning}`);
  }
  const transcript = transcriptLines(
    spec.tracks,
    captionsByTrack,
    video.fps,
    video.durationInFrames,
  );
  return { video, captionsByTrack, transcript };
};
