// Resolves videos without rendering and prints their timeline.
//   npm run inspect -- <video> [...]
//   npm run inspect -- --all        only checks that every video resolves

import { loadVideo } from "../src/dsl/load-video";
import { ResolvedVideo } from "../src/dsl/types";
import { findVideo, listVideos } from "./lib/content";
import { nodeSource } from "./lib/node-source";

const seconds = (frames: number, fps: number) =>
  `${(frames / fps).toFixed(1)}s`;

const printVideo = (yamlFile: string, video: ResolvedVideo): void => {
  const { fps } = video;
  console.log(
    `${yamlFile}: ${video.width}x${video.height}@${fps}, ${video.durationInFrames} frames (${seconds(video.durationInFrames, fps)})`,
  );
  for (const scene of video.scenes) {
    const transition = scene.transitionAfter
      ? ` → ${scene.transitionAfter.type} (${scene.transitionAfter.durationInFrames})`
      : "";
    console.log(
      `  ${scene.id.padEnd(16)} from ${seconds(scene.from, fps)}, ${scene.durationInFrames} frames${transition}`,
    );
  }
  for (const track of video.tracks) {
    if (track.kind === "captions") {
      console.log(`  ${track.id}: ${track.pages.length} pages`);
      for (const page of track.pages) {
        console.log(`    @${seconds(page.from, fps)} ${page.text}`);
      }
    }
  }
};

const args = process.argv.slice(2);
if (args.length === 0) {
  console.error("usage: npm run inspect -- <video> [...] | --all");
  process.exit(2);
}
const checkAll = args.includes("--all");
const files = checkAll
  ? listVideos().map(({ yamlFile }) => yamlFile)
  : args.map((name) => findVideo(name).yamlFile);

let failures = 0;
for (const yamlFile of files) {
  try {
    const source = nodeSource(
      checkAll ? () => {} : (message) => console.warn(`  warning: ${message}`),
    );
    const { video } = await loadVideo(source, yamlFile);
    if (!checkAll) {
      printVideo(yamlFile, video);
    }
  } catch (err) {
    failures++;
    console.error(`✗ ${(err as Error).message}`);
  }
}
if (checkAll) {
  console.log(`${files.length - failures} of ${files.length} videos resolve`);
}
process.exit(failures > 0 ? 1 : 0);
