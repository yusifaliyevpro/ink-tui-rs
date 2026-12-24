# Porting an Ink app with an AI agent

Instructions for a coding agent that moves an app from [Ink](https://github.com/vadimdemedes/ink) (TypeScript or JavaScript)
to Rust with [`ink-tui-rs`](https://github.com/yusifaliyevpro/ink-tui-rs). People start it with the prompt in the
[readme](../README.md#let-an-ai-agent-do-it).

The aim is the same program: the same screens, keys, texts, options and files. Improvements come later, and only if the
user wants them.

## 1. Look at the app

Read all of it before writing any Rust. Then write `PORTING.md` in the new project, with:

- **Every screen and its states**: loading, empty, error, done, and what it looks like in a narrow terminal.
- **Every key** and what it does on which screen.
- **Command line options**, environment variables, exit codes, and files that are read or written, with their formats.
- **What the app uses from Ink**: components, hooks, options of `render()`.
- **Every npm package**, and what replaces it. Use the list below and
  [the recipes](migrating-from-ink.md#recipes-for-popular-packages).
- **Things that happen in the background**: requests, child processes, timers.
- **Checkboxes** for the steps, so that you can continue after an interruption.

Run the original once, and its tests, to know that it works.

**Look at its version of Ink.** `ink-tui-rs` behaves like Ink 8.0.0. If the app uses an older one, install Ink 8 in a copy of
the original, and compare with that copy. Otherwise, changes that Ink made itself look like mistakes in your port, for example
in the width of emoji. List what these changes mean for the user.

**Ask the user now**, all at once, about whatever you can't decide on your own:

- packages with no good equivalent, especially if a big one would have to be rewritten;
- where the Rust version should live, and what it should be called;
- features that depend on Node.js itself, such as plugins or config files in JavaScript.

If nobody can answer, choose what keeps the behavior, and write the decision into `PORTING.md`.

## 2. Read these

1. [Moving an Ink app to Rust](migrating-from-ink.md): everything side by side, and recipes. Read all of it.
2. [Differences from Ink](differences.md): short, and the cause of most surprises.
3. [The examples](../crates/ink-tui-rs/examples), when you need a complete program. They have the same names as Ink's.

The API is documented on [docs.rs](https://docs.rs/ink-tui-rs). After `cargo add ink-tui-rs`, its source is also in
`~/.cargo/registry/src`. Look things up there instead of guessing names.

## 3. Set it up

```bash
cargo init                 # in a new folder, next to the original
cargo add ink-tui-rs
```

Keep one Rust file for each file of the original, with the same name in `snake_case`. That makes both easy to compare.

| npm | Rust |
| --- | --- |
| `meow`, `commander`, `yargs` | `clap`, or `std::env::args` for a few options. `clap` is stricter: `meow` ignores unknown options and accepts `--limit` without a value or `--no-limit` |
| `got`, `axios`, `fetch` | `ureq` in `spawn_blocking`, or `reqwest` if the app needs Tokio anyway |
| `execa`, `child_process` | `std::process::Command` in `spawn_blocking` |
| `conf`, `configstore` | `serde_json`. Keep the file, so that settings survive. `conf` uses `%APPDATA%\<name>-nodejs\Config\config.json` on Windows, `~/Library/Preferences/<name>-nodejs/config.json` on macOS, and `$XDG_CONFIG_HOME` or `~/.config`, then `<name>-nodejs/config.json`, on Linux. The `dirs` crate has other folders |
| `chalk` | props of `<Text>` |
| `clipboardy` | `arboard`. On Linux, its text can be lost when the program ends, so an app that copies and exits needs `wl-copy`, `xclip` or `xsel` there |
| `open` | the `open` crate |
| `date-fns`, `dayjs` | `jiff` |
| `zod` | `serde` with types |
| `lodash`, `mem` | iterators, `use_memo`, `HashMap` |
| JSON data from a package | the same JSON file with `include_str!`, or a table that is generated from it. Check its license |

## 4. Port it from the inside out

1. **Code without UI** first: parsing, formatting, files. Port its tests along with it.
2. **One screen at a time**, starting with the first one. After each, build it, test it and tick it off.
3. **What connects them**: navigation, background work, `render()` and the exit code.

Translate line by line. Keep props, component names and the order of hooks. These are the usual traps:

- Text goes in quotes: `<Text>"Hello "{name}</Text>`. JSX removes line breaks between children; here, write the spaces
  that you want into the strings.
- `{condition && <Text/>}` is `if condition { <Text>…</Text> }`, and `.map()` is `for`. Give each repeated element a `key`.
- Setters are `set_count.set(1)` and `set_count.update(|count| count + 1)`.
- `wait_until_exit()` runs the app, and nothing happens before it is called.
- Blocking work freezes the screen. Put it into `spawn_blocking`, and set state when the result arrives.
- Print with `ink_tui::println!` while the app runs, not with the one from std.
- `key.return` is `key.return_`.
- `jsx!` has one element at the top. Wrap several in `<>…</>`.
- When an effect starts a request again and again, let it return the task: `spawn(…)` without `;` at the end. An old answer
  can't replace a newer one then.
- Clone what a closure needs before `move`, or use `Rc` and `Shared` for bigger data.

Don't write `unsafe`, don't silence warnings, and don't leave `todo!()` behind.

## 5. Show that it's the same

- **Test each screen** with `ink_tui::testing`, which works like `ink-testing-library`: render, press keys with
  `app.stdin.write("\x1b[B")`, and compare `app.last_frame()`. Port the existing tests, and add one for each screen
  and key in `PORTING.md`.
- **Compare with the original**, running on Ink 8. Record its frames for the same input, save them as files, and compare the
  Rust version with those. Layout, wrapping and colors should be identical. If they aren't, it is a mistake in the port, or
  something listed in [the differences](differences.md).
  - In Node.js, call `render(<App />, {debug: true, stdout, stdin})` with streams of your own, `FORCE_COLOR=3`, and fake
    timers. `stdout` is an `EventEmitter` with `columns`, `rows`, `isTTY: true`, and a `write(text, callback)` that keeps the
    text and calls the callback, or Ink never exits. Every write is a whole frame.
  - In Rust, use `testing::set_color_level(ColorLevel::TrueColor)` and `testing::render_to`, with the same size, and
    `testing::advance` for the time.
  - Ignore repeated frames. `ink-tui-rs` doesn't render again when a state gets an equal value.
- **Don't touch the user's things.** Replace the clipboard, requests and the config folder in tests, and use a temporary home
  folder when you run the program.
- **Try the real program** in a terminal, as far as you can.
- `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` have to pass.

## 6. Report

Tell the user, briefly: what works, how you checked it, what is different and why, which decisions you made, and what is
missing. Never call something finished that you haven't run. Leave the original alone, unless you were asked to replace it.

If you found a difference that looks like a bug of `ink-tui-rs`, tell the user, with the smallest example that shows it. They
can [report it](https://github.com/yusifaliyevpro/ink-tui-rs/issues).
