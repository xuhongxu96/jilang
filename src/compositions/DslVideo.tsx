// The single composition that renders any resolved DSL video: a font gate, a
// TransitionSeries of scenes, and the continuous tracks (audio + captions)
// layered above, outside the transitions.

import { Audio } from "@remotion/media";
import { linearTiming, TransitionSeries } from "@remotion/transitions";
import React from "react";
import { AbsoluteFill, Sequence } from "remotion";
import { CaptionsTrack } from "../components/captions/CaptionsTrack";
import {
  DslCompositionProps,
  ResolvedAudioTrack,
  ResolvedScene,
} from "../dsl/types";
import { resolveAssetSrc } from "../engine/assets";
import { FontLoader } from "../engine/FontLoader";
import { RenderNode } from "../engine/RenderNode";
import { interpolateVolume } from "../engine/volume";
import { presentationFor } from "./transitions";

// Shown only before calculateMetadata has populated the props.
const Placeholder: React.FC = () => (
  <AbsoluteFill
    style={{
      backgroundColor: "#111",
      color: "white",
      justifyContent: "center",
      alignItems: "center",
      fontFamily: "sans-serif",
      fontSize: 40,
    }}
  >
    Resolving video spec…
  </AbsoluteFill>
);

const SceneView: React.FC<{ scene: ResolvedScene }> = ({ scene }) => (
  <AbsoluteFill
    style={{ ...(scene.css as React.CSSProperties), isolation: "isolate" }}
  >
    {scene.children.map((node) => (
      <RenderNode key={node.key} node={node} />
    ))}
  </AbsoluteFill>
);

const AudioTrack: React.FC<{ track: ResolvedAudioTrack }> = ({ track }) => {
  const { volume, volumePoints } = track;
  return (
    <Sequence
      from={track.startFrame}
      durationInFrames={track.durationInFrames}
      name={`audio: ${track.id}`}
    >
      <Audio
        src={resolveAssetSrc(track.src)}
        volume={(frame) =>
          volumePoints ? interpolateVolume(volumePoints, frame) : volume
        }
        loop={track.loop}
        // Without this a looped bed restarts its fades on every iteration.
        loopVolumeCurveBehavior={volumePoints ? "extend" : undefined}
      />
    </Sequence>
  );
};

// TransitionSeries only accepts its own elements as direct children, so this
// returns a flat list rather than a component per scene.
const sceneSequences = (scenes: ResolvedScene[]): React.ReactNode[] =>
  scenes.flatMap((scene) => [
    <TransitionSeries.Sequence
      key={scene.id}
      durationInFrames={scene.durationInFrames}
    >
      <SceneView scene={scene} />
    </TransitionSeries.Sequence>,
    scene.transitionAfter ? (
      <TransitionSeries.Transition
        key={`${scene.id}-transition`}
        presentation={presentationFor(scene.transitionAfter)}
        timing={linearTiming({
          durationInFrames: scene.transitionAfter.durationInFrames,
        })}
      />
    ) : null,
  ]);

export const DslVideo: React.FC<DslCompositionProps> = ({ spec }) => {
  if (!spec) {
    return <Placeholder />;
  }
  return (
    <FontLoader fonts={spec.fonts}>
      <AbsoluteFill style={{ backgroundColor: "black" }}>
        <TransitionSeries>{sceneSequences(spec.scenes)}</TransitionSeries>
        {spec.tracks.map((track) =>
          track.kind === "audio" ? (
            <AudioTrack key={track.id} track={track} />
          ) : (
            <CaptionsTrack key={track.id} track={track} />
          ),
        )}
      </AbsoluteFill>
    </FontLoader>
  );
};
