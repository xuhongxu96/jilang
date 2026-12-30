// CLI and Studio options: https://remotion.dev/docs/config

import { Config } from "@remotion/cli/config";
import { enableTailwind } from "@remotion/tailwind-v4";
import { publicDir } from "./scripts/lib/content";

Config.setPublicDir(publicDir);
Config.setVideoImageFormat("jpeg");
Config.setOverwriteOutput(true);
Config.overrideWebpackConfig(enableTailwind);
