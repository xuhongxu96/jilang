import React, { useId } from "react";
import { useCurrentFrame } from "remotion";
import { Curve, CurvePoint, sampleCurve } from "../../engine/curves";

// Smooth deterministic wobble along the stroke, −1…1.
const wobble = (t: number, seed: number): number =>
  (Math.sin(t * 17.3 + seed * 2.1) +
    Math.sin(t * 41.7 + seed * 5.3) * 0.6 +
    Math.sin(t * 93.1 + seed * 1.7) * 0.4) /
  2;

// Filled outline of the stroke between arc positions 0 and `draw`: full in the
// middle, tapering to a point at both ends like a single confident pencil line.
const outline = (
  points: CurvePoint[],
  draw: number,
  thickness: number,
  offset: number,
  seed: number,
): string => {
  const visible = points.filter((p) => p.t <= draw);
  if (visible.length < 2) {
    return "";
  }
  const left: string[] = [];
  const right: string[] = [];
  for (const p of visible) {
    const taper = Math.pow(Math.max(0, Math.sin(Math.PI * p.t)), 0.55);
    const half =
      (thickness / 2) * (0.16 + 0.84 * taper) * (1 + 0.16 * wobble(p.t, seed));
    const shift = thickness * offset * (0.35 + 0.65 * taper);
    left.push(
      `${(p.x + p.nx * (shift + half)).toFixed(1)} ${(p.y + p.ny * (shift + half)).toFixed(1)}`,
    );
    right.push(
      `${(p.x + p.nx * (shift - half)).toFixed(1)} ${(p.y + p.ny * (shift - half)).toFixed(1)}`,
    );
  }
  return `M${left.join("L")}L${right.reverse().join("L")}Z`;
};

// A graphite line: a tapered body plus a few loose strands, broken up by paper
// grain. The grain re-seeds a few times per second ("boil") so the line stays
// alive the way hand-drawn frames do. `thickness` is in viewBox units.
export const PencilStroke: React.FC<{
  curve: Curve;
  draw: number;
  thickness: number;
  color: string;
  viewBox: string;
  style: React.CSSProperties;
}> = ({ curve, draw, thickness, color, viewBox, style }) => {
  const frame = useCurrentFrame();
  const id = useId().replace(/:/g, "");
  const seed = (Math.floor(frame / 5) % 4) + 1;
  const points = sampleCurve(curve);
  const [vx, vy, vw, vh] = viewBox
    .trim()
    .split(/[\s,]+/)
    .map(Number);
  const pad = thickness * 4;

  return (
    <svg
      viewBox={viewBox}
      preserveAspectRatio="none"
      style={{ overflow: "visible", ...style }}
    >
      <filter
        id={id}
        filterUnits="userSpaceOnUse"
        x={vx - pad}
        y={vy - pad}
        width={vw + pad * 2}
        height={vh + pad * 2}
      >
        <feTurbulence
          type="fractalNoise"
          baseFrequency={0.05}
          numOctaves={2}
          seed={seed}
          result="rough"
        />
        <feDisplacementMap
          in="SourceGraphic"
          in2="rough"
          scale={thickness * 0.45}
          xChannelSelector="R"
          yChannelSelector="G"
          result="edge"
        />
        <feTurbulence
          type="fractalNoise"
          baseFrequency={0.55}
          numOctaves={2}
          seed={seed + 10}
        />
        <feColorMatrix
          type="matrix"
          values="0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 -4.2 3.05"
          result="grain"
        />
        <feComposite in="edge" in2="grain" operator="in" />
      </filter>
      <g filter={`url(#${id})`} fill={color}>
        <path d={outline(points, draw, thickness, 0, 1)} opacity={0.9} />
        <path
          d={outline(points, draw, thickness * 0.34, 1.5, 2)}
          opacity={0.6}
        />
        <path
          d={outline(points, draw, thickness * 0.3, -1.9, 3)}
          opacity={0.5}
        />
        <path
          d={outline(points, draw, thickness * 0.2, 3.6, 4)}
          opacity={0.35}
        />
      </g>
    </svg>
  );
};
