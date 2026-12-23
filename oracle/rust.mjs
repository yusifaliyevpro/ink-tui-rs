// Helpers for writing Rust source code.
const ESCAPES = { "\n": "\\n", "\r": "\\r", "\t": "\\t", "\\": "\\\\", '"': '\\"', "\0": "\\0" };

/** A string literal that shows control and invisible characters as escapes. */
export const rustString = (value) =>
  `"${Array.from(value, (c) => ESCAPES[c] ?? (/[\p{C}\p{Z}\p{M}]/u.test(c) && c !== " " ? `\\u{${c.codePointAt(0).toString(16)}}` : c))
    .join("")
    .replaceAll("\\u{1b}", "\\x1b")}"`;

const KEYWORDS = new Set("as break const continue crate else enum extern false fn for if impl in let loop match mod move mut pub ref return self static struct super trait true type unsafe use where while async await dyn abstract become box do final macro override priv typeof unsized virtual yield try gen".split(" "));

/** The name of the Rust function for an upstream test. `used` keeps names unique within a file. */
export const testName = (name, used) => {
  let snake = name
    .replace(/([a-z\d])([A-Z])/g, "$1_$2")
    .replace(/[^A-Za-z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "")
    .toLowerCase();
  if (/^\d/.test(snake) || snake === "" || KEYWORDS.has(snake)) snake = `test_${snake}`;
  let unique = snake;
  for (let i = 2; used.has(unique); i++) unique = `${snake}_${i}`;
  used.add(unique);
  return unique;
};
