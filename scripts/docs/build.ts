// Fills the generated blocks of the language reference in docs/.
//   npm run docs                update the blocks
//   npm run docs:check          fail when a block is out of date
//
// The prose in docs/*.md is written by hand. Tables that mirror the code sit
// between <!-- generated: name --> and <!-- /generated -->; blocks.ts renders
// them, and fails when a documented name no longer matches the code.

import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { blocks } from "./blocks";

const DOCS_DIR = "docs";
const BLOCK = /(<!-- generated: ([\w-]+) -->\n)[\s\S]*?(<!-- \/generated -->)/g;

const used = new Set<string>();

const fill = (file: string, text: string): string =>
  text.replace(BLOCK, (_, open: string, name: string, close: string) => {
    const render = blocks[name];
    if (!render) {
      throw new Error(
        `${file}: unknown generated block "${name}" — known: ${Object.keys(blocks).join(", ")}`,
      );
    }
    used.add(name);
    return `${open}\n${render()}\n\n${close}`;
  });

const stale: string[] = [];
for (const name of readdirSync(DOCS_DIR).filter((f) => f.endsWith(".md"))) {
  const file = path.join(DOCS_DIR, name);
  const before = readFileSync(file, "utf8");
  const after = fill(file, before);
  if (after !== before) {
    stale.push(file);
    if (!process.argv.includes("--check")) {
      writeFileSync(file, after);
    }
  }
}

const unused = Object.keys(blocks).filter((name) => !used.has(name));
if (unused.length > 0) {
  throw new Error(`no page in ${DOCS_DIR}/ shows: ${unused.join(", ")}`);
}

if (process.argv.includes("--check")) {
  for (const file of stale) {
    console.error(`✗ ${file} is out of date — run npm run docs`);
  }
  process.exit(stale.length > 0 ? 1 : 0);
}
console.log(`[docs] updated ${stale.length} files in ${DOCS_DIR}/`);
