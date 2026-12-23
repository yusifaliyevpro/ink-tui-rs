// Imports a package as pinned Ink sees it, optionally through the package that depends on it.
import { createRequire } from "node:module";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { realpathSync } from "node:fs";

export const inkRoot = join(import.meta.dirname, ".upstream", "ink");

const packageDir = (name, from) => {
  let dir = from;
  while (true) {
    try {
      return realpathSync(join(dir, "node_modules", name));
    } catch {
      const parent = join(dir, "..");
      if (parent === dir) throw new Error(`${name} not found from ${from}`);
      dir = parent;
    }
  }
};

/** `load("slice-ansi", "cli-truncate")` loads the slice-ansi that cli-truncate uses. */
export const load = async (name, ...through) => {
  let dir = inkRoot;
  for (const parent of through) dir = packageDir(parent, dir);
  const { exports, main } = createRequire(import.meta.url)(join(packageDir(name, dir), "package.json"));
  const pick = (e) => (typeof e === "string" ? e : pick(e["."] ?? e.default ?? e.import));
  return import(pathToFileURL(join(packageDir(name, dir), exports ? pick(exports) : (main ?? "index.js"))));
};
