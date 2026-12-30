# jilang

Describe a video in a YAML file; the engine renders it with
[Remotion](https://remotion.dev). Layout, styling, animation, captions and
timing are all declared there, and animations can be anchored to the words of
the narration.

```yaml
id: 示例视频
format: vertical
fonts:
  display: { google: Noto Sans SC, weights: [500, 900] }
defaults: { font: display, color: "#26221C" }

tracks:
  - { type: audio, id: narration, src: videos/示例视频/voice.mp3 }
  - { type: captions, of: narration, style: { fontSize: 88, bottom: 170 } }

scenes:
  - duration: auto
    style: { background: "#FFF1DC" }
    children:
      - type: text
        text: 快来呀
        ruby: [kuài, lái, ya]
        style: { fontSize: 240 }
        animate: [{ preset: popIn, when: { word: 快来呀 } }]
```

The full language reference is in [`docs/`](docs/README.md).

## Getting started

Needs Node 22 or later, and ffmpeg for `render`, `strip`, `vr` and
`audit:overlap`.

```console
npm install
npm run dev                             # Remotion Studio
npm run render -- 看懂Transformer        # → out/看懂Transformer.mp4
```

Editing a YAML refreshes the Studio.

## The example

[![Highlights of the example video](docs/example.webp)](docs/example.mp4)

[▶ Watch the whole video with sound](docs/example.mp4) (2 minutes)

**看懂Transformer** explains how a transformer works in two minutes. It is also
a tour of the language: each scene starts with a comment that names what it
shows, from templates, word triggers and karaoke to paths that morph.

- [`transformer.yaml`](public/videos/看懂Transformer/transformer.yaml): the video
- [`transformer-theme.yaml`](public/lib/transformer-theme.yaml): its styles and
  templates
- [`make-media.py`](public/videos/看懂Transformer/make-media.py): makes the
  narration with word timings, the music and the background

## Using your own videos

The engine and the videos are separate. Keep your content in its own
repository and point the engine at its public directory in `.env`:

```console
JILANG_PUBLIC_DIR=../my-videos/public
```

Every command then works on that content. The directory looks like this; only
`videos/` has a fixed meaning, and every path in a YAML is relative to it:

```
public/
  videos/<topic>/   the YAML, its narration, caption JSON and own images
  lib/              shared styles and element templates, used by include:
  audio/ fonts/ images/ svg/ …
```

Captions and word timings come from a JSON file next to the narration with the
same name (`voice.mp3` → `voice.json`). jilang only reads them; transcribe and
align in an external editor. The format is described under _Tracks_ in the
reference.

## Commands

| Command                                    |                                                          |
| ------------------------------------------ | -------------------------------------------------------- |
| `npm run dev`                              | Studio, with new videos picked up automatically          |
| `npm run render -- <id> [output] [flags]`  | render and strip container metadata                      |
| `npm run still -- <id> <output> --frame=N` | render one frame                                         |
| `npm run inspect -- <video.yaml>`          | resolve and print the timeline, captions and warnings    |
| `npm run inspect -- --all`                 | check that every video resolves                          |
| `npm run audit:videos`                     | ids, missing assets, cross-video dependencies            |
| `npm run audit:overlap -- <video.yaml>`    | frame-accurate overlap, pacing and timing defects        |
| `npm run vr [-- --update]`                 | compare stills with the content repository's `tests/vr/` |
| `npm test`                                 | engine tests                                             |
| `npm run lint` / `npm run format`          | ESLint, TypeScript and Prettier                          |
| `npm run docs`                             | refresh the tables in `docs/`                            |

## How it works

```
YAML ─→ parse (zod, 2 passes) ─→ resolve (in calculateMetadata)
     ─→ plain-JSON ResolvedVideo ─→ <DslVideo> renders synchronously
```

| Path                |                                                                         |
| ------------------- | ----------------------------------------------------------------------- |
| `src/dsl/`          | the language: `expand/` (templates), `schema/`, `parse.ts`, `resolver/` |
| `src/engine/`       | component definitions and registry, animations, styles, fonts           |
| `src/components/`   | React components, all generic                                           |
| `src/compositions/` | the one composition that plays a resolved video                         |
| `scripts/`          | command-line tools, audits and the docs generator                       |
| `tests/`            | engine tests; `tests/errors/` lists every error message                 |

Contributor rules and invariants are in [`AGENTS.md`](AGENTS.md).

## License

- **The engine** (code, tests and docs) is under the [Apache License 2.0](LICENSE).
- **The example** in `public/` is for reference only: you may read it and run
  it unmodified, but not modify or publish it. See
  [`public/LICENSE.md`](public/LICENSE.md). Fonts there keep their own license.
- **Remotion**, which this engine depends on, has [its own license](https://www.remotion.dev/license);
  some companies need a paid one.
