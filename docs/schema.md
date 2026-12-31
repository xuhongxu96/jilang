# Schema

The structural grammar of a video file: the document envelope, scenes and tracks, the per-node envelope, and the shared trigger / animation / param vocabularies. Component-specific props live on the [Components](components.md) page.

## The document

One YAML file below `videos/` is one composition. The full shape:

```yaml
id: 示例视频
title: My video
format: vertical            # vertical | landscape | square | { width, height }
fps: 30

params:                     # named values, referenced as ${name}
  accent: "#FFD23F"

include: [lib/theme.yaml]   # optional shared styles/fonts/elements

fonts:                      # aliases for the `font` style key
  display: { google: Noto Sans SC, weights: [500, 700, 900] }

defaults: { font: display, color: "#26221C" }   # inherited by everything

styles:                     # reusable classes; extends chains, later wins
  card: { background: white, radius: 36 }

elements:                   # reusable node templates
  label: { type: text, class: chip }

decorations:                # named groups, prepended to every scene unless
  ambient:                  # the scene selects (decorations: ambient) or
    - { use: label, text: "draft" }   # opts out (decorations: false)

tracks:                     # continuous media, OUTSIDE scene transitions
  - { type: audio, id: narration, src: voice.mp3 }
  - { type: captions, of: narration }

scenes:                     # the timeline; at least one
  - id: intro
    endAt: 5s
    transition: { type: fade, duration: 0.4s }
    children:
      - { type: text, text: 快来呀, ruby: [kuài, lái, ya] }
```

| Field | Default | Meaning |
| --- | --- | --- |
| `id` | required | Unique name of the video. Commands take it, and exports are named after it. |
| `title` | file name | Title shown in tools. |
| `format` | `vertical` | `vertical` 1080×1920, `landscape` 1920×1080, `square` 1080×1080, or explicit `{ width, height }`. |
| `fps` | `30` | 1–120. All resolved times are integer frames at this rate. |
| `params` | `{}` | Tunable scalars referenced as `${name}` — see [Params](#params). |
| `include` | — | Public-relative shared YAML files; see [Templates & repetition](#templates--repetition). |
| `fonts` | `{}` | Font aliases — see [Fonts](styles.md#fonts). |
| `styles` | `{}` | Reusable classes — see [Styles](styles.md#the-cascade). |
| `elements` | `{}` | Reusable node templates; consumed before validation. |
| `decorations` | `{}` | Named groups of decorative nodes prepended behind scene content; scenes select with `decorations: name \| [names] \| false`. Consumed before validation. |
| `defaults` | `{}` | A style map inherited by every scene and node. |
| `tracks` | `[]` | Continuous audio / captions — see [Tracks](#tracks). |
| `strictLayout` | `true` | Text estimated to be wider than its container is an error; `false` turns that into a warning. |
| `scenes` | required | At least one scene. |

Validation is two-pass: the structural envelope first (durations normalized, triggers tagged), then each node's type-specific props against its component schema. Errors carry YAML paths like `scenes[3].children[1] (text): ruby has 3 entries but text has 4 characters`.

## Durations

Anywhere a duration is expected, three spellings are equivalent and normalize to seconds:

```yaml
duration: 1.5      # bare number = seconds
duration: "1.5s"   # explicit seconds
duration: "500ms"  # milliseconds
```

## Scenes & transitions

| Field | Meaning |
| --- | --- |
| `id` | Names the scene; exposes `scene:<id>.start / .end` signals. Defaults to `scene-N`. |
| `duration` | Scene length, or `"auto"` (= until the tracks end) / `"auto + 1s"` (= tracks end plus an offset). |
| `endAt` | Alternative to `duration`: a trigger for the scene boundary — bare times are *absolute* here, and `word:` triggers let narration cut scenes. Also accepts `"auto"`. |
| `transition` | `{ type: fade \| slide \| wipe, duration: 0.4s, direction? }` into the *next* scene. |
| `class` / `style` | Style the scene root (a full-frame centered flex column: `gap 48, padding 80, background white` by default). |
| `children` | The scene's node tree. |

Every scene except the last needs an end (`duration` or `endAt`). Transitions overlap the *outgoing* scene — the incoming scene starts exactly on its boundary, which keeps word-anchored times frame-exact.

## Tracks

Tracks play continuously *outside* the scene transition series — narration and captions don't flinch when scenes fade.

### audio

| Field | Default | Meaning |
| --- | --- | --- |
| `id` | required | Referenced by captions (`of:`) and `word:` triggers (`in:`). |
| `src` | required | File under `public/`; its duration is probed at metadata time. |
| `volume` | `1` | 0–2 multiplier. |
| `loop` | `false` | Loop to the video duration. Looped tracks do not define `duration: auto` scene ends. |
| `offset` | `0` | Start this audio track later on the timeline. The sibling caption JSON is shifted by the same amount for visible captions, `word:` triggers, karaoke, and ducking. |
| `fadeIn` / `fadeOut` | `0` | Duration of linear fades applied as a multiplier to the track volume curve. |
| `duck` | — | `{ under, to: 0.2, attack: 0.3s, release: 0.8s, gap: 1s }`. Lowers this track under another captioned audio track. |

```yaml
tracks:
  - { type: audio, id: narration, src: voice.mp3, offset: 1s }
  - type: audio
    id: music
    src: bed.mp3
    volume: 0.8
    loop: true
    fadeIn: 0.5s
    fadeOut: 0.5s
    duck: { under: narration, to: 0.2, attack: 0.3s, release: 0.8s, gap: 1s }
```

Ducking uses the `under` track's caption tokens as speech intervals. Adjacent tokens merge when their gap is small enough that attack/release ramps would overlap, then the resolver emits sparse frame/volume points. When a looped track has volume points, the renderer extends the curve across loop iterations.

### captions

| Field | Default | Meaning |
| --- | --- | --- |
| `of` | required | The audio track to caption. |
| `pageDuration` | `1.2s` | Target length of a TikTok-style caption page. |
| `maxWords` | — | Optional maximum number of Latin/digit word tokens on each mono caption page. |
| `balance` | `false` | With `maxWords`: one page per transcript sentence (a pause inside a sentence does not start a new page); a sentence longer than `maxWords` splits into evenly sized pages at nearby clause punctuation, and a page's leading comma moves to the end of the previous page. |
| `bridge` | `0` | Seconds. When the pause between two consecutive pages is at most this long (and no muted page lies between them), the first page stays up until the next starts and the text swaps in place, so the caption box does not blink off and on between sentences. With `captionEntrance: fade`, a page that is not continued fades out. |
| `mute` | — | Phrases whose caption page is hidden — for lines already shown on-screen (a card, chip or karaoke). See below. |
| `translate` | — | Bilingual captions: map spoken sentences to a translation, shown together one sentence per page. See below. |
| `colors` | — | Keyword colours on mono pages: a map from token text to a CSS colour, e.g. `{ 不: "#2878B8", 没有: "#D97732" }`. A transcript token whose alphanumeric text equals a key (case-insensitive) is always drawn in that colour, overriding the base and highlight colours — for colour-coded grammar words that must keep their meaning in the subtitles too. |
| `class` / `style` | — | Styling: `fontSize, color, stroke, bottom, height, highlightColor, fitWidth, accentColor, translation*, rubySize/Color, case…` |

Captions render from the audio file's *sibling* JSON (`voice.mp3` → `voice.json`). **All new videos must use the sentence transcript format** exemplified by `public/videos/看懂Transformer/narration.json`: top-level `sentences`, a stable UUID per sentence, and aligned tokens in each sentence's `characters`. Flat word-level `Caption[]` remains readable only for legacy videos. The flattened aligned tokens power both visible captions and `word:` triggers, so they cannot drift.

### Muting caption pages

`mute` suppresses caption pages whose spoken line is already on the screen as a card, chip or karaoke text. Each entry matches against the page text after both are normalized (alphanumeric, lower-cased — so punctuation, spacing and case never matter), and the whole page is dropped.

- A bare **string** matches as a *substring* and must hit **exactly one** page. If it matches several, resolution fails and asks you to disambiguate — pick a longer unique substring, or use the long form.
- `{ text, occurrences: […] }` selects which matching pages to mute by **1-based index in transcript order** — one or more at once.
- `{ text, whole: true }` switches matching from substring to the **whole page** (exact, after normalization). Combine with `occurrences` as needed.

```yaml
tracks:
  - type: captions
    of: narration
    mute:
      - "already good like this"               # one unique substring → one page
      - { text: at the bottom of a well, occurrences: [3] }  # 3rd match only
      - { text: "You can't", whole: true }     # only a page that IS "You can't"
```

A phrase that matches no page is a warning (usually a typo); an `occurrences` index past the match count is an error.

### Bilingual captions

`translate` turns the caption track bilingual: instead of relying on automatic sentence pagination, you map each spoken sentence to its translation, and the two render together — the original (with pinyin ruby) on top, the translation below — one sentence per page.

- Each entry is `{ line, to }`. `line` is the spoken sentence, annotated with `{汉字|pīn yīn}` ruby; its plain text is matched to a contiguous run of transcript tokens. `to` is the translation.
- Both `line` and `to` may wrap a keyword in `` `backticks` `` to render it in `accentColor` on both lines (the teaching cue). The original karaoke-fills as it's spoken (`highlightColor`); accent keywords keep their accent color.
- Entries are matched **in transcript order** via a forward cursor, so repeated sentences just consume the next occurrence and overlaps are impossible. A line not found in the remaining stream is an error.
- Transcript not covered by any entry still auto-paginates as normal mono captions — so a mixed track (e.g. a Chinese story + an English summary) needs `translate` entries only for the part you want bilingual.
- One entry = one page (no auto-splitting, since a translation isn't word-aligned to the source). An over-long line is a warning telling you to split it.

```yaml
tracks:
  - type: captions
    of: narration
    style: { accentColor: "#CF3A2B", translationColor: "#F4E4C8", translationSize: 54 }
    translate:
      - line: "{他养了很多|tā yǎng le hěn duō}`{羊|yáng}`。"
        to: "He had many `sheep`."
```

## Node envelope

Keys every node accepts, whatever its `type`. Anything else on the node is a type-specific prop (see [Components](components.md)).

<!-- generated: envelope-keys -->

| Key | Meaning |
| --- | --- |
| `type` | Which component renders this node. Required. |
| `id` | Exposes `<id>.appear` / `<id>.disappear` signals for triggers. |
| `chapter` | Names the part of the video that begins when this node appears, for the transcript in the preview. Not drawn. See Chapters. |
| `if` | Boolean; `false` drops the node and its subtree before validation. Idiomatically a param reference: `if: "${showGlosses}"`. |
| `class` | Style class list — `"chip chipBig"` or `[chip, chipBig]`, later wins. |
| `style` | Inline style map; the last cascade layer (wins over classes). |
| `at` | Trigger: when the node appears. Default: scene start. |
| `until` | Trigger: when the node disappears. Default: scene end. |
| `animate` | List of animation specs (see Animations). |
| `stagger` | Container only. Offsets omitted enter/emphasis animation `when:` defaults for each direct child; explicit `when:` and exits are unchanged. |
| `children` | Child nodes — only on container components. |

<!-- /generated -->

### Chapters

The transcript in the preview lists the scenes and the sentences spoken in them. When one scene holds a whole lesson, name its parts with `chapter:`; they are then listed instead of the scene. A chapter begins when its node appears and lasts until the next chapter or scene. What comes before the first one stays under the scene's `id`.

```yaml
scenes:
  - id: lesson
    children:
      - { use: opening, chapter: Opening, until: 70s }
      - { use: tones, chapter: The four tones, at: 70s }
```

It works on nodes at any depth, and changes nothing in the picture or the export.

## Templates & repetition

Authoring-only keys are expanded before zod validation, so the resolver still receives ordinary nodes. The order is: params, includes, decorations, `repeat:`, then `use:`.

### Shared includes

`include:` files are public-relative and may define only `styles`, `fonts` and `elements`. Includes do not include other files; the video file wins when names collide.

```yaml
# videos/示例视频/video.yaml
include: [lib/theme.yaml]

# lib/theme.yaml
styles:
  chip: { background: white, radius: 999 }
elements:
  sparkle: { type: text, text: "sparkle", class: chip }
```

### Elements and use

`elements:` names reusable node templates. A node can `use: name`; the use-site wins over the template. `class:` concatenates template classes first, use-site classes second, and `style:` shallow-merges.

```yaml
elements:
  exampleCard:
    type: card
    class: cardBase
    children:
      - { type: text, text: "${item.label}" }

scenes:
  - children:
      - use: exampleCard
        class: cardBlue
        style: { rotate: -2deg }
```

For structural templates with values that must never be omitted, define a parameterized element with `inputs:` and `template:`. Every declared input is required; missing, unknown, duplicate or undeclared input references fail before zod validation. Exact `${input.name}` references preserve typed YAML values, including arrays and trigger mappings; interpolation inside a larger string accepts scalar inputs only.

```yaml
elements:
  timedGloss:
    inputs: [han, ruby, gloss, glossWhen]
    template:
      type: card
      children:
        - { type: text, text: "${input.han}", ruby: "${input.ruby}" }
        - type: text
          text: "${input.gloss}"
          animate: [ { preset: fadeIn, when: "${input.glossWhen}" } ]

scenes:
  - children:
      - use: timedGloss
        inputs:
          han: 小
          ruby: [ xiǎo ]
          gloss: small
          glossWhen: { word: small, sentence: 62 }
```

### Repeat

`repeat:` clones one node for each scalar or flat scalar-map item. Exact references keep their type; inline references stringify. Available names are `${item}`, `${index}` and `${item.key}`. Repeated ids must interpolate the item or index, nested repeats are rejected, and expansion is capped to keep Studio responsive.

```yaml
- type: grid
  columns: 2
  children:
    - use: exampleCard
      repeat:
        - { label: 快来呀, tone: cardBlue, show: true }
        - { label: 多好啊, tone: cardPink, show: false }
      id: card-${index}
      class: "${item.tone}"
      children:
        - { type: text, text: "${item.label}", if: "${item.show}" }
```

### Decorations

Top-level `decorations:` is a map of named groups, each a list of nodes. Group nodes are deep-cloned and prepended to a scene's children, so they paint behind scene content. Use absolute positioning for watermarks, clouds or background flourishes. By default a scene gets *all* groups (in declaration order); it can select one with `decorations: ambient`, several with `decorations: [frame, ambient]` (in selection order), or none with `decorations: false`.

```yaml
decorations:
  ambient: [ { use: cloud }, { use: sparkle } ]
  frame: [ { use: border } ]

scenes:
  - children: [...]                  # gets ambient + frame
  - decorations: ambient             # just the clouds & sparkles
    children: [...]
  - decorations: false               # bare scene
    children: [...]
```

## Triggers

One grammar everywhere a moment is named: `at:` / `until:` on nodes, `when:` on animations, `endAt:` on scenes.

| Form | Meaning |
| --- | --- |
| `1.5s`, `500ms`, `2` | Scene-local time (absolute for scene `endAt:`). |
| `{ global: 12s }` | Absolute video time. |
| `{ word: 啊, occurrence: 2, sentence: 12, edge: start, offset: -0.2s, in: narration }` | When a caption token is spoken. `occurrence` is 1-based (default 1) and is counted only inside optional 1-based `sentence`. Use `sentenceId` instead for a stable sentence id. `edge` is `start` (default) or `end`; `in:` may be omitted with a single captioned track. |
| `{ signal: cardA.appear, offset: 0.3s }` | Another node's lifecycle: `<id>.appear / .disappear`, or `scene:<id>.start / .end`. References may chain; true cycles are errors. |

**Word matching is substring-based** on whitespace-normalized caption tokens. ASR output may merge words or contain transcript variants, so anchor on a stable substring.

## Karaoke text

`karaoke:` on a `text` node aligns that node's text against a captioned audio track and embeds character ranges in the resolved props. At render time, already-spoken ranges use the inherited `highlightColor` style key (default `#39E508`).

```yaml
tracks:
  - { type: audio, id: narration, src: voice.mp3 }

scenes:
  - children:
      - type: text
        text: 真好看啊
        karaoke: { in: narration, occurrence: 1 }
        style: { highlightColor: "#39E508" }
```

The matcher normalizes both the node text and caption tokens to alphanumeric lowercase streams, then finds the requested contiguous token run. Chinese caption tokens often cover several characters and English tokens cover whole words; each caption token becomes one highlight range, so its timing is not split across characters. Punctuation is attached to the preceding range.

## Animations

Each entry in a node's `animate:` list is `{ preset, when?, duration?, easing?, direction? }` with easing `linear | in | out | inOut | smooth | bouncy` (`in`/`out`/`inOut` are the cubic family, `smooth` a strong decelerate, `bouncy` a spring) and direction `left | right | up | down`. `crop` takes a `to:` rect; `shake` takes an `options:` map of numeric knobs (see its row).

<!-- generated: presets -->

| Preset | Kind | Duration | Easing | Direction | Effect |
| --- | --- | --- | --- | --- | --- |
| `fadeIn` | enter | 0.4s | smooth | up | Opacity 0 → 1. |
| `fadeOut` | exit | 0.4s | smooth | up | Opacity 1 → 0. |
| `popIn` | enter | 0.5s | bouncy | up | Scales up from nothing, overshooting with the bouncy easing. |
| `slideIn` | enter | 0.5s | smooth | right | Slides in from `direction:` while fading in. `options: { distance }` sets the travel in px (default 30% of the smaller video side). |
| `slideOut` | exit | 0.5s | smooth | left | Slides out toward `direction:` while fading out. `options: { distance }` sets the travel in px. |
| `pulse` | emphasis | 0.6s | linear | up | One gentle scale pulse (+12%) — emphasis, not entrance. `options: { amount }` sets the peak gain (0.08 = +8%). |
| `wiggle` | emphasis | 0.6s | linear | up | A decaying rotation shake. `options: { amount }` sets the peak angle in degrees (default 6; 1–3 reads as a gentle sway). |
| `move` | emphasis | 0.8s | inOut | right | Glides by `options: { x, y, scale, rotate }` and stays there — offsets in px and degrees, relative to the node's own layout. Entries chain, so a node can visit several places; give a child the opposite `x`/`y` to hold its content still inside a moving, clipped parent (a travelling lens). |
| `shake` | emphasis | 0.8s | linear | up | Noisy random jitter (translate + rotate) under a ramp-in/out envelope with a tiny punch-in scale — an earthquake/impact shake. Tunable via `options: { x, y, rotate, scale, freq }` (per-axis max displacement in px, max degrees, punch-in scale, jitter frequency). |
| `drawOn` | enter | 0.8s | linear | right | Reveals SVG annotation strokes by animating their draw progress. |
| `drawOff` | exit | 0.5s | linear | right | Exit counterpart of `drawOn`: the stroke, or an image with `reveal`, retracts along its path. |
| `morph` | enter | 0.8s | inOut | right | Shape paths only — bends the line into `path: "M x y C …"`. List several to keep reshaping one line; each resumes from where the previous settled. All curves must be a single absolute cubic stroke with the same number of segments as `d`. |
| `crop` | enter | 1.2s | out | right | Image only — glides the visible crop rect to `to: [x, y, w, h]` (a focus-zoom). List several to move between regions over time; each resumes from where the previous settled (or the static `crop` rect). |

<!-- /generated -->

*Enter* presets hold their hidden state until `when:` fires, so a card that pops in at a spoken word still reserves its layout space from scene start — prefer `animate:` over a late `at:` for in-flow elements to avoid reflow. *Exit* presets default to ending when the node disappears.

```yaml
- type: card
  animate:
    - { preset: popIn, when: { word: 快来呀 } }
    - { preset: pulse, when: { signal: cardA.appear, offset: 1s } }
    - { preset: fadeOut }   # exit: ends when the node disappears
```

## Stagger

`stagger:` on a container offsets default animation starts for its rendered direct children. For child index `i`, omitted `when:` on enter/emphasis animations in that child's subtree defaults to the child node start plus `i * stagger`. Explicit `when:` values are untouched, exit animations stay end-anchored, and nested staggered containers accumulate offsets.

```yaml
- type: column
  stagger: 0.3s
  children:
    - { type: text, text: One, animate: [ { preset: popIn } ] }   # starts at 0.0s
    - { type: text, text: Two, animate: [ { preset: popIn } ] }   # starts at 0.3s
    - { type: text, text: Three, animate: [ { preset: popIn } ] } # starts at 0.6s
```

Use `stagger` for repeated cards and bullet reveals where layout should be present from scene start but entrance animations should cascade.

## Params

The `params:` block declares tunable scalars; reference them anywhere as `${name}`. Substitution happens *before* validation, and a string that is exactly `${name}` keeps the param's type — numbers stay numbers, booleans stay booleans (that's how `if: "${flag}"` works). Values are strings, numbers or booleans:

```yaml
params:
  accent: "#FFD23F"
  captionSize: 88
  showGlosses: true

tracks:
  - { type: captions, of: narration,
      style: { fontSize: "${captionSize}", highlightColor: "${accent}" } }

scenes:
  - children:
      - { type: text, text: Come here!, if: "${showGlosses}" }
```

Edit values in the YAML, or override them for one export: `npm run render -- 示例视频 --params '{ "accent": "#FF5A36" }'`.
