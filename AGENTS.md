# AGENTS.md

Guidance for AI coding agents working in this repository.

## What this is

A full Rust port of [Ink](https://github.com/vadimdemedes/ink) 8.0.0. The goal is that people with an existing Ink CLI
can move to Rust easily, so when familiarity for Ink users and Rust idiom conflict, familiarity wins.

- `crates/ink-tui-rs` (imported as `ink_tui`): the public crate.
- `crates/ink-tui-rs-macros`: `jsx!` and `#[component]`.
- `crates/ink-tui-rs-yoga` (imported as `ink_tui_yoga`): port of the Yoga 3.2.1 layout engine.
- `oracle/`: Node scripts that record what the real Ink, Yoga and text libraries return.

## Rules

- No `unsafe`. Every crate forbids it through the workspace lints.
- Never change an expected value to make a ported test pass. A mismatch is a bug, or a difference that has to be
  listed in `docs/differences.md`.
- Keep comments short, and only where the code can't explain itself.
- Commits and docs never mention AI tools.

## Commands

```bash
cargo test --workspace         # everything, including the examples in the docs
cargo test --test ink          # Ink's test suite, on a fake terminal and clock
cargo test --test terminal     # programs in a real pseudo terminal
node oracle/parity.mjs         # is every test of Ink accounted for?
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

## Tests

- `tests/ink/recorded` is generated from what the real Ink did. Change `oracle/gen-tests.mjs`, not the files.
- Other files in `tests/ink` are named like the upstream file they port, and tests like the upstream test. The parity
  check relies on that. Tests that can't be ported need a reason in `oracle/not-applicable.json`.
- `tests/ui` holds the messages for mistakes in `jsx!`. Update them with
  `TRYBUILD=overwrite cargo test --test macro_errors`, and read the changes.
- Rust examples in `docs/migrating-from-ink.md` and `README.md` run as doc tests.

### Comparing with the original

`oracle/setup.sh` clones the pinned Ink and Yoga into `oracle/.upstream` (ignored by git) and installs Ink's
dependencies. After that:

```bash
node oracle/list-tests.mjs      # every upstream test by name
node oracle/run-upstream.mjs    # which of them pass on this machine
node oracle/gen-unicode.mjs     # regenerate the Unicode tables
node oracle/gen-text.mjs        # recorded cases for the text engine
node oracle/gen-yoga-tests.mjs  # Yoga's own tests as recorded cases
node oracle/gen-yoga-random.mjs # random trees laid out by the real Yoga
node oracle/record-sessions.mjs # run Ink's tests and record what they write (about a minute)
node oracle/gen-tests.mjs       # turn the recording into tests/ink/recorded
```

`gen-text.mjs` and `gen-yoga-random.mjs` take a case count, a seed and an output file. Run a large comparison like this:

```bash
node oracle/gen-text.mjs 4000 77 target/text.jsonl
INK_TUI_TEXT_CASES=$PWD/target/text.jsonl cargo test --profile compare --test oracle_text
```
