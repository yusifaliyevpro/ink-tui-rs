// Records what the real JS text libraries return for random styled strings.
// Usage: node gen-text.mjs [cases per function] [seed] [output file]
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { inkRoot, load } from "./load.mjs";
import { createRandom } from "./random.mjs";

const [count = 120, seed = 1, output = join(import.meta.dirname, "../crates/ink-tui-rs/tests/data/text.jsonl")] = process.argv.slice(2);
const { int, pick, chance } = createRandom(Number(seed));

const ink = async (file) => import(pathToFileURL(join(inkRoot, "build", file)));
const stringWidth = (await load("string-width")).default;
const wrapAnsi = (await load("wrap-ansi")).default;
const stripAnsi = (await load("strip-ansi", "string-width")).default;
const sliceAnsi = (await load("slice-ansi", "cli-truncate")).default;
const cliTruncate = (await load("cli-truncate")).default;
const { tokenize, styledCharsFromTokens, styledCharsToString } = await load("@alcalzone/ansi-tokenize");
const chalk = (await load("chalk")).default;
const sanitizeAnsi = (await ink("sanitize-ansi.js")).default;
const { tokenizeAnsi } = await ink("ansi-tokenizer.js");
const wrapText = (await ink("wrap-text.js")).default;
const colorize = (await ink("colorize.js")).default;

const E = "\u{1B}";
const words = ["a", "hello", "world", "wrapping", "supercalifragilistic", "x1", "foo-bar", "I", "ends."];
const wide = ["日本語", "你好", "한국어", "ｆｕｌｌ", "ﾊﾝｶｸ", "ｶﾞ", "你"];
const odd = [
  "e\u0301", "n\u0303o", "\u0301", "\u200B", "\u00AD", "\u{FEFF}", "क्षि", "நி", "\u1100\u1161\u11A8", "\u1100\u1100\u1161", "\u1161",
  "가\u11A8", "ﷺ", "\u0E33", "\u00A0", "…", "─│", "§", "\u2028",
];
const emoji = ["😀", "👨‍👩‍👧‍👦", "🇦🇿", "🇿🇿", "🇦", "☝🏽", "☝", "❤️", "❤", "1️⃣", "1⃣", "🏳️‍🌈", "🏴󠁧󠁢󠁥󠁮󠁧󠁿", "👩🏽‍💻", "⚠️", "⚠", "🫠", "©️"];
const sgr = [
  "1", "2", "3", "4", "7", "9", "0", "", "22", "23", "24", "27", "29", "39", "49", "31", "32", "36", "90", "97", "41", "44", "107", "53", "55",
  "38;5;208", "48;5;17", "38;2;255;136;0", "48;2;1;2;3", "58;5;9", "58;2;1;2;3", "59", "1;31", "1;3;4;38;5;200", "38;5", "38;2;1", "38", "0;32",
  "38:5:208", "38:2::255:0:0", "48:2:1:2:3", "4:3", "4:0", "58:5:1", "38:2:1:255:0:0", "38;7;1", "01", "999",
].map((code) => `${E}[${code}m`);
const links = [`${E}]8;;https://example.com\u0007`, `${E}]8;;\u0007`, `${E}]8;id=1;https://a.b/c d;e${E}\\`, `${E}]8;;${E}\\`, `${E}]8;;https://c1.st\u009C`];
const controls = [
  `${E}[2J`, `${E}[10;5H`, `${E}[?25l`, `${E}[K`, `${E}]0;title\u0007`, `${E}7`, `${E}(0`, `${E}M`, `${E}`, `${E}[`, `${E}]`, `${E}[31`, `${E}P1;2q${E}\\`,
  "\u009B31m", "\u009D8;;x\u009C", "\u009C", "\u0085", "\u0090abc\u009C", "\u0007", "\u0000", "\u007F", "\b", `${E}_apc${E}\\`, `${E}^pm`, `${E}[1;2`, `${E}c`, `${E}#8`,
  `${E}]8;;`, `${E}]P1234567`, `${E}[>0;276;0c`,
];

const text = (extra = 0.08) => {
  let out = "";
  for (let i = int(1, 9); i > 0; i--) {
    if (chance(0.3)) out += pick(sgr);
    if (chance(0.06)) out += pick(links);
    if (chance(extra)) out += pick(controls);
    out += chance(0.55) ? pick(words) : pick([...wide, ...odd, ...emoji]);
    if (chance(0.25)) out += pick(sgr);
    if (chance(0.15)) out += pick([...odd, ...emoji]);
    if (chance(0.6)) out += pick([" ", " ", " ", "  ", "   "]);
    if (chance(0.05)) out += "\t";
    if (chance(0.08)) out += pick(["\n", "\n", "\n\n", "\r\n"]);
  }
  return chance(0.03) ? "" : out;
};
const line = () => text().replaceAll(/[\r\n]/g, "");

const colors = [
  "red", "gray", "grey", "blackBright", "cyanBright", "whiteBright", "nope", "", "#f80", "#FF8800", "#ff", "#12345", "#xyz", "rgb(1, 2, 3)", "rgb( 255,0 ,10 )",
  "rgb(1,2)", "rgb(300,0,0)", "ansi256(208)", "ansi256( 7 )", "ansi256(12)", "ansi256(240)", "ansi256(  7)", "ansi256(x)", "rgb(128,128,128)", "rgb(255,255,255)", "rgb(3,3,3)",
];

const functions = {
  width: () => { const s = text(); return [s, [], stringWidth(s)]; },
  strip: () => { const s = text(0.4); return [s, [], stripAnsi(s)]; },
  wrap: () => { const s = text(), columns = int(1, 24); return [s, [columns], wrapAnsi(s, columns, { trim: false, hard: true })]; },
  hard: () => { const s = text(), columns = int(1, 24); return [s, [columns], wrapAnsi(s, columns, { trim: false, hard: true, wordWrap: false })]; },
  tabs: () => { const s = `${line()}\t${text()}`; return [s, [], wrapAnsi(s, Infinity, { trim: false })]; },
  slice: () => { const s = text(), start = int(0, 12), end = start + int(0, 14); return [s, [start, end], sliceAnsi(s, start, end)]; },
  truncate: () => {
    const s = line(), columns = int(0, 20), position = pick(["start", "middle", "end"]);
    return [s, [columns, position], cliTruncate(s, columns, { position })];
  },
  styled: () => { const s = text(); return [s, [], styledCharsToString(styledCharsFromTokens(tokenize(s)))]; },
  sanitize: () => { const s = text(0.3); return [s, [], sanitizeAnsi(s)]; },
  tokenize: () => { const s = text(0.3); return [s, [], tokenizeAnsi(s).map((t) => [t.type, t.value])]; },
  wrapText: () => {
    const s = text(), columns = pick([int(0, 24), int(0, 24), 0.5, int(1, 9) + 0.5]);
    const mode = pick(["wrap", "hard", "truncate", "truncate-end", "truncate-middle", "truncate-start"]);
    return [s, [columns, mode], wrapText(s, columns, mode)];
  },
  colorize: () => {
    const s = text(), color = pick(colors), layer = pick(["foreground", "background"]), level = int(0, 3);
    chalk.level = level;
    return [s, [color, layer, level], colorize(s, color, layer)];
  },
  modifier: () => {
    const s = text(), name = pick(["bold", "dim", "italic", "underline", "strikethrough", "inverse"]);
    chalk.level = 3;
    return [s, [name], chalk[name](s)];
  },
};

const lines = [];
for (const [name, run] of Object.entries(functions)) {
  for (let i = 0; i < Number(count); i++) {
    const [input, args, expected] = run();
    lines.push(JSON.stringify([name, input, args, expected]));
  }
}
writeFileSync(output, `${lines.join("\n")}\n`);
console.log(`${lines.length} cases written to ${output}`);
