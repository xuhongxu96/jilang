# Agent instructions

The single source of agent rules for this repository; `CLAUDE.md` imports it.
Setup, commands and the directory map are in `README.md`; the language
reference is in `docs/`.

This repository is the engine only, and it is public. Videos live in a separate
content repository selected by `JILANG_PUBLIC_DIR` in `.env`; for work on a
video, follow the instructions there. `public/` here holds one example and
its dependencies. Do not add other videos or media, personal paths, account
names, or details of anyone's content repository.

## Checks

- `npm run lint` and `npm test` gate every change; for changes in `native/`,
  also `npm run test:native`. No warnings, neither from ESLint nor from Clippy.
- After changing components, styles, animations or the resolver, also run
  `npm run inspect -- --all` and `npm run vr` against the content repository.
- After changing a component, prop, preset, style key or envelope key, update
  `scripts/docs/` and run `npm run docs`. The build fails when the prose and
  the code list different names. Prose in `docs/*.md` is written by hand;
  never edit between the `<!-- generated -->` markers.
- New validation needs a case in `tests/errors/`.

## Rules

- **Nothing video-specific in code.** Colors, sizes, positions, timing and text
  belong in the YAML. A missing capability becomes a generic prop or style key.
- **Every frame is a pure function of its number.** No state that carries over
  from frame to frame, no clocks, no randomness without a fixed seed.
- **A new component type needs an approved plan**: what it is, its YAML, and
  why existing components do not suffice.
- **Unknown style keys are errors.** `src/engine/style-keys.json` lists the CSS
  properties; a Rust test checks that `native/core/src/style/` draws each one.
- One concern per module. Published videos must keep their look: line breaks stay
  the same and nothing moves by more than two pixels. Make additions optional,
  and compare stills before and after a refactor.

## Architecture

- **TypeScript decides, Rust draws.** `dsl/load-video.ts` reads the YAML,
  includes, caption sidecars, media durations and lottie data through a
  `VideoSource`; the native programs receive the resulting `ResolvedVideo` and
  know nothing about the language.
- **`ResolvedVideo` is plain JSON**: presets are referenced by name, all times
  are integer frames. `native/core/src/spec.rs` mirrors it.
- **One renderer.** `native/core` turns a frame number into a picture;
  `native/export` and `native/studio` only differ in where it goes. The preview
  may lower the resolution to keep up, but sound and picture stay in sync.
- **Authoring keys are expanded before validation.** Order: params, includes
  (the video wins), decorations, `repeat:`, `use:`. The expansion keys are gone
  before zod runs, so the schema stays strict.
- **Validation has two passes**: the envelope (`dsl/schema/`), then each node's
  props against its component's schema (`dsl/parse.ts`). Messages start with
  the YAML path, e.g. `scenes[3].children[1] (text): …`, and say how to fix it.
- **A component type has two halves**: `engine/definitions.ts` (schema, default
  styles, child policy) and a file in `native/core/src/nodes/`. Animation presets
  likewise: defaults in `engine/animations.ts`, motion in
  `native/core/src/animate.rs`.
- **The resolver's order matters** (`dsl/resolver/index.ts`): speech, scene
  boundaries and transitions, node windows (triggers and signals), the node
  tree (styles and animations), then audio and caption tracks.

## Invariants

- **Transitions**: the outgoing scene overstays by the transition's duration;
  the incoming one starts exactly at its boundary. Change neither side alone.
- **Node windows nest**: a node lives inside its parent's window, so
  its window is clamped to the parent's and `from` is relative to the parent.
- **Enter animations hold their hidden state** until they start, so nodes keep
  their layout space. `stagger:` shifts only omitted start times.
- **`word:` triggers match substrings** of whitespace-normalized caption
  tokens, because ASR merges words. Triggers and visible captions come from the
  same tokens; karaoke never splits one token across characters.
- **Style cascade**: component defaults → inherited keys → `class:` left to
  right through `extends` → inline `style:`. A later shorthand replaces earlier
  longhands. All containers are `position: relative`, so absolute children pin
  to their parent.
- **Looped audio** lasts as long as the video, and never determines its length.
- **Caption page durations are in frames**, not milliseconds.

## Gotchas

- Quote YAML strings that contain `{`, and flow-mapping values with commas.
- `cargo test` without `--release` compiles Skia a second time. Use
  `npm run test:native`.
- Google fonts arrive in slices by Unicode range; an accented letter may be in
  another file than its base letter.
- zod is v4: `.default()` takes the output type (`.prefault` for input), and
  recursive schemas use getters on `looseObject`.
