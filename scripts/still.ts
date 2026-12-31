// Draws single frames.
//   npm run still -- <video> <frame> [...frames] [--scale 0.5] [--params json]
// Writes out/<id>/<frame>.png.

import path from "node:path";
import { parseArgs } from "node:util";
import { loadVideo } from "../src/dsl/load-video";
import { findVideo } from "./lib/content";
import { build, exportStills } from "./lib/native";
import { nodeSource } from "./lib/node-source";

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    params: { type: "string" },
    scale: { type: "string", default: "1" },
  },
});
const [name, ...numbers] = positionals;
const frames = numbers.map(Number);
if (!name || frames.length === 0 || !frames.every(Number.isInteger)) {
  console.error(
    "usage: npm run still -- <video> <frame> [...frames] [--scale n] [--params json]",
  );
  process.exit(2);
}

const { id, yamlFile } = findVideo(name);
const { video } = await loadVideo(
  nodeSource(console.warn),
  yamlFile,
  JSON.parse(values.params ?? "{}"),
);
const dir = path.join("out", id);
build("jilang-export");
await exportStills(video, dir, frames, Number(values.scale));
console.log(`[still] wrote ${frames.length} frames to ${dir}`);
