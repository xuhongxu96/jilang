// Annotation shapes are stretched to the node's pixel size before drawing.

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  annotationPath,
  fitAnnotation,
} from "../src/components/shape/shape-paths";

describe("fitAnnotation", () => {
  it("scales x by the width and y by the height", () => {
    assert.equal(
      fitAnnotation("M12 60 L240 120", 480, 360),
      "M24 180 L480 360",
    );
  });

  it("leaves the shape alone at its own size", () => {
    for (const shape of ["circle", "underline", "arrow"]) {
      const path = annotationPath(shape, "right");
      assert.equal(fitAnnotation(path, 240, 120), path);
    }
  });
});
