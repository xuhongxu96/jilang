// Loads videos from disk, so scripts see exactly what the Studio resolves.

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

// Accepts what people paste on the command line: a public-relative path, or a
// file system path that points into the content directory.
export const toYamlFile = (argument: string): string => {
  const inPublic = path.relative(publicDir, path.resolve(argument));
  const candidates = [
    inPublic,
    argument,
    argument.replace(/^(\.\/)?public\//, ""),
  ];
  const found = candidates.find(
    (file) => !file.startsWith("..") && existsSync(publicPath(file)),
  );
  if (!found) {
    throw new Error(`${argument}: not found in ${publicDir}`);
  }
  return found.split(path.sep).join("/");
};
