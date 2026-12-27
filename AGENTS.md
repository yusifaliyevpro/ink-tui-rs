# AGENTS.md

Guidance for AI coding agents working in this repository.

## What this is

A full Rust port of [Ink](https://github.com/vadimdemedes/ink) 8.0.0. The goal is that people with an existing Ink CLI
can move to Rust easily, so when familiarity for Ink users and Rust idiom conflict, familiarity wins.

- `crates/ink-tui-rs` (imported as `ink_tui`): the public crate.
- `crates/ink-tui-rs-macros`: `jsx!` and `#[component]`.
- The layout engine is [`yoga-layout-rs`](https://github.com/yusifaliyevpro/yoga-layout-rs), a port of Yoga 3.2.1 in a
  repository of its own.
- `assets/`: the logo, charts and demo. `node assets/generate.mjs` draws all of them. Don't edit the SVG files.
- `oracle/`: Node scripts that record what the real Ink and its text libraries return.

## Rules

- No `unsafe`. Every crate forbids it through the workspace lints.
- Never change an expected value to make a ported test pass. A mismatch is a bug, or a difference that has to be
  listed in `docs/differences.md`.
- Keep comments short, and only where the code can't explain itself.
- Commits and pull requests have no AI attribution. The readme says openly that AI wrote most of this.

## Commands

```bash
cargo test --workspace         # everything, including the examples in the docs
cargo test --test ink          # Ink's test suite, on a fake terminal and clock
cargo test --test terminal     # programs in a real pseudo terminal
node oracle/parity.mjs         # is every test of Ink accounted for?
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
node bench/run.mjs             # compare the speed with Ink and iocraft, then draw the charts again
```

## Test-driven development

- **Bugs:** first write a test that reproduces the bug, and see it fail for the right reason. Then fix it, and see the test
  pass.
- **Features and optimizations:** first implement them, then write tests for them in the same pull request. For an
  optimization, measure before and after, and make sure that a test fails when its shortcut is wrong.
- After changes to drawing or the runtime, also run many random screens:
  `INK_TUI_COUNT=2000 INK_TUI_SEED=1000 cargo test --release --test redraw`.
- Run all checks at the end, so that everything else stays green.

## Tests

- `tests/ink/recorded` is generated from what the real Ink did. Change `oracle/gen-tests.mjs`, not the files.
- Other files in `tests/ink` are named like the upstream file they port, and tests like the upstream test. The parity
  check relies on that. Tests that can't be ported need a reason in `oracle/not-applicable.json`.
- `tests/ui` holds the messages for mistakes in `jsx!`. Update them with
  `TRYBUILD=overwrite cargo test --test macro_errors`, and read the changes.
- Rust examples in `docs/migrating-from-ink.md` and `README.md` run as doc tests.
- Tests also have to pass with `FORCE_COLOR=1`. Those that compare styled text choose a level with
  `testing::set_color_level`.

### Comparing with the original

`oracle/setup.sh` clones the pinned Ink into `oracle/.upstream` (ignored by git) and installs Ink's
dependencies. After that:

```bash
node oracle/list-tests.mjs      # every upstream test by name
node oracle/run-upstream.mjs    # which of them pass on this machine
node oracle/gen-unicode.mjs     # regenerate the Unicode tables
node oracle/gen-text.mjs        # recorded cases for the text engine
node oracle/record-sessions.mjs # run Ink's tests and record what they write (about a minute)
node oracle/gen-tests.mjs       # turn the recording into tests/ink/recorded
```

`gen-text.mjs` takes a case count, a seed and an output file. Run a large comparison like this:

```bash
node oracle/gen-text.mjs 4000 77 target/text.jsonl
INK_TUI_TEXT_CASES=$PWD/target/text.jsonl cargo test --profile compare --test oracle_text
```

## Releases

Raise `version` in `Cargo.toml` (twice: for the workspace, and for `ink-tui-rs-macros` in the dependencies, where the `=`
stays) and open a pull request. When it is merged and CI passed, `publish.yml` publishes to crates.io, and creates the tag and the GitHub
release. The notes are generated from the pull requests, so give them titles that read well there. There is no changelog
file. When it needs changes of `yoga-layout-rs`, publish that first. Until then, `.cargo/config.toml` (ignored by git)
can point to a local copy:

```toml
[patch.crates-io]
yoga-layout-rs = { path = "../yoga-layout-rs" }
```

- CI runs once for each merge. Its last job starts `publish.yml` if the version is new, which checks that this CI run passed
  for this very commit. `workflow_run` would be simpler, but crates.io doesn't trust it.
- Nothing is published before the environment `crates-io` is approved on GitHub.
- Actions are pinned to exact commits, with the version behind them. Change both together.
