// The rainbow crab. `X` is its body, `W` its eyes.
import { join } from "node:path";
import { pixels, save, social, svg } from "./draw.mjs";

export const rainbow = ["#ff2d20", "#ff7a00", "#ffc400", "#8be000", "#00d68f", "#00c8ff", "#2f6bff", "#8a3dff", "#e02bff"];

const crab = [
  "XX...........XX",
  "X.X.........X.X",
  "XXX.........XXX",
  ".X...XXXXX...X.",
  ".XX.XXXXXXX.XX.",
  "..XXXWXXXWXXX..",
  "...XXXXXXXXX...",
  "..X.XXXXXXX.X..",
  ".X..X.X.X.X..X.",
];
const color = (character, x) => (character === "W" ? "#0d1117" : rainbow[Math.floor((x / crab[0].length) * rainbow.length)]);

export const drawLogos = (directory) => {
  const size = 24;
  const [width, height] = [crab[0].length * size, crab.length * size];
  save(join(directory, "logo.svg"), svg(width, height, "ink-tui-rs", pixels(crab, size, 0, 0, color)));
  const tile = `<rect width="512" height="512" rx="104" fill="#0d1117"/>`;
  save(join(directory, "icon.svg"), svg(512, 512, "ink-tui-rs", `${tile}\n${pixels(crab, 28, 46, 130, color)}`));
  const lines = ["Ink for Rust. Same components,", "same hooks, same output."];
  save(join(directory, "social.svg"), social({ rows: crab, color, name: "ink-tui-rs", lines, facts: "Updates 20× faster, 1/8 of the memory" }));
};
