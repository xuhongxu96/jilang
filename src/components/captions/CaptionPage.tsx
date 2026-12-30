// One caption page: places the block, fits the text to the width budget and
// plays the entrance. What is inside the block depends on the page: transcript
// tokens (SpokenLine) or a hanzi line over its translation (BilingualLines).

import { fitText, TextTransform } from "@remotion/layout-utils";
import React from "react";
import { interpolate, spring, useCurrentFrame, useVideoConfig } from "remotion";
import { ResolvedCaptionPage, StyleMap } from "../../dsl/types";
import { BilingualLines } from "./BilingualLines";
import { SpokenLine } from "./SpokenLine";

const FADE_FRAMES = 6;

// Keys that position the caption block; everything else styles the text.
const CONTAINER_KEYS = new Set([
  "top",
  "bottom",
  "left",
  "right",
  "width",
  "height",
  "padding",
  "justifyContent",
  "alignItems",
]);

const splitCss = (css: StyleMap) => {
  const container: React.CSSProperties = {
    position: "absolute",
    left: 0,
    right: 0,
    display: "flex",
    justifyContent: "center",
    alignItems: "center",
  };
  const text: React.CSSProperties = {};
  for (const [key, value] of Object.entries(css)) {
    const target = CONTAINER_KEYS.has(key) ? container : text;
    (target as StyleMap)[key] = value;
  }
  if (container.top === undefined && container.bottom === undefined) {
    container.inset = 0;
  }
  return { container, text };
};

const useFittedFontSize = (
  text: string,
  style: React.CSSProperties,
  widthFraction: unknown,
): number => {
  const { width } = useVideoConfig();
  const desired = typeof style.fontSize === "number" ? style.fontSize : 105;
  const fraction = typeof widthFraction === "number" ? widthFraction : 0.9;
  const fitted = fitText({
    text,
    withinWidth: width * fraction,
    fontFamily: style.fontFamily ?? "sans-serif",
    fontWeight: style.fontWeight,
    letterSpacing: style.letterSpacing as string | undefined,
    textTransform: style.textTransform as TextTransform | undefined,
  });
  return Math.min(desired, fitted.fontSize);
};

// "pop" (default) springs in; "fade" is calmer, for long-form subtitles. A
// page bridged to the previous one swaps in place without any entrance.
const useEntrance = (
  page: ResolvedCaptionPage,
  entrance: unknown,
): React.CSSProperties => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const enter = spring({
    frame,
    fps,
    config: { damping: 200 },
    durationInFrames: 5,
  });
  const clamp = {
    extrapolateLeft: "clamp",
    extrapolateRight: "clamp",
  } as const;

  if (entrance === "fade") {
    const fadeIn = page.continued
      ? 1
      : interpolate(frame, [0, FADE_FRAMES], [0, 1], clamp);
    // On a bridged track, a page that is not continued fades out too.
    const end = page.durationInFrames;
    const fadeOut =
      page.heldOpen === false
        ? interpolate(frame, [end - FADE_FRAMES, end], [1, 0], clamp)
        : 1;
    return {
      opacity: Math.min(fadeIn, fadeOut),
      transform: "scale(1) translateY(0px)",
    };
  }
  const scale = page.continued ? 1 : interpolate(enter, [0, 1], [0.8, 1]);
  const translateY = page.continued ? 0 : interpolate(enter, [0, 1], [50, 0]);
  return { transform: `scale(${scale}) translateY(${translateY}px)` };
};

export const CaptionPage: React.FC<{
  page: ResolvedCaptionPage;
  css: StyleMap;
  options: Record<string, unknown>;
}> = ({ page, css, options }) => {
  const { container, text } = splitCss(css);
  const fontSize = useFittedFontSize(page.text, text, options.fitWidth);
  const entrance = useEntrance(page, options.captionEntrance);
  const style: React.CSSProperties = {
    ...text,
    ...(options.textPadding === undefined
      ? {}
      : { padding: options.textPadding as string | number }),
    fontSize,
    ...entrance,
  };
  const Lines = page.glyphs ? BilingualLines : SpokenLine;
  return (
    <div style={container}>
      <Lines page={page} style={style} options={options} />
    </div>
  );
};
