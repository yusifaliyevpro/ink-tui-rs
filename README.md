# ink-tui-rs

[Ink](https://github.com/vadimdemedes/ink) for Rust. Build terminal UIs with components, hooks and flexbox, using the API
you already know from Ink and React.

```rust,no_run
use ink_tui::prelude::*;

#[component]
fn Counter(initial: i32) -> Element {
    let (count, set_count) = use_state(|| initial);

    use_input(move |_input, key| {
        if key.up_arrow {
            set_count.update(|count| count + 1);
        }
    });

    jsx! {
        <Box flexDirection="column" padding={1}>
            <Text color="green" bold>"Count: " {count}</Text>
            if count > 9 { <Text dimColor>"Double digits"</Text> }
        </Box>
    }
}

fn main() -> Result {
    render(jsx! { <Counter initial={0} /> }).wait_until_exit()
}
```

- **All of Ink 8.** `Box`, `Text`, `Static`, `Transform`, every hook, focus, paste, kitty keyboard, screen readers,
  suspending, incremental rendering and the alternate screen.
- **The parts of React that matter in a terminal.** Effects, context, memo, Suspense, transitions, error boundaries and
  strict mode.
- **The same output.** Ink's own test suite is ported ([1,617 of 1,646 tests](docs/parity.md), the rest can't exist in
  Rust), and layout is a port of the same Yoga version.
- **Mistakes are compile errors.** `flexDirection="colum"` asks whether you meant `"column"`.
- **Fast.** About 8 times as fast as Ink for a first render and 14 times for an update, and three times as fast as
  `iocraft` in [our benchmark](docs/benchmarks.md).
- **No `unsafe` code**, no async runtime to choose, and handles that are `Copy`, so closures don't need clones.

## Use it

It isn't published yet. Until then, use it from a folder:

```toml
[dependencies]
ink-tui-rs = { path = "../ink-tui-rs/crates/ink-tui-rs" }
```

The package is called `ink-tui-rs`, and code uses it as `ink_tui`. It needs Rust 1.89 or newer.

## Documentation

- [Moving an Ink app to Rust](docs/migrating-from-ink.md): TypeScript and Rust side by side, with recipes for popular
  npm packages.
- [Differences from Ink](docs/differences.md)
- [Benchmarks](docs/benchmarks.md)
- [Examples](crates/ink-tui-rs/examples): all of Ink's, ported. Run one with `cargo run --example alternate_screen`.

## Platforms

Windows, Linux and macOS. So far it has only been run on Windows. The code for Linux and macOS compiles, but nobody has
tried it.

## Credits

This is a port of [Ink](https://github.com/vadimdemedes/ink) by Vadim Demedes and Sindre Sorhus, and of
[Yoga](https://github.com/facebook/yoga) by Meta. The text handling follows `string-width`, `wrap-ansi`, `slice-ansi`,
`cli-truncate`, `chalk` and `ansi-tokenize`. It isn't affiliated with any of them.

MIT licensed, see [LICENSE](LICENSE).
