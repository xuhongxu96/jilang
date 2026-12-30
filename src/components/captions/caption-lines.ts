import type { CSSProperties } from "react";
import { useCurrentFrame, useVideoConfig } from "remotion";
import { ResolvedCaptionPage } from "../../dsl/types";

export interface CaptionLinesProps {
  page: ResolvedCaptionPage;
  // Text style with the fitted fontSize and the entrance already applied.
  style: CSSProperties;
  // Component keys of the track style (highlightColor, accentColor, …).
  options: Record<string, unknown>;
}

// Tells whether a transcript time has been reached on this page.
export const useReached = (page: ResolvedCaptionPage) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const elapsedMs = (frame / fps) * 1000;
  return (ms: number): boolean => ms - page.startMs <= elapsedMs;
};

export const captionColors = ({
  style,
  options,
}: Pick<CaptionLinesProps, "style" | "options">) => ({
  base: style.color ?? "white",
  highlight: (options.highlightColor as string | undefined) ?? "#39E508",
});
