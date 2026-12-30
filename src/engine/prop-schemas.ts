// Prop schemas (pass-2 validation) of the components with cross-field rules;
// trivial ones are declared inline in definitions.ts.

import { z } from "zod";
import { zRect } from "../dsl/schema/rect";
import { parseCurve } from "./curves";
import { parseInlineSegments, TextSegment } from "./text-markup";

// `.gif` sources render via @remotion/gif (frame-synced); everything else
// is a plain <Img>. Shared between schema validation and the component.
export const isGifSrc = (src: string): boolean =>
  /\.gif$/i.test(src.split(/[?#]/)[0]);

export const textSchema = z
  .strictObject({
    text: z.coerce.string(),
    ruby: z.array(z.coerce.string()).optional(),
    karaoke: z
      .union([
        z.boolean(),
        z.strictObject({
          in: z.string().min(1).optional(),
          occurrence: z.number().int().min(1).default(1),
          text: z.string().min(1).optional(),
        }),
      ])
      .optional(),
  })
  .transform((val, ctx) => {
    const issue = (message: string) => {
      ctx.addIssue({ code: "custom", message });
      return z.NEVER;
    };
    if (val.ruby) {
      if (val.text.includes("{")) {
        return issue(
          `use either "ruby:" or inline {汉字|pīn yīn} markup, not both`,
        );
      }
      const chars = Array.from(val.text).length;
      if (val.ruby.length !== chars) {
        return issue(
          `ruby has ${val.ruby.length} entries but text has ${chars} characters — use "_" (or "") for a character with no ruby (e.g. erhua 儿)`,
        );
      }
      const ruby = val.ruby.map((s) => (s === "_" ? "" : s));
      return {
        text: val.text,
        segments: [{ text: val.text, ruby }] as TextSegment[],
        karaoke: val.karaoke,
      };
    }
    if (val.text.includes("{")) {
      const parsed = parseInlineSegments(val.text);
      if ("error" in parsed) {
        return issue(parsed.error);
      }
      return {
        text: parsed.segments.map((s) => s.text).join(""),
        segments: parsed.segments,
        karaoke: val.karaoke,
      };
    }
    return {
      text: val.text,
      segments: [{ text: val.text }] as TextSegment[],
      karaoke: val.karaoke,
    };
  });

export const shapeSchema = z
  .strictObject({
    shape: z.enum(["circle", "underline", "arrow", "path"]),
    thickness: z.number().positive().default(8),
    direction: z.enum(["right", "left", "up", "down"]).default("right"),
    // `shape: path` only: SVG path data in `viewBox` units. Give the node
    // the viewBox's pixel size to draw in scene pixels. `drawOn` reveals
    // it from start to end; `dash` ("14 12") draws it dashed.
    d: z.string().min(1).optional(),
    viewBox: z.string().min(1).optional(),
    dash: z.string().min(1).optional(),
    // `shape: path` only: "pencil" draws a tapered, grainy graphite line
    // instead of a clean vector stroke.
    brush: z.enum(["pen", "pencil"]).optional(),
  })
  .superRefine((val, ctx) => {
    if (val.shape === "path" && !val.d) {
      ctx.addIssue({
        code: "custom",
        message: `shape "path" requires "d" (SVG path data)`,
      });
    }
    if (
      val.shape !== "path" &&
      (val.d || val.viewBox || val.dash || val.brush)
    ) {
      ctx.addIssue({
        code: "custom",
        message: `"d", "viewBox", "dash" and "brush" only apply to shape "path"`,
      });
    }
    if (val.brush === "pencil" && val.dash) {
      ctx.addIssue({
        code: "custom",
        message: `"dash" does not apply to brush "pencil"`,
      });
    }
    if (val.brush === "pencil" && val.d && !parseCurve(val.d)) {
      ctx.addIssue({
        code: "custom",
        message: `brush "pencil" needs a single absolute cubic stroke ("M x y C …")`,
      });
    }
  });

export const imageSchema = z
  .strictObject({
    src: z.string().min(1),
    // Force GIF mode for extension-less URLs.
    gif: z.boolean().optional(),
    // GIF-only knobs; must stay .optional() (a .default() would make
    // the refinement below fire on every static image).
    loop: z.boolean().optional(),
    playbackRate: z.number().positive().optional(),
    // Static crop: show only this sub-rectangle of the displayed frame
    // ([x, y, w, h], 0–1 fractions). For an animated focus-zoom, leave this
    // as the starting view (or omit for the full frame) and add one or more
    // `{ preset: crop, to, when }` entries to the node's `animate:` list.
    crop: zRect.optional(),
    // Paint the image on along a stroke: `drawOn` sweeps a soft-edged
    // brush of `thickness` along `d` (both in `viewBox` units, stretched
    // over the node), `drawOff` takes it back.
    reveal: z
      .strictObject({
        d: z.string().min(1),
        viewBox: z.string().min(1).default("0 0 1000 1000"),
        thickness: z.number().positive().default(320),
      })
      .optional(),
  })
  .superRefine((val, ctx) => {
    if (
      !isGifSrc(val.src) &&
      !val.gif &&
      (val.loop !== undefined || val.playbackRate !== undefined)
    ) {
      ctx.addIssue({
        code: "custom",
        message: `"loop"/"playbackRate" only apply to GIFs — src must end in .gif (or set gif: true)`,
      });
    }
    if (val.reveal && (isGifSrc(val.src) || val.gif)) {
      ctx.addIssue({
        code: "custom",
        message: `"reveal" does not apply to GIFs`,
      });
    }
  });
