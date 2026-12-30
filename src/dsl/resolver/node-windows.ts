// Resolves when every node appears and disappears (absolute frames). Nodes may
// be anchored on each other's lifecycle signals, so signal references are
// settled as a fixed point over the whole video.

import { RawNode, RawTrigger, SignalTrigger } from "../types";
import { ResolveContext } from "./context";
import { Speech } from "./speech";
import { resolveMarkerTrigger, resolveWordTrigger } from "./speech-triggers";
import { SceneSpan } from "./timeline";

// A node with its window before clamping to the parent (see nodes.ts).
export interface NodeWork {
  raw: RawNode;
  path: string;
  sceneIndex: number;
  at: number;
  until: number;
  children: NodeWork[];
}

export type TriggerResolver = (
  trigger: RawTrigger,
  sceneIndex: number,
  path: string,
) => number;

type Slot = "at" | "until";
type Pending = { work: DraftWork; slot: Slot; trigger: SignalTrigger };
type DraftWork = Omit<NodeWork, Slot | "children"> &
  Partial<Pick<NodeWork, Slot>> & { children: DraftWork[] };

interface NodeIndex {
  sceneWork: DraftWork[][];
  allWork: DraftWork[];
  nodeIds: Set<string>;
  sceneIds: Set<string>;
}

const indexNodes = (ctx: ResolveContext, spans: SceneSpan[]): NodeIndex => {
  const { scenes } = ctx.spec;
  const sceneIds = new Set<string>();
  const nodeIds = new Set<string>();
  const allWork: DraftWork[] = [];

  scenes.forEach((scene, i) => {
    if (scene.id && sceneIds.has(scene.id)) {
      ctx.fail(`${spans[i].path}: duplicate scene id "${scene.id}"`);
    }
    if (scene.id) {
      sceneIds.add(scene.id);
    }
  });

  const collect = (
    raw: RawNode,
    path: string,
    sceneIndex: number,
  ): DraftWork => {
    const work: DraftWork = { raw, path, sceneIndex, children: [] };
    allWork.push(work);
    if (raw.id) {
      if (nodeIds.has(raw.id) || sceneIds.has(raw.id)) {
        ctx.fail(`${path}: duplicate id "${raw.id}"`);
      }
      nodeIds.add(raw.id);
    }
    work.children = (raw.children ?? []).map((child, i) =>
      collect(child, `${path}.children[${i}]`, sceneIndex),
    );
    return work;
  };
  const sceneWork = scenes.map((scene, si) =>
    scene.children.map((node, ni) =>
      collect(node, `scenes[${si}].children[${ni}]`, si),
    ),
  );
  return { sceneWork, allWork, nodeIds, sceneIds };
};

export const resolveNodeWindows = (
  ctx: ResolveContext,
  speech: Speech,
  spans: SceneSpan[],
): { sceneWork: NodeWork[][]; resolveTrigger: TriggerResolver } => {
  const { sceneWork, allWork, nodeIds, sceneIds } = indexNodes(ctx, spans);

  const knownSignals = new Set([
    ...[...nodeIds].flatMap((id) => [`${id}.appear`, `${id}.disappear`]),
    ...[...sceneIds].flatMap((id) => [`scene:${id}.start`, `scene:${id}.end`]),
  ]);
  const signals = new Map<string, number>();
  ctx.spec.scenes.forEach((scene, i) => {
    if (scene.id) {
      signals.set(`scene:${scene.id}.start`, spans[i].start);
      signals.set(`scene:${scene.id}.end`, spans[i].end);
    }
  });

  // Undefined only for a known signal that is not published yet.
  const tryResolve = (
    trigger: RawTrigger,
    sceneIndex: number,
    path: string,
  ): number | undefined => {
    switch (trigger.kind) {
      case "time":
        return spans[sceneIndex].start + ctx.toFrames(trigger.seconds);
      case "global":
        return ctx.toFrames(trigger.seconds);
      case "word":
        return resolveWordTrigger(ctx, speech, trigger, path);
      case "marker":
        return resolveMarkerTrigger(ctx, speech, trigger, path);
      case "signal": {
        if (!knownSignals.has(trigger.signal)) {
          ctx.fail(
            `${path}: unknown signal "${trigger.signal}". Signals look like "<nodeId>.appear", "<nodeId>.disappear", "scene:<sceneId>.start" or "scene:<sceneId>.end" (known ids: ${[...nodeIds, ...sceneIds].sort().join(", ") || "none"})`,
          );
        }
        const base = signals.get(trigger.signal);
        return base === undefined
          ? undefined
          : base + ctx.toFrames(trigger.offsetSeconds);
      }
    }
  };

  const publish = ({ raw, at, until }: DraftWork) => {
    if (raw.id && at !== undefined && until !== undefined) {
      signals.set(`${raw.id}.appear`, at);
      signals.set(`${raw.id}.disappear`, until);
    }
  };

  let pending: Pending[] = [];
  for (const work of allWork) {
    const span = spans[work.sceneIndex];
    const defaults = { at: span.start, until: span.sequenceEnd };
    for (const slot of ["at", "until"] as const) {
      const trigger = work.raw[slot];
      work[slot] = trigger
        ? tryResolve(trigger, work.sceneIndex, `${work.path}.${slot}`)
        : defaults[slot];
      if (work[slot] === undefined) {
        pending.push({ work, slot, trigger: trigger as SignalTrigger });
      }
    }
    publish(work);
  }

  while (pending.length > 0) {
    const unresolved = pending.filter(({ work, slot, trigger }) => {
      work[slot] = tryResolve(trigger, work.sceneIndex, work.path);
      publish(work);
      return work[slot] === undefined;
    });
    if (unresolved.length === pending.length) {
      ctx.fail(
        `signal triggers form a cycle and cannot be resolved: ${unresolved
          .map((p) => `${p.work.path}.${p.slot} → "${p.trigger.signal}"`)
          .join(", ")}`,
      );
    }
    pending = unresolved;
  }

  return {
    sceneWork: sceneWork as NodeWork[][],
    resolveTrigger: (trigger, sceneIndex, path) =>
      tryResolve(trigger, sceneIndex, path) ??
      // Every signal is published once the fixed point is reached.
      ctx.fail(`${path}: signal trigger could not be resolved`),
  };
};
