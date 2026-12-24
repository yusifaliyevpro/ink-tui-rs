// Turns recorded terminal frames into an animated SVG.
import { svg } from "./draw.mjs";

const COLORS = ["#484f58", "#ff7b72", "#3fb950", "#d29922", "#58a6ff", "#bc8cff", "#39c5cf", "#e6edf3", "#6e7681", "#ffa198", "#56d364", "#e3b341", "#79c0ff", "#d2a8ff", "#56d4dd", "#ffffff"];
const TEXT = "#e6edf3";
const FONT = "ui-monospace, SFMono-Regular, 'SF Mono', Menlo, Consolas, 'Liberation Mono', monospace";
const [CELL, LINE, PAD, BAR] = [8.4, 19, 20, 34];
const escape = (text) => text.replaceAll("&", "&amp;").replaceAll("<", "&lt;");

/** Splits a line into parts with the same style. */
const parse = (line) => {
  const parts = [];
  const style = {};
  for (const [, codes, text] of line.matchAll(/\x1b\[([\d;]*)m|([^\x1b]+)/g)) {
    if (text !== undefined) {
      parts.push({ text, ...style });
      continue;
    }
    for (const code of codes.split(";").map(Number)) {
      if (code === 0) Object.assign(style, { color: undefined, bold: false, dim: false });
      else if (code === 1) style.bold = true;
      else if (code === 2) style.dim = true;
      else if (code === 22) Object.assign(style, { bold: false, dim: false });
      else if (code >= 30 && code <= 37) style.color = COLORS[code - 30];
      else if (code >= 90 && code <= 97) style.color = COLORS[code - 82];
      else if (code === 39) style.color = undefined;
      else throw new Error(`unknown style ${code}`);
    }
  }
  return parts;
};

const drawLine = (line, y) => {
  let column = 0;
  return parse(line)
    .map(({ text, color = TEXT, bold, dim }) => {
      const start = column;
      column += [...text].length;
      if (!text.trim()) return "";
      const lead = text.length - text.trimStart().length;
      const shown = text.trim();
      const width = [...shown].length * CELL;
      const style = `${bold ? ' font-weight="700"' : ""}${dim ? ' opacity=".6"' : ""}`;
      return `<text x="${((start + lead) * CELL).toFixed(1)}" y="${y}" fill="${color}"${style} textLength="${width.toFixed(1)}">${escape(shown)}</text>`;
    })
    .join("");
};

/** `frames: [{ duration, frame }]`, with durations in milliseconds. */
export const animate = (label, title, frames, { columns = 72 } = {}) => {
  const merged = [];
  for (const { duration, frame } of frames) {
    if (merged.at(-1)?.frame === frame) merged.at(-1).duration += duration;
    else merged.push({ duration, frame });
  }
  const rows = Math.max(...merged.map(({ frame }) => frame.split("\n").length));
  const [width, height] = [Math.ceil(columns * CELL + PAD * 2), BAR + rows * LINE + PAD + 6];
  const total = merged.reduce((sum, { duration }) => sum + duration, 0);
  // All frames are in one strip that jumps to the next one. Lines that repeat are only stored once.
  const lines = new Map();
  const strip = rows * LINE;
  let time = 0;
  const steps = [];
  const uses = merged.map(({ duration, frame }, index) => {
    steps.push(`${((time / total) * 100).toFixed(3)}%{transform:translateY(-${index * strip}px)}`);
    time += duration;
    return frame
      .split("\n")
      .map((line, row) => {
        if (!line.trim()) return "";
        if (!lines.has(line)) lines.set(line, `l${lines.size}`);
        return `<use href="#${lines.get(line)}" y="${index * strip + row * LINE}"/>`;
      })
      .join("");
  });
  const body = `<style>
text{font-family:${FONT};font-size:14px;white-space:pre}
.s{animation:s ${(total / 1000).toFixed(2)}s step-end infinite}
@keyframes s{${steps.join("")}}
@media (prefers-reduced-motion:reduce){.s{animation:none;transform:translateY(-${(merged.length - 1) * strip}px)}}
</style>
<defs>${[...lines].map(([line, id]) => `<g id="${id}">${drawLine(line, 14)}</g>`).join("\n")}</defs>
<rect x=".5" y=".5" width="${width - 1}" height="${height - 1}" rx="10" fill="#0d1117" stroke="#30363d"/>
<circle cx="20" cy="17" r="5" fill="#ff5f57"/><circle cx="37" cy="17" r="5" fill="#febc2e"/><circle cx="54" cy="17" r="5" fill="#28c840"/>
<text x="${width / 2}" y="21" text-anchor="middle" fill="#7d8590" style="font-size:12px">${escape(title)}</text>
<svg x="${PAD}" y="${BAR}" width="${width - PAD * 2}" height="${rows * LINE}"><g class="s">
${uses.join("\n")}
</g></svg>`;
  return svg(width, height, label, body);
};
