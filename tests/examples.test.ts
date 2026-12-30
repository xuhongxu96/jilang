// The bundled example videos keep resolving.

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { loadVideo } from "../src/dsl/load-video";
import { listVideos } from "../scripts/lib/content";
import { nodeSource } from "../scripts/lib/node-source";

describe("examples", () => {
  for (const { id, yamlFile } of listVideos()) {
    it(id, async () => {
      const { video } = await loadVideo(
        nodeSource(() => {}),
        yamlFile,
      );
      assert.ok(video.durationInFrames > 0);
      assert.ok(video.scenes.length > 0);
    });
  }
});
