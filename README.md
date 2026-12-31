# jilang

Describe a video in a YAML file; a native engine draws it on the GPU. Layout,
styling, animation, captions and timing are all declared there, and animations
can be anchored to the words of the narration. The preview window and the
export share the same renderer, so what you see is what you get.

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

Runs on macOS; developed and tested on Apple silicon. You need:

- the Xcode command line tools: `xcode-select --install`
- [Node](https://nodejs.org) 22 or later
- a current [Rust](https://rustup.rs)
- ffmpeg: `brew install ffmpeg`

```console
npm install
npm run dev -- 看懂Transformer           # preview window
npm run render -- 看懂Transformer        # → out/看懂Transformer.mp4
```

**The first run takes a while.** It compiles the engine, including the
[Skia](https://skia.org) graphics library: about five minutes on an Apple M3.
The result stays in `native/target`; later runs start at once.

## The preview

Saving a YAML, or any file the video uses, updates the picture and keeps the
position. Mistakes in the YAML are shown in the window, with their place in the
file.

| Key                 |                                     |
| ------------------- | ----------------------------------- |
| Space               | play or pause                       |
| ← →, with Shift     | one frame, one second               |
| Home, End           | first or last frame                 |
| `[` `]`             | slower or faster, at the same pitch |
| `i` `o`, `x` or Esc | start and end of a loop, no loop    |
| `t`                 | show or hide the transcript         |
| ⌘F or `/`           | find a video                        |
| ⌘E                  | export the open video               |

The list on the left starts with the video that was edited last. Click another
order to sort by it, and click it again to turn it around. The lengths of new
videos appear after a moment. The date is that of the last edit, or of the
creation when sorting by it.

The transcript on the right lists the scenes and the sentences spoken in them,
with their times; click one to go there, or the arrow to fold a scene.
Name the parts of a long scene with `chapter:` and they are listed instead. It comes from the JSON next to the narration, so it also works for
videos without captions.

Sound sets the pace: when a frame is late, the picture skips ahead instead of
falling behind.

## The example

https://github.com/user-attachments/assets/a473dcd7-bdd7-4103-b799-d0714c2d9be2

[Download](docs/example.mp4) (2 minutes)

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

A `<video>` is an id or the path of a YAML file.

| Command                              |                                                          |
| ------------------------------------ | -------------------------------------------------------- |
| `npm run dev [-- <video>]`           | preview; without a name, the last edited video           |
| `npm run render -- <video> [output]` | export, by default to `out/<id>.mp4`                     |
| `npm run still -- <video> <frame> …` | draw single frames to `out/<id>/`                        |
| `npm run inspect -- <video>`         | resolve and print the timeline, captions and warnings    |
| `npm run inspect -- --all`           | check that every video resolves                          |
| `npm run audit:videos`               | ids, missing assets, cross-video dependencies            |
| `npm run audit:overlap -- <video>`   | frame-accurate overlap, pacing and timing defects        |
| `npm run vr [-- --update]`           | compare stills with the content repository's `tests/vr/` |
| `npm test` / `npm run test:native`   | tests of the language / of the engine                    |
| `npm run lint` / `npm run format`    | ESLint, TypeScript and Prettier                          |
| `npm run docs`                       | refresh the tables in `docs/`                            |

`render` takes these options:

- `--quality draft|standard|high`: `draft` is quick, `high` is slow and best
- `--scale 0.5`: a smaller picture
- `--frames 120-240`: only a part
- `--params '{ "accent": "#FF5A36" }'`: other values for the `params` of the YAML

### The cache

`.cache` holds downloaded fonts and small copies of video clips, which keep the
preview fluent; exports read the originals. What was not used for 30 days is
deleted, and so is the oldest part of anything beyond 10 GB. You can delete the
folder at any time.

## How it works

```
YAML ─→ parse (zod, 2 passes) ─→ resolve ─→ plain-JSON ResolvedVideo
     ─→ native engine: animate → lay out → draw ─→ window or mp4
```

| Path             |                                                                         |
| ---------------- | ----------------------------------------------------------------------- |
| `src/dsl/`       | the language: `expand/` (templates), `schema/`, `parse.ts`, `resolver/` |
| `src/engine/`    | component types, animation presets, styles, fonts                       |
| `native/core/`   | the renderer: animation, layout, text, painting, sound                  |
| `native/gpu/`    | Metal, through Skia Graphite                                            |
| `native/export/` | writes videos and stills                                                |
| `native/studio/` | the preview window                                                      |
| `scripts/`       | command-line tools, audits and the docs generator                       |
| `tests/`         | language tests; `tests/errors/` lists every error message               |

Contributor rules and invariants are in [`AGENTS.md`](AGENTS.md).

## License

- **jilang**, including the example video and its media, is under the
  [Apache License 2.0](LICENSE): use, change and publish it freely.
- **The fonts** in `public/fonts/` are under the
  [SIL Open Font License](public/fonts/LICENSE.txt).
