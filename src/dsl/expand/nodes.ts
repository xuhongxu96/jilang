// Expands `repeat:` and `use:` on nodes into plain nodes, recursively.

import { Fail } from "../types";
import { asMap, isMap, RawMap } from "./raw-map";
import {
  substituteInputs,
  substituteRepeatItem,
  validateRepeatItem,
} from "./references";

const INPUT_NAME = /^[A-Za-z][A-Za-z0-9_]*$/;
const MAX_REPEAT_ITEMS = 1000;
const MAX_EXPANDED_NODES = 8000;
const MAX_USE_DEPTH = 32;

interface ExpandScope {
  stack: string[]; // elements being expanded, outermost first
  insideRepeat: boolean;
}

export interface NodeExpander {
  expand: (node: unknown, path: string) => RawMap[];
  // Expanded node → where it came from, for error messages.
  provenance: WeakMap<object, string>;
}

const classList = (value: unknown): string[] => {
  if (Array.isArray(value)) {
    return value.map(String);
  }
  return typeof value === "string" ? value.split(/\s+/).filter(Boolean) : [];
};

// Use-site values win; class lists concatenate and styles shallow-merge.
const mergeUseSite = (element: RawMap, useSite: RawMap): RawMap => {
  const merged: RawMap = { ...structuredClone(element), ...useSite };
  const classes = [...classList(element.class), ...classList(useSite.class)];
  if (classes.length > 0) {
    merged.class = classes;
  }
  if (isMap(element.style) || isMap(useSite.style)) {
    merged.style = { ...asMap(element.style), ...asMap(useSite.style) };
  }
  return merged;
};

const readInputNames = (
  definition: RawMap,
  name: string,
  fail: Fail,
): string[] => {
  const names = definition.inputs;
  if (
    !Array.isArray(names) ||
    names.length === 0 ||
    !names.every((n) => typeof n === "string" && INPUT_NAME.test(n))
  ) {
    return fail(
      `elements.${name}.inputs: must be a non-empty list of unique names starting with a letter`,
    );
  }
  const duplicate = names.find((n, i) => names.indexOf(n) !== i);
  if (duplicate !== undefined) {
    fail(`elements.${name}.inputs: duplicate input "${duplicate}"`);
  }
  return names;
};

// The element's node, with a parameterized template's inputs filled in.
const instantiate = (
  definition: RawMap,
  name: string,
  useSite: RawMap,
  path: string,
  fail: Fail,
): RawMap => {
  if (!("inputs" in definition || "template" in definition)) {
    if ("inputs" in useSite) {
      fail(`${path}.inputs: element "${name}" does not declare inputs`);
    }
    return definition;
  }
  const declared = readInputNames(definition, name, fail);
  const { template } = definition;
  if (!isMap(template)) {
    return fail(`elements.${name}.template: must be a node mapping`);
  }
  const supplied = useSite.inputs;
  if (!isMap(supplied)) {
    return fail(`${path}.inputs: element "${name}" requires an inputs mapping`);
  }
  const missing = declared.filter((input) => !(input in supplied));
  if (missing.length > 0) {
    fail(
      `${path}.inputs: missing required input(s) for element "${name}": ${missing.join(", ")}`,
    );
  }
  const unknown = Object.keys(supplied).filter((k) => !declared.includes(k));
  if (unknown.length > 0) {
    fail(
      `${path}.inputs: unknown input(s) for element "${name}": ${unknown.join(", ")}`,
    );
  }
  return substituteInputs(
    template,
    supplied,
    `${path} (expanded from element "${name}")`,
    fail,
  );
};

export const createNodeExpander = (
  elements: RawMap,
  fail: Fail,
): NodeExpander => {
  const provenance = new WeakMap<object, string>();
  let nodeCount = 0;

  const expandNode = (
    node: unknown,
    path: string,
    scope: ExpandScope,
  ): RawMap[] => {
    if (!isMap(node)) {
      return fail(`${path}: node must be a mapping`);
    }
    if ("repeat" in node) {
      return expandRepeat(node, path, scope);
    }
    return "use" in node
      ? expandUse(node, path, scope)
      : [expandChildren(node, path, scope)];
  };

  const expandRepeat = (
    { repeat, ...node }: RawMap,
    path: string,
    scope: ExpandScope,
  ): RawMap[] => {
    if (scope.insideRepeat) {
      fail(`${path}.repeat: nested repeat is not supported in v1`);
    }
    if (!Array.isArray(repeat) || repeat.length === 0) {
      return fail(`${path}.repeat: must be a non-empty list`);
    }
    if (repeat.length > MAX_REPEAT_ITEMS) {
      fail(`${path}.repeat: repeat list exceeds ${MAX_REPEAT_ITEMS} items`);
    }
    if (
      repeat.length > 1 &&
      typeof node.id === "string" &&
      !/\$\{(index\}|item)/.test(node.id)
    ) {
      fail(
        `${path}.id: repeated nodes need a unique id; interpolate it (e.g. id: card-\${index})`,
      );
    }
    return repeat.flatMap((item, index) => {
      validateRepeatItem(item, `${path}.repeat[${index}]`, fail);
      const expanded = expandNode(
        substituteRepeatItem(node, item, index, path, fail),
        path,
        { ...scope, insideRepeat: true },
      );
      for (const result of expanded) {
        provenance.set(
          result,
          `${path}, repeat item ${index + 1} of ${repeat.length}`,
        );
      }
      return expanded;
    });
  };

  const expandUse = (
    node: RawMap,
    path: string,
    scope: ExpandScope,
  ): RawMap[] => {
    const { use: name, inputs, ...useSite } = node;
    if (typeof name !== "string") {
      return fail(`${path}.use: must be an element name`);
    }
    if (!(name in elements)) {
      fail(`${path}.use: unknown element "${name}"`);
    }
    if (scope.stack.includes(name)) {
      fail(
        `${path}.use: element cycle detected: ${[...scope.stack, name].join(" -> ")}`,
      );
    }
    if (scope.stack.length >= MAX_USE_DEPTH) {
      fail(`${path}.use: element expansion exceeded depth ${MAX_USE_DEPTH}`);
    }
    const definition = elements[name];
    if (!isMap(definition)) {
      return fail(`elements.${name}: must be a node mapping`);
    }
    return expandNode(
      mergeUseSite(instantiate(definition, name, node, path, fail), useSite),
      `${path} (expanded from element "${name}")`,
      { ...scope, stack: [...scope.stack, name] },
    );
  };

  const expandChildren = (
    node: RawMap,
    path: string,
    scope: ExpandScope,
  ): RawMap => {
    const expanded = structuredClone(node);
    if (expanded.children !== undefined) {
      if (!Array.isArray(expanded.children)) {
        return fail(`${path}.children: must be a list`);
      }
      expanded.children = expanded.children.flatMap((child, i) =>
        expandNode(child, `${path}.children[${i}]`, scope),
      );
    }
    nodeCount++;
    if (nodeCount > MAX_EXPANDED_NODES) {
      fail(`${path}: expanded node limit exceeded (${MAX_EXPANDED_NODES})`);
    }
    provenance.set(expanded, path);
    return expanded;
  };

  return {
    expand: (node, path) =>
      expandNode(node, path, { stack: [], insideRepeat: false }),
    provenance,
  };
};
