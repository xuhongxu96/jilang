import { Gif } from "@remotion/gif";
import React from "react";
import { Img, useCurrentFrame, useVideoConfig } from "remotion";
import { CropKeyframe, Rect } from "../../dsl/types";
import { drawProgress } from "../../engine/AnimatedWrapper";
import { resolveAssetSrc } from "../../engine/assets";
import { keyframeValue } from "../../engine/keyframes";
import { isGifSrc } from "../../engine/prop-schemas";
import { NodeComponentProps } from "../component-props";
import { PaintedReveal, Reveal } from "./PaintedReveal";

interface ImageProps {
  src: string;
  gif?: boolean;
  loop?: boolean;
  playbackRate?: number;
  crop?: Rect;
  cropKeyframes?: CropKeyframe[];
  reveal?: Reveal;
}

// <Gif> draws to a canvas, so object-fit must go through its own prop.
const gifFit = (
  objectFit: React.CSSProperties["objectFit"],
): "fill" | "contain" | "cover" =>
  objectFit === "contain" || objectFit === "cover" ? objectFit : "fill";

const GifImage: React.FC<{ props: ImageProps; style: React.CSSProperties }> = ({
  props,
  style,
}) => (
  <Gif
    src={resolveAssetSrc(props.src)}
    fit={gifFit(style.objectFit)}
    playbackRate={props.playbackRate ?? 1}
    loopBehavior={props.loop === false ? "pause-after-finish" : "loop"}
    // Numeric sizes also size the canvas bitmap (CSS alone would scale it).
    width={typeof style.width === "number" ? style.width : undefined}
    height={typeof style.height === "number" ? style.height : undefined}
    style={style}
  />
);

// Uniform cover transform that fills the viewport with a view rect, centred on
// it — no distortion regardless of the rect's aspect.
const coverTransform = ([x, y, w, h]: Rect): React.CSSProperties => {
  const scale = Math.max(1 / w, 1 / h);
  const cx = x + w / 2;
  const cy = y + h / 2;
  return {
    transform: `translate(${-(cx - 0.5) * scale * 100}%, ${-(cy - 0.5) * scale * 100}%) scale(${scale})`,
    transformOrigin: "50% 50%",
  };
};

// The visible rect: the animated focus-zoom, or the static `crop:`.
const useCropTransform = ({
  crop,
  cropKeyframes,
}: ImageProps): React.CSSProperties | undefined => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const rect = cropKeyframes ? keyframeValue(cropKeyframes, frame, fps) : crop;
  return rect && coverTransform(rect);
};

export const ImageNode: React.FC<NodeComponentProps> = ({ node, style }) => {
  const props = node.props as unknown as ImageProps;
  const cropTransform = useCropTransform(props);

  if (isGifSrc(props.src) || props.gif) {
    return <GifImage props={props} style={style} />;
  }

  const src = resolveAssetSrc(props.src);
  if (props.reveal) {
    const { objectFit = "contain", ...box } = style;
    return (
      <div style={box}>
        <PaintedReveal reveal={props.reveal} draw={drawProgress(style)}>
          <Img
            src={src}
            style={{
              display: "block",
              width: "100%",
              height: "100%",
              objectFit,
              ...cropTransform,
            }}
          />
        </PaintedReveal>
      </div>
    );
  }

  if (cropTransform) {
    // The outer box (style, incl. any enter-animation transform) is the
    // viewport; the inner <Img> fills it and carries the focus transform.
    return (
      <div style={{ ...style, overflow: "hidden" }}>
        <Img
          src={src}
          style={{
            width: "100%",
            height: "100%",
            objectFit: style.objectFit ?? "cover",
            willChange: "transform",
            ...cropTransform,
          }}
        />
      </div>
    );
  }
  return <Img src={src} style={style} />;
};
