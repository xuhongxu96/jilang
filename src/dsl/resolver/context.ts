// Shared state of one resolveVideo() run: error reporting, unit conversion
// and the style/font lookups every stage needs. Stages take this context plus
// their own inputs, so none of them depends on another stage's internals.

import {
  flattenClasses,
  styleFromClassList,
  toCSS,
  CssResult,
} from "../../engine/styles";
import { resolveFontSpecs } from "../../engine/fonts";
import { Fail, RawSpec, ResolvedFont, StyleMap } from "../types";

export interface ResolveContext {
  spec: RawSpec;
  fileName: string;
  fonts: ResolvedFont[];
  warnings: string[];
  // Explicitly typed so TypeScript treats `ctx.fail()` as a control-flow end.
  fail: Fail;
  warn: (message: string) => void;
  // Estimated-width problems: an error, or a warning with strictLayout: false.
  layoutIssue: (message: string) => void;
  toFrames: (seconds: number) => number;
  classStyle: (classes: string[] | undefined, path: string) => StyleMap;
  css: (style: StyleMap, path: string) => CssResult;
}

export const createContext = (
  spec: RawSpec,
  fileName: string,
): ResolveContext => {
  const warnings: string[] = [];
  const fail: Fail = (message) => {
    throw new Error(`${fileName}: ${message}`);
  };
  const warn = (message: string) => {
    warnings.push(message);
  };
  const { fonts, familyByAlias } = resolveFontSpecs(spec.fonts, fail);
  const flatClasses = flattenClasses(spec.styles, fail);
  const failAt =
    (path: string): Fail =>
    (message) =>
      fail(`${path}: ${message}`);

  return {
    spec,
    fileName,
    fonts,
    warnings,
    fail,
    warn,
    layoutIssue: spec.strictLayout ? fail : warn,
    toFrames: (seconds) => Math.round(seconds * spec.fps),
    classStyle: (classes, path) =>
      styleFromClassList(classes, flatClasses, failAt(path)),
    css: (style, path) =>
      toCSS(style, (alias) => familyByAlias[alias] ?? alias, failAt(path)),
  };
};
