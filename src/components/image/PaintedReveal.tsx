import React, { useId } from "react";

export interface Reveal {
  d: string;
  viewBox: string;
  thickness: number;
}

// Paints its content on along a stroke: a wide, rough-edged brush follows
// `reveal.d` as --draw goes 0 → 1. Outside that window (fully drawn) the
// content renders unmasked, so nothing is ever left uncovered.
export const PaintedReveal: React.FC<{
  reveal: Reveal;
  draw: number;
  children: React.ReactNode;
}> = ({ reveal, draw, children }) => {
  const id = useId().replace(/:/g, "");
  const { thickness } = reveal;
  return (
    <svg
      viewBox={reveal.viewBox}
      preserveAspectRatio="none"
      style={{ display: "block", width: "100%", height: "100%" }}
    >
      {/* User-space region: a straight stroke has an empty bounding box. */}
      <filter
        id={`${id}f`}
        filterUnits="userSpaceOnUse"
        x="-50%"
        y="-50%"
        width="200%"
        height="200%"
      >
        <feTurbulence
          type="fractalNoise"
          baseFrequency="0.02 0.05"
          numOctaves={2}
          seed={7}
        />
        <feDisplacementMap in="SourceGraphic" scale={thickness * 0.22} />
        <feGaussianBlur stdDeviation={thickness * 0.025} />
      </filter>
      <mask
        id={id}
        maskUnits="userSpaceOnUse"
        x="-50%"
        y="-50%"
        width="200%"
        height="200%"
      >
        <path
          d={reveal.d}
          pathLength={1}
          fill="none"
          stroke="white"
          strokeWidth={thickness}
          strokeLinecap="round"
          strokeLinejoin="round"
          strokeDasharray="1 2"
          strokeDashoffset={1 - draw}
          filter={`url(#${id}f)`}
          // A zero-length dash with round caps would still paint a dot.
          opacity={draw <= 0 ? 0 : 1}
        />
      </mask>
      <g mask={draw >= 1 ? undefined : `url(#${id})`}>
        <foreignObject x="0" y="0" width="100%" height="100%">
          {children}
        </foreignObject>
      </g>
    </svg>
  );
};
