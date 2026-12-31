// Font alias registry. The YAML declares aliases like
//   fonts:
//     display: { google: Noto Sans SC, weights: [700, 900] }
//     accent:  { file: fonts/my-font.ttf }
// Styles then reference them with `font: display`. The native engine loads the
// files (native/core/src/provision.rs).

import { FontSpec, ResolvedFont } from "../dsl/types";

interface ResolvedFontSpecs {
  fonts: ResolvedFont[];
  familyByAlias: Record<string, string>;
}

export const resolveFontSpecs = (
  specs: Record<string, FontSpec>,
): ResolvedFontSpecs => {
  const fonts: ResolvedFont[] = [];
  const familyByAlias: Record<string, string> = {};

  for (const [alias, spec] of Object.entries(specs)) {
    if ("google" in spec) {
      familyByAlias[alias] = spec.google;
      fonts.push({
        family: spec.google,
        source: { kind: "google", name: spec.google, weights: spec.weights },
      });
    } else {
      const family = spec.family ?? alias;
      familyByAlias[alias] = family;
      fonts.push({
        family,
        source: {
          kind: "file",
          file: spec.file,
          weight: spec.weight,
          style: spec.style,
        },
      });
    }
  }

  return { fonts, familyByAlias };
};
