// Resolves videos exactly as the renderer does and checks them frame by frame for
// the defects reviewers keep reporting.
//   npm run audit:overlap -- <video> [...] [--strict]
// Errors exit with 1; --strict makes warnings count too. Every check is
// described where it is implemented, in checks/.

import { loadVideo } from "../../../src/dsl/load-video";
import { findVideo } from "../../lib/content";
import { nodeSource, publicPath } from "../../lib/node-source";
import { checkCutOff, checkDrawOrder, checkLatePitch } from "./checks/drawing";
import {
  checkDoubleEmphasis,
  checkEdges,
  checkSpill,
  checkTextDistance,
} from "./checks/layout";
import { checkRushed, checkShortText, checkSweep } from "./checks/pacing";
import { checkCaptionTiming, checkRepeatedPause } from "./checks/recording";
import {
  checkDemoFirst,
  checkIdle,
  checkUnspokenWords,
} from "./checks/teaching";
import {
  checkBlank,
  checkFlash,
  checkHandoff,
  checkOverlap,
} from "./checks/transitions";
import { SceneContext } from "./context";
import { Report } from "./report";
import { buildSceneModel } from "./scene-model";

const SCENE_CHECKS = [
  checkOverlap,
  checkHandoff,
  checkFlash,
  checkBlank,
  checkTextDistance,
  checkSpill,
  checkEdges,
  checkDoubleEmphasis,
  checkDrawOrder,
  checkCutOff,
  checkLatePitch,
  checkShortText,
  checkRushed,
  checkSweep,
  checkIdle,
  checkDemoFirst,
  checkUnspokenWords,
];

const audit = async (yamlFile: string, strict: boolean): Promise<boolean> => {
  const source = nodeSource(() => {}); // `npm run inspect` prints resolver warnings
  const { video, captionsByTrack } = await loadVideo(source, yamlFile);
  const { fps } = video;
  const report = new Report(fps);

  for (const track of video.tracks) {
    const captions = captionsByTrack[track.id];
    if (track.kind === "audio" && captions) {
      checkCaptionTiming(publicPath(track.src), captions, fps, report);
      checkRepeatedPause(captions, fps, report);
    }
  }
  for (const scene of video.scenes) {
    const context = new SceneContext(
      scene,
      buildSceneModel(video, scene),
      Object.values(captionsByTrack),
      fps,
      report,
    );
    for (const check of SCENE_CHECKS) {
      check(context);
    }
  }
  report.print(yamlFile);
  return report.passed(strict);
};

const args = process.argv.slice(2);
const files = args.filter((arg) => !arg.startsWith("--"));
if (files.length === 0) {
  console.error("usage: npm run audit:overlap -- <video> [...] [--strict]");
  process.exit(2);
}
const results: boolean[] = [];
for (const file of files) {
  results.push(
    await audit(findVideo(file).yamlFile, args.includes("--strict")),
  );
}
process.exit(results.every(Boolean) ? 0 : 1);
