// How long every video is. Finding out means resolving it, which takes too
// long to do for all of them while someone waits, so scripts/measure.ts does
// it in the background and remembers the results.

import { fork } from "node:child_process";
import { mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import path from "node:path";
import { loadVideo } from "../../src/dsl/load-video";
import { listYamlFiles } from "./content";
import { cacheDir } from "./native";
import { nodeSource, publicPath } from "./node-source";

export interface Measured {
  yamlFile: string;
  seconds: number;
}

interface Remembered {
  seconds: number;
  // When each file that the video was resolved from last changed.
  files: Record<string, number>;
}

const cacheFile = path.join(cacheDir, "durations.json");

const changedAt = (file: string): number =>
  statSync(file, { throwIfNoEntry: false })?.mtimeMs ?? 0;

const readCache = (): Record<string, Remembered> => {
  try {
    return JSON.parse(readFileSync(cacheFile, "utf8"));
  } catch {
    return {};
  }
};

const measure = async (yamlFile: string): Promise<Remembered> => {
  const files: Remembered["files"] = {};
  const note = (src: string) => {
    files[publicPath(src)] = changedAt(publicPath(src));
  };
  const source = nodeSource(() => {});
  const { video } = await loadVideo(
    {
      ...source,
      readText: (src) => {
        note(src);
        return source.readText(src);
      },
      mediaDuration: (src) => {
        note(src);
        return source.mediaDuration(src);
      },
    },
    yamlFile,
  );
  return { seconds: video.durationInFrames / video.fps, files };
};

export const measureAll = async (
  onMeasured: (measured: Measured) => void,
): Promise<void> => {
  const known = readCache();
  const current: typeof known = {};
  const pending: string[] = [];
  const keep = (yamlFile: string, result: Remembered) => {
    current[publicPath(yamlFile)] = result;
    onMeasured({ yamlFile, seconds: result.seconds });
  };
  const save = () => writeFileSync(cacheFile, JSON.stringify(current));
  mkdirSync(cacheDir, { recursive: true });
  for (const yamlFile of listYamlFiles()) {
    const result = known[publicPath(yamlFile)];
    const isCurrent =
      result &&
      Object.entries(result.files).every(([f, time]) => changedAt(f) === time);
    if (isCurrent) {
      keep(yamlFile, result);
    } else {
      pending.push(yamlFile);
    }
  }
  for (const yamlFile of pending) {
    try {
      keep(yamlFile, await measure(yamlFile));
      // The window may close before all are done.
      save();
    } catch {
      // Opening the video shows what is wrong with it.
    }
  }
  save();
};

// Returns a function that brings the durations up to date, one run at a time.
export const createMeasurer = (onMeasured: (measured: Measured) => void) => {
  const script = path.resolve(import.meta.dirname, "../measure.ts");
  let isRunning = false;
  let isOutdated = false;
  const run = (): void => {
    if (isRunning) {
      isOutdated = true;
      return;
    }
    isRunning = true;
    isOutdated = false;
    const child = fork(script);
    child.on("message", (message) => onMeasured(message as Measured));
    child.on("exit", () => {
      isRunning = false;
      if (isOutdated) {
        run();
      }
    });
  };
  return run;
};
