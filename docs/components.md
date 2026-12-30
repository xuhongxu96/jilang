# Components

Every node in a scene has a `type:` naming one of the components below, plus the shared [envelope keys](schema.md#node-envelope) (`id, if, class, style, at, until, animate, stagger, children`). Type-specific props sit directly on the node and are validated against the component's schema with friendly YAML-path errors. Components are registered in `src/engine/definitions.ts` (schema + default styles, pure) and `src/engine/registry.tsx` (React component) — adding a type is one entry in each.

<!-- generated: component-list -->

| Type | Kind | Summary |
| --- | --- | --- |
| [`audio`](#audio) | leaf | Scene-scoped sound effect or music. |
| [`badge`](#badge) | container | Round numbered chip, made to pin over a corner. |
| [`banner`](#banner) | container | Dark pill-shaped row for labels and rule statements. |
| [`box`](#box) | container | Neutral flex container (column, tighter gap). |
| [`card`](#card) | container | White rounded panel with padding and a soft shadow. |
| [`column`](#column) | container | Vertical flex container. |
| [`grid`](#grid) | container | Equal-width column grid for card layouts. |
| [`image`](#image) | leaf | Static image, or a frame-synced animated GIF. |
| [`lottie`](#lottie) | leaf | Plays a Lottie vector animation, synced to the timeline. |
| [`row`](#row) | container | Horizontal flex container. |
| [`shape`](#shape) | leaf | Hand-drawn circle, underline or arrow annotation, or a custom SVG path. |
| [`stack`](#stack) | container | Layers its children on top of each other. |
| [`text`](#text) | leaf | A run of styled text with optional ruby (pinyin) annotations. |
| [`video`](#video) | leaf | Embedded video clip, filling its box. |

<!-- /generated -->

<!-- generated: components -->

## audio

*Leaf, no children.*

Invisible; plays for the node's visible window (`at:` / `until:` apply). For continuous narration or music that must keep playing across scene transitions, use an audio track instead — tracks live outside the transition series.

| Prop | Type | Required | Default | Description |
| --- | --- | --- | --- | --- |
| `src` | `string` (non-empty) | yes | — | Path under `public/` or a full URL. |
| `volume` | `number` (0–2) | no | `1` | 0–2 multiplier. |
| `loop` | `boolean` | no | `false` | Restart when the file ends. |

Example:

```yaml
- { type: audio, src: ding.mp3, at: { word: 快来呀 } }
```

## badge

*Container, accepts children.*

A small circular chip with bold centered content (its `fontSize` / `weight` / `color` defaults are inherited by a bare text child). The chip look is the component default; where it sits is per-video YAML — pin it over a parent's corner with a `position:` keyword plus negative offsets.

No props: its look comes from default styles and the style cascade.

Default styles:

```yaml
display: flex
alignItems: center
justifyContent: center
position: relative
width: 88
height: 88
radius: 999
background: #23283B
color: white
fontSize: 44
weight: 900
shadow: soft
```

Example:

```yaml
styles:
  pin: { position: top-left, top: -22, left: -22, zIndex: 2 }

scenes:
  - children:
      - type: card
        children:
          - { type: badge, class: pin, children: [ { type: text, text: "1" } ] }
          - { type: text, text: Exclaim }
```

## banner

*Container, accepts children.*

A horizontal pill — dark background, white text, fully rounded. Used for rule banners, glosses and footers in the demos.

No props: its look comes from default styles and the style cascade.

Default styles:

```yaml
display: flex
alignItems: center
justifyContent: center
position: relative
flexDirection: row
gap: 16
background: #111111
color: white
radius: 28
padding: 24 44
```

Example:

```yaml
- type: banner
  style: { background: "#23283B", color: "#FFE53F" }
  children:
    - { type: text, text: "a / e / i / o / ü + 啊 → 呀", style: { fontSize: 56 } }
```

## box

*Container, accepts children.*

The plainest grouping container — a centered flex column with a smaller gap than `column`. Use it when the grouping is structural rather than a layout statement.

No props: its look comes from default styles and the style cascade.

Default styles:

```yaml
display: flex
alignItems: center
justifyContent: center
position: relative
flexDirection: column
gap: 24
```

Example:

```yaml
- type: box
  style: { gap: 12 }
  children:
    - { type: text, text: 你好, ruby: [nǐ, hǎo] }
    - { type: text, text: "Hello!", style: { fontSize: 34, color: "#8A8276" } }
```

## card

*Container, accepts children.*

A flex column dressed as a card: white background, rounded corners, generous padding, soft shadow. Restyle it per video with classes (`extends` chains make palette variants cheap).

No props: its look comes from default styles and the style cascade.

Default styles:

```yaml
display: flex
alignItems: center
justifyContent: center
position: relative
flexDirection: column
gap: 16
background: white
radius: 32
padding: 40 56
shadow: soft
```

Example:

```yaml
styles:
  cardBlue: { background: "#D6E9FF", radius: 36 }

scenes:
  - children:
      - type: card
        class: cardBlue
        children:
          - { type: text, text: 快来呀, ruby: [kuài, lái, ya] }
          - { type: text, text: "Come here!", style: { fontSize: 34 } }
```

## column

*Container, accepts children.*

Lays children out top-to-bottom, centered, with a 32px default gap. Scenes themselves default to a centered column, so an explicit `column` is mostly useful for nesting inside a `row` or `grid`.

No props: its look comes from default styles and the style cascade.

Default styles:

```yaml
display: flex
alignItems: center
justifyContent: center
position: relative
flexDirection: column
gap: 32
```

Example:

```yaml
- type: row
  children:
    - type: column
      children:
        - { type: text, text: Before }
        - { type: text, text: 啊, ruby: [a] }
    - type: column
      children:
        - { type: text, text: After }
        - { type: text, text: 呀, ruby: [ya] }
```

## grid

*Container, accepts children.*

Lays children into `columns` equal-width columns, row by row in document order — the idiomatic way to build infographic card walls. Rows size automatically; tune with `gap`, `gridAutoRows`, or override `gridTemplateColumns` entirely via `style:` for unequal columns.

| Prop | Type | Required | Default | Description |
| --- | --- | --- | --- | --- |
| `columns` | `int` (≥ 1) | no | `2` | Number of equal-width columns children flow into. |

Default styles:

```yaml
display: grid
gap: 32
width: 100%
position: relative
```

Example:

```yaml
- type: grid
  columns: 2
  style: { gap: 44 }
  children:
    - { type: card, children: [ { type: text, text: One } ] }
    - { type: card, children: [ { type: text, text: Two } ] }
    - { type: card, children: [ { type: text, text: Three } ] }
    - { type: card, children: [ { type: text, text: Four } ] }
```

## image

*Leaf, no children.*

Renders PNG / JPG / WebP / SVG from `public/` (or a full URL) as a plain image. A `.gif` src switches to `@remotion/gif`: playback is locked to the timeline, so renders are deterministic and `loop` / `playbackRate` behave frame-exactly. Size via the `width` / `height` / `fit` style keys; zoom into part of the frame with `crop`.

| Prop | Type | Required | Default | Description |
| --- | --- | --- | --- | --- |
| `src` | `string` (non-empty) | yes | — | Path under `public/` or a full URL. `.gif` extensions select frame-synced GIF playback. |
| `gif` | `boolean` | no | — | Force GIF mode for extension-less URLs (otherwise they fall back to the static path and would render frozen). |
| `loop` | `boolean` | no | — | GIF only — `true` (default) loops; `false` pauses on the last frame. |
| `playbackRate` | `number` (> 0) | no | — | GIF only — speed multiplier. |
| `crop` | `any[]` | no | — | Show only a sub-rectangle `[x, y, w, h]` of the displayed frame (0–1 fractions), centred and scaled to cover the box (no distortion). This is a *static* crop / the starting view; for an animated focus-zoom (Ken Burns) add one or more `{ preset: crop, to, when }` entries to the node's `animate:` list — each glides the view to its `to:` rect, resuming from where the previous one settled. |
| `reveal` | `object` | no | — | Paints the image on along a stroke: `{ d, viewBox?, thickness? }`. `drawOn` sweeps a soft, rough-edged brush of `thickness` along `d` (both in `viewBox` units, default `0 0 1000 1000`, stretched over the node); `drawOff` takes the picture back the same way. Not for GIFs. |

Example:

```yaml
- { type: image, src: photo.png, style: { width: 340, height: 220, fit: cover, radius: 24 } }
- { type: image, src: clip.gif, loop: true, playbackRate: 1.5 }
- type: image
  src: dragons.png
  style: { position: absolute, inset: 0, width: 100%, height: 100%, fit: cover }
  crop: [0.1, 0.05, 0.8, 0.8]   # static starting view
  animate:
    - { preset: crop, to: [0.34, 0.16, 0.34, 0.30], when: { word: 眼睛 }, duration: 1.6s, easing: out }
```

## lottie

*Leaf, no children.*

Plays a [Lottie](https://lottiefiles.com) `.json` animation via `@remotion/lottie`. The animation data is fetched once at metadata time and embedded in the resolved props — components never fetch — so keep files reasonably small (the resolver warns above ~1.5 MB). Size it with `width` / `height` styles.

| Prop | Type | Required | Default | Description |
| --- | --- | --- | --- | --- |
| `src` | `string` (non-empty) | yes | — | A `.json` Lottie file under `public/` (or a full URL). |
| `loop` | `boolean` | no | `true` | Restart when the animation ends. |
| `playbackRate` | `number` (> 0) | no | `1` | Speed multiplier. |
| `direction` | `forward \| backward` | no | `"forward"` | Play forward or backward. |

Example:

```yaml
- type: lottie
  src: demo-lottie.json
  loop: true
  style: { width: 340, height: 220 }
```

## row

*Container, accepts children.*

Lays children out left-to-right, centered, with a 32px default gap. All flow containers (`box / row / column / card / banner / badge`) render the same generic div — only their default styles differ.

No props: its look comes from default styles and the style cascade.

Default styles:

```yaml
display: flex
alignItems: center
justifyContent: center
position: relative
flexDirection: row
gap: 32
```

Example:

```yaml
- type: row
  style: { gap: 48 }
  children:
    - { type: text, text: 呀, class: chip }
    - { type: text, text: 哇, class: chip }
    - { type: text, text: 哪, class: chip }
```

## shape

*Leaf, no children.*

An SVG annotation shape for circling or pointing at content. It is usually absolutely positioned over a target and paired with the `drawOn` preset. Stroke color comes from the normal `color` style key; the SVG uses non-scaling strokes so thickness stays stable.

| Prop | Type | Required | Default | Description |
| --- | --- | --- | --- | --- |
| `shape` | `circle \| underline \| arrow \| path` | yes | — | Which annotation to draw: `circle`, `underline`, `arrow`, or `path` for your own SVG path data (`d`). |
| `thickness` | `number` (> 0) | no | `8` | Stroke width in px. |
| `direction` | `right \| left \| up \| down` | no | `"right"` | Arrow direction. Ignored by circle and underline, but kept valid for shared templates. |
| `d` | `string` (non-empty) | no | — | `shape: path` only: SVG path data in `viewBox` units, each sub-path starting with an absolute `M`. `drawOn` reveals the first sub-path over 80% of its duration, then any further ones (arrow heads) — so a head never shows before its line arrives. |
| `viewBox` | `string` (non-empty) | no | — | `shape: path` only: the coordinate box for `d` (default `0 0 240 120`). Give the node the same pixel size to draw in scene pixels, e.g. a full-frame connector with `viewBox: "0 0 1920 1080"`. |
| `dash` | `string` (non-empty) | no | — | `shape: path` only: SVG dash pattern (`"14 12"`) for a dashed or dotted line; `drawOn` still reveals it progressively. |
| `brush` | `pen \| pencil` | no | — | `shape: path` only: `pencil` draws a tapered, grainy graphite line that keeps a slight hand-drawn shimmer. `d` must be one absolute cubic stroke (`M x y C …`) and `thickness` is then in `viewBox` units. Default `pen` is the clean vector stroke. |

Default styles:

```yaml
width: 240
height: 120
```

Example:

```yaml
- type: shape
  shape: arrow
  direction: right
  style: { position: top-right, width: 260, height: 130, color: "#E4572E" }
  animate:
    - { preset: drawOn, when: { word: 真好看 } }
```

## stack

*Container, accepts children.*

Every child occupies the same grid cell (centered), so later children paint over earlier ones — for overlays, watermarks, text-over-image. For corner-pinned overlays prefer the `position:` keywords (see Styles), which work inside any container.

No props: its look comes from default styles and the style cascade.

Default styles:

```yaml
position: relative
```

Example:

```yaml
- type: stack
  children:
    - { type: image, src: photo.png, style: { width: 600 } }
    - { type: text, text: 真好看哪, style: { color: white, stroke: "8 black" } }
```

## text

*Leaf, no children.*

The workhorse. Renders a single run of text; per-character ruby annotations (e.g. pinyin) sit above it, styled with the `rubySize` / `rubyColor` / `rubyGap` / `rubyFont` style keys (all inherited, so a card class can set them for all its texts). Mixed-language sentences embed ruby runs inline as `{汉字|pīn yīn}` — quote those YAML strings, `{` starts a flow mapping otherwise. A syllable written as `_` is a placeholder for a character with no annotation — keep erhua syllables together and leave 儿 bare: `{会儿|huìr _}`. `karaoke:` highlights already-spoken character ranges from a captioned audio track.

| Prop | Type | Required | Default | Description |
| --- | --- | --- | --- | --- |
| `text` | `string` | yes | — | The string to display (numbers are coerced). May embed inline ruby runs as `{汉字\|pīn yīn}`; mutually exclusive with `ruby:`. |
| `ruby` | `string[]` | no | — | Whole-string ruby: one syllable per character of `text`, validated at parse time. `_` (or an empty string) marks a character with no annotation (e.g. erhua 儿). |
| `karaoke` | `any` | no | — | `true`, or `{ in, occurrence }`, to align this text against caption tokens and highlight spoken ranges. Uses `highlightColor` from the style cascade. |

Default styles:

```yaml
fontSize: 72
weight: 700
lineHeight: 1.25
align: center
whiteSpace: pre-wrap
```

Example:

```yaml
# whole-string ruby — pure-Chinese examples
- { type: text, text: 快来呀, ruby: [kuài, lái, ya] }

# inline runs — mixed-language sentences ("{" is special in YAML: quote it)
- { type: text, text: "Why does {啊|a} turn into {呀|ya}?" }

# erhua: keep huìr together, "_" leaves 儿 without an annotation
- { type: text, text: "{等|děng}{会儿|huìr _}{啊|a}" }

# karaoke highlight against the default captioned track
- { type: text, text: 真好看啊, karaoke: true, style: { highlightColor: "#39E508" } }
```

## video

*Leaf, no children.*

Plays a video file via `@remotion/media`, frame-synced to the timeline. Defaults to filling its parent (`width/height: 100%`, `objectFit: cover`); override via styles for picture-in-picture boxes.

| Prop | Type | Required | Default | Description |
| --- | --- | --- | --- | --- |
| `src` | `string` (non-empty) | yes | — | Path under `public/` or a full URL. |
| `volume` | `number` (0–2) | no | `1` | 0–2 multiplier. |
| `muted` | `boolean` | no | `false` | Silence the clip's audio entirely. |
| `loop` | `boolean` | no | `false` | Restart the clip when it ends. |

Default styles:

```yaml
width: 100%
height: 100%
objectFit: cover
```

Example:

```yaml
- type: video
  src: b-roll.mp4
  muted: true
  style: { width: 720, height: 405, radius: 24 }
```

<!-- /generated -->
