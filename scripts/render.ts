// Exports a video.
//   npm run render -- <video> [output] [--quality draft|standard|high]
//                     [--frames 120-240] [--scale 0.5]
//                     [--params '{ "accent": "#FF5A36" }']
// <video> is an id or a YAML path; the output defaults to out/<id>.mp4.

import { parseArgs } from "node:util";
import { loadVideo } from "../src/dsl/load-video";
import { findVideo } from "./lib/content";
import { build, exportVideo } from "./lib/native";
import { nodeSource } from "./lib/node-source";

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    frames: { type: "string" },
    params: { type: "string" },
    quality: { type: "string" },
    scale: { type: "string" },
  },
});
const [name, output] = positionals;
if (!name || positionals.length > 2) {
  console.error(
    "usage: npm run render -- <video> [output] [--quality draft|standard|high] [--frames a-b] [--scale n] [--params json]",
  );
  process.exit(2);
}

const { params, ...options } = values;
const { id, yamlFile } = findVideo(name);
const { video } = await loadVideo(
  nodeSource(console.warn),
  yamlFile,
  JSON.parse(params ?? "{}"),
);
const file = output ?? `out/${id}.mp4`;
build("jilang-export");
await exportVideo(video, file, options);
console.log(`[render] wrote ${file}`);
