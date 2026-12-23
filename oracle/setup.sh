#!/usr/bin/env bash
# Clones the pinned upstream sources and installs what the oracle scripts need.
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p .upstream
cd .upstream
[ -d ink ] || git clone -q --depth 1 --branch v8.0.0 https://github.com/vadimdemedes/ink.git
[ -d yoga ] || git clone -q --depth 1 --branch v3.2.1 https://github.com/facebook/yoga.git

cd ink
# Linters and React DevTools aren't needed, and DevTools pulls in Electron.
node -e '
  const fs = require("fs");
  const pkg = JSON.parse(fs.readFileSync("package.json", "utf8"));
  for (const name of ["react-devtools", "xo", "eslint-config-xo-react", "prettier", "@vdemedes/prettier-config"]) {
    delete pkg.devDependencies[name];
  }
  delete pkg.scripts.prepare;
  delete pkg.prettier;
  fs.writeFileSync("package.json", JSON.stringify(pkg, null, "\t") + "\n");
'
pnpm install --ignore-scripts --ignore-workspace
pnpm tsc
