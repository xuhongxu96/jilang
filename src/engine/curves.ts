// Pure helpers for single-stroke cubic curves ("M x y C …"). Used by the
// `morph` animation (resolver validates and chains, the component blends) and
// by the pencil brush / painted image reveal. No React, no browser APIs.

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

export const curveToPath = (curve: Curve): string => {
  const f = (n: number) => n.toFixed(2);
  let d = `M${f(curve[0])} ${f(curve[1])}`;
  for (let i = 2; i < curve.length; i += 6) {
    d += `C${curve
      .slice(i, i + 6)
      .map(f)
      .join(" ")}`;
  }
  return d;
};

export interface CurvePoint {
  x: number;
  y: number;
  // Unit normal, and the fraction of the arc length travelled so far (0–1).
  nx: number;
  ny: number;
  t: number;
}

// Evenly usable samples along the curve with normals and arc-length position.
export const sampleCurve = (curve: Curve, perSegment = 16): CurvePoint[] => {
  const xy: Array<[number, number]> = [[curve[0], curve[1]]];
  let px = curve[0];
  let py = curve[1];
  for (let i = 2; i < curve.length; i += 6) {
    const [ax, ay, bx, by, x, y] = curve.slice(i, i + 6);
    for (let k = 1; k <= perSegment; k++) {
      const u = k / perSegment;
      const v = 1 - u;
      const w0 = v * v * v;
      const w1 = 3 * v * v * u;
      const w2 = 3 * v * u * u;
      const w3 = u * u * u;
      xy.push([
        w0 * px + w1 * ax + w2 * bx + w3 * x,
        w0 * py + w1 * ay + w2 * by + w3 * y,
      ]);
    }
    px = x;
    py = y;
  }
  const lengths = [0];
  for (let i = 1; i < xy.length; i++) {
    lengths.push(
      lengths[i - 1] +
        Math.hypot(xy[i][0] - xy[i - 1][0], xy[i][1] - xy[i - 1][1]),
    );
  }
  const total = lengths[lengths.length - 1] || 1;
  return xy.map(([x, y], i) => {
    const a = xy[Math.max(0, i - 1)];
    const b = xy[Math.min(xy.length - 1, i + 1)];
    const len = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
    return {
      x,
      y,
      nx: -(b[1] - a[1]) / len,
      ny: (b[0] - a[0]) / len,
      t: lengths[i] / total,
    };
  });
};
