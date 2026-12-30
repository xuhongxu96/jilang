import { spawnSync } from "node:child_process";

// Runs a command with inherited output; exits with its status when it fails.
export const run = (command: string, args: string[]): void => {
  const { status } = spawnSync(command, args, { stdio: "inherit" });
  if (status !== 0) {
    process.exit(status ?? 1);
  }
};

// Copies a media file without re-encoding, dropping container metadata.
export const metadataStripArgs = (input: string, output: string): string[] => [
  "-y",
  "-i",
  input,
  "-map",
  "0",
  "-map_metadata",
  "-1",
  "-c",
  "copy",
  ...(/\.(mp4|mov|m4v)$/i.test(output) ? ["-movflags", "+faststart"] : []),
  output,
];
