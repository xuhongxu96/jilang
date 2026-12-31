// Strips container metadata from rendered videos in place, without re-encoding.
//   npm run strip                  every video under out/
//   npm run strip -- a.mp4 dir/    given files and directories
// `npm run render` already does this; use it for files rendered elsewhere.

import { spawnSync } from "node:child_process";
import { existsSync, readdirSync, renameSync, rmSync, statSync } from "node:fs";
import path from "node:path";

const VIDEO_FILE = /\.(mp4|mov|m4v|webm|mkv)$/i;

const videosIn = (target: string): string[] => {
  if (!existsSync(target)) {
    console.warn(`[strip] ${target} does not exist`);
    return [];
  }
  if (!statSync(target).isDirectory()) {
    return [target];
  }
  return readdirSync(target, { recursive: true })
    .map((file) => path.join(target, String(file)))
    .filter((file) => VIDEO_FILE.test(file) && statSync(file).isFile());
};

const strip = (file: string): boolean => {
  const temporary = `${file}.strip-tmp${path.extname(file)}`;
  const { status } = spawnSync(
    "ffmpeg",
    [
      ...["-v", "error", "-y", "-i", file, "-map", "0"],
      ...["-map_metadata", "-1", "-c", "copy"],
      ...(/\.(mp4|mov|m4v)$/i.test(file) ? ["-movflags", "+faststart"] : []),
      temporary,
    ],
    { stdio: "inherit" },
  );
  if (status !== 0) {
    rmSync(temporary, { force: true });
    console.error(`[strip] FAILED ${file}`);
    return false;
  }
  renameSync(temporary, file);
  console.log(`[strip] ${file}`);
  return true;
};

const targets = process.argv.slice(2);
const files = new Set((targets.length ? targets : ["out"]).flatMap(videosIn));
const failed = [...files].filter((file) => !strip(file)).length;
console.log(`[strip] ${files.size - failed} stripped, ${failed} failed`);
process.exit(failed > 0 ? 1 : 0);
