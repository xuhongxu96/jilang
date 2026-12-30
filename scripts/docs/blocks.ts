// The parts of docs/*.md that come from the code, by block name.

import { ENVELOPE_KEYS } from "../../src/dsl/envelope";
import { definitions, KNOWN_TYPES } from "../../src/engine/definitions";
import { SUPPORTED_GOOGLE_FONTS } from "../../src/engine/fonts";
import {
  INHERITED_KEYS,
  POSITION_KEYWORDS,
  SHADOWS,
} from "../../src/engine/styles";
import { PRESETS } from "../../src/engine/animations";
import {
  componentDocs,
  componentKeyDocs,
  envelopeKeyDocs,
  presetDocs,
  styleKeyDocs,
} from "./content";
import { codeBlock, inlineCode, table } from "./markdown";
import { propRowsOf } from "./prop-rows";
import { assertSameKeys } from "./same-keys";

assertSameKeys(
  "envelopeKeyDocs",
  [...ENVELOPE_KEYS],
  Object.keys(envelopeKeyDocs),
);
assertSameKeys("presetDocs", Object.keys(PRESETS), Object.keys(presetDocs));
assertSameKeys("componentDocs", KNOWN_TYPES, Object.keys(componentDocs));
for (const type of KNOWN_TYPES) {
  assertSameKeys(
    `componentDocs.${type}.props`,
    propRowsOf(type).map((r) => r.name),
    Object.keys(componentDocs[type].props),
  );
}

const kindOf = (type: string) =>
  definitions[type].acceptsChildren ? "container" : "leaf";

const propsTable = (type: string): string => {
  const rows = propRowsOf(type);
  if (rows.length === 0) {
    return "No props: its look comes from default styles and the style cascade.";
  }
  return table(
    ["Prop", "Type", "Required", "Default", "Description"],
    rows.map((r) => [
      inlineCode(r.name),
      inlineCode(r.type) + (r.constraints ? ` (${r.constraints})` : ""),
      r.required ? "yes" : "no",
      r.def === undefined ? "—" : inlineCode(JSON.stringify(r.def)),
      componentDocs[type].props[r.name],
    ]),
  );
};

const defaultStyles = (type: string): string[] => {
  const defaults = Object.entries(definitions[type].defaults);
  return defaults.length === 0
    ? []
    : [
        "Default styles:",
        codeBlock(defaults.map(([k, v]) => `${k}: ${v}`).join("\n")),
      ];
};

const componentSection = (type: string): string =>
  [
    `## ${type}`,
    `*${kindOf(type) === "container" ? "Container, accepts children." : "Leaf, no children."}*`,
    componentDocs[type].body,
    propsTable(type),
    ...defaultStyles(type),
    "Example:",
    codeBlock(componentDocs[type].example),
  ].join("\n\n");

export const blocks: Record<string, () => string> = {
  "component-list": () =>
    table(
      ["Type", "Kind", "Summary"],
      KNOWN_TYPES.map((t) => [
        `[${inlineCode(t)}](#${t})`,
        kindOf(t),
        componentDocs[t].summary,
      ]),
    ),
  components: () => KNOWN_TYPES.map(componentSection).join("\n\n"),
  "envelope-keys": () =>
    table(
      ["Key", "Meaning"],
      [...ENVELOPE_KEYS].map((k) => [inlineCode(k), envelopeKeyDocs[k]]),
    ),
  presets: () =>
    table(
      ["Preset", "Kind", "Duration", "Easing", "Direction", "Effect"],
      Object.entries(PRESETS).map(([name, def]) => [
        inlineCode(name),
        def.kind,
        `${def.defaultDuration}s`,
        def.defaultEasing,
        def.defaultDirection,
        presetDocs[name],
      ]),
    ),
  "inherited-keys": () => INHERITED_KEYS.map(inlineCode).join(" "),
  "style-keys": () =>
    table(
      ["Key", "Maps to", "Notes"],
      styleKeyDocs.map((r) => [inlineCode(r.key), inlineCode(r.maps), r.notes]),
    ),
  shadows: () =>
    table(
      ["Name", "CSS"],
      Object.entries(SHADOWS).map(([name, css]) => [
        inlineCode(name),
        inlineCode(css),
      ]),
    ),
  positions: () =>
    table(
      ["Keyword", "Anchors", "Transform"],
      Object.entries(POSITION_KEYWORDS).map(([name, { anchors, transform }]) => [
        inlineCode(name),
        Object.entries(anchors)
          .map(([k, v]) => inlineCode(`${k}: ${v}`))
          .join(" "),
        transform ? inlineCode(transform) : "—",
      ]),
    ),
  "component-keys": () =>
    table(
      ["Key", "Meaning"],
      componentKeyDocs.map((r) => [inlineCode(r.key), r.notes]),
    ),
  "google-fonts": () => SUPPORTED_GOOGLE_FONTS.map(inlineCode).join(", "),
};
