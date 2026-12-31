// Authoring guard: estimates whether unwrappable text fits the width its
// layout leaves for it. The estimate needs no browser, so an overflow is
// reported while resolving instead of being noticed on a rendered frame.

import { RawNode, ResolvedNode, StyleMap, StyleValue } from "../types";
import { ResolveContext } from "./context";

const TOLERANCE_PX = 8;
const NO_WRAP = new Set(["nowrap", "pre", "pre-line"]);

const numericPx = (value: StyleValue | undefined): number | undefined => {
  if (typeof value === "number") {
    return value;
  }
  if (typeof value === "string" && /^-?\d+(?:\.\d+)?px$/.test(value)) {
    return Number.parseFloat(value);
  }
  return undefined;
};

const horizontalPadding = (value: StyleValue | undefined): number => {
  if (typeof value !== "string" && typeof value !== "number") {
    return 0;
  }
  const parts = String(value).trim().split(/\s+/).map(numericPx);
  if (parts.some((part) => part === undefined)) {
    return 0;
  }
  // CSS shorthand order: top, right, bottom, left.
  const [top, right = top, , left = right] = parts as number[];
  return right + left;
};

// Content width of a node inside `parentWidth`. Nodes anchored on both sides
// keep the parent's width as a conservative bound: absolute children are often
// anchored to the full scene while `parentWidth` is already a content box, so
// subtracting the anchors would count them twice.
export const contentWidth = (parentWidth: number, css: StyleMap): number => {
  let width = parentWidth;
  const percent =
    typeof css.width === "string" ? /^(\d+(?:\.\d+)?)%$/.exec(css.width) : null;
  if (percent) {
    width = (parentWidth * Number(percent[1])) / 100;
  } else {
    width = numericPx(css.width) ?? parentWidth;
  }
  return Math.max(0, width - horizontalPadding(css.padding));
};

const charWidth = (char: string): number => {
  if (/\s/u.test(char)) {
    return 0.3;
  }
  return /[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}]/u.test(char)
    ? 1
    : 0.56;
};

const estimatedTextWidth = (text: string, fontSize: number): number =>
  Math.max(
    ...text
      .split(/\r?\n/)
      .map((line) =>
        Array.from(line).reduce(
          (width, char) => width + fontSize * charWidth(char),
          0,
        ),
      ),
  );

const sum = (values: number[]) => values.reduce((a, b) => a + b, 0);

const rowWidth = (children: ResolvedNode[], css: StyleMap): number =>
  sum(children.map(estimatedNodeWidth)) +
  Math.max(0, children.length - 1) * (numericPx(css.gap) ?? 0);

const estimatedNodeWidth = (node: ResolvedNode): number => {
  if (node.type === "text" && typeof node.css.fontSize === "number") {
    return estimatedTextWidth(String(node.props.text ?? ""), node.css.fontSize);
  }
  const explicit = numericPx(node.css.width);
  if (explicit !== undefined) {
    return explicit;
  }
  return node.css.flexDirection === "row"
    ? rowWidth(node.children, node.css)
    : Math.max(0, ...node.children.map(estimatedNodeWidth));
};

export const checkTextBounds = (
  ctx: ResolveContext,
  raw: RawNode,
  css: StyleMap,
  availableWidth: number,
  path: string,
): void => {
  const whiteSpace = String(css.whiteSpace ?? "");
  if (
    raw.type !== "text" ||
    !NO_WRAP.has(whiteSpace) ||
    css.textOverflow === "ellipsis" ||
    typeof css.fontSize !== "number"
  ) {
    return;
  }
  const limit = Math.min(
    contentWidth(availableWidth, css),
    numericPx(css.maxWidth) ?? Infinity,
  );
  const text = String(raw.text ?? "");
  if (!text || limit <= 0) {
    return;
  }
  const estimate = estimatedTextWidth(text, css.fontSize);
  if (estimate > limit + TOLERANCE_PX) {
    ctx.layoutIssue(
      `${path} (text): estimated width ${Math.round(estimate)}px exceeds available ${Math.round(limit)}px for ${whiteSpace} text "${text}" — add a semantic line break, use a two-line layout, or widen the container`,
    );
  }
};

export const checkRowBounds = (
  ctx: ResolveContext,
  raw: RawNode,
  css: StyleMap,
  availableWidth: number,
  children: ResolvedNode[],
  path: string,
): void => {
  if (raw.type !== "row" || css.whiteSpace !== "nowrap") {
    return;
  }
  const width = rowWidth(children, css);
  const limit = Math.min(
    contentWidth(availableWidth, css),
    numericPx(css.maxWidth) ?? Infinity,
  );
  if (width > limit + TOLERANCE_PX) {
    ctx.layoutIssue(
      `${path}: nowrap row content is estimated at ${Math.round(width)}px but only ${Math.round(limit)}px is available — use a centered semantic stack or a wider container`,
    );
  }
};
