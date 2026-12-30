import { Audio, Video } from "@remotion/media";
import React from "react";
import { resolveAssetSrc } from "../engine/assets";
import { NodeComponentProps } from "./component-props";

interface ClipProps {
  src: string;
  volume: number;
  loop: boolean;
}

export const VideoClipNode: React.FC<NodeComponentProps> = ({
  node,
  style,
}) => {
  const props = node.props as unknown as ClipProps & { muted: boolean };
  return (
    <Video
      src={resolveAssetSrc(props.src)}
      volume={() => props.volume}
      muted={props.muted}
      loop={props.loop}
      style={style}
    />
  );
};

export const AudioClipNode: React.FC<NodeComponentProps> = ({ node }) => {
  const props = node.props as unknown as ClipProps;
  return (
    <Audio
      src={resolveAssetSrc(props.src)}
      volume={() => props.volume}
      loop={props.loop}
    />
  );
};
