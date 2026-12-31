// Style system: CSS-like classes with `extends` chains, an explicit
// inheritance whitelist that the resolver threads down the node tree, and a
// translation from friendly DSL keys to CSS properties. Everything here
// is pure.

import { StyleClassRaw, StyleMap, StyleValue } from "../dsl/types";
import styleKeys from "./style-keys.json";

// The CSS properties that native/core/src/style/ draws.
const CSS_KEYS = new Set(styleKeys);

// Friendly keys that flow from parents to children (CSS-inheritance-like,
// but resolved explicitly so each node's flat `css` is self-contained).
export const INHERITED_KEYS: readonly string[] = [
  "font",
  "fontFamily",
  "fontSize",
  "color",
  "weight",
  "fontWeight",
  "lineHeight",
  "letterSpacing",
  "align",
  "textAlign",
  "case",
  "textTransform",
  "rubySize",
  "rubyColor",
  "rubyGap",
  "rubyFont",
  "highlightColor",
  "highlightWeight",
];

// Keys that are not CSS: they are plucked out of the flat style and handed
// to the component as props (e.g. <Text> reads rubySize, the caption page
// reads highlightColor/fitWidth). `rubyFont` is also plucked, but it carries a
// font alias so it is resolved explicitly in toCSS (see below) rather than here.
const COMPONENT_KEYS = new Set([
  "rubySize",
  "rubyColor",
  "rubyGap",
  "highlightColor",
  "highlightWeight",
  // When set (truthy), karaoke highlights only the character currently being
  // spoken (a moving spotlight) instead of the cumulative spoken-so-far fill —
  // so the base colour returns after each char passes.
  "karaokeSpotlight",
  // Replaces karaoke fill highlighting with a timestamp-driven per-character
  // vertical wave. Height is px; duration is milliseconds per character.
  "karaokeWave",
  "karaokeWaveRainbow",
  "karaokeWaveHeight",
  "karaokeWaveDurationMs",
  "fitWidth",
  // Bilingual caption keys (read by CaptionPage): keyword accent colour shared
  // by the hanzi + its translation, and the translation line's own styling.
  "accentColor",
  "translationColor",
  "translationSize",
  "translationWeight",
  "translationGap",
  // Caption pages: entrance style ("pop" = the default spring pop-up,
  // "fade" = a short opacity fade for calm long-form subtitles) and padding
  // inside the text block, so a `background` reads as a pill behind the line.
  "captionEntrance",
  "textPadding",
]);

export const SHADOWS: Record<string, string> = {
  soft: "0 12px 40px rgba(0, 0, 0, 0.18)",
  medium: "0 10px 28px rgba(0, 0, 0, 0.30)",
  hard: "0 10px 0 rgba(0, 0, 0, 0.22)",
  none: "none",
};

// A shorthand replaces what came before it, down to its longhands: a class
// may set `paddingTop` and a node `padding`.
const LONGHANDS: Record<string, RegExp> = {
  padding: /^padding[A-Z]/,
  margin: /^margin[A-Z]/,
  inset: /^(inset[A-Z]\w*|top|right|bottom|left)$/,
  gap: /^(rowGap|columnGap)$/,
  border: /^border(Top|Right|Bottom|Left)?(Width|Style|Color)?$/,
  borderRadius: /^border\w+Radius$/,
  radius: /^border\w+Radius$/,
  background: /^background[A-Z]/,
  outline: /^outline(Width|Style|Color)$/,
  flex: /^flex(Grow|Shrink|Basis)$/,
  flexFlow: /^flex(Direction|Wrap)$/,
  overflow: /^overflow[XY]$/,
  placeItems: /^(align|justify)Items$/,
  placeSelf: /^(align|justify)Self$/,
  placeContent: /^(align|justify)Content$/,
  gridArea: /^grid(Row|Column)/,
  textDecoration: /^textDecoration[A-Z]/,
};

const override = (target: StyleMap, source: StyleMap): StyleMap => {
  for (const key of Object.keys(source)) {
    const longhands = LONGHANDS[key];
    for (const earlier of longhands ? Object.keys(target) : []) {
      if (earlier !== key && longhands.test(earlier)) {
        delete target[earlier];
      }
    }
  }
  return Object.assign(target, source);
};

export const mergeStyles = (...maps: (StyleMap | undefined)[]): StyleMap => {
  const out: StyleMap = {};
  for (const map of maps) {
    if (map) {
      override(out, map);
    }
  }
  return out;
};

export const pickInherited = (style: StyleMap): StyleMap => {
  const out: StyleMap = {};
  for (const key of INHERITED_KEYS) {
    if (style[key] !== undefined) {
      out[key] = style[key];
    }
  }
  return out;
};

// Flattens every class through its `extends` chain (depth-first, later
// entries win), with cycle detection and friendly errors.
export const flattenClasses = (
  classes: Record<string, StyleClassRaw>,
  fail: (message: string) => never,
): Record<string, StyleMap> => {
  const flat: Record<string, StyleMap> = {};
  const visiting = new Set<string>();

  // `chain` holds the extends path leading up to (not including) `name`.
  const visit = (name: string, chain: string[]): StyleMap => {
    const cached = flat[name];
    if (cached) {
      return cached;
    }
    const cls = classes[name];
    if (!cls) {
      fail(
        `style class "${name}" not found (referenced from ${chain.join(" → ")}); available: ${Object.keys(classes).sort().join(", ") || "(none)"}`,
      );
    }
    if (visiting.has(name)) {
      fail(
        `circular "extends" between style classes: ${[...chain, name].join(" → ")}`,
      );
    }
    visiting.add(name);
    const merged: StyleMap = {};
    for (const parent of cls.extends) {
      override(merged, visit(parent, [...chain, name]));
    }
    visiting.delete(name);
    override(merged, cls.props);
    flat[name] = merged;
    return merged;
  };

  for (const name of Object.keys(classes)) {
    visit(name, []);
  }
  return flat;
};

// Merge a `class:` list (left → right, later wins).
export const styleFromClassList = (
  classList: string[] | undefined,
  flat: Record<string, StyleMap>,
  fail: (message: string) => never,
): StyleMap => {
  const out: StyleMap = {};
  for (const name of classList ?? []) {
    const cls = flat[name];
    if (!cls) {
      fail(
        `unknown style class "${name}"; available: ${Object.keys(flat).sort().join(", ") || "(none)"}`,
      );
    }
    override(out, cls);
  }
  return out;
};

// "48 64" → "48px 64px"; numbers pass through as they are.
const pxify = (value: StyleValue): StyleValue => {
  if (typeof value === "number") {
    return value;
  }
  return value
    .split(/\s+/)
    .map((tok) => (/^-?\d+(\.\d+)?$/.test(tok) ? `${tok}px` : tok))
    .join(" ");
};

export interface CssResult {
  css: StyleMap;
  componentProps: Record<string, StyleValue>;
}

// Keyword placements for `position:`. Each expands to absolute positioning;
// anchors only fill in when the style does not set them explicitly, so
// `position: top-left` + `top: -22, left: -22` composes naturally.
export const POSITION_KEYWORDS: Record<
  string,
  { anchors: StyleMap; transform?: string }
> = {
  center: {
    anchors: { top: "50%", left: "50%" },
    transform: "translate(-50%, -50%)",
  },
  top: { anchors: { top: 0, left: "50%" }, transform: "translateX(-50%)" },
  bottom: {
    anchors: { bottom: 0, left: "50%" },
    transform: "translateX(-50%)",
  },
  left: { anchors: { left: 0, top: "50%" }, transform: "translateY(-50%)" },
  right: { anchors: { right: 0, top: "50%" }, transform: "translateY(-50%)" },
  "top-left": { anchors: { top: 0, left: 0 } },
  "top-right": { anchors: { top: 0, right: 0 } },
  "bottom-left": { anchors: { bottom: 0, left: 0 } },
  "bottom-right": { anchors: { bottom: 0, right: 0 } },
};

const CSS_POSITIONS = new Set([
  "static",
  "relative",
  "absolute",
  "fixed",
  "sticky",
]);

// Maps friendly DSL keys to CSS; the camelCase CSS properties in
// style-keys.json pass through unchanged.
export const toCSS = (
  style: StyleMap,
  resolveFontAlias: (alias: string) => string,
  fail: (message: string) => never,
): CssResult => {
  const css: StyleMap = {};
  const componentProps: Record<string, StyleValue> = {};
  let position: StyleValue | undefined;

  for (const [key, value] of Object.entries(style)) {
    if (key === "rubyFont") {
      // A font alias for the ruby (pinyin) annotations — resolve it like `font`
      // but hand it to the component as a prop rather than onto the node's CSS.
      componentProps.rubyFont = resolveFontAlias(String(value));
      continue;
    }
    if (COMPONENT_KEYS.has(key)) {
      componentProps[key] = value;
      continue;
    }
    switch (key) {
      case "font":
        css.fontFamily = resolveFontAlias(String(value));
        break;
      case "weight":
        css.fontWeight = value;
        break;
      case "align":
        css.textAlign = value;
        break;
      case "case":
        css.textTransform = value;
        break;
      case "radius":
        css.borderRadius = value;
        break;
      case "fit":
        css.objectFit = value;
        break;
      case "padding":
      case "margin":
      case "gap":
      case "top":
      case "right":
      case "bottom":
      case "left":
      case "inset":
        css[key] = pxify(value);
        break;
      case "shadow":
        css.boxShadow = SHADOWS[String(value)] ?? value;
        break;
      case "stroke":
        css.WebkitTextStroke = pxify(String(value));
        css.paintOrder = "stroke";
        break;
      case "position":
        // Applied after the loop so explicit anchor keys always win,
        // regardless of the order they appear in the style map.
        position = value;
        break;
      default:
        if (!CSS_KEYS.has(key) && !key.startsWith("--")) {
          fail(
            `unknown style key "${key}"; docs/styles.md lists the supported ones`,
          );
        }
        css[key] = value;
    }
  }

  if (position !== undefined) {
    const keyword = POSITION_KEYWORDS[String(position)];
    if (keyword) {
      css.position = "absolute";
      for (const [anchor, anchorValue] of Object.entries(keyword.anchors)) {
        if (css[anchor] === undefined) {
          css[anchor] = anchorValue;
        }
      }
      if (keyword.transform) {
        css.transform =
          css.transform === undefined
            ? keyword.transform
            : `${keyword.transform} ${css.transform}`;
      }
    } else if (CSS_POSITIONS.has(String(position))) {
      css.position = position;
    } else {
      fail(
        `unknown position "${position}"; use one of ${Object.keys(POSITION_KEYWORDS).sort().join(", ")} or a CSS position value`,
      );
    }
  }

  return { css, componentProps };
};
