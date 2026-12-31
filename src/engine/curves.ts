// Validates single-stroke cubic curves ("M x y C …") for the `morph` animation,
// the pencil brush and the painted image reveal.

// Flat [x0, y0, c1x, c1y, c2x, c2y, x1, y1, …]: a start point followed by
// six numbers per cubic segment.
export type Curve = number[];

export const parseCurve = (d: string): Curve | null => {
  const match = /^\s*M([^A-Za-z]+)((?:C[^A-Za-z]+)+)$/.exec(d);
  if (!match) {
    return null;
  }
  const numbers = (s: string) =>
    (s.match(/-?\d*\.?\d+(?:e-?\d+)?/gi) ?? []).map(Number);
  const start = numbers(match[1]);
  const rest = numbers(match[2].replace(/C/g, " "));
  if (start.length !== 2 || rest.length === 0 || rest.length % 6 !== 0) {
    return null;
  }
  return [...start, ...rest];
};

export const curveSegments = (curve: Curve): number => (curve.length - 2) / 6;
