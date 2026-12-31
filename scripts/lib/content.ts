// Where the videos live. The engine is content-agnostic: `public/` holds the
// bundled examples, and JILANG_PUBLIC_DIR (environment or .env) points it at
// another content repository's public directory instead.

import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import YAML from "yaml";

if (existsSync(".env")) {
  process.loadEnvFile(".env");
}

export const publicDir = path.resolve(
  process.env.JILANG_PUBLIC_DIR || "public",
);
const videosDir = path.join(publicDir, "videos");
// The content repository itself, where its own tests and guides live.
export const contentRoot = path.dirname(publicDir);

if (!existsSync(publicDir)) {
  throw new Error(
    `content directory ${publicDir} does not exist — check JILANG_PUBLIC_DIR in .env`,
  );
}

export interface VideoFile {
  // Public-relative path with forward slashes, e.g. videos/啊/a-sound.yaml.
  yamlFile: string;
  id: string;
  // The parsed document; null when the YAML does not parse.
  doc: Record<string, unknown> | null;
  // Whether `id` was declared in the YAML rather than derived.
  declaredId: boolean;
}

const fallbackId = (file: string) =>
  path
    .basename(file)
    .replace(/\.ya?ml$/, "")
    .replace(/[^a-zA-Z0-9-]/g, "-");

const readVideo = (yamlFile: string): VideoFile => {
  const file = path.join(publicDir, yamlFile);
  let doc: VideoFile["doc"] = null;
  try {
    doc = YAML.parse(readFileSync(file, "utf8"));
  } catch {
    // Keep the video listed: the Studio shows the syntax error itself.
  }
  const id = typeof doc?.id === "string" ? doc.id.trim() : "";
  return {
    yamlFile,
    id: id || fallbackId(file),
    doc,
    declaredId: id !== "",
  };
};

// The path of every YAML below videos/, in a stable order.
export const listYamlFiles = (): string[] => {
  const walk = (dir: string): string[] =>
    readdirSync(dir, { withFileTypes: true })
      .sort((a, b) => a.name.localeCompare(b.name))
      .flatMap((entry) => {
        const file = path.join(dir, entry.name);
        if (entry.isDirectory()) {
          return walk(file);
        }
        return /\.ya?ml$/.test(entry.name) ? [file] : [];
      });
  const files = existsSync(videosDir) ? walk(videosDir) : [];
  return files.map((file) =>
    path.relative(publicDir, file).split(path.sep).join("/"),
  );
};

export const listVideos = (): VideoFile[] => listYamlFiles().map(readVideo);

// A video by id or by YAML path.
export const findVideo = (name: string): VideoFile => {
  const videos = listVideos();
  const paths = [
    name.replace(/^(\.\/)?public\//, ""),
    path.relative(publicDir, path.resolve(name)),
  ];
  const found = videos.find(
    ({ id, yamlFile }) => id === name || paths.includes(yamlFile),
  );
  if (!found) {
    const similar = videos.filter(({ id }) => id.includes(name));
    const hint =
      similar.length > 0
        ? ` — did you mean ${similar.map(({ id }) => id).join(", ")}?`
        : "";
    throw new Error(`no video "${name}" in ${publicDir}${hint}`);
  }
  return found;
};
