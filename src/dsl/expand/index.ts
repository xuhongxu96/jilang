// Authoring expansion, before validation: decorations, `repeat:` and `use:`
// become ordinary nodes and the authoring-only keys disappear, so the zod
// schema can stay strict.

import { Fail } from "../types";
import { createDecorationSelector } from "./decorations";
import { createNodeExpander } from "./nodes";
import { asMap, isMap, RawMap } from "./raw-map";

export interface ExpandResult {
  doc: RawMap;
  provenance: WeakMap<object, string>;
}

export const expandSpec = (source: RawMap, fail: Fail): ExpandResult => {
  const { include, elements, decorations, ...doc } = source;
  const { expand, provenance } = createNodeExpander(asMap(elements), fail);
  const selectDecorations = createDecorationSelector(decorations, fail);

  if (Array.isArray(doc.scenes)) {
    doc.scenes = doc.scenes.map((scene: unknown, si) => {
      if (!isMap(scene)) {
        return scene; // reported by the schema
      }
      const { decorations: selection, ...rest } = scene;
      const path = `scenes[${si}]`;
      const children = [
        ...selectDecorations(selection, `${path}.decorations`),
        ...(Array.isArray(scene.children) ? scene.children : []),
      ];
      return {
        ...rest,
        children: children.flatMap((child, i) =>
          expand(child, `${path}.children[${i}]`),
        ),
      };
    });
  }
  return { doc, provenance };
};
