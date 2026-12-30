// Volume curves as sparse frame/volume points: built while resolving, evaluated
// per frame by the composition.

export interface VolumePoint {
  frame: number;
  volume: number;
}

export const interpolateVolume = (
  points: VolumePoint[],
  frame: number,
): number => {
  if (points.length === 0) {
    return 1;
  }
  if (frame <= points[0].frame) {
    return points[0].volume;
  }
  for (let i = 1; i < points.length; i++) {
    const prev = points[i - 1];
    const next = points[i];
    if (frame <= next.frame) {
      if (next.frame === prev.frame) {
        return next.volume;
      }
      const t = (frame - prev.frame) / (next.frame - prev.frame);
      return prev.volume + (next.volume - prev.volume) * t;
    }
  }
  return points[points.length - 1].volume;
};

// Sorts points by frame; of several points on one frame the last one wins.
export const compactVolumePoints = (points: VolumePoint[]): VolumePoint[] => {
  const byFrame = new Map(
    [...points]
      .sort((a, b) => a.frame - b.frame) // stable: ties keep their order
      .map(({ frame, volume }): [number, number] => [frame, volume]),
  );
  return [...byFrame].map(([frame, volume]) => ({ frame, volume }));
};
