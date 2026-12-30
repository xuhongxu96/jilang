import type { CaptionWithSentence } from "../../../src/dsl/caption-sidecar";
import { ResolvedScene } from "../../../src/dsl/types";
import { Report } from "./report";
import { SceneModel } from "./scene-model";

// Coexisting longer than this is a layout, not a transition.
export const TRANSITION_SECONDS = 1.5;

export class SceneContext {
  constructor(
    readonly scene: ResolvedScene,
    readonly model: SceneModel,
    readonly tracks: CaptionWithSentence[][],
    readonly fps: number,
    private readonly report: Report,
  ) {}

  // Milliseconds on the video's timeline → scene-local frame.
  frameOf(ms: number): number {
    return Math.round((ms / 1000) * this.fps) - this.scene.from;
  }

  error(frame: number, kind: string, message: string): void {
    this.report.error(this.scene.from + frame, kind, message);
  }

  warn(frame: number, kind: string, message: string): void {
    this.report.warn(this.scene.from + frame, kind, message);
  }
}
