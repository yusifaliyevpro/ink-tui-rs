# Moving an Ink app to Rust

This guide shows Ink code in TypeScript and the same thing with `ink-tui-rs`. You should know Ink. Rust basics help
too, and the places where Rust usually gets in the way are explained.

Components, props, hooks and layout work the way you know them, so most of a port is translating line by line. The
Rust examples on this page are complete and are compiled as part of the crate's tests.

- [Set up](#set-up)
- [At a glance](#at-a-glance)
- [JSX](#jsx)
- [Components and props](#components-and-props)
- [State](#state)
- [Refs, memo and reducers](#refs-memo-and-reducers)
- [Effects and timers](#effects-and-timers)
- [Async work](#async-work)
- [Suspense](#suspense)
- [Keyboard input](#keyboard-input)
- [Context](#context)
- [Printing and `<Static>`](#printing-and-static)
- [Starting and ending the app](#starting-and-ending-the-app)
- [Errors](#errors)
- [Testing](#testing)
- [Recipes for popular packages](#recipes-for-popular-packages)
- [When the compiler complains](#when-the-compiler-complains)

Ink's own examples are ported too, with the same names: compare
[`examples/`](../crates/ink-tui-rs/examples) with [Ink's](https://github.com/vadimdemedes/ink/tree/v8.0.0/examples).
[`differences.md`](differences.md) lists everything that isn't the same.

## Set up

```toml
[dependencies]
ink-tui-rs = "0.1"
```

The package is called `ink-tui-rs`, and code uses it as `ink_tui`.

```tsx
import React, {useState} from 'react';
import {render, Box, Text, useInput} from 'ink';

const Counter = ({initial}: {initial: number}) => {
  const [count, setCount] = useState(initial);

  useInput((input, key) => {
    if (key.upArrow) {
      setCount(count => count + 1);
    }
  });

  return (
    <Box flexDirection="column" padding={1}>
      <Text color="green" bold>Count: {count}</Text>
      {count > 9 && <Text dimColor>Double digits</Text>}
    </Box>
  );
};

render(<Counter initial={0} />);
```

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

`wait_until_exit` is what runs the app. Node has an event loop that keeps going after the last line of a file. Rust
doesn't, so an app only reacts to anything while you wait for it.

## At a glance

| Ink | ink-tui-rs |
| --- | --- |
| `const App = () => {…}` | `#[component] fn App() -> Element {…}` |
| `<Text>Hello {name}</Text>` | `<Text>"Hello " {name}</Text>` |
| `{ok && <A />}`, `{ok ? <A /> : <B />}` | `if ok { <A /> } else { <B /> }` |
| `{items.map(item => <A key={item} />)}` | `for item in items { <A key={item} /> }` |
| `const [x, setX] = useState(0)` | `let (x, set_x) = use_state(\|\| 0);` |
| `setX(1)`, `setX(x => x + 1)` | `set_x.set(1)`, `set_x.update(\|x\| x + 1)` |
| `useEffect(() => {…}, [a, b])` | `use_effect(move \|\| {…}, (a, b))` |
| `useEffect(() => {…})` | `use_effect(move \|\| {…}, EveryRender)` |
| `const ref = useRef(0)`, `ref.current` | `let r = use_ref(0);`, `r.current()`, `r.set(1)` |
| `useMemo(() => f(a), [a])` | `use_memo(move \|\| f(a), a)` |
| `useInput((input, key) => {…}, {isActive})` | `use_input_with(move \|input, key\| {…}, InputOptions { is_active })` |
| `key.return` | `key.return_`, because `return` is a keyword |
| `const {exit} = useApp()`, `exit()` | `let app = use_app();`, `app.exit()` |
| `exit(new Error('x'))`, `exit(value)` | `app.exit_with_error(Error::new("x"))`, `app.exit_with(value)` |
| `render(<App />, {maxFps: 60})` | `render_with(jsx! { <App /> }, RenderOptions { max_fps: 60, ..Default::default() })` |
| `await waitUntilExit()` | `app.wait_until_exit()?` |
| `console.log('x')` | `ink_tui::println!("x")` |
| `setTimeout(f, 100)`, `clearTimeout(t)` | `let t = set_timeout(f, Duration::from_millis(100));`, `t.clear()` |
| `renderToString(<App />)` | `render_to_string(jsx! { <App /> }, 80)?` |

Props keep Ink's names inside of `jsx!`: `flexDirection`, `borderStyle`, `aria-label`. Everything in plain Rust code is
`snake_case`.

## JSX

```tsx
const List = ({items, selected}: {items: string[]; selected?: string}) => (
  <Box flexDirection="column" borderStyle="round" paddingX={1}>
    {items.length === 0 ? (
      <Text dimColor>Nothing here</Text>
    ) : (
      items.map(item => {
        const isSelected = item === selected;
        return (
          <Text key={item} color={isSelected ? 'blue' : undefined}>
            {isSelected ? '> ' : '  '}
            {item}
          </Text>
        );
      })
    )}
  </Box>
);
```

```rust
use ink_tui::prelude::*;

#[component]
fn List(items: Vec<String>, selected: Option<String>) -> Element {
    jsx! {
        <Box flexDirection="column" borderStyle="round" paddingX={1}>
            if items.is_empty() {
                <Text dimColor>"Nothing here"</Text>
            } else {
                for item in items {
                    let is_selected = Some(&item) == selected.as_ref();
                    <Text key={&item} color={is_selected.then_some("blue")}>
                        {if is_selected { "> " } else { "  " }}
                        {item}
                    </Text>
                }
            }
        </Box>
    }
}

let items = vec!["one".to_string(), "two".to_string()];
let output = render_to_string(jsx! { <List items={items} selected={"two".to_string()} /> }, 20).unwrap();
assert!(output.contains("> two"));
```

What is different:

- **Text is in quotes.** `<Text>Hello</Text>` becomes `<Text>"Hello"</Text>`. Spaces only count inside of quotes, so
  `{' '}` becomes `" "`.
- **`if`, `match` and `for` are part of the syntax.** They can start with `let` lines, as above. `if let` works too. If
  you write `{ok && <Text />}` out of habit, the error tells you what to use.
- **Nothing is nothing:** `None`, `false`, `true` and `()` don't render, as in React. `Option`, `Vec` and iterators' results
  collected into a `Vec` do.
- **Optional props take an `Option`.** `color={cond.then_some("blue")}` is `color={cond ? 'blue' : undefined}`.
- **Fragments and `key`** work as usual: `<>…</>`, `<Fragment key={id}>…</Fragment>`.
- **There is no `{...props}`.** Pass the props one by one.

Typos in built-in props are compile errors with a suggestion. `flexDirection="colum"` says: did you mean `"column"`?

You don't have to use the macro. Every component is also a builder, and both can be mixed:

```rust
use ink_tui::prelude::*;
use ink_tui::style::FlexDirection;

let element = ink_tui::Box::new()
    .flex_direction(FlexDirection::Column)
    .padding(1)
    .child(Text::new().bold(true).child("Hello"));
ink_tui::testing::set_color_level(ink_tui::ColorLevel::None);
assert_eq!(render_to_string(element, 10).unwrap(), "\n Hello\n");
```

`Box` isn't in the prelude, because then `Box<dyn Error>` and `Box::new(value)` would stop working in the same file.
`jsx!` finds Ink's `<Box>` anyway.

## Components and props

```tsx
type Props = {
  readonly label: string;
  readonly count?: number;
  readonly color?: string;
  readonly isActive?: boolean;
  readonly onSelect?: (label: string) => void;
  readonly children?: React.ReactNode;
};

function Item({label, count = 1, color, isActive, onSelect, children}: Props) {
  useInput((_, key) => {
    if (key.return) {
      onSelect?.(label);
    }
  });

  return (
    <Box>
      <Text color={color} bold={isActive}>{label} × {count}</Text>
      {children}
    </Box>
  );
}

<Item label="Tests" isActive onSelect={label => console.log(label)}>
  <Text> done</Text>
</Item>;
```

```rust
use ink_tui::prelude::*;

#[component]
fn Item(
    label: String,
    #[prop(default = 1)] count: usize,
    color: Option<Color>,
    is_active: bool,
    on_select: Option<Callback<fn(String)>>,
    children: Children,
) -> Element {
    let name = label.clone();
    use_input(move |_, key| {
        if let (true, Some(on_select)) = (key.return_, on_select) {
            on_select.call(name.clone());
        }
    });

    jsx! {
        <Box>
            <Text color={color} bold={is_active}>{label} " × " {count}</Text>
            {children}
        </Box>
    }
}

let element = jsx! {
    <Item label="Tests" isActive onSelect={|label| ink_tui::println!("{label}")}>
        <Text>" done"</Text>
    </Item>
};
ink_tui::testing::set_color_level(ink_tui::ColorLevel::None);
assert_eq!(render_to_string(element, 40).unwrap(), "Tests × 1 done");
```

- Parameters are the props. They are passed in camelCase: `is_active` is `isActive`.
- `Option<T>`, `bool` and `children` can be left out. For other defaults use `#[prop(default)]` or
  `#[prop(default = value)]`. Leaving out any other prop is a compile error.
- `String` props also take `"text"`.
- Functions are `Callback<fn(String)>`. They are `Copy`, and always call the newest closure they were given, so you
  don't need `useCallback` for them.
- Props are owned values, not references. Use `Rc<T>` for something big that you don't want to copy on every render.
- `#[component(memo)]` is `React.memo`.

A custom hook is a function that calls hooks:

```rust
use std::time::Duration;
use ink_tui::prelude::*;

fn use_seconds() -> u32 {
    let (seconds, set_seconds) = use_state(|| 0);
    use_effect(
        move || {
            let timer = set_interval(move || set_seconds.update(|n| n + 1), Duration::from_secs(1));
            move || timer.clear()
        },
        (),
    );
    seconds
}

#[component]
fn Clock() -> Element {
    jsx! { <Text>{use_seconds()} "s"</Text> }
}

let app = ink_tui::testing::render(jsx! { <Clock /> });
ink_tui::testing::advance(Duration::from_secs(3));
assert_eq!(app.last_frame(), "3s");
```

## State

```tsx
const [name, setName] = useState('');
const [todos, setTodos] = useState<Todo[]>([]);

setName('Ada');
setTodos(todos => [...todos, {title: name, done: false}]);
setTodos(todos => todos.map((todo, i) => (i === index ? {...todo, done: true} : todo)));
```

```rust
use ink_tui::prelude::*;

#[derive(Clone, PartialEq)]
struct Todo {
    title: String,
    done: bool,
}

#[component]
fn Todos() -> Element {
    let (name, set_name) = use_state(String::new);
    let (todos, set_todos) = use_state(Vec::<Todo>::new);

    use_effect(move || set_name.set("Ada".to_string()), ());

    let title = name.clone();
    use_input(move |input, _| match input {
        "a" => {
            let title = title.clone();
            set_todos.update(move |mut todos| {
                todos.push(Todo { title: title.clone(), done: false });
                todos
            });
        }
        "d" => set_todos.update(|mut todos| {
            if let Some(todo) = todos.last_mut() {
                todo.done = true;
            }
            todos
        }),
        _ => {}
    });

    jsx! {
        <Box flexDirection="column">
            for (index, todo) in todos.iter().enumerate() {
                <Text key={index} strikethrough={todo.done}>{&todo.title}</Text>
            }
        </Box>
    }
}

let app = ink_tui::testing::render(jsx! { <Todos /> });
app.stdin.write("a");
assert_eq!(app.last_frame(), "Ada");
```

- `use_state` takes a function for the first value: `use_state(|| 0)`, `use_state(String::new)`.
- `update` gets its own copy of the value, so you can change it and return it. No spreading needed.
- State needs `Clone` and `PartialEq`, which `#[derive(Clone, PartialEq)]` adds. Setting an equal value doesn't render
  again. React compares objects by identity, but here a new `Vec` with the same content counts as equal.
- You get a copy of the state on each render. Put large values in an `Rc` to make that free.
- Setters are `Copy`. You can use them in as many closures as you like, without cloning anything.
- A closure sees the state of the render it was created in, exactly like in React. When a timer or task needs the latest
  value, call `set_name.get()`.

## Refs, memo and reducers

```tsx
const attempts = useRef(0);
attempts.current += 1;

const sorted = useMemo(() => [...items].sort(), [items]);

const [state, dispatch] = useReducer(reducer, {count: 0});
dispatch({type: 'add', amount: 2});
```

```rust
use ink_tui::prelude::*;

#[derive(Clone)]
enum Action {
    Add(i32),
    Reset,
}

fn reducer(count: i32, action: Action) -> i32 {
    match action {
        Action::Add(amount) => count + amount,
        Action::Reset => 0,
    }
}

#[component]
fn Example(items: Vec<String>) -> Element {
    let attempts = use_ref(0);
    let source = items.clone();
    let sorted = use_memo(
        move || {
            let mut sorted = source;
            sorted.sort();
            sorted
        },
        items,
    );
    let (count, dispatch) = use_reducer(reducer, || 0);

    use_input(move |input, _| {
        attempts.update(|attempts| *attempts += 1);
        dispatch.dispatch(if input == "r" { Action::Reset } else { Action::Add(2) });
    });

    jsx! { <Text>{sorted.join(",")} " " {count} " " {attempts.current()}</Text> }
}

let items = vec!["b".to_string(), "a".to_string()];
let app = ink_tui::testing::render(jsx! { <Example items={items} /> });
app.stdin.write("x");
assert_eq!(app.last_frame(), "a,b 2 1");
```

`use_ref` also works for values that aren't `Clone`, such as a running `Child` process: use `r.with(|value| …)` and
`r.update(|value| …)`. For `ref={…}` on a `<Box>`, start with `use_ref(None)` and pass the ref to `use_box_metrics` or
`measure_element`.

## Effects and timers

```tsx
useEffect(() => {
  const timer = setInterval(() => {
    setFrame(frame => frame + 1);
  }, 80);

  return () => {
    clearInterval(timer);
  };
}, []);

useEffect(() => {
  onChange(value);
}, [value]);
```

```rust
use std::time::Duration;
use ink_tui::prelude::*;

#[component]
fn Example(value: i32, on_change: Callback<fn(i32)>) -> Element {
    let (frame, set_frame) = use_state(|| 0);

    use_effect(
        move || {
            let timer = set_interval(move || set_frame.update(|frame| frame + 1), Duration::from_millis(80));
            move || timer.clear()
        },
        (),
    );

    use_effect(move || on_change.call(value), value);

    jsx! { <Text>{frame}</Text> }
}

let app = ink_tui::testing::render(jsx! { <Example value={1} onChange={|_| {}} /> });
ink_tui::testing::advance(Duration::from_millis(170));
assert_eq!(app.last_frame(), "2");
```

- Dependencies are `()` for `[]`, a single value, or a tuple. `EveryRender` stands for leaving them out.
- They are compared with `==`.
- Return a closure to clean up, or nothing. If there is only sometimes something to clean up, return an `Option`.
- Effects can use `?` when they return a `Result`. An error is handled like one from a component.
- For spinners and other animations, `use_animation` is simpler than a timer.

## Async work

```tsx
useEffect(() => {
  let isCancelled = false;

  (async () => {
    const text = await readFile('package.json', 'utf8');
    await delay(100);
    if (!isCancelled) {
      setText(text);
    }
  })();

  return () => {
    isCancelled = true;
  };
}, []);
```

```rust
use std::fs;
use std::time::Duration;
use ink_tui::prelude::*;

#[component]
fn Package() -> Element {
    let (text, set_text) = use_state(|| "Loading...".to_string());

    use_effect(
        move || {
            spawn(async move {
                let text = spawn_blocking(|| fs::read_to_string("Cargo.toml").unwrap_or_default()).await;
                sleep(Duration::from_millis(100)).await;
                set_text.set(text.lines().next().unwrap_or_default().to_string());
            });
        },
        (),
    );

    jsx! { <Text>{text}</Text> }
}

let app = ink_tui::testing::render(jsx! { <Package /> });
assert_eq!(app.last_frame(), "Loading...");
app.wait_until_exit().unwrap();
assert_eq!(app.last_frame(), "[package]");
```

- `spawn` runs a future on the UI thread, so setters and all other handles work in it.
- `spawn_blocking` moves blocking work (files, processes, HTTP with `ureq`) to another thread and gives you the result.
  The closure can't use setters, because it isn't on the UI thread.
- To report progress from another thread, create a sender with `channel(move |value| set_progress.set(value))` and move it
  into the thread. [`examples/subprocess_output.rs`](../crates/ink-tui-rs/examples/subprocess_output.rs) shows the output
  of a command that way.
- Setting state after the component is gone does nothing. The `isCancelled` pattern is only needed when a component stays
  and starts new work, as in a search while typing, where an old answer could replace a newer one. For that, leave out
  the `;` after `spawn(…)`: the effect then returns the task, and it is cancelled before the effect runs again.
  `spawn(…).cancel()` works anywhere else.
- `Promise.all`: start all of them first, then `await` one after the other. The work runs at the same time.
- There is no runtime to choose. Libraries that need Tokio work too: keep a `tokio::runtime::Handle` around, start work
  with `handle.spawn(…)`, and `await` the returned `JoinHandle` inside of `spawn`.

## Suspense

```tsx
const Message = ({promise}: {promise: Promise<string>}) => <Text>{use(promise)}</Text>;

<Suspense fallback={<Text>Loading...</Text>}>
  <Message promise={fetchMessage()} />
</Suspense>;
```

```rust
use std::time::Duration;
use ink_tui::prelude::*;

#[component]
fn Message(message: Resource<String>) -> Result<Element> {
    let message = message.read()?;
    Ok(jsx! { <Text>{message}</Text> })
}

let message = Resource::new(async {
    sleep(Duration::from_millis(500)).await;
    "Hello".to_string()
});
let app = ink_tui::testing::render(jsx! {
    <Suspense fallback={<Text>"Loading..."</Text>}>
        <Message message={message} />
    </Suspense>
});
assert_eq!(app.last_frame(), "Loading...");
ink_tui::testing::advance(Duration::from_millis(500));
assert_eq!(app.last_frame(), "Hello");
```

A `Resource` takes the place of a promise, and `?` the place of throwing it. Create it outside of the component that
reads it, for example with `use_memo` in its parent. The same is true for promises in React.

`use_transition`, `start_transition` and `use_deferred_value` exist too, with
`RenderOptions { concurrent: true, .. }`.

## Keyboard input

```tsx
useInput((input, key) => {
  if (input === 'q' || key.escape) {
    exit();
  } else if (key.ctrl && input === 's') {
    save();
  }
}, {isActive: isFocused});

usePaste(text => setValue(text));

const {isFocused} = useFocus({autoFocus: true});
```

```rust
use ink_tui::prelude::*;

#[component]
fn Editor() -> Element {
    let app = use_app();
    let (value, set_value) = use_state(String::new);
    let is_focused = use_focus_with(FocusOptions { auto_focus: true, ..Default::default() }).is_focused;

    use_input_with(
        move |input, key| {
            if input == "q" || key.escape {
                app.exit();
            } else if key.ctrl && input == "s" {
                set_value.set("saved".to_string());
            }
        },
        InputOptions { is_active: is_focused },
    );
    use_paste(move |text| set_value.set(text.to_string()));

    jsx! { <Text>{value}</Text> }
}

let app = ink_tui::testing::render(jsx! { <Editor /> });
app.stdin.write("\x13");
assert_eq!(app.last_frame(), "saved");
```

`key` has the same fields as in Ink, in snake_case. Two of them would be Rust keywords: `key.return_` and `key.super_`.

`use_focus_manager`, `use_cursor`, `use_window_size`, `use_stdin`, `use_stdout`, `use_stderr`, `use_box_metrics` and
`use_is_screen_reader_enabled` are all there.

## Context

```tsx
const ThemeContext = createContext('light');

const Title = () => {
  const theme = useContext(ThemeContext);
  return <Text>{theme}</Text>;
};

<ThemeContext.Provider value="dark">
  <Title />
</ThemeContext.Provider>;
```

```rust
use ink_tui::prelude::*;

static THEME: Context<&str> = create_context(|| "light");

#[component]
fn Title() -> Element {
    let theme = use_context(&THEME);
    jsx! { <Text>{theme}</Text> }
}

let element = jsx! {
    <THEME value="dark">
        <Title />
    </THEME>
};
assert_eq!(render_to_string(element, 80).unwrap(), "dark");
```

## Printing and `<Static>`

```tsx
console.log('Building...');

<Static items={finished}>
  {task => <Text key={task.id} color="green">✔ {task.name}</Text>}
</Static>;
```

```rust
use ink_tui::prelude::*;
use ink_tui::println;

#[derive(Clone)]
struct Task {
    id: u32,
    name: String,
}

#[component]
fn Tasks(finished: Vec<Task>) -> Element {
    use_effect(|| println!("Building..."), ());
    jsx! {
        <Static items={finished}>
            {|task: Task, _index| jsx! { <Text key={task.id} color="green">"✔ " {task.name}</Text> }}
        </Static>
    }
}

let finished = vec![Task { id: 1, name: "lint".to_string() }];
ink_tui::testing::set_color_level(ink_tui::ColorLevel::None);
assert_eq!(render_to_string(jsx! { <Tasks finished={finished} /> }, 80).unwrap(), "✔ lint");
```

Ink catches `console.log`. In Rust nobody can catch the standard `println!`, so its output would end up in the middle of
your app. Add `use ink_tui::println;` and the same line prints above it. When no app is running, it behaves like the
standard one.

## Starting and ending the app

```tsx
const app = render(<App />, {alternateScreen: true, exitOnCtrlC: false});

try {
  const result = await app.waitUntilExit();
  console.log(result);
} catch (error) {
  console.error(error);
  process.exit(1);
}
```

```rust,no_run
use ink_tui::prelude::*;

#[component]
fn App() -> Element {
    let app = use_app();
    use_input(move |input, _| {
        if input == "y" {
            app.exit_with(true);
        }
    });
    jsx! { <Text>"Press y"</Text> }
}

fn main() -> Result {
    let options = RenderOptions { alternate_screen: true, exit_on_ctrl_c: false, ..Default::default() };
    let app = render_with(jsx! { <App /> }, options);
    let result: Option<bool> = app.wait_for_result()?;
    println!("{result:?}");
    Ok(())
}
```

- `wait_until_exit()` returns `Ok(())` or the error the app ended with. `wait_for_result::<T>()` also gives you what was
  passed to `exit_with`.
- As in Node, the app also ends when nothing is left to do: no timers, no spawned futures, nobody waiting for input.
- `std::process::exit` ends the process at once and leaves the terminal as it is. Inside of an app, use
  `app.exit()` or `ink_tui::exit_process(code)`, which cleans up first.
- `useApp().suspendTerminal(async () => {…})` is `app.suspend_terminal(|| Command::new("vim").status())`.
- Where Ink code passes `unmount` of the returned instance into the app, call `use_app().exit()` inside of the app instead.
  `app.exit_with_error(error)` ends it with an error, for example from an input handler, which can't return one.

## Errors

```tsx
const Config = () => {
  const text = readFileSync('config.json', 'utf8'); // Throws
  return <Text>{text}</Text>;
};
```

```rust
use ink_tui::prelude::*;

#[component]
fn Config() -> Result<Element> {
    let text = std::fs::read_to_string("no-such-config.json")?;
    Ok(jsx! { <Text>{text}</Text> })
}

let element = jsx! {
    <ErrorBoundary fallback={|error: Error| jsx! { <Text color="red">"Failed: " {error.to_string()}</Text> }}>
        <Config />
    </ErrorBoundary>
};
assert!(render_to_string(element, 80).unwrap().contains("Failed:"));
```

A component that can fail returns `Result<Element>` and uses `?` with any error type. Without a boundary the app ends,
shows Ink's error screen with the place in your code, and `wait_until_exit` returns the error. A `panic!` is handled the
same way, as long as the program isn't built with `panic = "abort"`.

`ErrorBoundary` is built in, since there are no class components to write your own.

## Testing

`ink_tui::testing` does what `ink-testing-library` does, and controls the clock as well.

```tsx
import {render} from 'ink-testing-library';

const {lastFrame, stdin} = render(<Counter initial={0} />);
stdin.write('\u001B[A');
await delay(100);
expect(lastFrame()).toContain('Count: 1');
```

```rust
use std::time::Duration;
use ink_tui::prelude::*;
use ink_tui::testing;

#[component]
fn Counter(initial: i32) -> Element {
    let (count, set_count) = use_state(|| initial);
    use_input(move |_, key| {
        if key.up_arrow {
            set_timeout(move || set_count.update(|count| count + 1), Duration::from_secs(60));
        }
    });
    jsx! { <Text>"Count: " {count}</Text> }
}

let app = testing::render(jsx! { <Counter initial={0} /> });
app.stdin.write("\x1b[A");
testing::advance(Duration::from_secs(60)); // Takes no time.
assert_eq!(app.last_frame(), "Count: 1");
```

Time stands still until a test moves it, so there is nothing to wait for and tests don't depend on how fast the computer
is. For components without input or effects, `render_to_string` is enough.

Colors depend on the environment, for example on `FORCE_COLOR`. `testing::set_color_level` makes them the same everywhere.

`testing::render` ignores Ctrl+C, unlike `render`. To test that, use `testing::render_with` and
`RenderOptions { exit_on_ctrl_c: true, debug: true, ..Default::default() }`.

## Recipes for popular packages

There are no Rust versions of the npm component packages, but the common ones are short.

### Text input

In place of `ink-text-input`, with the same props except for `highlightPastedText`. It handles emoji and other characters
that consist of several code points, with the `unicode-segmentation` crate. It also does a few things that the original
doesn't: Home and End move the cursor, Delete removes the character after the cursor instead of the one before it, and
Ctrl or Alt with a letter doesn't type the letter. Change `use_input_with` if your app needs exactly the old keys.

```rust
use ink_tui::prelude::*;
use unicode_segmentation::UnicodeSegmentation;

#[component]
fn TextInput(
    value: String,
    on_change: Callback<fn(String)>,
    on_submit: Option<Callback<fn(String)>>,
    placeholder: Option<String>,
    mask: Option<String>,
    #[prop(default = true)] focus: bool,
    #[prop(default = true)] show_cursor: bool,
) -> Element {
    // Counted from the end, so that it stays there while typing.
    let (from_end, set_from_end) = use_state(|| 0);
    let characters: Vec<String> = value.graphemes(true).map(str::to_string).collect();
    let cursor = characters.len().saturating_sub(from_end);

    let text = characters.clone();
    use_input_with(
        move |input, key| {
            let change = |before: usize, inserted: &str, after: usize| {
                on_change.call(text[..before].concat() + inserted + &text[after..].concat());
            };
            if key.return_ {
                if let Some(on_submit) = on_submit {
                    on_submit.call(text.concat());
                }
            } else if key.left_arrow {
                set_from_end.set((from_end + 1).min(text.len()));
            } else if key.right_arrow {
                set_from_end.set(from_end.saturating_sub(1));
            } else if key.home {
                set_from_end.set(text.len());
            } else if key.end {
                set_from_end.set(0);
            } else if key.backspace {
                if cursor > 0 {
                    change(cursor - 1, "", cursor);
                }
            } else if key.delete {
                if cursor < text.len() {
                    set_from_end.set(from_end - 1);
                    change(cursor, "", cursor + 1);
                }
            } else if !input.is_empty() && !key.ctrl && !key.meta && !key.tab && !key.escape {
                change(cursor, input, cursor);
            }
        },
        InputOptions { is_active: focus },
    );

    let is_empty = characters.is_empty();
    let shown: Vec<String> = if is_empty {
        placeholder.unwrap_or_default().graphemes(true).map(str::to_string).collect()
    } else {
        characters.into_iter().map(|character| mask.clone().unwrap_or(character)).collect()
    };
    let has_cursor = focus && show_cursor;
    let color = is_empty.then_some("gray");
    jsx! {
        <Text>
            <Text color={color}>{shown[..cursor].concat()}</Text>
            if has_cursor { <Text inverse>{shown.get(cursor).map_or(" ", |character| character)}</Text> }
            <Text color={color}>{shown[(cursor + usize::from(has_cursor)).min(shown.len())..].concat()}</Text>
        </Text>
    }
}

#[component]
fn Form() -> Element {
    let (query, set_query) = use_state(String::new);
    let (sent, set_sent) = use_state(String::new);
    jsx! {
        <Box flexDirection="column">
            <TextInput
                value={query}
                placeholder="Search"
                onChange={move |value| set_query.set(value)}
                onSubmit={move |value| set_sent.set(value)}
            />
            <Text>"Sent: " {sent}</Text>
        </Box>
    }
}

ink_tui::testing::set_color_level(ink_tui::ColorLevel::None);
let app = ink_tui::testing::render(jsx! { <Form /> });
app.stdin.write("helo👩‍💻");
app.stdin.write("\x7f"); // Backspace
app.stdin.write("\x1b[D"); // Left
app.stdin.write("l");
app.stdin.write("\r");
assert_eq!(app.last_frame(), "hello\nSent: hello");
```

### Spinner

In place of `ink-spinner`.

```rust
use std::time::Duration;
use ink_tui::prelude::*;

#[component]
fn Spinner() -> Element {
    const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
    let options = AnimationOptions { interval: Duration::from_millis(80), ..Default::default() };
    let frame = use_animation_with(options).frame;
    jsx! { <Text>{FRAMES[frame % FRAMES.len()]}</Text> }
}

let app = ink_tui::testing::render(jsx! { <Spinner /> });
ink_tui::testing::advance(Duration::from_millis(160));
assert_eq!(app.last_frame(), "⠹");
```

### Everything else

| npm | Rust |
| --- | --- |
| `ink-select-input` | [`examples/select_input.rs`](../crates/ink-tui-rs/examples/select_input.rs) |
| `ink-testing-library` | `ink_tui::testing` |
| `chalk` inside of `<Transform>` | `<Text>` props, or crates like `owo-colors` |
| `string-width`, `strip-ansi`, `wrap-ansi`, `slice-ansi`, `cli-truncate` | `ink_tui::ansi` |
| `react-router` | a context, see [`examples/router.rs`](../crates/ink-tui-rs/examples/router.rs) |
| `meow`, `commander` | `clap`. It rejects options it doesn't know, which `meow` accepts |
| `execa` | `std::process::Command` in `spawn_blocking` |
| `got`, `fetch` | `ureq` in `spawn_blocking`, or `reqwest` with Tokio |
| `Intl.Segmenter` | `unicode-segmentation` |

## When the compiler complains

**closure may outlive the current function, but it borrows `x`**: add `move` in front of the closure. Handlers and effects
nearly always need it.

**borrow of moved value: `name`**: a `move` closure took a `String` or `Vec` that is still needed for rendering. Clone it
in the line before, and move the copy:

```rust
use ink_tui::prelude::*;

#[component]
fn Greeting(name: String) -> Element {
    let greeted = name.clone();
    use_effect(move || ink_tui::println!("Hello, {greeted}"), ());
    jsx! { <Text>{name}</Text> }
}
```

Numbers, `bool`, `&'static str`, setters, refs, callbacks and `use_app()` are all `Copy` and never have this problem.
Variables used in `jsx!` stay usable afterwards.

**cannot move out of `name`, a captured variable in an `Fn` closure**: handlers can run many times, so they can't give
their only copy away. Clone inside of the handler: `on_change.call(name.clone())`.

**the trait `PartialEq` is not implemented**: add `#[derive(Clone, PartialEq)]` to the type in your state, props or
dependencies. For types from other crates that don't have it, wrap the value in `Shared::new(value)`. It compares by
identity, like an object in JavaScript.

**`Rc<…>` cannot be sent between threads safely**: something from the UI thread is used in `spawn_blocking`. Copy plain data
into it, and use the result after `.await`.
