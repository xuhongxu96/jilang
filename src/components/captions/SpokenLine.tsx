import React from "react";
import { normalizeText } from "../../dsl/text-match";
import { captionColors, CaptionLinesProps, useReached } from "./caption-lines";

// Transcript tokens with the currently spoken one highlighted. Keywords listed
// in the track's `colors:` always keep their own colour.
export const SpokenLine: React.FC<CaptionLinesProps> = ({
  page,
  style,
  options,
}) => {
  const reached = useReached(page);
  const { base, highlight } = captionColors({ style, options });
  const tokenColors = options.tokenColors as Record<string, string> | undefined;
  return (
    <div style={style}>
      {page.tokens.map((token) => {
        const active = reached(token.fromMs) && !reached(token.toMs);
        return (
          <span
            key={token.fromMs}
            style={{
              display: "inline",
              whiteSpace: "pre",
              color:
                tokenColors?.[normalizeText(token.text)] ??
                (active ? highlight : base),
            }}
          >
            {token.text}
          </span>
        );
      })}
    </div>
  );
};
