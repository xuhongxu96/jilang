// Measures how long the videos are, for the list in the studio, which starts
// this in the background.

import { setPriority } from "node:os";
import { measureAll } from "./lib/durations";

// The preview comes first.
setPriority(10);
process.on("disconnect", () => process.exit());

await measureAll((measured) => {
  // Fails only when the studio has just closed.
  process.send?.(measured, () => {});
});
process.disconnect?.();
