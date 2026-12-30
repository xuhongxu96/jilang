// Style maps, `class:` lists and style classes with `extends`.

import { z } from "zod";
import { StyleClassRaw, StyleMap } from "../types";

const zStyleValue = z.union([z.string(), z.number()]);

export const zStyleMap: z.ZodType<StyleMap, unknown> = z.record(
  z.string(),
  zStyleValue,
);

// "card cardBlue" | ["card", "cardBlue"] → ["card", "cardBlue"]
export const zClassList = z
  .union([z.string(), z.array(z.string())])
  .transform((v) =>
    typeof v === "string" ? v.split(/\s+/).filter(Boolean) : v,
  );

export const zStyleClass: z.ZodType<StyleClassRaw, unknown> = z
  .record(z.string(), z.union([zStyleValue, z.array(z.string())]))
  .transform((obj, ctx) => {
    const { extends: ext, ...rest } = obj;
    const props: StyleMap = {};
    for (const [key, value] of Object.entries(rest)) {
      if (Array.isArray(value)) {
        ctx.addIssue({
          code: "custom",
          message: `style property "${key}" cannot be a list`,
        });
        return z.NEVER;
      }
      props[key] = value;
    }
    const extendsList =
      ext === undefined ? [] : Array.isArray(ext) ? ext : [String(ext)];
    return { extends: extendsList, props };
  });
