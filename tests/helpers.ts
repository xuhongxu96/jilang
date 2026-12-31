import { readFileSync } from "node:fs";
import { loadVideo } from "../src/dsl/load-video";
import { ParamMap, ResolvedNode, ResolvedVideo } from "../src/dsl/types";

const YAML_FILE = "test.yaml";
const NARRATION = readFileSync("tests/fixtures/narration.json", "utf8");

export interface InlineVideo {
  video: string;
  includes?: Record<string, string>;
  params?: ParamMap;
}

// Resolves an inline YAML. `narration.mp3` is the only media with captions,
// and every media file is ten seconds long.
export const loadInline = async ({
  video,
  includes = {},
  params,
}: InlineVideo) => {
  const files: Record<string, string> = {
    ...includes,
    [YAML_FILE]: video,
    "narration.json": NARRATION,
  };
  const source = {
    readText: async (src: string) => files[src] ?? null,
    mediaDuration: async () => 10,
    warn: () => {},
  };
  return loadVideo(source, YAML_FILE, params);
};

export const resolveInline = async (
  input: InlineVideo,
): Promise<ResolvedVideo> => (await loadInline(input)).video;

export const firstNode = (video: ResolvedVideo): ResolvedNode =>
  video.scenes[0].children[0];
