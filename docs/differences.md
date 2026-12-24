# Differences from Ink 8

Everything that a component renders is meant to be the same as in Ink, down to the escape sequences. That is tested:
[`parity.md`](parity.md) lists every test of Ink's own suite with its counterpart here. This page lists what is different
on purpose. If you find something that isn't on it, that is a bug.

For how to translate code, see [the migration guide](migrating-from-ink.md).

## How the code looks

- Text in `jsx!` is in quotes, and `if`, `match` and `for` take the place of `&&`, `?:` and `.map()`. There is no spread
  syntax for props.
- Functions and fields are in snake_case. Props inside of `jsx!` keep Ink's names.
- State setters are objects: `set_count.set(1)`, `set_count.update(|count| count + 1)` and `set_count.get()`.
- Hooks with options have a second version: `use_input` and `use_input_with`.
- `key.return` and `key.super` are `key.return_` and `key.super_`.
- `exit(errorOrResult)` is three methods: `exit()`, `exit_with(result)` and `exit_with_error(error)`.
- Values for props that don't exist in TypeScript don't exist here either, but some checks happen when the program runs in
  Ink and when it is compiled here.

## How apps run

- **`wait_until_exit()` runs the app and blocks.** `render()` draws the first frame, but no timer, effect that is due
  later, or key press is handled before you wait. `wait_until_render_flush()` on the instance does the same until
  everything is drawn. Inside of components, `app.wait_until_render_flush().await` is async as in Ink.
- **The standard `println!` isn't intercepted.** Use `ink_tui::println!`, `print!`, `eprintln!` or `eprint!`, or
  `use_stdout().write(…)`.
- **`std::process::exit` leaves the terminal as it is**, for example with a hidden cursor. `ink_tui::exit_process` cleans
  up first. Signals and Ctrl+C are handled as in Ink.
- **`suspend_terminal` takes a normal closure** and the app stands still while it runs. `app.suspend()` returns a guard to
  keep the app running in the meantime.
- **An app belongs to the thread that rendered it.** Handles such as setters can't be sent to other threads. Several
  threads can each have their own app with their own output.

## State and effects

- State, context values and dependencies are compared with `==`, not by identity. A new list with equal items is no
  change. `Shared<T>` brings back comparing by identity.
- State has to be `Clone`, and every render gets a copy.
- Callbacks passed as props always call the newest closure. A child never calls an outdated one.
- Refs are read with `.current()`, which returns a copy, or `.with(…)` and `.update(…)`.
- The values of an unmounted component can stay in memory for a while: they are only dropped once some thousand others
  came after them. That keeps `Copy` handles safe to use from timers that are still running. Close files and stop
  processes in a cleanup function and don't rely on them being dropped.
- `use_animation` uses `Duration` for `interval`, `time` and `delta`.

## Layout

- **Boxes are drawn up to 10,000 cells wide.** When a row has far too little room, Yoga can calculate a width of many
  millions for one of its boxes. Ink runs out of memory drawing the border of it.

## React features

These exist: `useState`, `useReducer`, `useEffect`, `useLayoutEffect`, `useInsertionEffect`, `useEffectEvent`, `useRef`,
`useMemo`, `useCallback`, `useContext`, `useId`, `useTransition`, `useDeferredValue`, `memo`, `Suspense`, `StrictMode`,
fragments, keys, `startTransition`, `flushSync` and concurrent rendering.

These don't:

- Class components. `ErrorBoundary` is built in.
- `use(promise)` and throwing promises. `Resource::read` with `?` does the same.
- `useSyncExternalStore`, `useImperativeHandle`, `useOptimistic`, `useActionState`, `useDebugValue`, `Activity` and
  portals.
- React DevTools, and with them the `DEV` environment variable.
- Warnings for missing or repeated keys.

## Errors

- Components return a `Result` to fail. A panic counts as an error too, except in programs built with
  `panic = "abort"`. There the terminal is put back in order, and the message is printed below the last frame.
- The error screen shows places in Rust files. The part of the source is only shown where the source is available, so
  usually not on other people's computers. It needs debug information; without it only the message is shown.

## Text

- Strings are UTF-8, so half of a surrogate pair can't occur. Input that isn't valid UTF-8 becomes `�`.
- Numbers are shown the way Rust formats them. That is the same as in JavaScript except for very large and very small
  ones, which JavaScript shortens to `1e21`.
