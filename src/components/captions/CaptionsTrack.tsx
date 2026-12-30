import React from "react";
import { AbsoluteFill, Sequence } from "remotion";
import { ResolvedCaptionsTrack } from "../../dsl/types";
import { CaptionPage } from "./CaptionPage";

// One Sequence per precomputed page. Pages are in absolute frames, so this
// track lives outside the scene TransitionSeries and never drifts across cuts.
export const CaptionsTrack: React.FC<{ track: ResolvedCaptionsTrack }> = ({
  track,
}) => (
  <AbsoluteFill style={{ pointerEvents: "none", zIndex: 100 }}>
    {track.pages.map((page) => (
      <Sequence
        key={page.from}
        from={page.from}
        durationInFrames={page.durationInFrames}
        name="caption"
      >
        <CaptionPage page={page} css={track.css} options={track.props} />
      </Sequence>
    ))}
  </AbsoluteFill>
);
