// `${input.name}` references inside parameterized elements and `${item}`,
// `${index}`, `${item.key}` references inside repeated nodes. A string that is
// exactly one reference keeps the referenced value's type.

import { Fail } from "../types";
import { isMap, isScalar, mapStrings, RawMap } from "./raw-map";

const INPUT_REF = /\$\{input\.([A-Za-z][A-Za-z0-9_]*)\}/g;
const ITEM_REF = /\$\{(item|index|item\.[A-Za-z][A-Za-z0-9_]*)\}/g;

const exactMatch = (pattern: RegExp, text: string): string | undefined =>
  new RegExp(`^${pattern.source}$`).exec(text)?.[1];

export const substituteInputs = (
  template: RawMap,
  inputs: RawMap,
  path: string,
  fail: Fail,
): RawMap => {
  const lookup = (name: string, at: string): unknown =>
    name in inputs
      ? inputs[name]
      : fail(`${at}: template references undeclared input "${name}"`);
  return mapStrings(template, path, (text, at) => {
    const exact = exactMatch(INPUT_REF, text);
    if (exact) {
      return structuredClone(lookup(exact, at));
    }
    return text.replace(INPUT_REF, (_, name: string) => {
      const value = lookup(name, at);
      return isScalar(value)
        ? String(value)
        : fail(
            `${at}: input "${name}" must be scalar when interpolated inside a string`,
          );
    });
  }) as RawMap;
};

export const validateRepeatItem = (
  item: unknown,
  path: string,
  fail: Fail,
): void => {
  if (isScalar(item)) {
    return;
  }
  if (!isMap(item)) {
    fail(`${path}: repeat items must be scalars or flat scalar maps`);
  }
  const entries = Object.entries(item);
  if (entries.length === 0) {
    fail(`${path}: repeat item maps cannot be empty`);
  }
  for (const [key, value] of entries) {
    if (!isScalar(value)) {
      fail(`${path}.${key}: repeat item values must be scalar`);
    }
  }
};

export const substituteRepeatItem = (
  node: RawMap,
  item: unknown,
  index: number,
  path: string,
  fail: Fail,
): RawMap => {
  const lookup = (ref: string): unknown => {
    if (ref === "index") {
      return index;
    }
    if (ref === "item") {
      return isMap(item)
        ? fail(
            `${path}: "\${item}" cannot refer to a map item; use "\${item.key}"`,
          )
        : item;
    }
    const key = ref.slice("item.".length);
    if (!isMap(item)) {
      return fail(`${path}: "\${${ref}}" requires repeat items to be maps`);
    }
    return key in item
      ? item[key]
      : fail(`${path}: unknown repeat item key "${key}"`);
  };
  return mapStrings(node, path, (text) => {
    const exact = exactMatch(ITEM_REF, text);
    return exact
      ? lookup(exact)
      : text.replace(ITEM_REF, (_, ref: string) => String(lookup(ref)));
  }) as RawMap;
};
