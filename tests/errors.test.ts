// Malformed videos must fail with a message that names the YAML path and the
// fix. Each file in tests/errors/ lists cases for one part of the language.

import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { describe, it } from "node:test";
import YAML from "yaml";
import { InlineVideo, resolveInline } from "./helpers";

interface ErrorCase extends InlineVideo {
  name: string;
  error: string;
}

const DIR = "tests/errors";

for (const file of readdirSync(DIR).sort()) {
  const cases: ErrorCase[] = YAML.parse(
    readFileSync(path.join(DIR, file), "utf8"),
  );
  describe(`errors: ${path.parse(file).name}`, () => {
    for (const { name, error, ...input } of cases) {
      it(name, () => assert.rejects(resolveInline(input), { message: error }));
    }
  });
}
