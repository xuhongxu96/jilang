// What the engine makes of valid videos.

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { parseCaptionSidecar } from "../src/dsl/caption-sidecar";
import { ResolvedNode } from "../src/dsl/types";
import { interpolateVolume } from "../src/engine/volume";
import { firstNode, loadInline, resolveInline } from "./helpers";

const startFrames = (node: ResolvedNode) =>
  node.animations.map((animation) => animation.startFrame);

describe("caption sidecar", () => {
  it("keeps the sentence of every token and the full text", () => {
    const captions = parseCaptionSidecar({
      sentences: [
        {
          id: "sentence-a",
          text: "大 plus 大。",
          characters: [
            { text: "大", startMs: 100, endMs: 200 },
            { text: "plus", startMs: 250, endMs: 450 },
            { text: "大", startMs: 500, endMs: 600 },
          ],
        },
      ],
    });
    assert.ok(captions);
    assert.equal(captions.length, 3);
    assert.equal(captions[0].sentence, 1);
    assert.equal(captions[0].sentenceId, "sentence-a");
    assert.equal(captions.map(({ text }) => text).join(""), "大 plus 大。");
  });
});

describe("transcript", () => {
  it("has a line per spoken sentence, without a caption track", async () => {
    const { transcript } = await loadInline({
      video: `
fps: 30
tracks: [{ type: audio, id: narration, src: narration.mp3, offset: 1s }]
scenes: [{ duration: 10s }]
`,
    });
    assert.equal(transcript[0].text, "Why do we say 真好看啊？");
    assert.equal(transcript[0].frame, 45);
    assert.equal(
      new Set(transcript.map(({ text }) => text)).size,
      transcript.length,
    );
  });
});

describe("chapters", () => {
  it("name the node they are on, also through use", async () => {
    const video = await resolveInline({
      video: `
elements:
  part: { type: column, children: [ { type: text, text: hi } ] }
scenes:
  - duration: 4s
    children:
      - { use: part, chapter: Opening, until: 2s }
      - { use: part, at: 2s }
`,
    });
    const [first, second] = video.scenes[0].children;
    assert.equal(first.chapter, "Opening");
    assert.ok(!("chapter" in first.props));
    assert.ok(!("chapter" in second));
  });
});

describe("params", () => {
  const input = {
    video: `
params: { accent: "#FFE53F", showGloss: true }
scenes:
  - duration: 1s
    children:
      - type: box
        style: { color: "\${accent}" }
        children:
          - { type: text, text: 啊 }
          - { type: text, text: ah, if: "\${showGloss}" }
`,
  };

  it("substitutes declared values", async () => {
    const box = firstNode(await resolveInline(input));
    assert.equal(box.css.color, "#FFE53F");
    assert.equal(box.children.length, 2);
  });

  it("lets the caller override them", async () => {
    const params = { accent: "#FF5A36", showGloss: false };
    const box = firstNode(await resolveInline({ ...input, params }));
    assert.equal(box.css.color, "#FF5A36");
    assert.equal(box.children.length, 1);
  });
});

describe("styles", () => {
  it("lets a shorthand replace the longhands before it", async () => {
    const box = firstNode(
      await resolveInline({
        video: `
styles:
  a: { paddingTop: 5, borderTop: 1px solid red, borderRadius: 8 }
scenes:
  - duration: 1s
    children:
      - { type: box, class: a, style: { padding: 10, border: none, paddingLeft: 3, placeItems: stretch } }
`,
      }),
    );
    assert.equal(box.css.paddingTop, undefined);
    assert.equal(box.css.paddingLeft, 3);
    assert.equal(box.css.borderTop, undefined);
    assert.equal(box.css.borderRadius, 8);
    assert.equal(box.css.alignItems, undefined);
  });
});

describe("templates", () => {
  it("expands includes, decorations, repeat and use", async () => {
    const video = await resolveInline({
      video: `
include: [lib/theme.yaml]
styles:
  local: { color: "#00AAFF" }
decorations:
  badges: [ { type: text, text: badge } ]
  stamps: [ { type: text, text: stamp } ]
scenes:
  - duration: 1s
    children:
      - type: column
        children:
          - use: themedCard
            repeat:
              - { label: One, flag: true, tone: local }
              - { label: Two, flag: false, tone: themed }
            id: card-\${index}
            class: "\${item.tone}"
            children:
              - { type: text, text: "\${item.label}", if: "\${item.flag}" }
  - duration: 1s
    decorations: false
    children: [ { type: text, text: clean } ]
  - duration: 1s
    decorations: stamps
    children: [ { type: text, text: picked } ]
`,
      includes: {
        "lib/theme.yaml": `
styles:
  themed: { color: "#123456" }
elements:
  themedCard: { type: card, class: themed, style: { padding: 10 } }
`,
      },
    });
    const texts = video.scenes.map((scene) =>
      scene.children
        .filter((node) => node.type === "text")
        .map((node) => node.props.text),
    );
    assert.deepEqual(texts, [
      ["badge", "stamp"],
      ["clean"],
      ["stamp", "picked"],
    ]);
    const cards = video.scenes[0].children[2].children;
    assert.deepEqual(
      cards.map(({ css }) => css.color),
      ["#00AAFF", "#123456"],
    );
    assert.deepEqual(
      cards.map(({ children }) => children.length),
      [1, 0],
    );
  });
});

describe("animations", () => {
  it("staggers only default entrance times", async () => {
    const column = firstNode(
      await resolveInline({
        video: `
scenes:
  - duration: 2s
    children:
      - type: column
        stagger: 0.3s
        children:
          - { type: text, text: A, animate: [ { preset: popIn } ] }
          - type: text
            text: B
            animate:
              - { preset: popIn }
              - { preset: pulse, when: 0.1s }
              - { preset: fadeOut }
          - { type: text, text: C, animate: [ { preset: popIn } ] }
`,
      }),
    );
    assert.deepEqual(column.children.map(startFrames), [[0], [9, 3, 48], [18]]);
  });

  it("starts at the spoken word", async () => {
    const node = firstNode(
      await resolveInline({
        video: `
tracks: [ { type: audio, id: narration, src: narration.mp3 } ]
scenes:
  - duration: auto
    children:
      - type: text
        text: 真好看啊
        animate: [ { preset: popIn, when: { word: 真好看 } } ]
`,
      }),
    );
    assert.deepEqual(startFrames(node), [51]); // 1.7s
  });

  it("follows another node's signal", async () => {
    const video = await resolveInline({
      video: `
scenes:
  - duration: 3s
    children:
      - { type: text, id: first, text: A, at: 1s }
      - type: text
        text: B
        animate: [ { preset: popIn, when: { signal: first.appear, offset: 0.5s } } ]
`,
    });
    assert.deepEqual(startFrames(video.scenes[0].children[1]), [45]);
  });
});

describe("styles and components", () => {
  it("expands position keywords and keeps explicit offsets", async () => {
    const node = firstNode(
      await resolveInline({
        video: `
scenes:
  - duration: 1s
    children:
      - { type: banner, style: { position: bottom, bottom: 60 }, children: [] }
`,
      }),
    );
    assert.equal(node.css.position, "absolute");
    assert.equal(node.css.bottom, 60);
    assert.equal(node.css.left, "50%");
    assert.equal(node.css.transform, "translateX(-50%)");
  });

  it("fills in component defaults", async () => {
    const node = firstNode(
      await resolveInline({
        video: `
scenes:
  - duration: 1s
    children:
      - { type: shape, shape: circle, animate: [ { preset: drawOn } ] }
`,
      }),
    );
    assert.equal(node.css.width, 240);
    assert.equal(node.props.thickness, 8);
  });

  it("embeds lottie data", async () => {
    const node = firstNode(
      await resolveInline({
        video: `
scenes:
  - duration: 1s
    children: [ { type: lottie, src: anim.json } ]
`,
        includes: { "anim.json": '{"layers":[]}' },
      }),
    );
    assert.deepEqual(node.props.animationData, { layers: [] });
  });

  it("turns estimated-width errors into warnings on request", async () => {
    const video = `
scenes:
  - duration: 1s
    children:
      - type: box
        style: { width: 100 }
        children:
          - { type: text, text: abcdefghij, style: { fontSize: 20, whiteSpace: nowrap } }
`;
    await assert.rejects(resolveInline({ video }), /estimated width/);
    const lenient = await resolveInline({
      video: `strictLayout: false\n${video}`,
    });
    assert.match(lenient.warnings.join("\n"), /estimated width/);
  });
});

describe("karaoke", () => {
  it("maps each caption token to a range of the text", async () => {
    const node = firstNode(
      await resolveInline({
        video: `
tracks: [ { type: audio, id: narration, src: narration.mp3 } ]
scenes:
  - duration: auto
    children: [ { type: text, text: 快来呀, karaoke: true } ]
`,
      }),
    );
    assert.deepEqual(node.props.karaokeRanges, [
      { fromChar: 0, toChar: 1, startMs: 2700, endMs: 3000 },
      { fromChar: 1, toChar: 2, startMs: 3000, endMs: 3300 },
      { fromChar: 2, toChar: 3, startMs: 3300, endMs: 3600 },
    ]);
  });
});

describe("tracks", () => {
  it("loops, fades and ducks music under speech", async () => {
    const video = await resolveInline({
      video: `
tracks:
  - { type: audio, id: narration, src: narration.mp3 }
  - type: audio
    id: bed
    src: bed.mp3
    volume: 0.8
    loop: true
    fadeIn: 0.5s
    fadeOut: 0.5s
    duck: { under: narration, to: 0.2, attack: 0.3s, release: 0.8s, gap: 1s }
scenes:
  - duration: auto
    children: []
`,
    });
    const bed = video.tracks.find((track) => track.id === "bed");
    assert.ok(bed?.kind === "audio" && bed.volumePoints);
    assert.equal(bed.durationInFrames, video.durationInFrames);
    assert.equal(bed.volumePoints[0].volume, 0);
    assert.equal(bed.volumePoints.at(-1)?.volume, 0);
    assert.ok(Math.abs(interpolateVolume(bed.volumePoints, 60) - 0.2) < 0.05);
  });

  it("shifts captions together with an offset track", async () => {
    const video = await resolveInline({
      video: `
tracks:
  - { type: audio, id: narration, src: narration.mp3, offset: 1s }
  - { type: captions, of: narration }
scenes:
  - duration: auto
    children: []
`,
    });
    const [audio, captions] = video.tracks;
    assert.ok(audio.kind === "audio" && captions.kind === "captions");
    assert.equal(audio.startFrame, 30);
    assert.equal(captions.pages[0].from, 45); // 0.5s into the recording
  });

  it("interpolates between volume points", () => {
    const points = [
      { frame: 0, volume: 0 },
      { frame: 10, volume: 1 },
    ];
    assert.equal(interpolateVolume(points, 5), 0.5);
  });
});
