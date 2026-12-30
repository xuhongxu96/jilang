import { staticFile } from "remotion";

// DSL `src:` values are public-relative paths unless they are full URLs.
export const resolveAssetSrc = (src: string): string =>
  /^https?:\/\//.test(src) ? src : staticFile(src);
