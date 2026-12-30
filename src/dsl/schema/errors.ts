// Friendly error formatting: scenes[3].children[1]: message.

import { z } from "zod";

const prettyPath = (path: PropertyKey[]): string => {
  let out = "";
  for (const part of path) {
    if (typeof part === "number") {
      out += `[${part}]`;
    } else {
      out += out === "" ? String(part) : `.${String(part)}`;
    }
  }
  return out;
};

export const formatZodError = (error: z.ZodError): string =>
  error.issues
    .slice(0, 6)
    .map((issue) => {
      const where = prettyPath(issue.path);
      return where === "" ? issue.message : `${where}: ${issue.message}`;
    })
    .join("; ");
