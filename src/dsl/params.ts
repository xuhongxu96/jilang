// Video parameters: a YAML declares tunable values in its top-level
// `params:` block; the rest of the document references them as "${name}".
// Substitution happens before zod validation, so a string that is *exactly*
// "${name}" is replaced by the typed value (numbers stay numbers, booleans
// stay booleans — that is what makes `fontSize: "${captionSize}"` and
// `if: "${showGlosses}"` work), while embedded references interpolate as
// strings. Everything here is pure and runs both in calculateMetadata and
// in the Node test scripts.

import { mapStrings } from "./expand/raw-map";
import { Fail, ParamMap, ParamValue } from "./types";

const NAME_RE = /^[A-Za-z][A-Za-z0-9_]*$/;
const REF_NAME = "[A-Za-z][A-Za-z0-9_]*(?:\\.[A-Za-z][A-Za-z0-9_]*)?";
const EXACT_REF_RE = new RegExp(`^\\$\\{(${REF_NAME})\\}$`);
const INLINE_REF_RE = new RegExp(`\\$\\{(${REF_NAME})\\}`, "g");
const RESERVED_EXPANSION_PARAMS = new Set(["item", "index", "input"]);

// Reads the raw (pre-zod) document's `params:` block.
export const extractParamDeclarations = (
  doc: Record<string, unknown>,
  fail: Fail,
): ParamMap => {
  const raw = doc.params;
  if (raw === undefined) {
    return {};
  }
  if (raw === null || typeof raw !== "object" || Array.isArray(raw)) {
    fail("params: must be a mapping of name → default value");
  }
  const declared: ParamMap = {};
  for (const [name, value] of Object.entries(raw)) {
    if (!NAME_RE.test(name)) {
      fail(
        `params: invalid name "${name}" — names must start with a letter and contain only letters, digits and _`,
      );
    }
    if (RESERVED_EXPANSION_PARAMS.has(name)) {
      fail(
        `params: "${name}" is reserved for authoring expansion and cannot be declared`,
      );
    }
    const kind = typeof value;
    if (kind !== "string" && kind !== "number" && kind !== "boolean") {
      fail(
        `params.${name}: default must be a string, number or boolean (got ${Array.isArray(value) ? "array" : kind})`,
      );
    }
    declared[name] = value as ParamValue;
  }
  return declared;
};

// Values passed on the command line (--props) merged over the declared
// defaults, with friendly errors for unknown names and wrong types.
export const mergeParams = (
  declared: ParamMap,
  user: ParamMap,
  fail: Fail,
): ParamMap => {
  const names = Object.keys(declared);
  for (const [name, value] of Object.entries(user)) {
    if (!(name in declared)) {
      fail(
        `params: "${name}" is not declared in the YAML (declared: ${names.join(", ") || "none"})`,
      );
    }
    if (typeof value !== typeof declared[name]) {
      fail(
        `params.${name}: expected a ${typeof declared[name]} (default ${JSON.stringify(declared[name])}), got ${typeof value} ${JSON.stringify(value)}`,
      );
    }
  }
  return { ...declared, ...user };
};

// Replaces ${name} references throughout the document (the `params` block
// itself is skipped). Returns a new document; the input is not mutated.
export const substituteParams = (
  doc: Record<string, unknown>,
  params: ParamMap,
  fail: Fail,
): Record<string, unknown> => {
  const lookup = (name: string, path: string): ParamValue => {
    const root = name.split(".")[0];
    if (RESERVED_EXPANSION_PARAMS.has(root)) {
      return `\${${name}}`;
    }
    if (!(name in params)) {
      fail(
        `${path}: unknown param "\${${name}}" — declared params: ${Object.keys(params).join(", ") || "(none)"}`,
      );
    }
    return params[name];
  };

  const substituteString = (value: string, path: string): unknown => {
    const exact = EXACT_REF_RE.exec(value);
    if (exact) {
      return lookup(exact[1], path);
    }
    return value.replace(INLINE_REF_RE, (_, name: string) =>
      String(lookup(name, path)),
    );
  };

  return Object.fromEntries(
    Object.entries(doc).map(([key, value]) => [
      key,
      key === "params" ? value : mapStrings(value, key, substituteString),
    ]),
  );
};
