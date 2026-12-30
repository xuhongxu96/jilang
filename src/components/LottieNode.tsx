import { Lottie, LottieAnimationData } from "@remotion/lottie";
import React from "react";
import { NodeComponentProps } from "./component-props";

// The animation JSON is fetched by calculateMetadata and embedded in the
// node's props by the resolver — this component never fetches.
export const LottieNode: React.FC<NodeComponentProps> = ({ node, style }) => {
  const data = node.props.animationData;
  if (data === undefined) {
    throw new Error(
      `lottie node "${String(node.props.src)}" has no animationData — was the spec resolved without lottieDataBySrc?`,
    );
  }
  return (
    <Lottie
      animationData={data as LottieAnimationData}
      loop={node.props.loop as boolean}
      playbackRate={node.props.playbackRate as number}
      direction={node.props.direction as "forward" | "backward"}
      style={style}
    />
  );
};
