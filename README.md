<p align="center">
  <img src="https://raw.githubusercontent.com/yusifaliyevpro/ink-tui-rs/main/assets/icon.svg" alt="A crab in rainbow colors" width="140">
</p>
<h1 align="center">ink-tui-rs</h1>
<p align="center">
  <strong>Ink for Rust. Same components, same hooks, same output.</strong>
</p>
<p align="center">
  <a href="https://crates.io/crates/ink-tui-rs"><img src="https://img.shields.io/crates/v/ink-tui-rs?color=e0521f" alt="crates.io"></a>
  <a href="https://docs.rs/ink-tui-rs"><img src="https://img.shields.io/docsrs/ink-tui-rs" alt="docs.rs"></a>
  <a href="https://github.com/yusifaliyevpro/ink-tui-rs/actions/workflows/ci.yml"><img src="https://github.com/yusifaliyevpro/ink-tui-rs/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
</p>

[Ink](https://github.com/vadimdemedes/ink) lets you build command line apps with React. This is a complete port of Ink 8
to Rust, made for people who already have an Ink app: it starts at once, needs little memory, and ships as one file
without Node.js.

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/yusifaliyevpro/ink-tui-rs/main/assets/app-dark.svg">
  <img src="https://raw.githubusercontent.com/yusifaliyevpro/ink-tui-rs/main/assets/app-light.svg" alt="ripen moved from Ink to ink-tui-rs: first screen in 62 instead of 250 ms, key presses in 2 instead of 16 ms, 14 instead of 113 MB of memory">
</picture>
</p>

## You know this already

<table>
<tr><th>Ink, TypeScript</th><th>ink-tui-rs, Rust</th></tr>
<tr>
<td valign="top">

```tsx
import {useState} from 'react';
import {
  render, Box, Text, useInput,
} from 'ink';

const Counter = ({initial}: Props) => {
  const [count, setCount] =
    useState(initial);

  useInput((_input, key) => {
    if (key.upArrow) {
      setCount(n => n + 1);
    }
  });

  return (
    <Box padding={1} gap={2}>
      <Text color="green" bold>
        Count: {count}
      </Text>
      {count > 9 && (
        <Text>Wow</Text>
      )}
    </Box>
  );
};

render(<Counter initial={0} />);
```

</td>
<td valign="top">

```rust,no_run
use ink_tui::prelude::*;

#[component]
fn Counter(initial: i32) -> Element {
    let (count, set_count) =
        use_state(|| initial);

    use_input(move |_input, key| {
        if key.up_arrow {
            set_count.update(|n| n + 1);
        }
    });

    jsx! {
        <Box padding={1} gap={2}>
            <Text color="green" bold>
                "Count: " {count}
            </Text>
            if count > 9 {
                <Text>"Wow"</Text>
            }
        </Box>
    }
}

fn main() -> Result {
    render(jsx! {
        <Counter initial={0} />
    })
    .wait_until_exit()
}
```

</td>
</tr>
</table>

- **[Moving an Ink app to Rust](https://github.com/yusifaliyevpro/ink-tui-rs/blob/main/docs/migrating-from-ink.md)** shows everything side by side: state, effects, async
  work, context, testing, and recipes for popular npm packages.
- **Mistakes are compile errors.** `flexDirection="colum"` asks whether you meant `"column"`.
- **Closures just work, mostly.** Setters, refs and callbacks are `Copy`, so handlers and effects rarely need clones.

## Let an AI agent do it

Give this to your coding agent, in the folder of your Ink app:

```text
Port this Ink app to Rust with ink-tui-rs, a port of Ink with the same components and hooks.

First read this guide and follow it step by step:
https://raw.githubusercontent.com/yusifaliyevpro/ink-tui-rs/main/docs/porting-with-an-agent.md

- Put the Rust version into a new folder. Don't change the original.
- Same screens, keys, texts, options and files. Don't add or leave out anything.
- Make a list of all features and npm packages first, and ask me about packages without a good equivalent.
- Port one screen at a time, with tests, and compare it with the original.
- Tell me at the end what you checked, what is different, and what is missing.
```

The [guide](https://github.com/yusifaliyevpro/ink-tui-rs/blob/main/docs/porting-with-an-agent.md) tells it how to take stock of the app, what replaces which npm package,
and how to prove that the result is the same.

## Start

```sh
cargo add ink-tui-rs
```

```rust,no_run
use ink_tui::prelude::*;

fn main() -> Result {
    render(jsx! { <Text color="green">"Hello from Rust"</Text> }).wait_until_exit()
}
```

<p>
  <img src="https://raw.githubusercontent.com/yusifaliyevpro/ink-tui-rs/main/assets/demo.svg" alt="A project generator with a menu, spinners and progress bars">
</p>

That is [`examples/showcase.rs`](https://github.com/yusifaliyevpro/ink-tui-rs/blob/main/crates/ink-tui-rs/examples/showcase.rs). All of
[Ink's examples](https://github.com/yusifaliyevpro/ink-tui-rs/blob/main/crates/ink-tui-rs/examples) are ported, too:

```sh
git clone https://github.com/yusifaliyevpro/ink-tui-rs && cd ink-tui-rs
cargo run --example showcase
```

## Everything from Ink 8

`Box`, `Text`, `Static`, `Transform` and every hook. Focus, paste, the kitty keyboard protocol, screen readers, suspending,
incremental rendering and the alternate screen. And the parts of React that matter in a terminal: effects, context, memo,
Suspense, transitions, error boundaries and strict mode.

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/yusifaliyevpro/ink-tui-rs/main/assets/tests-dark.svg">
  <img src="https://raw.githubusercontent.com/yusifaliyevpro/ink-tui-rs/main/assets/tests-light.svg" alt="1,617 of Ink's 1,646 tests pass in Rust">
</picture>
</p>

What you see is the same down to the byte. Layouts come from [`yoga-layout-rs`](https://github.com/yusifaliyevpro/yoga-layout-rs),
a port of the engine that Ink uses. Text is compared with Ink's npm packages, with thousands of random strings in every CI
run. The tests run on Linux, macOS and Windows. [Every test of Ink](https://github.com/yusifaliyevpro/ink-tui-rs/blob/main/docs/parity.md) is listed with its counterpart here.

## Fast

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/yusifaliyevpro/ink-tui-rs/main/assets/library-dark.svg">
  <img src="https://raw.githubusercontent.com/yusifaliyevpro/ink-tui-rs/main/assets/library-light.svg" alt="Drawing a list with 40 rows: Ink 6.8 ms, iocraft 2.4 ms, ink-tui-rs 0.61 ms. Updating it: Ink 3.8 ms, ink-tui-rs 0.19 ms">
</picture>
</p>

A program with a box and a text is 1.3 MB. [How this is measured](https://github.com/yusifaliyevpro/ink-tui-rs/blob/main/docs/benchmarks.md), and how to make your app faster.

## What is different

- **npm packages for Ink don't work here.** Common ones like `ink-text-input` and `ink-spinner` are
  [short recipes](https://github.com/yusifaliyevpro/ink-tui-rs/blob/main/docs/migrating-from-ink.md#recipes-for-popular-packages).
- **A program per platform.** It doesn't need Node.js, but you have to build it for each system.
- **Rust takes longer to compile** than a bundler needs, and handing data to closures takes some getting used to.
- `wait_until_exit()` runs the app and blocks, and `println!` has to be the one from `ink_tui` while the app runs.
- React DevTools, class components and `react-reconciler` don't exist here.

[The complete list](https://github.com/yusifaliyevpro/ink-tui-rs/blob/main/docs/differences.md) is short.

Would you rather have a framework that was designed for Rust? Have a look at [`ratatui`](https://ratatui.rs) and
[`iocraft`](https://crates.io/crates/iocraft).

## Rewritten by AI

Most of this was rewritten from TypeScript by Claude Opus 5.6, in its High and Extra High modes, and directed by me. That is
why so much here is about proof: Ink's own tests, comparisons with the real Ink, Yoga and npm packages, and no `unsafe`
code. They check the result, whoever wrote it.

## Thanks

To Vadim Demedes, Sindre Sorhus and everyone who made [Ink](https://github.com/vadimdemedes/ink), and to Meta for
[Yoga](https://github.com/facebook/yoga). This project isn't affiliated with them.

[MIT](https://github.com/yusifaliyevpro/ink-tui-rs/blob/main/LICENSE), like Ink.
