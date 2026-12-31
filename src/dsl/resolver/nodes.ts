// Builds the resolved node tree: windows nested inside the parent's, the style
// cascade threaded down the walk, and time-dependent props filled in.

import { definitions } from "../../engine/definitions";
import { mergeStyles, pickInherited } from "../../engine/styles";
import { extractNodeProps } from "../envelope";
import { Rect, ResolvedNode, StyleMap } from "../types";
import {
  resolveAnimations,
  resolveCropKeyframes,
  resolveMorphKeyframes,
} from "./animations";
import { ResolveContext } from "./context";
import { resolveKaraoke } from "./karaoke";
import { checkRowBounds, checkTextBounds, contentWidth } from "./layout-bounds";
import { NodeWork, TriggerResolver } from "./node-windows";
import { Speech } from "./speech";

const LOTTIE_SIZE_WARNING = 1_500_000;

// What a node receives from its parent (or from its scene, at the top level).
interface ParentFrame {
  kind: "scene" | "parent";
  at: number;
  until: number;
  inherited: StyleMap;
  staggerOffset: number;
  availableWidth: number;
}

export type NodeBuilder = (
  work: NodeWork,
  parent: ParentFrame,
) => ResolvedNode | null;

export const createNodeBuilder = (
  ctx: ResolveContext,
  speech: Speech,
  resolveTrigger: TriggerResolver,
  lottieDataBySrc: Record<string, unknown>,
): NodeBuilder => {
  // Each node renders inside its parent's <Sequence>, so its window is clamped
  // to the parent's; without its own at/until it simply shares it.
  const clampWindow = (work: NodeWork, parent: ParentFrame) => {
    if (
      work.at < parent.at &&
      (parent.kind === "scene" || work.raw.at !== undefined)
    ) {
      const early = `${work.path}: appears ${parent.at - work.at} frames before`;
      ctx.warn(
        parent.kind === "scene"
          ? `${early} its scene starts — clamped to the scene start`
          : `${early} its parent — clamped to the parent's start`,
      );
    }
    const at = Math.max(work.at, parent.at);
    const until = Math.min(work.until, parent.until);
    if (at >= parent.until || until <= at) {
      ctx.warn(
        `${work.path}: has no visible window inside its scene (frames ${parent.at}–${parent.until}) — dropped`,
      );
      return null;
    }
    return { at, until };
  };

  const checkedLotties = new Set<string>();
  const lottieData = (src: string, path: string): unknown => {
    const data = lottieDataBySrc[src];
    if (data === undefined) {
      ctx.fail(`${path}: lottie animation "${src}" was not loaded`);
    }
    if (!checkedLotties.has(src)) {
      checkedLotties.add(src);
      const bytes = JSON.stringify(data).length;
      if (bytes > LOTTIE_SIZE_WARNING) {
        ctx.warn(
          `lottie animation "${src}" is ${(bytes / 1e6).toFixed(1)} MB of JSON (embedded in the composition props) — consider optimizing it`,
        );
      }
    }
    return data;
  };

  const resolveProps = (
    work: NodeWork,
    at: number,
    componentProps: Record<string, unknown>,
  ): Record<string, unknown> => {
    const { raw, path } = work;
    const props = { ...extractNodeProps(raw), ...componentProps };
    const resolved = {
      cropKeyframes: resolveCropKeyframes(
        ctx,
        resolveTrigger,
        work,
        at,
        props.crop as Rect | undefined,
      ),
      morphKeyframes: resolveMorphKeyframes(
        ctx,
        resolveTrigger,
        work,
        at,
        props.d,
      ),
      karaokeRanges:
        raw.type === "text"
          ? resolveKaraoke(ctx, speech, raw, props, at, path)
          : undefined,
      animationData:
        raw.type === "lottie" ? lottieData(String(props.src), path) : undefined,
    };
    for (const [key, value] of Object.entries(resolved)) {
      if (value !== undefined) {
        props[key] = value;
      }
    }
    return props;
  };

  const buildNode: NodeBuilder = (work, parent) => {
    const window = clampWindow(work, parent);
    if (!window) {
      return null;
    }
    const { raw, path } = work;
    const { availableWidth, inherited, staggerOffset } = parent;
    const style = mergeStyles(
      definitions[raw.type].defaults,
      inherited,
      ctx.classStyle(raw.class, path),
      raw.style,
    );
    const { css, componentProps } = ctx.css(style, path);
    checkTextBounds(ctx, raw, css, availableWidth, path);

    const stagger = raw.stagger ? ctx.toFrames(raw.stagger) : 0;
    const childFrame = {
      ...window,
      kind: "parent" as const,
      inherited: mergeStyles(inherited, pickInherited(style)),
      availableWidth: contentWidth(availableWidth, css),
    };
    const children: ResolvedNode[] = [];
    for (const child of work.children) {
      // Dropped children do not consume a stagger step.
      const node = buildNode(child, {
        ...childFrame,
        staggerOffset: staggerOffset + children.length * stagger,
      });
      if (node) {
        children.push(node);
      }
    }
    checkRowBounds(ctx, raw, css, availableWidth, children, path);

    return {
      type: raw.type,
      key: path,
      from: window.at - parent.at,
      durationInFrames: window.until - window.at,
      css,
      props: resolveProps(work, window.at, componentProps),
      animations: resolveAnimations(
        ctx,
        resolveTrigger,
        work,
        window,
        staggerOffset,
      ),
      children,
      ...(raw.chapter ? { chapter: raw.chapter } : {}),
    };
  };
  return buildNode;
};
