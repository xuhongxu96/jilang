import React from "react";
import { ResolvedNode } from "../dsl/types";

// Every registered component receives the resolved node (for its
// type-specific props), the final style (cascade + animation decorations,
// already merged) and its pre-rendered children.
export interface NodeComponentProps {
  node: ResolvedNode;
  style: React.CSSProperties;
  children?: React.ReactNode;
}
