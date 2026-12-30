// Composite pattern: a single recursive renderer turns any resolved node
// tree into Remotion elements. Containers receive their children rendered
// through the same component; lookup goes through the registry.

import React from "react";
import { Sequence } from "remotion";
import { ResolvedNode } from "../dsl/types";
import { AnimatedWrapper } from "./AnimatedWrapper";
import { components } from "./registry";

export const RenderNode: React.FC<{ node: ResolvedNode }> = ({ node }) => {
  const Component = components[node.type];
  if (!Component) {
    // parse.ts guarantees this never happens; guard for safety.
    throw new Error(`Unknown component type "${node.type}"`);
  }
  return (
    <Sequence
      from={node.from}
      durationInFrames={node.durationInFrames}
      layout="none"
      name={`<${node.type}>`}
    >
      <AnimatedWrapper animations={node.animations} css={node.css}>
        {(style) => (
          <Component node={node} style={style}>
            {node.children.map((child) => (
              <RenderNode key={child.key} node={child} />
            ))}
          </Component>
        )}
      </AnimatedWrapper>
    </Sequence>
  );
};
