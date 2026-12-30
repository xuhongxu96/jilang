// `include:` files: public-relative YAML fragments that may define shared
// styles, fonts and elements. They merge left to right; the video wins.

import YAML from "yaml";
import { Fail } from "../types";
import { asMap, isMap, RawMap } from "./raw-map";

const SHARED_KEYS = ["styles", "fonts", "elements"];

export interface IncludeDoc {
  fileName: string;
  doc: RawMap;
}

export const readIncludeList = (doc: RawMap, fail: Fail): string[] => {
  const list = doc.include;
  if (list === undefined) {
    return [];
  }
  if (
    !Array.isArray(list) ||
    list.length === 0 ||
    list.some((item) => typeof item !== "string" || item.trim() === "")
  ) {
    fail("include: must be a non-empty list of file names");
  }
  for (const file of list as string[]) {
    if (
      file.startsWith("/") ||
      file.includes("://") ||
      file.split("/").includes("..")
    ) {
      fail(`include "${file}" must be public-relative`);
    }
  }
  return list as string[];
};

export const parseIncludes = (
  files: string[],
  texts: Record<string, string>,
  videoFile: string,
  fail: Fail,
): IncludeDoc[] =>
  files.map((fileName) => {
    const text = texts[fileName];
    if (text === undefined) {
      fail(
        `include "${fileName}" was not loaded — pass includeTexts when parsing ${videoFile}`,
      );
    }
    let doc: unknown;
    try {
      doc = YAML.parse(text);
    } catch (err) {
      fail(
        `include "${fileName}": YAML syntax error — ${(err as Error).message}`,
      );
    }
    if (!isMap(doc)) {
      return fail(
        `include "${fileName}": expected a YAML mapping at the top level`,
      );
    }
    for (const key of Object.keys(doc)) {
      if (!SHARED_KEYS.includes(key)) {
        fail(
          `include "${fileName}": top-level key "${key}" is not allowed (allowed: styles, fonts, elements)`,
        );
      }
    }
    return { fileName, doc };
  });

export const mergeIncludes = (
  includes: IncludeDoc[],
  videoDoc: RawMap,
): RawMap => {
  const merged: RawMap = { ...videoDoc };
  const docs = [...includes.map(({ doc }) => doc), videoDoc];
  for (const key of SHARED_KEYS) {
    if (docs.some((doc) => key in doc)) {
      merged[key] = Object.assign({}, ...docs.map((doc) => asMap(doc[key])));
    }
  }
  return merged;
};
