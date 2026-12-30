// Content checks over every video: explicit unique ids, existing assets, and
// no dependency on another video's private folder.

import { existsSync } from "node:fs";
import { listVideos } from "../lib/content";
import { publicPath } from "../lib/node-source";

const ASSET_KEYS = new Set(["src", "file", "ref"]);

const assetRefs = (value: unknown, key = ""): string[] => {
  if (typeof value === "string") {
    const isLocal = !/^https?:\/\//.test(value) && !value.includes("${");
    return ASSET_KEYS.has(key) && isLocal ? [value] : [];
  }
  if (Array.isArray(value)) {
    return value.flatMap((item) => assetRefs(item, key));
  }
  return value && typeof value === "object"
    ? Object.entries(value).flatMap(([k, item]) => assetRefs(item, k))
    : [];
};

const videoFolder = (file: string) => /^videos\/([^/]+)\//.exec(file)?.[1];

const videos = listVideos();
const errors = new Set<string>();
const files = new Map<string, string>();
for (const { yamlFile, id, doc, declaredId } of videos) {
  if (!doc) {
    errors.add(`${yamlFile}: YAML syntax error`);
    continue;
  }
  if (!declaredId || !/\p{Script=Han}/u.test(id)) {
    errors.add(`${yamlFile}: needs an explicit Chinese id`);
  }
  if (files.has(id)) {
    errors.add(`${yamlFile}: id "${id}" is also used by ${files.get(id)}`);
  }
  files.set(id, yamlFile);
  for (const asset of assetRefs(doc)) {
    if (!existsSync(publicPath(asset))) {
      errors.add(`${yamlFile}: missing public asset "${asset}"`);
    }
    const owner = videoFolder(asset);
    if (owner && owner !== videoFolder(yamlFile)) {
      errors.add(
        `${yamlFile}: must not depend on another video's private asset "${asset}"`,
      );
    }
  }
}

for (const error of errors) {
  console.error(`✗ ${error}`);
}
if (errors.size === 0) {
  console.log(
    `✓ ${videos.length} videos have unique ids, existing assets and no cross-video dependencies`,
  );
}
process.exit(errors.size > 0 ? 1 : 0);
