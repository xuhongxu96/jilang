// YAML text → validated RawSpec.
//
// Params, includes and authoring helpers are expanded first. Pass 1 then
// validates the structural envelope (schema/); pass 2 validates type-specific
// props against the component registry, with error paths like
// "scenes[3].children[1] (text): ruby has 3 entries but text has 4 characters".

import YAML from "yaml";
import { definitions, KNOWN_TYPES } from "../engine/definitions";
import { extractNodeProps } from "./envelope";
import { expandSpec } from "./expand";
import {
  mergeIncludes,
  parseIncludes,
  readIncludeList,
} from "./expand/includes";
import { isMap, RawMap } from "./expand/raw-map";
import {
  extractParamDeclarations,
  mergeParams,
  substituteParams,
} from "./params";
import { zSpec } from "./schema";
import { formatZodError } from "./schema/errors";
import { Fail, ParamMap, RawNode, RawSpec } from "./types";

const failIn =
  (fileName: string): Fail =>
  (message) => {
    throw new Error(`${fileName}: ${message}`);
  };

const parseDocument = (yamlText: string, fail: Fail): RawMap => {
  let doc: unknown;
  try {
    doc = YAML.parse(yamlText);
  } catch (err) {
    fail(`YAML syntax error — ${(err as Error).message}`);
  }
  return isMap(doc) ? doc : fail("expected a YAML mapping at the top level");
};

// The include files a video needs, so callers can load them for parseSpec.
export const listIncludes = (yamlText: string, fileName: string): string[] => {
  const fail = failIn(fileName);
  return readIncludeList(parseDocument(yamlText, fail), fail);
};

const validateNode = (
  node: RawNode,
  path: string,
  fail: Fail,
  provenance: WeakMap<object, string>,
): void => {
  const origin = provenance.get(node) ?? path;
  const def = definitions[node.type];
  if (!def) {
    fail(
      `${origin}: unknown component type "${node.type}". Available types: ${KNOWN_TYPES.join(", ")}`,
    );
  }
  const result = def.schema.safeParse(extractNodeProps(node));
  if (!result.success) {
    return fail(`${origin} (${node.type}): ${formatZodError(result.error)}`);
  }
  // Write back so schema defaults (e.g. volume: 1) land on the node.
  Object.assign(node, result.data);
  if (node.stagger !== undefined) {
    if (!def.acceptsChildren) {
      fail(`${origin}: stagger is only supported on container nodes`);
    }
    if (node.stagger < 0) {
      fail(`${origin}.stagger: must be non-negative`);
    }
  }
  if (node.children?.length && !def.acceptsChildren) {
    fail(`${origin}: <${node.type}> does not accept children`);
  }
  node.children?.forEach((child, i) =>
    validateNode(child, `${path}.children[${i}]`, fail, provenance),
  );
};

// Drops nodes whose (post-substitution) `if` is false before validating props:
// a disabled subtree is never inspected. Mutates nodes in place because
// provenance is keyed by identity.
const pruneDisabled = (nodes: RawNode[]): RawNode[] =>
  nodes.filter((node) => {
    if (node.children) {
      node.children = pruneDisabled(node.children);
    }
    return node.if !== false;
  });

export const parseSpec = (
  yamlText: string,
  fileName: string,
  userParams: ParamMap = {},
  includeTexts: Record<string, string> = {},
): RawSpec => {
  const fail = failIn(fileName);
  const doc = parseDocument(yamlText, fail);
  const includes = parseIncludes(
    readIncludeList(doc, fail),
    includeTexts,
    fileName,
    fail,
  );

  const params = mergeParams(
    extractParamDeclarations(doc, fail),
    userParams,
    fail,
  );
  const merged = mergeIncludes(
    includes.map((include) => ({
      ...include,
      doc: substituteParams(include.doc, params, (message) =>
        fail(`include "${include.fileName}": ${message}`),
      ),
    })),
    substituteParams(doc, params, fail),
  );
  const expanded = expandSpec({ ...merged, params }, fail);

  const result = zSpec.safeParse(expanded.doc);
  if (!result.success) {
    return fail(formatZodError(result.error));
  }
  const spec: RawSpec = result.data;
  spec.scenes.forEach((scene, si) => {
    scene.children = pruneDisabled(scene.children);
    scene.children.forEach((node, ni) =>
      validateNode(
        node,
        `scenes[${si}].children[${ni}]`,
        fail,
        expanded.provenance,
      ),
    );
  });
  return spec;
};
