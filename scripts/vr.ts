// Visual regression: renders the stills listed in the content repository's
// tests/vr/config.json and compares them with the goldens next to it.
//   npm run vr                  compare
//   npm run vr -- --update      bless the current rendering
// config.json maps video ids to frame numbers: { "啊": [480] }.

import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { loadVideo } from "../src/dsl/load-video";
import { contentRoot, findVideo } from "./lib/content";
import { build, exportStills } from "./lib/native";
import { nodeSource } from "./lib/node-source";

const MAX_MEAN_DIFF = 1; // of 255, averaged over the still
const SCALE = 0.25;

const goldenDir = path.join(contentRoot, "tests", "vr");
const update = process.argv.includes("--update");
const config: Record<string, number[]> = JSON.parse(
  readFileSync(path.join(goldenDir, "config.json"), "utf8"),
);

const decode = (file: string): Buffer =>
  execFileSync(
    "ffmpeg",
    ["-v", "error", "-i", file, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"],
    { maxBuffer: 1 << 30 },
  );

const meanDiff = (actual: string, golden: string): number => {
  const a = decode(actual);
  const b = decode(golden);
  if (a.length !== b.length) {
    return Infinity;
  }
  let total = 0;
  for (let i = 0; i < a.length; i++) {
    total += Math.abs(a[i] - b[i]);
  }
  return total / a.length;
};

build("jilang-export");
let failures = 0;
for (const [id, frames] of Object.entries(config)) {
  const { video } = await loadVideo(
    nodeSource(console.warn),
    findVideo(id).yamlFile,
  );
  const dir = path.join("out", "vr", id);
  await exportStills(video, dir, frames, SCALE);
  for (const frame of frames) {
    const name = `${id}-${frame}.png`;
    const actual = path.join(dir, `${frame}.png`);
    const golden = path.join(goldenDir, name);
    if (update) {
      copyFileSync(actual, golden);
      console.log(`[vr] updated ${golden}`);
    } else if (!existsSync(golden)) {
      failures++;
      console.error(`✗ ${name}: no golden — run npm run vr -- --update`);
    } else {
      const diff = meanDiff(actual, golden);
      const ok = diff <= MAX_MEAN_DIFF;
      failures += ok ? 0 : 1;
      console.log(
        `${ok ? "✓" : "✗"} ${name}: mean diff ${diff.toFixed(3)}/255`,
      );
    }
  }
}
process.exit(failures > 0 ? 1 : 0);
