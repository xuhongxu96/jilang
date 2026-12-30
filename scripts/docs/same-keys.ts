// Fails the build when the prose and the code no longer list the same names.

export const assertSameKeys = (label: string, code: string[], docs: string[]) => {
  const missing = code.filter((k) => !docs.includes(k));
  const stale = docs.filter((k) => !code.includes(k));
  if (missing.length || stale.length) {
    throw new Error(
      `${label} is out of sync with the code — ` +
        (missing.length ? `missing docs for: ${missing.join(", ")}; ` : "") +
        (stale.length ? `documented but gone from code: ${stale.join(", ")}` : ""),
    );
  }
};
