// Renders a composition and strips container metadata from the result.
//   npm run render -- <composition> [output] [...remotion flags]
// The output defaults to out/<composition>.mp4.

import { mkdirSync, rmSync } from "node:fs";
import path from "node:path";
import { metadataStripArgs, run } from "./lib/run";

const [composition, ...rest] = process.argv.slice(2);
if (!composition || composition.startsWith("-")) {
  console.error(
    "usage: npm run render -- <composition> [output] [...remotion flags]",
  );
  process.exit(1);
}
const hasOutput = rest.length > 0 && !rest[0].startsWith("-");
const output = hasOutput ? rest[0] : `out/${composition}.mp4`;
const flags = hasOutput ? rest.slice(1) : rest;

// Render to a sibling first, so a failure never leaves a half-written output.
const { dir, name, ext } = path.parse(output);
const temporary = path.join(dir, `${name}.remotion-tmp${ext || ".mp4"}`);
mkdirSync(dir || ".", { recursive: true });
run("npx", ["remotion", "render", composition, temporary, ...flags]);
run("ffmpeg", ["-v", "error", ...metadataStripArgs(temporary, output)]);
rmSync(temporary);
console.log(`[render] wrote ${output}`);
