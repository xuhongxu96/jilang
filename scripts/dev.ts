// Remotion Studio plus a watcher that regenerates src/Root.tsx whenever a video
// or shared YAML changes. Rewriting Root.tsx also triggers the Studio's hot
// reload, which is what makes YAML edits show up.

import { spawn } from "node:child_process";
import { existsSync, watch } from "node:fs";
import path from "node:path";
import { generateRoot } from "./gen-root";
import { publicDir } from "./lib/content";

const DEBOUNCE_MS = 300;

generateRoot();

let timer: NodeJS.Timeout | undefined;
const regenerateSoon = () => {
  clearTimeout(timer);
  timer = setTimeout(generateRoot, DEBOUNCE_MS);
};

for (const dir of ["videos", "lib"].map((name) => path.join(publicDir, name))) {
  if (existsSync(dir)) {
    watch(dir, { recursive: true }, (_event, file) => {
      if (file && /\.ya?ml$/i.test(file)) {
        regenerateSoon();
      }
    });
  }
}

const studio = spawn("npx", ["remotion", "studio", ...process.argv.slice(2)], {
  stdio: "inherit",
});
for (const signal of ["SIGINT", "SIGTERM"] as const) {
  process.on(signal, () => studio.kill(signal));
}
studio.on("exit", (code) => process.exit(code ?? 0));
