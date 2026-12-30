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

- `npm run lint` and `npm test` gate every change.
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
- **Never animate with CSS transitions or animations** — only
  `useCurrentFrame()` with `interpolate`/`spring`. Use a Remotion
  best-practices skill when available.
- **A new component type needs an approved plan**: what it is, its YAML, and
  why existing components do not suffice.
- **`src/Root.tsx` is generated** by `scripts/gen-root.ts` and gitignored.
- One concern per module. Published videos must keep rendering identically:
  make additions optional, and compare stills before and after a refactor.

## Architecture

- **Everything async or computed happens in `calculateMetadata`.**
  `dsl/load-video.ts` reads the YAML, includes, caption sidecars, media
  durations and lottie data through a `VideoSource`, implemented with `fetch`
  for the browser and with files for scripts. Components never fetch; the only
  `delayRender` is the font gate in `engine/FontLoader.tsx`.
- **`ResolvedVideo` stays plain JSON**, since it crosses the Remotion props
  boundary: presets are referenced by name, all times are integer frames.
- **Authoring keys are expanded before validation.** Order: params, includes
  (the video wins), decorations, `repeat:`, `use:`. The expansion keys are gone
  before zod runs, so the schema stays strict.
- **Validation has two passes**: the envelope (`dsl/schema/`), then each node's
  props against its component's schema (`dsl/parse.ts`). Messages start with
  the YAML path, e.g. `scenes[3].children[1] (text): …`, and say how to fix it.
- **The registry is split**: `engine/definitions.ts` is pure (schemas, default
  styles, child policy), `engine/registry.tsx` maps to React. `@remotion/media`
  has no Node export, so `src/dsl/` and `scripts/` import only the pure half
  and never `Root.tsx`. A component type is one entry in each.
- **The resolver's order matters** (`dsl/resolver/index.ts`): speech, scene
  boundaries and transitions, node windows (triggers and signals), the node
  tree (styles and animations), then audio and caption tracks.

## Invariants

- **Transitions**: the outgoing scene overstays by the transition's duration;
  the incoming one starts exactly at its boundary. Change neither side alone.
- **Node windows nest**: a node renders inside its parent's `<Sequence>`, so
  its window is clamped to the parent's and `from` is relative to the parent.
- **Enter animations hold their hidden state** until they start, so nodes keep
  their layout space. `stagger:` shifts only omitted start times.
- **`word:` triggers match substrings** of whitespace-normalized caption
  tokens, because ASR merges words. Triggers and visible captions come from the
  same tokens; karaoke never splits one token across characters.
- **Style cascade**: component defaults → inherited keys → `class:` left to
  right through `extends` → inline `style:`. All containers are
  `position: relative`, so absolute children pin to their parent.
- **Looped audio** lasts as long as the video, never determines its length, and
  renders with `loopVolumeCurveBehavior="extend"`.
- **Caption page durations are in frames**, not milliseconds.

## Gotchas

- Quote YAML strings that contain `{`, and flow-mapping values with commas.
- Google fonts come from the static allowlist in `engine/fonts.ts`.
- zod is v4: `.default()` takes the output type (`.prefault` for input), and
  recursive schemas use getters on `looseObject`.
