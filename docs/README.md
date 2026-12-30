# jilang language reference

- [Schema](schema.md): the document, scenes, tracks, templates, triggers and animations
- [Components](components.md): every node type with its props, defaults and an example
- [Styles](styles.md): the cascade, friendly keys, positioning and fonts

## How a video is built

```text
videos/<topic>/*.yaml ─→ parse (zod, 2 passes) ─→ resolver (calculateMetadata)
                                                     │  scene boundaries → transitions
                                                     │  → signals → triggers (frames)
                                                     │  → style cascade → caption pages
                                                     ▼
                              plain-JSON ResolvedVideo ─→ <DslVideo> renders synchronously
```

Everything async (YAML, caption JSON, media durations, lottie data) happens in
`calculateMetadata`. The composition receives a fully resolved, frame-exact,
JSON-serializable spec; components never fetch or guess.

## Gotchas

- Quote YAML strings that contain `{`: inline ruby markup collides with
  flow-mapping syntax. Quote values with commas inside flow mappings too.
- New YAML files need `npm run gen` and a Studio restart; edits to existing ones
  only need a browser refresh.
- `word:` anchors depend on the transcript. Check them against the sibling
  caption JSON when either changes.
- Prefer `animate:` with `when:` over a late `at:` for in-flow elements: enter
  presets reserve layout space from scene start.
