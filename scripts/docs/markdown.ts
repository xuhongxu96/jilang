// Small Markdown building blocks shared by the generated blocks.

export const inlineCode = (s: string) =>
  s.includes("`") ? `\`\` ${s} \`\`` : `\`${s}\``;

export const codeBlock = (s: string, lang = "yaml") =>
  `\`\`\`${lang}\n${s.trimEnd()}\n\`\`\``;

// A literal | would end the cell, even inside code.
const cell = (s: string) => s.replaceAll("|", "\\|");

const row = (cells: string[]) => `| ${cells.map(cell).join(" | ")} |`;

export const table = (headers: string[], rows: string[][]) =>
  [row(headers), row(headers.map(() => "---")), ...rows.map(row)].join("\n");
