# jilang language reference

- [Schema](schema.md): the document, scenes, tracks, templates, triggers and animations
- [Components](components.md): every node type with its props, defaults and an example
- [Styles](styles.md): the cascade, friendly keys, positioning and fonts

## How a video is built

```text
videos/<topic>/*.yaml ─→ parse (zod, 2 passes) ─→ resolver
                                                     │  scene boundaries → transitions
                                                     │  → signals → triggers (frames)
                                                     │  → style cascade → caption pages
                                                     ▼
                              plain-JSON ResolvedVideo ─→ native engine draws each frame
```

Everything the language decides (triggers, captions, styles, timing) is settled
before the first frame is drawn. The engine receives a fully resolved,
frame-exact JSON document and never guesses.

## Gotchas

- Quote YAML strings that contain `{`: inline ruby markup collides with
  flow-mapping syntax. Quote values with commas inside flow mappings too.
- `word:` anchors depend on the transcript. Check them against the sibling
  caption JSON when either changes.
- Prefer `animate:` with `when:` over a late `at:` for in-flow elements: enter
  presets reserve layout space from scene start.
