import React, { useId } from "react";
import { useCurrentFrame, useVideoConfig } from "remotion";
import { MorphKeyframe } from "../../dsl/types";
import { drawProgress } from "../../engine/AnimatedWrapper";
import { curveToPath, parseCurve } from "../../engine/curves";
import { keyframeValue } from "../../engine/keyframes";
import { NodeComponentProps } from "../component-props";
import { PencilStroke } from "./PencilStroke";
import {
  ANNOTATION_VIEW_BOX,
  annotationPath,
  drawStyle,
  fitAnnotation,
  splitSubpaths,
} from "./shape-paths";

interface ShapeProps {
  shape: string;
  thickness: number;
  direction: string;
  d?: string;
  viewBox?: string;
  dash?: string;
  brush?: string;
  morphKeyframes?: MorphKeyframe[];
}

// Hand-drawn annotations and free paths. `drawOn` reveals the stroke, `morph`
// bends it, and `brush: pencil` swaps the vector stroke for a graphite one.
export const ShapeNode: React.FC<NodeComponentProps> = ({ node, style }) => {
  const maskId = useId().replace(/:/g, "");
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const props = node.props as unknown as ShapeProps;
  const { thickness, dash } = props;
  const { width, height } = style;
  const fitted =
    !props.d && typeof width === "number" && typeof height === "number";
  const viewBox = fitted
    ? `0 0 ${width} ${height}`
    : (props.viewBox ?? ANNOTATION_VIEW_BOX);
  const color = style.color ?? "currentColor";
  const morphed =
    props.morphKeyframes && keyframeValue(props.morphKeyframes, frame, fps);

  if (props.brush === "pencil") {
    // The schema guarantees that a pencil path is a single cubic stroke.
    const curve = morphed ?? parseCurve(props.d ?? "") ?? [];
    return (
      <PencilStroke
        curve={curve}
        draw={drawProgress(style)}
        thickness={thickness}
        color={color}
        viewBox={viewBox}
        style={style}
      />
    );
  }

  const annotation = () => {
    const path = annotationPath(props.shape, props.direction);
    return fitted ? fitAnnotation(path, width, height) : path;
  };
  const d = morphed ? curveToPath(morphed) : (props.d ?? annotation());
  const stroke = {
    fill: "none",
    strokeWidth: thickness,
    strokeLinecap: "round" as const,
    strokeLinejoin: "round" as const,
    vectorEffect: "non-scaling-stroke" as const,
  };
  const drawnPaths = (overrides: React.SVGProps<SVGPathElement>) =>
    splitSubpaths(d).map((subpath, i, all) => (
      <path
        key={i}
        d={subpath}
        pathLength={1}
        {...stroke}
        {...overrides}
        style={drawStyle(i, all.length)}
      />
    ));

  return (
    <svg
      viewBox={viewBox}
      preserveAspectRatio="none"
      style={{ overflow: "visible", ...style }}
    >
      {dash ? (
        // The dash pattern occupies strokeDasharray, so a mask does the reveal.
        <>
          <mask id={maskId} maskUnits="userSpaceOnUse">
            {drawnPaths({ stroke: "white", strokeWidth: thickness * 3 })}
          </mask>
          <path
            d={d}
            stroke={color}
            {...stroke}
            strokeDasharray={dash}
            mask={`url(#${maskId})`}
          />
        </>
      ) : (
        drawnPaths({ stroke: color })
      )}
    </svg>
  );
};
