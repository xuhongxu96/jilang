import React from "react";

export interface RubyStyle {
  size: string | number;
  color?: string;
  font?: string;
  // Breathing room between the annotation and its base character.
  gap?: string | number;
}

// `rubySize` / `rubyColor` / `rubyFont` / `rubyGap` style keys → RubyStyle.
export const readRubyStyle = (props: Record<string, unknown>): RubyStyle => ({
  size: (props.rubySize as string | number | undefined) ?? "0.5em",
  color: props.rubyColor as string | undefined,
  font: props.rubyFont as string | undefined,
  gap: props.rubyGap as string | number | undefined,
});

// One character with its annotation (e.g. pinyin) above it.
export const RubyChar: React.FC<{
  char: string;
  annotation?: string;
  ruby: RubyStyle;
  style?: React.CSSProperties;
}> = ({ char, annotation, ruby, style }) => (
  <ruby style={{ rubyAlign: "center", ...style } as React.CSSProperties}>
    {char}
    <rt
      style={{
        fontSize: ruby.size,
        color: ruby.color,
        fontFamily: ruby.font,
        paddingBottom: ruby.gap,
        // The base text's tracking must not spread the pinyin letters apart.
        letterSpacing: "normal",
      }}
    >
      {annotation}
    </rt>
  </ruby>
);
