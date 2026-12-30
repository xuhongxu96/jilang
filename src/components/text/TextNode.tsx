import React from "react";
import { useCurrentFrame, useVideoConfig } from "remotion";
import { TextSegment } from "../../engine/text-markup";
import { NodeComponentProps } from "../component-props";
import { readRubyStyle, RubyChar } from "../RubyChar";
import { karaokeStyle } from "./karaoke";

interface TextChar {
  char: string;
  // Undefined for plain runs; "" for an unannotated character in a ruby run.
  annotation?: string;
}

const toChars = (segments: TextSegment[]): TextChar[] =>
  segments.flatMap(({ text, ruby }) =>
    Array.from(text).map((char, i) => ({ char, annotation: ruby?.[i] })),
  );

// Text rendered character by character: plain runs and ruby-annotated runs
// (e.g. pinyin), with optional karaoke styling.
export const TextNode: React.FC<NodeComponentProps> = ({ node, style }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const chars = toChars(node.props.segments as TextSegment[]);
  const ruby = readRubyStyle(node.props);
  const charStyle = karaokeStyle(
    chars.map(({ char }) => char),
    node.props,
  );
  const ms = (frame / fps) * 1000;

  return (
    <div style={style}>
      {chars.map(({ char, annotation }, i) => {
        const karaoke = charStyle(i, ms);
        if (annotation !== undefined) {
          return (
            <RubyChar
              key={i}
              char={char}
              annotation={annotation}
              ruby={ruby}
              style={karaoke}
            />
          );
        }
        return karaoke ? (
          <span key={i} style={karaoke}>
            {char}
          </span>
        ) : (
          <React.Fragment key={i}>{char}</React.Fragment>
        );
      })}
    </div>
  );
};
