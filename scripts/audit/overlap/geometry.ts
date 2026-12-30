// Approximate ink boxes. The audits run without a browser, so text is measured
// with per-character averages and curves are sampled into small squares.

// left, top, right, bottom
export type Box = [number, number, number, number];

const CURVE_SAMPLES = 12;
const STROKE_RADIUS = 5;

const charWidth = (char: string): number => {
  if (/[\u2e80-\u9fff]/.test(char)) {
    return 1;
  }
  if (/[ .,’'!|il]/.test(char)) {
    return 0.27;
  }
  return /[MmWw—]/.test(char) ? 0.85 : 0.54;
};

export const textWidth = (line: string, fontSize: number): number =>
  [...line].reduce((sum, char) => sum + fontSize * charWidth(char), 0);

export const intersects = (a: Box[], b: Box[]): boolean =>
  a.some((p) =>
    b.some((q) => p[0] < q[2] && q[0] < p[2] && p[1] < q[3] && q[1] < p[3]),
  );

// Distance between the closest pair of boxes; negative when they overlap.
export const distance = (a: Box[], b: Box[]): number =>
  Math.min(
    ...a.flatMap((p) =>
      b.map((q) =>
        Math.max(
          Math.max(p[0], q[0]) - Math.min(p[2], q[2]),
          Math.max(p[1], q[1]) - Math.min(p[3], q[3]),
        ),
      ),
    ),
  );

export const area = (box: Box): number => (box[2] - box[0]) * (box[3] - box[1]);

export const boundingBox = (boxes: Box[]): Box => [
  Math.min(...boxes.map((box) => box[0])),
  Math.min(...boxes.map((box) => box[1])),
  Math.max(...boxes.map((box) => box[2])),
  Math.max(...boxes.map((box) => box[3])),
];

// Points of an absolute M/L or M/C path as [x, y] in viewBox units.
const pathPoints = (d: string): [number, number][] => {
  const v = (d.match(/-?[\d.]+/g) ?? []).map(Number);
  const steps = Array.from(
    { length: CURVE_SAMPLES + 1 },
    (_, k) => k / CURVE_SAMPLES,
  );
  if (d.includes("C") && v.length >= 8) {
    const points: [number, number][] = [];
    for (let i = 0; i + 7 < v.length; i += 6) {
      for (const t of steps) {
        const weights = [
          (1 - t) ** 3,
          3 * t * (1 - t) ** 2,
          3 * t * t * (1 - t),
          t ** 3,
        ];
        points.push([
          weights.reduce((sum, w, j) => sum + w * v[i + 2 * j], 0),
          weights.reduce((sum, w, j) => sum + w * v[i + 2 * j + 1], 0),
        ]);
      }
    }
    return points;
  }
  if (v.length >= 4) {
    const [endX, endY] = v.slice(-2);
    return steps.map((t) => [
      v[0] + (endX - v[0]) * t,
      v[1] + (endY - v[1]) * t,
    ]);
  }
  return [];
};

export const curveBoxes = (
  d: string,
  viewBox: string,
  frame: { x: number; y: number; width: number; height: number },
): Box[] => {
  const [minX, minY, width, height] = viewBox.split(/\s+/).map(Number);
  return pathPoints(d).map(([px, py]) => {
    const x = frame.x + ((px - minX) * frame.width) / width;
    const y = frame.y + ((py - minY) * frame.height) / height;
    return [
      x - STROKE_RADIUS,
      y - STROKE_RADIUS,
      x + STROKE_RADIUS,
      y + STROKE_RADIUS,
    ];
  });
};
