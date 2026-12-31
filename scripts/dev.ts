// Opens the studio, a native preview window, and keeps it up to date: saving a
// file that the open video uses shows the change at once.
//   npm run dev -- [video]
// Without a name the most recently edited video opens.

import { spawn } from "node:child_process";
import { existsSync, statSync, watch } from "node:fs";
import path from "node:path";
import { createInterface } from "node:readline";
import { loadVideo } from "../src/dsl/load-video";
import { findVideo, listVideos, publicDir, VideoFile } from "./lib/content";
import { createMeasurer } from "./lib/durations";
import { build, exportVideo, spawnStudio } from "./lib/native";
import { nodeSource, publicPath } from "./lib/node-source";

const DEBOUNCE_MS = 20;
const MEASURE_DELAY_MS = 1000;
const LIST_DELAY_MS = 200;

type StudioRequest =
  | { type: "open"; id: string }
  | { type: "export"; id: string }
  | { type: "reveal"; file: string };

let videos = listVideos();
const editedAt = ({ yamlFile }: VideoFile) =>
  statSync(publicPath(yamlFile)).mtimeMs;
const wanted = process.argv[2];
let open: VideoFile | undefined = wanted
  ? findVideo(wanted)
  : [...videos].sort((a, b) => editedAt(b) - editedAt(a))[0];

build("jilang-studio", "jilang-export");
const studio = spawnStudio();
// A message may still be on its way when the window closes.
studio.stdin.on("error", () => {});
const send = (message: object) =>
  studio.stdin.write(`${JSON.stringify(message)}\n`);

// Editors often replace a file when they save it, which makes it look new; the
// folder of the video keeps its date.
const createdAt = ({ yamlFile }: VideoFile) => {
  const file = publicPath(yamlFile);
  const { birthtimeMs } = statSync(file);
  return path.dirname(yamlFile) === "videos"
    ? birthtimeMs
    : Math.min(birthtimeMs, statSync(path.dirname(file)).birthtimeMs);
};

// Local time, e.g. 2026-03-09 18:05.
const dateFormat = new Intl.DateTimeFormat("sv-SE", {
  dateStyle: "short",
  timeStyle: "short",
});
const date = (ms: number) => ({ ms, text: dateFormat.format(ms) });

const byName = new Intl.Collator("zh", { numeric: true });
const seconds = new Map<string, number>();

const sendList = () =>
  send({
    type: "videos",
    videos: videos
      .filter(({ yamlFile }) => existsSync(publicPath(yamlFile)))
      .sort((a, b) => byName.compare(a.id, b.id))
      .map((file) => ({
        id: file.id,
        file: file.yamlFile,
        created: date(createdAt(file)),
        edited: date(editedAt(file)),
        seconds: seconds.get(file.yamlFile),
      })),
  });

let listTimer: NodeJS.Timeout | undefined;
const setSeconds = (yamlFile: string, value: number): void => {
  if (seconds.get(yamlFile) !== value) {
    seconds.set(yamlFile, value);
    // Many arrive at once.
    listTimer ??= setTimeout(() => {
      listTimer = undefined;
      sendList();
    }, LIST_DELAY_MS);
  }
};
const measure = createMeasurer((measured) =>
  setSeconds(measured.yamlFile, measured.seconds),
);

// What the open video was made from: texts that were read, and its JSON, which
// names every other file it uses.
let textsRead = new Set<string>();
let resolved = "";

const load = async (file: VideoFile, onRead?: (src: string) => void) => {
  const source = nodeSource((message) => console.warn(`[dev] ${message}`));
  return loadVideo(
    {
      ...source,
      readText: (src) => {
        onRead?.(src);
        return source.readText(src);
      },
    },
    file.yamlFile,
  );
};

const sendVideo = async (): Promise<void> => {
  const file = open;
  if (!file) {
    return;
  }
  const read = new Set<string>();
  try {
    const { video, transcript } = await load(file, (src) =>
      read.add(src.normalize()),
    );
    if (file === open) {
      resolved = JSON.stringify(video).normalize();
      send({ type: "video", id: file.id, video, transcript });
      setSeconds(file.yamlFile, video.durationInFrames / video.fps);
    }
  } catch (err) {
    if (file === open) {
      send({ type: "error", id: file.id, message: (err as Error).message });
    }
  }
  if (file === open) {
    textsRead = read;
  }
};

const exportOpen = async (id: string): Promise<void> => {
  const state = (value: object) => send({ type: "export", id, state: value });
  const output = path.resolve("out", `${id}.mp4`);
  try {
    const { video } = await load(findVideo(id));
    await exportVideo(video, output, {}, (frames) =>
      state({ running: [frames, video.durationInFrames] }),
    );
    state({ done: output });
  } catch (err) {
    console.error(`[dev] ${(err as Error).message}`);
    state({ failed: (err as Error).message });
  }
};

createInterface(studio.stdout).on("line", (line) => {
  const request: StudioRequest = JSON.parse(line);
  switch (request.type) {
    case "open":
      open = videos.find(({ id }) => id === request.id);
      void sendVideo();
      break;
    case "export":
      void exportOpen(request.id);
      break;
    case "reveal":
      spawn("open", ["-R", request.file]);
  }
});

let measureTimer: NodeJS.Timeout | undefined;
let changed = new Set<string>();
const update = async (): Promise<void> => {
  const files = [...changed];
  changed = new Set();
  if (files.some((file) => textsRead.has(file) || resolved.includes(file))) {
    await sendVideo();
  }
  if (files.some((file) => /^videos\/.*\.ya?ml$/.test(file))) {
    videos = listVideos();
    sendList();
    clearTimeout(measureTimer);
    measureTimer = setTimeout(measure, MEASURE_DELAY_MS);
  }
};

let timer: NodeJS.Timeout | undefined;
watch(publicDir, { recursive: true }, (_event, file) => {
  if (file) {
    changed.add(file.split(path.sep).join("/").normalize());
    clearTimeout(timer);
    timer = setTimeout(() => void update(), DEBOUNCE_MS);
  }
});

for (const signal of ["SIGINT", "SIGTERM"] as const) {
  process.on(signal, () => studio.kill(signal));
}
studio.on("exit", (code) => process.exit(code ?? 0));

sendList();
void sendVideo().then(measure);
