// Loads videos from disk, so every script sees what the studio shows.

import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { ALL_FORMATS, FilePathSource, Input } from "mediabunny";
import { VideoSource } from "../../src/dsl/load-video";
import { publicDir } from "./content";

export const publicPath = (src: string) => path.join(publicDir, src);

export const nodeSource = (warn: (message: string) => void): VideoSource => ({
  readText: async (src) => {
    const file = publicPath(src);
    return existsSync(file) ? readFileSync(file, "utf8") : null;
  },
  mediaDuration: async (src) => {
    using input = new Input({
      formats: ALL_FORMATS,
      source: new FilePathSource(publicPath(src)),
    });
    return await input.computeDuration();
  },
  warn,
});
