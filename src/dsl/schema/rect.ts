// View rectangle [x, y, w, h] as 0–1 fractions of the displayed (object-fit)
// frame: the `image.crop` field and the `crop` animation's `to:`.

import { z } from "zod";

export const zRect = z
  .tuple([z.number(), z.number(), z.number(), z.number()])
  .refine(
    ([x, y, w, h]) =>
      x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= 1.0001 && y + h <= 1.0001,
    {
      message:
        "crop rect must be [x, y, w, h] as 0–1 fractions with x+w ≤ 1 and y+h ≤ 1",
    },
  );
