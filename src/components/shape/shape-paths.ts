// Path data of the hand-drawn annotation shapes, drawn on a 240 × 120 grid.

import type { CSSProperties } from "react";

export const ANNOTATION_VIEW_BOX = "0 0 240 120";

export const annotationPath = (shape: string, direction: string): string => {
  if (shape === "circle") {
    return "M120 10 C185 6 230 28 228 58 C226 90 178 113 112 109 C48 105 10 86 12 54 C14 25 62 13 120 10 Z";
  }
  if (shape === "underline") {
    return "M7 71 C24 64 39 77 56 70 C73 63 87 67 103 72 C122 78 139 66 156 70 C177 75 197 73 233 66";
  }
  switch (direction) {
    case "left":
      return "M222 32 C170 18 95 30 31 75 M31 75 L55 45 M31 75 L69 83";
    case "up":
      return "M57 105 C47 72 60 36 119 18 M119 18 L95 43 M119 18 L143 47";
    case "down":
      return "M52 16 C48 48 68 91 130 103 M130 103 L100 81 M130 103 L151 72";
    default:
      return "M18 78 C70 22 151 25 214 70 M214 70 L178 50 M214 70 L184 95";
  }
};

// Stretches an annotation (absolute M, L, C and Z only) from its grid to the
// node's pixel size. Leaving that to the SVG viewBox would break the reveal:
// a non-scaling stroke measures its dashes in screen pixels, so on a stretched
// path they no longer add up to the path length.
export const fitAnnotation = (
  d: string,
  width: number,
  height: number,
): string => {
  let isX = false;
  return d.replace(/-?\d+(?:\.\d+)?/g, (value) => {
    isX = !isX;
    return String(Number(value) * (isX ? width / 240 : height / 120));
  });
};

// A path's sub-paths (each starts with an absolute "M"). The first one is the
// stroke itself; any further ones are decorations such as arrow heads.
export const splitSubpaths = (d: string): string[] =>
  d
    .trim()
    .split(/(?=M)/)
    .map((p) => p.trim())
    .filter(Boolean);

// `drawOn` drives the --draw CSS variable from 0 to 1. The main stroke draws
// over the first 80% of that progress and any arrow heads over the last 20%,
// so a head never appears before its line arrives. Each sub-path is
// pathLength-normalized, so its reveal is a dash sliding in over [start, end].
export const drawStyle = (index: number, count: number): CSSProperties => {
  let start = 0;
  let end = 1;
  if (count > 1) {
    const heads = count - 1;
    start = index === 0 ? 0 : 0.8 + (0.2 * (index - 1)) / heads;
    end = index === 0 ? 0.8 : 0.8 + (0.2 * index) / heads;
  }
  return {
    strokeDasharray: 1,
    strokeDashoffset: `calc(1 - clamp(0, (var(--draw, 1) - ${start}) / ${end - start}, 1))`,
  };
};
