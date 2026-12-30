// `decorations:` — named groups of background nodes. A scene gets every group
// unless it selects some (`decorations: name` / `[a, b]`) or opts out (false).

import { Fail } from "../types";
import { isMap, RawMap } from "./raw-map";

export type DecorationSelector = (selection: unknown, path: string) => RawMap[];

export const createDecorationSelector = (
  decorations: unknown,
  fail: Fail,
): DecorationSelector => {
  if (decorations !== undefined && !isMap(decorations)) {
    fail(
      `decorations: must be a map of named groups, e.g. decorations: { ambient: [ { use: cloud } ] }${
        Array.isArray(decorations)
          ? " — the flat list form is no longer supported"
          : ""
      }`,
    );
  }
  const groups = new Map<string, RawMap[]>();
  for (const [name, nodes] of Object.entries(decorations ?? {})) {
    if (!Array.isArray(nodes) || nodes.length === 0 || !nodes.every(isMap)) {
      fail(`decorations.${name}: must be a non-empty list of node mappings`);
    }
    groups.set(name, nodes as RawMap[]);
  }

  const selectNames = (selection: unknown, path: string): string[] => {
    if (selection === undefined || selection === true) {
      return [...groups.keys()];
    }
    if (selection === false) {
      return [];
    }
    const names = typeof selection === "string" ? [selection] : selection;
    if (!Array.isArray(names) || names.some((n) => typeof n !== "string")) {
      return fail(`${path}: use a group name, a list of group names, or false`);
    }
    names.forEach((name: string, i) => {
      if (!groups.has(name)) {
        const hint =
          groups.size > 0
            ? ` (available: ${[...groups.keys()].join(", ")})`
            : " — no decoration groups are defined";
        fail(`${path}: unknown decoration group "${name}"${hint}`);
      }
      if (names.indexOf(name) !== i) {
        fail(`${path}: duplicate decoration group "${name}"`);
      }
    });
    return names;
  };

  return (selection, path) =>
    selectNames(selection, path).flatMap((name) => groups.get(name) ?? []);
};
