// Runs the native programs in native/, which draw, export and preview videos.
// Cargo builds them on first use and after changes.

import { spawn, spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import path from "node:path";
import { createInterface } from "node:readline";
import { ResolvedVideo } from "../../src/dsl/types";
import { publicDir } from "./content";

const nativeDir = path.resolve(import.meta.dirname, "../../native");
export const cacheDir = path.resolve(".cache");

// Where rustup and Homebrew put cargo, which is often not on the PATH.
const cargoPath = [
  process.env.PATH,
  path.join(homedir(), ".cargo/bin"),
  "/opt/homebrew/opt/rustup/bin",
  "/usr/local/opt/rustup/bin",
].join(path.delimiter);

type Program = "jilang-export" | "jilang-studio";

const programPath = (program: Program) =>
  path.join(nativeDir, "target", "release", program);

export const build = (...programs: Program[]): void => {
  const packages = programs.flatMap((program) => ["-p", program]);
  const { error, status } = spawnSync(
    "cargo",
    ["build", "--release", "--quiet", ...packages],
    {
      cwd: nativeDir,
      env: { ...process.env, PATH: cargoPath },
      stdio: "inherit",
    },
  );
  if (error) {
    throw new Error(
      "cargo was not found — install Rust from https://rustup.rs first",
    );
  }
  if (status !== 0) {
    throw new Error("building the native engine failed");
  }
};

export type Quality = "draft" | "standard" | "high";

export interface ExportOptions {
  // "120-240", both included.
  frames?: string;
  scale?: string;
  quality?: string;
}

const flagArgs = (options: object): string[] =>
  Object.entries(options).flatMap(([name, value]) =>
    value === undefined ? [] : [`--${name}`, String(value)],
  );

const runExport = async (
  video: ResolvedVideo,
  output: string,
  flags: string[],
  onProgress?: (frames: number) => void,
): Promise<void> => {
  const dir = mkdtempSync(path.join(tmpdir(), "jilang-"));
  try {
    const json = path.join(dir, "video.json");
    writeFileSync(json, JSON.stringify(video));
    const child = spawn(
      programPath("jilang-export"),
      [
        json,
        publicDir,
        output,
        "--cache",
        path.join(cacheDir, "fonts"),
        ...flags,
      ],
      { stdio: ["ignore", "pipe", "inherit"] },
    );
    createInterface(child.stdout).on("line", (line) =>
      onProgress?.(Number(line)),
    );
    const code = await new Promise<number | null>((resolve, reject) => {
      child.on("error", reject);
      child.on("close", resolve);
    });
    if (code !== 0) {
      throw new Error(`exporting ${output} failed`);
    }
  } finally {
    rmSync(dir, { recursive: true });
  }
};

export const exportVideo = (
  video: ResolvedVideo,
  output: string,
  options: ExportOptions = {},
  onProgress?: (frames: number) => void,
) =>
  runExport(
    video,
    output,
    [...flagArgs(options), ...(onProgress ? ["--progress"] : [])],
    onProgress,
  );

// Writes <dir>/<frame>.png for every frame.
export const exportStills = (
  video: ResolvedVideo,
  dir: string,
  frames: number[],
  scale = 1,
) => runExport(video, dir, flagArgs({ stills: frames.join(","), scale }));

export const spawnStudio = () =>
  spawn(programPath("jilang-studio"), [publicDir, cacheDir], {
    stdio: ["pipe", "pipe", "inherit"],
  });
