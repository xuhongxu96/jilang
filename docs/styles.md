# Styles

How a node gets its look: a CSS-like class system with `extends`, an explicit inheritance whitelist, friendly shorthand keys, and free passthrough for everything else. Per-video values belong here (or in the YAML's `styles:` block) — never in component code.

## The cascade

Styles resolve at metadata time into one flat `css` map per node. Later wins:

1. component default styles (see each component's page),
2. keys inherited from ancestors (whitelist below),
3. `class:` list left→right, each class flattened through its `extends` chain (cycles are errors),
4. inline `style:`.

```yaml
styles:
  chip:    { background: white, radius: 48, padding: "18 36", shadow: soft }
  chipBig: { extends: chip, fontSize: 92, radius: 999 }

scenes:
  - children:
      - { type: text, text: 呀, class: chipBig, style: { color: "#C73E2E" } }
```

The CSS properties [listed below](#css-properties) work under their camelCase names (e.g. `zIndex`, `gridAutoRows`, `letterSpacing`); the friendly keys are sugar on top. Numbers are pixels where CSS wants a length. An unknown key is an error, so typos do not go unnoticed.

A shorthand replaces the longhands before it: `padding` on a node wins over `paddingTop` from its class.

## Inherited keys

CSS-like inheritance, resolved explicitly: these keys flow from parents (and the top-level `defaults:`) down to children unless overridden.

<!-- generated: inherited-keys -->

`font` `fontFamily` `fontSize` `color` `weight` `fontWeight` `lineHeight` `letterSpacing` `align` `textAlign` `case` `textTransform` `rubySize` `rubyColor` `rubyGap` `rubyFont` `highlightColor` `highlightWeight`

<!-- /generated -->

## Friendly keys

<!-- generated: style-keys -->

| Key | Maps to | Notes |
| --- | --- | --- |
| `font` | `fontFamily` | A `fonts:` alias (see Fonts below). |
| `weight` | `fontWeight` |  |
| `align` | `textAlign` |  |
| `case` | `textTransform` | `uppercase`, `capitalize`, … |
| `radius` | `borderRadius` | `999` makes a pill/circle. |
| `fit` | `objectFit` | `cover \| contain \| fill` — for `image` / `video`. |
| `padding / margin / gap` | `same` | Multi-value strings get px added per token: `"40 56"` → `40px 56px`. |
| `top / right / bottom / left / inset` | `same` | px-ified like padding; combine with `position:` (below). |
| `shadow` | `boxShadow` | A named preset (listed below) or a raw CSS shadow. |
| `stroke` | `WebkitTextStroke + paintOrder` | `"12 black"` → text outline drawn under the fill. |
| `position` | `absolute placement` | Keyword set listed below, or any raw CSS position value. |

<!-- /generated -->

### Shadow presets

<!-- generated: shadows -->

| Name | CSS |
| --- | --- |
| `soft` | `0 12px 40px rgba(0, 0, 0, 0.18)` |
| `medium` | `0 10px 28px rgba(0, 0, 0, 0.30)` |
| `hard` | `0 10px 0 rgba(0, 0, 0, 0.22)` |
| `none` | `none` |

<!-- /generated -->

## Positioning

All containers are `position: relative`, so an absolutely-placed child anchors to its *parent*, not the scene. `position:` takes a keyword that expands to absolute placement; explicit `top / right / bottom / left` offsets win over the keyword's anchors, so nudging off a corner composes naturally. Raw CSS values (`absolute`, `relative`, …) also pass through.

<!-- generated: positions -->

| Keyword | Anchors | Transform |
| --- | --- | --- |
| `center` | `top: 50%` `left: 50%` | `translate(-50%, -50%)` |
| `top` | `top: 0` `left: 50%` | `translateX(-50%)` |
| `bottom` | `bottom: 0` `left: 50%` | `translateX(-50%)` |
| `left` | `left: 0` `top: 50%` | `translateY(-50%)` |
| `right` | `right: 0` `top: 50%` | `translateY(-50%)` |
| `top-left` | `top: 0` `left: 0` | — |
| `top-right` | `top: 0` `right: 0` | — |
| `bottom-left` | `bottom: 0` `left: 0` | — |
| `bottom-right` | `bottom: 0` `right: 0` | — |

<!-- /generated -->

```yaml
# a numbered badge overlapping its card's corner
- type: card
  children:
    - { type: badge, style: { position: top-left, top: -22, left: -22, zIndex: 2 },
        children: [ { type: text, text: "1" } ] }

# a footer pinned to the bottom of the scene
- type: banner
  style: { position: bottom, bottom: 60 }
  children: [ { type: text, text: "Here are four ways to use it." } ]
```

## Component keys (non-CSS)

These ride the style cascade (so they inherit and live in classes) but are plucked out of the CSS and handed to the component as props:

<!-- generated: component-keys -->

| Key | Meaning |
| --- | --- |
| `rubySize` | Font size of ruby annotations (`text`). Inherited. |
| `rubyColor` | Color of ruby annotations (`text`). Inherited. |
| `rubyGap` | Vertical space between ruby annotations and their base characters (`text`). Inherited. |
| `rubyFont` | Font alias (from `fonts:`) applied to the ruby annotations only (`text`) — a clean Latin sans places pinyin tone marks better than a CJK display face. Inherited. |
| `highlightColor` | Color of the currently-spoken caption token (captions track). Inherited. |
| `karaokeWave` | Text: replace karaoke fill highlighting with a timestamp-driven per-character vertical wave (`1` enables it). |
| `karaokeWaveHeight` | Text karaoke wave: peak rise in pixels (default 18). |
| `karaokeWaveRainbow` | Text karaoke wave: color successive non-space characters across a continuous rainbow (`1` enables it). |
| `karaokeWaveDurationMs` | Text karaoke wave: rise-and-fall duration per character in ms (default 320). |
| `fitWidth` | Captions track: fraction of the video width the page text fits into. |
| `captionEntrance` | Captions track: page entrance — `pop` (default spring pop-up) or `fade` (a short fade for calm long-form subtitles). |
| `textPadding` | Captions track: CSS padding inside the text block (`"12px 34px"`), so a `background` reads as a pill behind the line. |
| `accentColor` | Bilingual captions (`translate`): color of `backtick`-wrapped keyword spans on both the hanzi and translation lines. |
| `translationColor` | Bilingual captions: color of the translation (second) line. |
| `translationSize` | Bilingual captions: font size of the translation line. |
| `translationWeight` | Bilingual captions: font weight of the translation line. |
| `translationGap` | Bilingual captions: vertical gap between the hanzi and translation lines. |

<!-- /generated -->

## Fonts

The `fonts:` block declares aliases; styles reference them with `font: <alias>`.

```yaml
fonts:
  display: { google: Noto Sans SC, weights: [500, 700, 900] }
  accent:  { file: fonts/my-font.ttf }    # any font file under public/
  # several files can share one CSS family, one weight each:
  han:      { file: fonts/NotoSansSC-Bold.woff2,  family: NotoHan, weight: 700 }
  hanMedium: { file: fonts/NotoSansSC-Medium.woff2, family: NotoHan, weight: 500 }
```

Any [Google font](https://fonts.google.com) works. It is downloaded on first use and kept in `.cache`. List the `weights` you use; without them all nine are requested, which fails for fonts that have fewer.

## CSS properties

Lengths take `px`, `%`, `em`, `rem`, `vw`, `vh`, `vmin`, `vmax` and `calc()`, which may mix `%` and `px` in sizes and positions. Backgrounds and masks take colors and linear, radial and conic gradients; for pictures, put an `image` node behind the others. `backgroundClip: text` with `color: transparent` fills letters with a gradient. `transform` includes `perspective()`, `rotateX()` and `rotateY()`.

<!-- generated: css-keys -->

`MozOsxFontSmoothing` `WebkitBackdropFilter` `WebkitBackgroundClip` `WebkitFontSmoothing` `WebkitLineClamp` `WebkitMask` `WebkitMaskImage` `WebkitTextFillColor` `WebkitTextStroke` `WebkitTextStrokeColor` `WebkitTextStrokeWidth` `WebkitUserSelect` `alignContent` `alignItems` `alignSelf` `aspectRatio` `backdropFilter` `background` `backgroundClip` `backgroundColor` `backgroundImage` `backgroundPosition` `backgroundPositionX` `backgroundPositionY` `backgroundRepeat` `backgroundSize` `blockSize` `border` `borderBottom` `borderBottomColor` `borderBottomLeftRadius` `borderBottomRightRadius` `borderBottomStyle` `borderBottomWidth` `borderColor` `borderEndEndRadius` `borderEndStartRadius` `borderLeft` `borderLeftColor` `borderLeftStyle` `borderLeftWidth` `borderRadius` `borderRight` `borderRightColor` `borderRightStyle` `borderRightWidth` `borderStartEndRadius` `borderStartStartRadius` `borderStyle` `borderTop` `borderTopColor` `borderTopLeftRadius` `borderTopRightRadius` `borderTopStyle` `borderTopWidth` `borderWidth` `bottom` `boxShadow` `boxSizing` `clipPath` `color` `columnGap` `cursor` `display` `filter` `flex` `flexBasis` `flexDirection` `flexFlow` `flexGrow` `flexShrink` `flexWrap` `fontFamily` `fontFeatureSettings` `fontKerning` `fontSize` `fontStyle` `fontVariant` `fontVariantCaps` `fontVariantLigatures` `fontVariantNumeric` `fontWeight` `gap` `gridArea` `gridAutoColumns` `gridAutoFlow` `gridAutoRows` `gridColumn` `gridColumnEnd` `gridColumnStart` `gridRow` `gridRowEnd` `gridRowStart` `gridTemplate` `gridTemplateAreas` `gridTemplateColumns` `gridTemplateRows` `height` `inlineSize` `inset` `insetBlock` `insetBlockEnd` `insetBlockStart` `insetInline` `insetInlineEnd` `insetInlineStart` `isolation` `justifyContent` `justifyItems` `justifySelf` `left` `letterSpacing` `lineClamp` `lineHeight` `margin` `marginBlock` `marginBlockEnd` `marginBlockStart` `marginBottom` `marginInline` `marginInlineEnd` `marginInlineStart` `marginLeft` `marginRight` `marginTop` `mask` `maskImage` `maxHeight` `maxWidth` `minHeight` `minWidth` `mixBlendMode` `objectFit` `objectPosition` `opacity` `order` `outline` `outlineColor` `outlineOffset` `outlineStyle` `outlineWidth` `overflow` `overflowWrap` `overflowX` `overflowY` `padding` `paddingBlock` `paddingBlockEnd` `paddingBlockStart` `paddingBottom` `paddingInline` `paddingInlineEnd` `paddingInlineStart` `paddingLeft` `paddingRight` `paddingTop` `paintOrder` `placeContent` `placeItems` `placeSelf` `pointerEvents` `position` `right` `rotate` `rowGap` `scale` `textAlign` `textDecoration` `textDecorationColor` `textDecorationLine` `textDecorationStyle` `textDecorationThickness` `textIndent` `textOverflow` `textRendering` `textShadow` `textTransform` `textUnderlineOffset` `textWrap` `top` `transform` `transformOrigin` `translate` `userSelect` `visibility` `whiteSpace` `width` `willChange` `wordSpacing` `wordWrap` `zIndex`

<!-- /generated -->
