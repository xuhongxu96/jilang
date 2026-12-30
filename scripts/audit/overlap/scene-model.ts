// Flattens a resolved scene into what is visibly on screen and when. All times
// are scene-local frames; all boxes are frame pixels.

import {
  ResolvedAnimation,
  ResolvedNode,
  ResolvedScene,
  ResolvedVideo,
} from "../../../src/dsl/types";
import { Box, curveBoxes, textWidth } from "./geometry";

const VISIBLE_OPACITY = 0.12;
const ENTER_PRESETS = new Set(["fadeIn", "popIn", "slideIn", "scaleIn"]);
const DEFAULT_FONT_SIZE = 46;
const DEFAULT_LINE_HEIGHT = 1.35; // what browsers use for the bundled fonts
const IMAGE_MARGIN = 0.12; // illustrations have transparent margins
const CARD_BLEED = 40; // painted paper cards have a soft edge
const MIN_RING_BORDER = 5;

interface OpacityStep {
  preset: string;
  start: number;
  frames: number;
}

interface Span {
  start: number;
  end: number; // exclusive
}

// One piece of content over the frames in which it can be seen.
export interface Leaf extends Span {
  kind: "text" | "line" | "image";
  label: string;
  boxes: Box[];
  // Child indices from the scene root.
  path: number[];
  // False inside rows/columns, whose layout only the browser knows.
  placed: boolean;
  opacityAt: (frame: number) => number;
  // When its drawOn animation completes.
  drawEnd?: number;
  // A flat strip filling up linearly.
  isProgressBar: boolean;
  // The frames during which a pitch line is being drawn.
  pitch?: Span;
}

interface EdgeGap {
  frame: number;
  label: string;
  left: number;
  top: number;
}

export interface SceneModel {
  leaves: Leaf[]; // by start
  rings: (Span & { box: Box })[];
  pulses: { at: number; box: Box }[];
  cards: (Span & { box: Box })[];
  dots: Span[];
  edgeGaps: EdgeGap[];
}

// What a node passes on to its children.
interface Frame {
  start: number;
  x: number;
  y: number;
  width: number;
  height: number;
  steps: OpacityStep[];
  placed: boolean;
}

const num = (value: unknown): number => (typeof value === "number" ? value : 0);
const baseName = (src: unknown) => String(src).split("/").pop() ?? "";
const isMedia = (node: ResolvedNode) =>
  node.type === "image" || node.type === "video";
const textOf = (node: ResolvedNode) =>
  node.type === "text" ? String(node.props.text ?? "") : "";

const opacityOf =
  (steps: OpacityStep[]) =>
  (frame: number): number =>
    steps.reduce((opacity, { preset, start, frames }) => {
      const progress = Math.min(1, Math.max(0, (frame - start) / frames));
      if (preset === "fadeOut") {
        return opacity * (1 - progress);
      }
      if (preset === "drawOn") {
        return frame >= start ? opacity : 0;
      }
      return opacity * progress;
    }, 1);

const visibleSpan = (
  { start, end }: Span,
  opacityAt: (frame: number) => number,
): Span => {
  let from = start;
  while (from < end && opacityAt(from) <= VISIBLE_OPACITY) {
    from++;
  }
  let to = end;
  while (to > from && opacityAt(to - 1) <= VISIBLE_OPACITY) {
    to--;
  }
  return { start: from, end: to };
};

type Ink = Pick<Leaf, "kind" | "label" | "boxes">;

const textInk = (node: ResolvedNode, { x, y, width }: Frame): Ink => {
  const text = textOf(node);
  const size = num(node.css.fontSize) || DEFAULT_FONT_SIZE;
  const lineHeight = num(node.css.lineHeight) || DEFAULT_LINE_HEIGHT;
  const isLeft = node.css.textAlign === "left" || !width;
  return {
    kind: "text",
    label: text.replace(/\n/g, " "),
    boxes: text.split("\n").map((line, i) => {
      const inkWidth = textWidth(line, size);
      const left = isLeft ? x : x + (width - inkWidth) / 2;
      const middle = y + size * lineHeight * (i + 0.5);
      return [
        left,
        middle - 0.38 * size,
        left + inkWidth,
        middle + 0.36 * size,
      ];
    }),
  };
};

const inkOf = (node: ResolvedNode, frame: Frame, parent: Frame): Ink | null => {
  const { x, y, width, height } = frame;
  if (node.type === "text") {
    return textOf(node).trim() ? textInk(node, frame) : null;
  }
  const { d, viewBox, src } = node.props;
  if (node.type === "shape" && d && viewBox) {
    return {
      kind: "line",
      label: "(line)",
      boxes: curveBoxes(String(d), String(viewBox), frame),
    };
  }
  const inkHeight = height || parent.height;
  if (
    isMedia(node) &&
    width &&
    inkHeight &&
    node.css.mixBlendMode !== "multiply"
  ) {
    return {
      kind: "image",
      label: baseName(src),
      boxes: [
        [
          x + width * IMAGE_MARGIN,
          y + inkHeight * IMAGE_MARGIN,
          x + width * (1 - IMAGE_MARGIN),
          y + inkHeight * (1 - IMAGE_MARGIN),
        ],
      ],
    };
  }
  return null;
};

// Paper textures and painted washes are backgrounds, and runs of spaces are
// layout filler.
const isBackground = ({ kind, label }: Ink) =>
  /\s{3,}/.test(label) || (kind === "image" && /^(paper|wash-)/.test(label));

const isRing = ({ css, children, props }: ResolvedNode) => {
  const border = /^(\d+)px solid/.exec(String(css.border ?? ""));
  return (
    border !== null &&
    Number(border[1]) >= MIN_RING_BORDER &&
    children.length === 0 &&
    !css.backgroundColor &&
    !css.background &&
    !props.text
  );
};

export const buildSceneModel = (
  video: ResolvedVideo,
  scene: ResolvedScene,
): SceneModel => {
  const { fps } = video;
  const model: SceneModel = {
    leaves: [],
    rings: [],
    pulses: [],
    cards: [],
    dots: [],
    edgeGaps: [],
  };

  const isLinearDraw = ({ preset, easing }: ResolvedAnimation) =>
    preset === "drawOn" && easing === "linear";

  const fillsFrame = ({ width, height }: Frame) =>
    width >= video.width * 0.98 && height >= video.height * 0.95;
  const reachesEdges = ({ x, y, width, height }: Frame) =>
    x <= 1 &&
    y <= 1 &&
    x + width >= video.width - 1 &&
    y + height >= video.height - 1;

  const collectPlaced = (
    node: ResolvedNode,
    frame: Frame,
    end: number,
    own: OpacityStep[],
  ) => {
    const { start, x, y, width, height } = frame;
    if (
      node.type === "image" &&
      /(^|\/)wash-cream/.test(String(node.props.src))
    ) {
      const visible = visibleSpan({ start, end }, opacityOf(frame.steps));
      model.cards.push({
        start: visible.start,
        end,
        box: [
          x + CARD_BLEED,
          y + CARD_BLEED,
          x + width - CARD_BLEED,
          y + height - CARD_BLEED,
        ],
      });
    }
    if (
      isMedia(node) &&
      fillsFrame(frame) &&
      !node.css.mixBlendMode &&
      !reachesEdges(frame)
    ) {
      model.edgeGaps.push({
        frame: start,
        label: baseName(node.props.src),
        left: x,
        top: y,
      });
    }
    const box: Box = [
      x,
      y,
      x + width,
      y + (height || num(node.css.fontSize) * 1.2),
    ];
    if (isRing(node)) {
      const entrances = own.filter(({ preset }) => ENTER_PRESETS.has(preset));
      model.rings.push({
        start: Math.max(start, ...entrances.map((step) => step.start)),
        end,
        box,
      });
    }
    for (const { preset, startFrame } of node.animations) {
      if (preset === "pulse") {
        model.pulses.push({ at: start + startFrame, box });
      }
    }
  };

  const collectLeaf = (
    node: ResolvedNode,
    ink: Ink,
    frame: Frame,
    end: number,
    own: OpacityStep[],
    path: number[],
  ) => {
    const opacityAt = opacityOf(frame.steps);
    const visible = visibleSpan({ start: frame.start, end }, opacityAt);
    if (visible.end <= visible.start) {
      return;
    }
    const draw = own.find(({ preset }) => preset === "drawOn");
    const drawEnd = draw && draw.start + draw.frames;
    // Progress bars are flat strips; annotations use an eased stroke.
    const isPitch = frame.height > 20 && node.animations.some(isLinearDraw);
    model.leaves.push({
      ...ink,
      ...visible,
      path,
      placed: frame.placed,
      opacityAt,
      drawEnd,
      isProgressBar: node.animations.some(
        (a) => isLinearDraw(a) && a.durationInFrames >= 0.8 * fps,
      ),
      pitch:
        draw && drawEnd !== undefined && isPitch
          ? { start: draw.start, end: drawEnd }
          : undefined,
    });
  };

  const walk = (node: ResolvedNode, parent: Frame, path: number[]) => {
    const start = parent.start + node.from;
    const end = start + node.durationInFrames;
    const own = node.animations
      .filter(
        ({ preset }) =>
          ENTER_PRESETS.has(preset) ||
          preset === "fadeOut" ||
          preset === "drawOn",
      )
      .map((animation) => ({
        preset: animation.preset,
        start: start + animation.startFrame,
        frames: Math.max(1, animation.durationInFrames),
      }));
    const frame: Frame = {
      start,
      x: parent.x + num(node.css.left),
      y: parent.y + num(node.css.top),
      width: num(node.css.width) || parent.width,
      height: num(node.css.height),
      steps: [...parent.steps, ...own],
      placed:
        parent.placed &&
        (node.css.position === "absolute" || path.at(-1) === 0),
    };
    if (frame.placed) {
      collectPlaced(node, frame, end, own);
    }
    const moves = node.animations.filter(({ preset }) => preset === "move");
    if (
      node.type === "text" &&
      !textOf(node).trim() &&
      moves.length > 1 &&
      end - start < 0.6 * fps
    ) {
      model.dots.push({ start, end });
    }
    const ink = inkOf(node, frame, parent);
    if (ink && !isBackground(ink)) {
      collectLeaf(node, ink, frame, end, own, path);
    }
    const flows = node.type === "row" || node.type === "column";
    const childFrame = { ...frame, placed: frame.placed && !flows };
    node.children.forEach((child, i) => walk(child, childFrame, [...path, i]));
  };

  const root: Frame = {
    start: 0,
    x: 0,
    y: 0,
    width: video.width,
    height: video.height,
    steps: [],
    placed: true,
  };
  scene.children.forEach((child, i) => walk(child, root, [i]));
  model.leaves.sort((a, b) => a.start - b.start);
  return model;
};
