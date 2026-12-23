# Benchmarks

The same screen in three frameworks: a bordered list of 40 rows with four styled texts each, 100 columns wide.
`ink-tui-rs` and Ink produce exactly the same bytes for it.

|                                     | Ink 8.0.0 | iocraft 0.9.7 | ink-tui-rs |
| ----------------------------------- | --------- | ------------- | ---------- |
| Render to a string                  | 14.9 ms   | 5.7 ms        | 2.5 ms     |
| Update a running app                | 8.5 ms    |               | 1.2 ms     |
| Update, with incremental rendering  | 9.0 ms    |               | 1.3 ms     |
| Program with a box and one text     |           | 1825 KB       | 1277 KB    |
| The same, compressed with gzip      |           | 706 KB        | 549 KB     |

Medians of three runs on Windows 11 with an i7-12700H and Node.js 26. The processor was running at less than half of its
speed, so compare the columns and don't take the times as absolute. Updating isn't measured for iocraft, because it has
no way to wait for a single update.

```bash
cd bench && cargo build --release
target/release/ink_tui && target/release/iocraft
NODE_ENV=production FORCE_COLOR=3 node ink.mjs   # needs oracle/setup.sh
```

## Making an app faster

- **Another memory allocator.** On Windows, creating and removing components takes about half as long with `mimalloc` as
  with the system's allocator. Layout isn't affected. Add the crate and one line to `main.rs`:

  ```rust,ignore
  #[global_allocator]
  static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;
  ```

- **`#[component(memo)]`** for parts of a big screen that rarely change.
- **`Shared<T>` or `Rc<T>`** for long lists in state and props, because every render gets a copy.
- **A small program:** `lto = "fat"`, `codegen-units = 1`, `strip = "symbols"` and `opt-level = "s"` in
  `[profile.release]`. Keep `panic = "unwind"`, or the error screen can't show panics.
