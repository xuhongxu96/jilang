// Stops Remotion from writing its hardcoded `comment=Made with Remotion <ver>`
// container tag. There is no option for it, so the installed renderer is
// patched; running from postinstall re-applies it after every install, and it
// covers every render path (Studio, CLI and API).
//
// Idempotent, and never fails an install: text that is neither original nor
// patched (e.g. after a Remotion upgrade) only warns.

import { existsSync, readFileSync, writeFileSync } from "node:fs";

const DIST = "node_modules/@remotion/renderer/dist";
const MADE_WITH = "`comment=Made with Remotion ${version_1.VERSION}`";

const PATCHES = [
  {
    file: "make-metadata-args.js",
    before:
      "    const newMetadata = {\n        comment: defaultComment,\n    };",
    after: "    const newMetadata = {};",
  },
  {
    file: "make-metadata-args.js",
    before:
      "            newMetadata[lowercaseKey] = `${defaultComment}; ${metadata[key]}`;",
    after: "            newMetadata[lowercaseKey] = metadata[key];",
  },
  // Intermediate chunk muxes: blank the value, keep the expression's shape.
  { file: "combine-audio.js", before: MADE_WITH, after: "`comment=`" },
  { file: "combine-video-streams.js", before: MADE_WITH, after: "`comment=`" },
];

for (const { file, before, after } of PATCHES) {
  const target = `${DIST}/${file}`;
  const source = existsSync(target) ? readFileSync(target, "utf8") : "";
  if (source.includes(before)) {
    writeFileSync(target, source.replaceAll(before, after));
    console.log(`[patch-remotion] removed the "Made with" comment in ${file}`);
  } else if (!source.includes(after)) {
    console.warn(
      `[patch-remotion] ${file}: target text not found (Remotion changed?)`,
    );
  }
}
