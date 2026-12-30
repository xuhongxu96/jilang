// Font alias registry. The YAML declares aliases like
//   fonts:
//     display: { google: Noto Sans SC, weights: [700, 900] }
//     accent:  { file: fonts/my-font.ttf }
// Styles then reference them with `font: display`. Google fonts come from a
// static allowlist (webpack needs static imports); local files are loaded
// from public/ via @remotion/fonts.

import { loadFont as loadLocalFont } from "@remotion/fonts";
import { staticFile } from "remotion";
import * as Inter from "@remotion/google-fonts/Inter";
import * as Montserrat from "@remotion/google-fonts/Montserrat";
import * as NotoSansSC from "@remotion/google-fonts/NotoSansSC";
import * as NotoSansTC from "@remotion/google-fonts/NotoSansTC";
import * as NotoSerifSC from "@remotion/google-fonts/NotoSerifSC";
import * as Poppins from "@remotion/google-fonts/Poppins";
import * as Roboto from "@remotion/google-fonts/Roboto";
import { FontSpec, ResolvedFont } from "../dsl/types";

interface GoogleFontModule {
  fontFamily: string;
  loadFont: (
    style?: string,
    options?: { weights?: string[] },
  ) => { fontFamily: string; waitUntilDone: () => Promise<void> };
  getInfo: () => { fonts: Record<string, Record<string, unknown>> };
}

const asModule = (mod: unknown): GoogleFontModule => mod as GoogleFontModule;

const normalizeName = (name: string) => name.toLowerCase().replace(/\s+/g, "");

const GOOGLE_FONTS: Record<string, GoogleFontModule> = Object.fromEntries(
  [Inter, Montserrat, NotoSansSC, NotoSansTC, NotoSerifSC, Poppins, Roboto].map(
    (mod) => {
      const m = asModule(mod);
      return [normalizeName(m.fontFamily), m];
    },
  ),
);

export const SUPPORTED_GOOGLE_FONTS = Object.values(GOOGLE_FONTS)
  .map((m) => m.fontFamily)
  .sort();

export interface ResolvedFontSpecs {
  fonts: ResolvedFont[];
  familyByAlias: Record<string, string>;
}

export const resolveFontSpecs = (
  specs: Record<string, FontSpec>,
  fail: (message: string) => never,
): ResolvedFontSpecs => {
  const fonts: ResolvedFont[] = [];
  const familyByAlias: Record<string, string> = {};

  for (const [alias, spec] of Object.entries(specs)) {
    if ("google" in spec) {
      const mod = GOOGLE_FONTS[normalizeName(spec.google)];
      if (!mod) {
        fail(
          `fonts.${alias}: Google font "${spec.google}" is not in the bundled allowlist (${SUPPORTED_GOOGLE_FONTS.join(", ")}). Use one of those or a local "file:" font.`,
        );
      }
      const available = Object.keys(mod.getInfo().fonts.normal ?? {});
      for (const w of spec.weights ?? []) {
        if (!available.includes(w)) {
          fail(
            `fonts.${alias}: weight ${w} is not available for "${mod.fontFamily}" (available: ${available.join(", ")})`,
          );
        }
      }
      familyByAlias[alias] = mod.fontFamily;
      fonts.push({
        family: mod.fontFamily,
        source: { kind: "google", name: mod.fontFamily, weights: spec.weights },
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

// Runtime loading (browser only — used by the FontLoader gate).
export const loadResolvedFont = async (font: ResolvedFont): Promise<void> => {
  if (font.source.kind === "file") {
    await loadLocalFont({
      family: font.family,
      url: staticFile(font.source.file),
      weight: font.source.weight,
      style: font.source.style,
    });
    return;
  }
  const mod = GOOGLE_FONTS[normalizeName(font.source.name)];
  if (!mod) {
    throw new Error(`Google font "${font.source.name}" missing from allowlist`);
  }
  const { waitUntilDone } = mod.loadFont(
    "normal",
    font.source.weights ? { weights: font.source.weights } : undefined,
  );
  await waitUntilDone();
};
