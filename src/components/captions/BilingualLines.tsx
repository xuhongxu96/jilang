import React from "react";
import { readRubyStyle, RubyChar } from "../RubyChar";
import { captionColors, CaptionLinesProps, useReached } from "./caption-lines";

// A hanzi line (ruby, accented keywords, progressive karaoke fill) over its
// translation.
export const BilingualLines: React.FC<CaptionLinesProps> = ({
  page,
  style,
  options,
}) => {
  const reached = useReached(page);
  const { base, highlight } = captionColors({ style, options });
  const accent = (options.accentColor as string | undefined) ?? highlight;
  const ruby = readRubyStyle(options);
  const fontSize = style.fontSize as number;

  return (
    <div
      style={{
        ...style,
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        gap: (options.translationGap as number | undefined) ?? 14,
      }}
    >
      <div style={{ textAlign: "center" }}>
        {(page.glyphs ?? []).map((glyph, i) => {
          const spoken = reached(glyph.fromMs);
          const color = glyph.accent ? accent : spoken ? highlight : base;
          return glyph.ruby ? (
            <RubyChar
              key={i}
              char={glyph.char}
              annotation={glyph.ruby}
              ruby={glyph.accent ? { ...ruby, color: accent } : ruby}
              style={{ color }}
            />
          ) : (
            <span key={i} style={{ color, whiteSpace: "pre" }}>
              {glyph.char}
            </span>
          );
        })}
      </div>
      <div
        style={{
          fontSize:
            (options.translationSize as number | undefined) ??
            Math.round(fontSize * 0.5),
          fontWeight:
            (options.translationWeight as number | string | undefined) ??
            style.fontWeight,
          color: (options.translationColor as string | undefined) ?? base,
          textAlign: "center",
          lineHeight: 1.2,
        }}
      >
        {(page.translation ?? []).map((span, i) => (
          <span key={i} style={{ color: span.accent ? accent : undefined }}>
            {span.text}
          </span>
        ))}
      </div>
    </div>
  );
};
