// Prop tables read live from the components' zod schemas.

import { z } from "zod";
import { definitions } from "../../src/engine/definitions";

interface JsonSchema {
  type?: string;
  properties?: Record<string, JsonSchema>;
  required?: string[];
  items?: JsonSchema;
  enum?: unknown[];
  default?: unknown;
  minimum?: number;
  maximum?: number;
  exclusiveMinimum?: number;
  minLength?: number;
}

const typeLabel = (js: JsonSchema): string => {
  if (js.enum) {
    return js.enum.map((v) => String(v)).join(" | ");
  }
  if (js.type === "array") {
    return `${js.items ? typeLabel(js.items) : "any"}[]`;
  }
  if (js.type === "integer") {
    return "int";
  }
  return js.type ?? "any";
};

const constraintLabel = (js: JsonSchema): string => {
  const parts: string[] = [];
  if (js.minLength !== undefined && js.minLength > 0) {
    parts.push("non-empty");
  }
  if (js.exclusiveMinimum !== undefined) {
    parts.push(`> ${js.exclusiveMinimum}`);
  }
  const max =
    js.maximum !== undefined && js.maximum < Number.MAX_SAFE_INTEGER
      ? js.maximum
      : undefined;
  if (js.minimum !== undefined && max !== undefined) {
    parts.push(`${js.minimum}–${max}`);
  } else if (js.minimum !== undefined) {
    parts.push(`≥ ${js.minimum}`);
  } else if (max !== undefined) {
    parts.push(`≤ ${max}`);
  }
  return parts.join(", ");
};

interface PropRow {
  name: string;
  type: string;
  required: boolean;
  def?: unknown;
  constraints: string;
}

export const propRowsOf = (type: string): PropRow[] => {
  const js = z.toJSONSchema(definitions[type].schema, {
    io: "input",
    unrepresentable: "any",
  }) as JsonSchema;
  if (!js.properties) {
    return [];
  }
  return Object.entries(js.properties).map(([name, prop]) => ({
    name,
    type: typeLabel(prop),
    required: js.required?.includes(name) ?? false,
    def: prop.default,
    constraints: constraintLabel(prop),
  }));
};
