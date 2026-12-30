import React from "react";
import { NodeComponentProps } from "./component-props";

// All flow containers (box, row, column, card, banner) are the same div —
// their differences live entirely in the registry's default styles, so the
// DSL stays data-driven and nothing is hardcoded per use case.
export const ContainerNode: React.FC<NodeComponentProps> = ({
  style,
  children,
}) => {
  return <div style={style}>{children}</div>;
};

// Grid lays children out in `columns` equal columns, row by row in document
// order. An explicit gridTemplateColumns style still wins (spread last).
export const GridNode: React.FC<NodeComponentProps> = ({
  node,
  style,
  children,
}) => {
  return (
    <div
      style={{
        gridTemplateColumns: `repeat(${node.props.columns as number}, 1fr)`,
        ...style,
      }}
    >
      {children}
    </div>
  );
};

// Stack layers its children on top of each other (grid cell 1/1).
export const StackNode: React.FC<NodeComponentProps> = ({
  style,
  children,
}) => {
  return (
    <div style={{ display: "grid", placeItems: "center", ...style }}>
      {React.Children.map(children, (child) => (
        <div style={{ gridArea: "1 / 1" }}>{child}</div>
      ))}
    </div>
  );
};
