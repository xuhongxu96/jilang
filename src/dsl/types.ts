// Core data shapes of the YAML DSL.
//
// Raw* types are what the zod schemas produce from the YAML document
// (durations already normalized to seconds). Resolved* types are the
// plain-JSON output of the resolver: everything is in absolute or
// scene-local *frames*, all styles are flattened, and no functions,
// Maps or class instances appear anywhere — the composition renders
// them purely synchronously.

import type { Curve } from "../engine/curves";

// Error reporter that never returns. Annotate parameters with it so TypeScript
// treats a call as the end of the control flow.
export type Fail = (message: string) => never;

export type StyleValue = string | number;
export type StyleMap = Record<string, StyleValue>;

export type EasingName =
  | "linear"
  | "in"
  | "out"
  | "inOut"
  | "smooth"
  | "bouncy";
export type DirectionName = "left" | "right" | "up" | "down";
type TransitionType = "fade" | "slide" | "wipe";

// ---------------------------------------------------------------------------
// Triggers
// ---------------------------------------------------------------------------

export type RawTrigger =
  // Bare duration. Scene-local for node `at`/`until`/`when`; absolute for
  // scene `endAt`.
  | { kind: "time"; seconds: number }
  | { kind: "global"; seconds: number }
  | {
      kind: "word";
      word: string;
      track?: string;
      sentence?: number;
      sentenceId?: string;
      occurrence: number;
      edge: "start" | "end";
      offsetSeconds: number;
    }
  | { kind: "signal"; signal: string; offsetSeconds: number }
  // Named marker supplied in the caption sidecar JSON. Each marker appears exactly once,
  // so no occurrence counting is needed — the resolver finds the
  // caption entry whose "markers" array includes the name.
  | { kind: "marker"; marker: string; track?: string; offsetSeconds: number };

export type WordTrigger = Extract<RawTrigger, { kind: "word" }>;
export type SignalTrigger = Extract<RawTrigger, { kind: "signal" }>;
export type MarkerTrigger = Extract<RawTrigger, { kind: "marker" }>;

// ---------------------------------------------------------------------------
// Raw spec (validated YAML)
// ---------------------------------------------------------------------------

export interface RawAnimation {
  preset: string;
  when?: RawTrigger;
  duration?: number; // seconds
  easing?: EasingName;
  direction?: DirectionName;
  to?: number[]; // crop preset only: target view rect [x, y, w, h]
  path?: string; // morph preset only: target curve ("M x y C …")
  options?: Record<string, number>; // per-preset numeric knobs (e.g. shake x/y)
}

export interface RawNode {
  type: string;
  id?: string;
  // Conditional include — usually written as if: "${someBooleanParam}";
  // nodes with if === false are dropped during parsing.
  if?: boolean;
  class?: string[];
  style?: StyleMap;
  at?: RawTrigger;
  until?: RawTrigger;
  animate?: RawAnimation[];
  stagger?: number; // seconds; shifts default enter/emphasis animation timing for direct children
  children?: RawNode[];
  // Type-specific props (validated in pass 2 against the registry schema).
  [key: string]: unknown;
}

interface RawTransition {
  type: TransitionType;
  duration: number; // seconds
  direction?: DirectionName;
}

export interface RawScene {
  id?: string;
  duration?: number | "auto" | { kind: "auto"; offsetSeconds: number }; // seconds
  endAt?: RawTrigger | "auto";
  transition?: RawTransition;
  class?: string[];
  style?: StyleMap;
  children: RawNode[];
}

export interface RawAudioTrack {
  type: "audio";
  id: string;
  src: string;
  volume: number;
  loop: boolean;
  offset: number; // timeline shift for the media and sibling captions (seconds)
  from?: number; // playback window start (seconds); default 0
  to?: number; // playback window end (seconds); default total duration
  fadeIn: number;
  fadeOut: number;
  duck?: {
    under: string;
    to: number;
    attack: number;
    release: number;
    gap: number;
  };
}

export interface RawCaptionsTrack {
  type: "captions";
  id?: string;
  of: string;
  class?: string[];
  style?: StyleMap;
  pageDuration: number; // seconds
  maxWords?: number; // hard cap for mono caption-page Latin/digit word tokens
  balance?: boolean; // split long sentences into even chunks, preferring punctuation
  bridge?: number; // seconds: close shorter gaps between consecutive pages (no blink)
  // Phrases whose caption page is suppressed — use when that spoken line is
  // already shown on-screen (e.g. an example-sentence card). Matched against
  // the normalized (alphanumeric, lower-cased) page text: a substring by
  // default, or the whole page when `whole: true`. A bare string must match
  // exactly one page; { text, occurrences } disambiguates a phrase that matches
  // several (1-based, transcript order; one or more).
  mute?: (string | { text: string; occurrences?: number[]; whole?: boolean })[];
  // Bilingual captions: each entry maps one spoken line (annotated with ruby +
  // `accent` keyword spans) to its translation. `line`'s plain text is matched
  // to a contiguous transcript token run (in order, forward cursor) and becomes
  // one bilingual page; uncovered transcript still auto-paginates.
  translate?: { line: string; to: string }[];
  // Keyword colours for mono caption pages: a transcript token whose
  // alphanumeric text equals a key (case-insensitive) is always drawn in that
  // colour — e.g. a lesson's colour-coded grammar words.
  colors?: Record<string, string>;
}

type RawTrack = RawAudioTrack | RawCaptionsTrack;

export type FontSpec =
  | { google: string; weights?: string[] }
  | { file: string; family?: string; weight?: string; style?: string };

export interface StyleClassRaw {
  extends: string[];
  props: StyleMap;
}

export type ParamValue = string | number | boolean;
export type ParamMap = Record<string, ParamValue>;

export interface RawSpec {
  title?: string;
  format: { width: number; height: number };
  fps: number;
  // false: estimated text overflow is a warning instead of an error.
  strictLayout: boolean;
  // Effective params (declared defaults merged with --props overrides);
  // substitution has already been applied when a RawSpec exists.
  params: ParamMap;
  fonts: Record<string, FontSpec>;
  styles: Record<string, StyleClassRaw>;
  defaults: StyleMap;
  tracks: RawTrack[];
  scenes: RawScene[];
}

// ---------------------------------------------------------------------------
// Resolved video (plain JSON, frame-exact)
// ---------------------------------------------------------------------------

export interface ResolvedFont {
  family: string; // CSS font-family to use
  source:
    | { kind: "google"; name: string; weights?: string[] }
    | { kind: "file"; file: string; weight?: string; style?: string };
}

export interface ResolvedAnimation {
  preset: string;
  startFrame: number; // relative to the node's own sequence
  durationInFrames: number;
  easing: EasingName;
  direction?: DirectionName;
  options?: Record<string, number>; // per-preset numeric knobs (e.g. shake x/y)
}

// One segment of a keyframe chain, in node-local frames.
export interface Keyframe<T> {
  from: T;
  to: T;
  startFrame: number;
  durationInFrames: number;
  easing: EasingName;
}

// View rectangle [x, y, w, h] as 0–1 fractions of the displayed frame.
export type Rect = [number, number, number, number];
export type CropKeyframe = Keyframe<Rect>;
export type MorphKeyframe = Keyframe<Curve>;

export interface KaraokeRange {
  fromChar: number;
  toChar: number;
  startMs: number;
  endMs: number;
}

export interface ResolvedNode {
  type: string;
  key: string;
  from: number; // scene-local frames
  durationInFrames: number;
  css: StyleMap; // DOM-ready CSS (camelCase keys)
  props: Record<string, unknown>;
  animations: ResolvedAnimation[];
  children: ResolvedNode[];
}

export interface ResolvedTransition {
  type: TransitionType;
  durationInFrames: number;
  direction?: DirectionName;
}

export interface ResolvedScene {
  id: string;
  from: number; // absolute start frame (for reference/debugging)
  durationInFrames: number; // includes the overstay of transitionAfter
  css: StyleMap;
  children: ResolvedNode[];
  transitionAfter?: ResolvedTransition;
}

export interface ResolvedCaptionToken {
  text: string;
  fromMs: number;
  toMs: number;
}

// One glyph of a bilingual caption's primary (hanzi) line: a character with
// optional ruby, an accent (keyword) flag, and its spoken-time window for the
// karaoke sweep. Punctuation/space inherits the preceding character's window.
export interface ResolvedCaptionGlyph {
  char: string;
  ruby?: string;
  accent?: boolean;
  fromMs: number;
  toMs: number;
}

export interface ResolvedCaptionPage {
  from: number; // absolute frames
  durationInFrames: number;
  startMs: number;
  text: string;
  tokens: ResolvedCaptionToken[];
  // Bilingual pages (from a captions `translate` entry): the primary line as
  // ruby/accent glyphs plus the translation line as accent-tagged spans. When
  // present, CaptionPage renders the two-line bilingual layout instead of the
  // plain token spans.
  glyphs?: ResolvedCaptionGlyph[];
  translation?: { text: string; accent?: boolean }[];
  // Set by a captions `bridge`: this page starts exactly where the previous
  // one ended (no entrance animation), and/or the next page continues it (no
  // exit fade).
  continued?: boolean;
  heldOpen?: boolean;
}

export interface ResolvedAudioTrack {
  kind: "audio";
  id: string;
  src: string;
  volume: number;
  loop: boolean;
  startFrame: number; // absolute frame the track's playback window begins at
  durationInFrames: number; // length of that window
  volumePoints?: Array<{ frame: number; volume: number }>;
}

export interface ResolvedCaptionsTrack {
  kind: "captions";
  id: string;
  pages: ResolvedCaptionPage[];
  css: StyleMap;
  props: Record<string, unknown>;
}

type ResolvedTrack = ResolvedAudioTrack | ResolvedCaptionsTrack;

export interface ResolvedVideo {
  title: string;
  width: number;
  height: number;
  fps: number;
  durationInFrames: number;
  fonts: ResolvedFont[];
  tracks: ResolvedTrack[];
  scenes: ResolvedScene[];
  warnings: string[];
}

// Props of the DslVideo composition. `spec` is null until calculateMetadata
// has run; afterwards it carries the fully resolved video. (A type alias —
// not an interface — so it satisfies Remotion's Record<string, unknown>.)
export type DslCompositionProps = {
  yamlFile: string;
  // Optional one-off overrides of the YAML's params: block, passed via --props.
  params?: ParamMap;
  spec?: ResolvedVideo | null;
};
