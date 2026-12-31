// Keys every node shares. Anything else on a node is a type-specific prop,
// validated against the component registry.

import { RawNode } from "./types";

export const ENVELOPE_KEYS = new Set([
  "type",
  "id",
  "chapter",
  "if",
  "class",
  "style",
  "at",
  "until",
  "animate",
  "stagger",
  "children",
]);

export const extractNodeProps = (node: RawNode): Record<string, unknown> =>
  Object.fromEntries(
    Object.entries(node).filter(([key]) => !ENVELOPE_KEYS.has(key)),
  );
