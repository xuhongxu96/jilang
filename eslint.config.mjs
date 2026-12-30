import { config } from "@remotion/eslint-config-flat";

export default [
  { ignores: ["docs", "out", "public"] },
  ...config,
  {
    rules: {
      // `const { dropped, ...rest } = value` is how keys are removed here.
      "@typescript-eslint/no-unused-vars": [
        "error",
        { ignoreRestSiblings: true },
      ],
    },
  },
  {
    // `transition` is a key of the video language there, not a CSS transition.
    files: ["src/dsl/**"],
    rules: { "@remotion/non-pure-animation": "off" },
  },
];
