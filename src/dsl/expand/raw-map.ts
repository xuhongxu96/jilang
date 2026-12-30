// Helpers for the untyped YAML document, before zod validation.

export type RawMap = Record<string, unknown>;

export const isMap = (value: unknown): value is RawMap =>
  value !== null && typeof value === "object" && !Array.isArray(value);

export const asMap = (value: unknown): RawMap => (isMap(value) ? value : {});

export const isScalar = (value: unknown): value is string | number | boolean =>
  ["string", "number", "boolean"].includes(typeof value);

// Rebuilds a document tree, replacing every string through `replace`.
export const mapStrings = (
  value: unknown,
  path: string,
  replace: (text: string, path: string) => unknown,
): unknown => {
  if (typeof value === "string") {
    return replace(value, path);
  }
  if (Array.isArray(value)) {
    return value.map((item, i) => mapStrings(item, `${path}[${i}]`, replace));
  }
  if (isMap(value)) {
    return Object.fromEntries(
      Object.entries(value).map(([key, item]) => [
        key,
        mapStrings(item, path === "" ? key : `${path}.${key}`, replace),
      ]),
    );
  }
  return value;
};
