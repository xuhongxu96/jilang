// Hand-authored prose for the generated blocks in docs/ (see blocks.ts).
// Everything mechanical — prop types, defaults, constraints, preset
// parameters — is derived live from the registry; this file only holds the
// words and examples. The build fails if a component, prop or preset here
// drifts from the code (or is missing), so this stays in sync by force.

export interface ComponentDoc {
  // One-line summary shown in the overview table.
  summary: string;
  // Longer intro paragraph(s); plain text with `code` backticks.
  body: string;
  // Per-prop descriptions; must cover exactly the props the zod schema has.
  props: Record<string, string>;
  // A YAML snippet showing idiomatic use.
  example: string;
}

export const componentDocs: Record<string, ComponentDoc> = {
  text: {
    summary: "A run of styled text with optional ruby (pinyin) annotations.",
    body:
      "The workhorse. Renders a single run of text; per-character ruby " +
      "annotations (e.g. pinyin) sit above it, styled with the `rubySize` / " +
      "`rubyColor` / `rubyGap` / `rubyFont` style keys (all inherited, so a card class " +
      "can set them for all its texts). Mixed-language sentences embed ruby runs inline " +
      "as `{汉字|pīn yīn}` — quote those YAML strings, `{` starts a flow " +
      "mapping otherwise. A syllable written as `_` is a placeholder for a " +
      "character with no annotation — keep erhua syllables together and " +
      "leave 儿 bare: `{会儿|huìr _}`. `karaoke:` highlights already-spoken " +
      "character ranges from a captioned audio track.",
    props: {
      text:
        "The string to display (numbers are coerced). May embed inline ruby " +
        "runs as `{汉字|pīn yīn}`; mutually exclusive with `ruby:`.",
      ruby:
        "Whole-string ruby: one syllable per character of `text`, validated " +
        "at parse time. `_` (or an empty string) marks a character with no " +
        "annotation (e.g. erhua 儿).",
      karaoke:
        "`true`, or `{ in, occurrence }`, to align this text against caption " +
        "tokens and highlight spoken ranges. Uses `highlightColor` from the " +
        "style cascade.",
    },
    example: `# whole-string ruby — pure-Chinese examples
- { type: text, text: 快来呀, ruby: [kuài, lái, ya] }

# inline runs — mixed-language sentences ("{" is special in YAML: quote it)
- { type: text, text: "Why does {啊|a} turn into {呀|ya}?" }

# erhua: keep huìr together, "_" leaves 儿 without an annotation
- { type: text, text: "{等|děng}{会儿|huìr _}{啊|a}" }

# karaoke highlight against the default captioned track
- { type: text, text: 真好看啊, karaoke: true, style: { highlightColor: "#39E508" } }`,
  },
  box: {
    summary: "Neutral flex container (column, tighter gap).",
    body:
      "The plainest grouping container — a centered flex column with a " +
      "smaller gap than `column`. Use it when the grouping is structural " +
      "rather than a layout statement.",
    props: {},
    example: `- type: box
  style: { gap: 12 }
  children:
    - { type: text, text: 你好, ruby: [nǐ, hǎo] }
    - { type: text, text: "Hello!", style: { fontSize: 34, color: "#8A8276" } }`,
  },
  row: {
    summary: "Horizontal flex container.",
    body:
      "Lays children out left-to-right, centered, with a 32px default gap. " +
      "All flow containers (`box / row / column / card / banner / badge`) " +
      "render the same generic div — only their default styles differ.",
    props: {},
    example: `- type: row
  style: { gap: 48 }
  children:
    - { type: text, text: 呀, class: chip }
    - { type: text, text: 哇, class: chip }
    - { type: text, text: 哪, class: chip }`,
  },
  column: {
    summary: "Vertical flex container.",
    body:
      "Lays children out top-to-bottom, centered, with a 32px default gap. " +
      "Scenes themselves default to a centered column, so an explicit " +
      "`column` is mostly useful for nesting inside a `row` or `grid`.",
    props: {},
    example: `- type: row
  children:
    - type: column
      children:
        - { type: text, text: Before }
        - { type: text, text: 啊, ruby: [a] }
    - type: column
      children:
        - { type: text, text: After }
        - { type: text, text: 呀, ruby: [ya] }`,
  },
  stack: {
    summary: "Layers its children on top of each other.",
    body:
      "Every child occupies the same grid cell (centered), so later children " +
      "paint over earlier ones — for overlays, watermarks, text-over-image. " +
      "For corner-pinned overlays prefer the `position:` keywords (see " +
      "Styles), which work inside any container.",
    props: {},
    example: `- type: stack
  children:
    - { type: image, src: photo.png, style: { width: 600 } }
    - { type: text, text: 真好看哪, style: { color: white, stroke: "8 black" } }`,
  },
  grid: {
    summary: "Equal-width column grid for card layouts.",
    body:
      "Lays children into `columns` equal-width columns, row by row in " +
      "document order — the idiomatic way to build infographic card walls. " +
      "Rows size automatically; tune with `gap`, `gridAutoRows`, or override " +
      "`gridTemplateColumns` entirely via `style:` for unequal columns.",
    props: {
      columns: "Number of equal-width columns children flow into.",
    },
    example: `- type: grid
  columns: 2
  style: { gap: 44 }
  children:
    - { type: card, children: [ { type: text, text: One } ] }
    - { type: card, children: [ { type: text, text: Two } ] }
    - { type: card, children: [ { type: text, text: Three } ] }
    - { type: card, children: [ { type: text, text: Four } ] }`,
  },
  card: {
    summary: "White rounded panel with padding and a soft shadow.",
    body:
      "A flex column dressed as a card: white background, rounded corners, " +
      "generous padding, soft shadow. Restyle it per video with classes " +
      "(`extends` chains make palette variants cheap).",
    props: {},
    example: `styles:
  cardBlue: { background: "#D6E9FF", radius: 36 }

scenes:
  - children:
      - type: card
        class: cardBlue
        children:
          - { type: text, text: 快来呀, ruby: [kuài, lái, ya] }
          - { type: text, text: "Come here!", style: { fontSize: 34 } }`,
  },
  banner: {
    summary: "Dark pill-shaped row for labels and rule statements.",
    body:
      "A horizontal pill — dark background, white text, fully rounded. Used " +
      "for rule banners, glosses and footers in the demos.",
    props: {},
    example: `- type: banner
  style: { background: "#23283B", color: "#FFE53F" }
  children:
    - { type: text, text: "a / e / i / o / ü + 啊 → 呀", style: { fontSize: 56 } }`,
  },
  badge: {
    summary: "Round numbered chip, made to pin over a corner.",
    body:
      "A small circular chip with bold centered content (its `fontSize` / " +
      "`weight` / `color` defaults are inherited by a bare text child). The " +
      "chip look is the component default; where it sits is per-video YAML " +
      "— pin it over a parent's corner with a `position:` keyword plus " +
      "negative offsets.",
    props: {},
    example: `styles:
  pin: { position: top-left, top: -22, left: -22, zIndex: 2 }

scenes:
  - children:
      - type: card
        children:
          - { type: badge, class: pin, children: [ { type: text, text: "1" } ] }
          - { type: text, text: Exclaim }`,
  },
  shape: {
    summary: "Hand-drawn circle, underline or arrow annotation, or a custom SVG path.",
    body:
      "An SVG annotation shape for circling or pointing at content. It is " +
      "usually absolutely positioned over a target and paired with the " +
      "`drawOn` preset. Stroke color comes from the normal `color` style key; " +
      "the SVG uses non-scaling strokes so thickness stays stable.",
    props: {
      shape:
        "Which annotation to draw: `circle`, `underline`, `arrow`, or `path` " +
        "for your own SVG path data (`d`).",
      d:
        "`shape: path` only: SVG path data in `viewBox` units, each sub-path " +
        "starting with an absolute `M`. `drawOn` reveals the first sub-path " +
        "over 80% of its duration, then any further ones (arrow heads) — so a " +
        "head never shows before its line arrives.",
      viewBox:
        "`shape: path` only: the coordinate box for `d` (default `0 0 240 120`). " +
        "Give the node the same pixel size to draw in scene pixels, e.g. a " +
        "full-frame connector with `viewBox: \"0 0 1920 1080\"`.",
      dash:
        "`shape: path` only: SVG dash pattern (`\"14 12\"`) for a dashed or " +
        "dotted line; `drawOn` still reveals it progressively.",
      brush:
        "`shape: path` only: `pencil` draws a tapered, grainy graphite line " +
        "that keeps a slight hand-drawn shimmer. `d` must be one absolute " +
        "cubic stroke (`M x y C …`) and `thickness` is then in `viewBox` " +
        "units. Default `pen` is the clean vector stroke.",
      thickness: "Stroke width in px.",
      direction:
        "Arrow direction. Ignored by circle and underline, but kept valid " +
        "for shared templates.",
    },
    example: `- type: shape
  shape: arrow
  direction: right
  style: { position: top-right, width: 260, height: 130, color: "#E4572E" }
  animate:
    - { preset: drawOn, when: { word: 真好看 } }`,
  },
  image: {
    summary: "Static image, or a frame-synced animated GIF.",
    body:
      "Renders PNG / JPG / WebP / SVG from `public/` (or a full URL) as a " +
      "plain image. A `.gif` src switches to `@remotion/gif`: playback is " +
      "locked to the timeline, so renders are deterministic and `loop` / " +
      "`playbackRate` behave frame-exactly. Size via the `width` / `height` / " +
      "`fit` style keys; zoom into part of the frame with `crop`.",
    props: {
      src:
        "Path under `public/` or a full URL. `.gif` extensions select " +
        "frame-synced GIF playback.",
      gif:
        "Force GIF mode for extension-less URLs (otherwise they fall back " +
        "to the static path and would render frozen).",
      loop:
        "GIF only — `true` (default) loops; `false` pauses on the last " +
        "frame.",
      playbackRate: "GIF only — speed multiplier.",
      crop:
        "Show only a sub-rectangle `[x, y, w, h]` of the displayed frame " +
        "(0–1 fractions), centred and scaled to cover the box (no " +
        "distortion). This is a *static* crop / the starting view; for an " +
        "animated focus-zoom (Ken Burns) add one or more " +
        "`{ preset: crop, to, when }` entries to the node's `animate:` list — " +
        "each glides the view to its `to:` rect, resuming from where the " +
        "previous one settled.",
      reveal:
        "Paints the image on along a stroke: `{ d, viewBox?, thickness? }`. " +
        "`drawOn` sweeps a soft, rough-edged brush of `thickness` along `d` " +
        "(both in `viewBox` units, default `0 0 1000 1000`, stretched over the " +
        "node); `drawOff` takes the picture back the same way. Not for GIFs.",
    },
    example: `- { type: image, src: photo.png, style: { width: 340, height: 220, fit: cover, radius: 24 } }
- { type: image, src: clip.gif, loop: true, playbackRate: 1.5 }
- type: image
  src: dragons.png
  style: { position: absolute, inset: 0, width: 100%, height: 100%, fit: cover }
  crop: [0.1, 0.05, 0.8, 0.8]   # static starting view
  animate:
    - { preset: crop, to: [0.34, 0.16, 0.34, 0.30], when: { word: 眼睛 }, duration: 1.6s, easing: out }`,
  },
  lottie: {
    summary: "Plays a Lottie vector animation, synced to the timeline.",
    body:
      "Plays a [Lottie](https://lottiefiles.com) `.json` animation via " +
      "`@remotion/lottie`. The animation data is fetched once at metadata " +
      "time and embedded in the resolved props — components never fetch — " +
      "so keep files reasonably small (the resolver warns above ~1.5 MB). " +
      "Size it with `width` / `height` styles.",
    props: {
      src: "A `.json` Lottie file under `public/` (or a full URL).",
      loop: "Restart when the animation ends.",
      playbackRate: "Speed multiplier.",
      direction: "Play forward or backward.",
    },
    example: `- type: lottie
  src: demo-lottie.json
  loop: true
  style: { width: 340, height: 220 }`,
  },
  video: {
    summary: "Embedded video clip, filling its box.",
    body:
      "Plays a video file via `@remotion/media`, frame-synced to the " +
      "timeline. Defaults to filling its parent (`width/height: 100%`, " +
      "`objectFit: cover`); override via styles for picture-in-picture " +
      "boxes.",
    props: {
      src: "Path under `public/` or a full URL.",
      volume: "0–2 multiplier.",
      muted: "Silence the clip's audio entirely.",
      loop: "Restart the clip when it ends.",
    },
    example: `- type: video
  src: b-roll.mp4
  muted: true
  style: { width: 720, height: 405, radius: 24 }`,
  },
  audio: {
    summary: "Scene-scoped sound effect or music.",
    body:
      "Invisible; plays for the node's visible window (`at:` / `until:` " +
      "apply). For continuous narration or music that must keep playing " +
      "across scene transitions, use an audio track instead — tracks " +
      "live outside the transition series.",
    props: {
      src: "Path under `public/` or a full URL.",
      volume: "0–2 multiplier.",
      loop: "Restart when the file ends.",
    },
    example: `- { type: audio, src: ding.mp3, at: { word: 快来呀 } }`,
  },
};

// One line per animation preset; kind/duration/easing/direction columns are
// derived from PRESETS in src/engine/animations.ts.
export const presetDocs: Record<string, string> = {
  fadeIn: "Opacity 0 → 1.",
  fadeOut: "Opacity 1 → 0.",
  popIn: "Scales up from nothing, overshooting with the bouncy easing.",
  slideIn:
    "Slides in from `direction:` while fading in. `options: { distance }` " +
    "sets the travel in px (default 30% of the smaller video side).",
  slideOut:
    "Slides out toward `direction:` while fading out. `options: { distance }` " +
    "sets the travel in px.",
  pulse:
    "One gentle scale pulse (+12%) — emphasis, not entrance. " +
    "`options: { amount }` sets the peak gain (0.08 = +8%).",
  wiggle:
    "A decaying rotation shake. `options: { amount }` sets the peak angle in " +
    "degrees (default 6; 1–3 reads as a gentle sway).",
  move:
    "Glides by `options: { x, y, scale, rotate }` and stays there — offsets " +
    "in px and degrees, relative to the node's own layout. Entries chain, so a " +
    "node can visit several places; give a child the opposite `x`/`y` to hold " +
    "its content still inside a moving, clipped parent (a travelling lens).",
  shake:
    "Noisy random jitter (translate + rotate) under a ramp-in/out envelope " +
    "with a tiny punch-in scale — an earthquake/impact shake. Tunable via " +
    "`options: { x, y, rotate, scale, freq }` (per-axis max displacement in px, " +
    "max degrees, punch-in scale, jitter frequency).",
  drawOn: "Reveals SVG annotation strokes by animating their draw progress.",
  drawOff:
    "Exit counterpart of `drawOn`: the stroke, or an image with `reveal`, " +
    "retracts along its path.",
  morph:
    "Shape paths only — bends the line into `path: \"M x y C …\"`. List " +
    "several to keep reshaping one line; each resumes from where the previous " +
    "settled. All curves must be a single absolute cubic stroke with the same " +
    "number of segments as `d`.",
  crop:
    "Image only — glides the visible crop rect to `to: [x, y, w, h]` " +
    "(a focus-zoom). List several to move between regions over time; each " +
    "resumes from where the previous settled (or the static `crop` rect).",
};

// Friendly style keys: what toCSS() maps. Position/shadow values are listed
// live by the build; this table documents each key's meaning.
export const styleKeyDocs: Array<{
  key: string;
  maps: string;
  notes: string;
}> = [
  { key: "font", maps: "fontFamily", notes: "A `fonts:` alias (see Fonts below)." },
  { key: "weight", maps: "fontWeight", notes: "" },
  { key: "align", maps: "textAlign", notes: "" },
  { key: "case", maps: "textTransform", notes: "`uppercase`, `capitalize`, …" },
  { key: "radius", maps: "borderRadius", notes: "`999` makes a pill/circle." },
  { key: "fit", maps: "objectFit", notes: "`cover | contain | fill` — for `image` / `video`." },
  {
    key: "padding / margin / gap",
    maps: "same",
    notes: 'Multi-value strings get px added per token: `"40 56"` → `40px 56px`.',
  },
  {
    key: "top / right / bottom / left / inset",
    maps: "same",
    notes: "px-ified like padding; combine with `position:` (below).",
  },
  {
    key: "shadow",
    maps: "boxShadow",
    notes: "A named preset (listed below) or a raw CSS shadow.",
  },
  {
    key: "stroke",
    maps: "WebkitTextStroke + paintOrder",
    notes: '`"12 black"` → text outline drawn under the fill.',
  },
  {
    key: "position",
    maps: "absolute placement",
    notes: "Keyword set listed below, or any raw CSS position value.",
  },
];

// Non-CSS keys plucked out of the flat style and handed to the component.
export const componentKeyDocs: Array<{ key: string; notes: string }> = [
  { key: "rubySize", notes: "Font size of ruby annotations (`text`). Inherited." },
  { key: "rubyColor", notes: "Color of ruby annotations (`text`). Inherited." },
  {
    key: "rubyGap",
    notes:
      "Vertical space between ruby annotations and their base characters " +
      "(`text`). Inherited.",
  },
  {
    key: "rubyFont",
    notes:
      "Font alias (from `fonts:`) applied to the ruby annotations only " +
      "(`text`) — a clean Latin sans places pinyin tone marks better than a " +
      "CJK display face. Inherited.",
  },
  {
    key: "highlightColor",
    notes: "Color of the currently-spoken caption token (captions track). Inherited.",
  },
  {
    key: "karaokeWave",
    notes:
      "Text: replace karaoke fill highlighting with a timestamp-driven " +
      "per-character vertical wave (`1` enables it).",
  },
  {
    key: "karaokeWaveHeight",
    notes: "Text karaoke wave: peak rise in pixels (default 18).",
  },
  {
    key: "karaokeWaveRainbow",
    notes:
      "Text karaoke wave: color successive non-space characters across a " +
      "continuous rainbow (`1` enables it).",
  },
  {
    key: "karaokeWaveDurationMs",
    notes: "Text karaoke wave: rise-and-fall duration per character in ms (default 320).",
  },
  {
    key: "fitWidth",
    notes: "Captions track: fraction of the video width the page text fits into.",
  },
  {
    key: "captionEntrance",
    notes:
      "Captions track: page entrance — `pop` (default spring pop-up) or `fade` " +
      "(a short fade for calm long-form subtitles).",
  },
  {
    key: "textPadding",
    notes:
      "Captions track: CSS padding inside the text block (`\"12px 34px\"`), so a " +
      "`background` reads as a pill behind the line.",
  },
  {
    key: "accentColor",
    notes:
      "Bilingual captions (`translate`): color of `backtick`-wrapped keyword " +
      "spans on both the hanzi and translation lines.",
  },
  {
    key: "translationColor",
    notes: "Bilingual captions: color of the translation (second) line.",
  },
  {
    key: "translationSize",
    notes: "Bilingual captions: font size of the translation line.",
  },
  {
    key: "translationWeight",
    notes: "Bilingual captions: font weight of the translation line.",
  },
  {
    key: "translationGap",
    notes: "Bilingual captions: vertical gap between the hanzi and translation lines.",
  },
];

// Node envelope keys (must match ENVELOPE_KEYS in src/dsl/parse.ts).
export const envelopeKeyDocs: Record<string, string> = {
  type: "Which component renders this node. Required.",
  id: "Exposes `<id>.appear` / `<id>.disappear` signals for triggers.",
  if:
    "Boolean; `false` drops the node and its subtree before validation. " +
    'Idiomatically a param reference: `if: "${showGlosses}"`.',
  class: 'Style class list — `"chip chipBig"` or `[chip, chipBig]`, later wins.',
  style: "Inline style map; the last cascade layer (wins over classes).",
  at: "Trigger: when the node appears. Default: scene start.",
  until: "Trigger: when the node disappears. Default: scene end.",
  animate: "List of animation specs (see Animations).",
  stagger:
    "Container only. Offsets omitted enter/emphasis animation `when:` defaults for each direct child; explicit `when:` and exits are unchanged.",
  children: "Child nodes — only on container components.",
};
