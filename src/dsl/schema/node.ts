// The recursive node envelope. Extra keys are type-specific props: they pass
// through here and are validated against the registry in pass 2 (parse.ts).

import { z } from "zod";
import { RawNode } from "../types";
import { zAnimation } from "./animation";
import { zDuration } from "./duration";
import { zClassList, zStyleMap } from "./style";
import { zTrigger } from "./trigger";

export const zNode: z.ZodType<RawNode, unknown> = z.looseObject({
  type: z.string().min(1),
  id: z
    .string()
    .regex(
      /^[A-Za-z][A-Za-z0-9_-]*$/,
      "ids must start with a letter and contain only letters, digits, - and _",
    )
    .optional(),
  chapter: z
    .string()
    .trim()
    .min(1, "must be a name, not empty text")
    .optional(),
  // Validated after ${param} substitution, so it must already be a boolean
  // (typically written as if: "${someBooleanParam}").
  if: z.boolean().optional(),
  class: zClassList.optional(),
  style: zStyleMap.optional(),
  at: zTrigger.optional(),
  until: zTrigger.optional(),
  animate: z.array(zAnimation).optional(),
  stagger: zDuration.optional(),
  get children() {
    return z.array(zNode).optional();
  },
}) as unknown as z.ZodType<RawNode, unknown>;
