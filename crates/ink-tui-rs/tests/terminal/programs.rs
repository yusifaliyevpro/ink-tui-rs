//! The programs that run in the terminal.

use std::io::{self, Write};
use std::rc::Rc;
use std::time::Duration;

use ink_tui::prelude::*;
use ink_tui::{OutputStream, println, testing};

#[allow(dead_code, reason = "`main` isn't used here")]
#[path = "../../examples/subprocess_output.rs"]
mod subprocess_output;
#[allow(dead_code, reason = "`main` isn't used here")]
#[path = "../../examples/suspend_terminal.rs"]
mod suspend_example;

const MOMENT: Duration = Duration::from_millis(50);

macro_rules! programs {
    ($(fn $name:ident() $body:block)+) => {
        $(fn $name() -> Result $body)+

        pub fn run(program: &str) {
            let result = match program {
                $(stringify!($name) => $name(),)+
                _ => panic!("there is no program {program}"),
            };
            result.unwrap();
        }
    };
}

programs! {
    fn exit_normally() {
        render(jsx! { <Text>"Hello World"</Text> }).wait_until_exit()?;
        println!("exited");
        Ok(())
    }

    fn exit_on_unmount() {
        let app = render(jsx! { <Counter /> });
        let handle = app.clone();
        set_timeout(move || handle.unmount(), MOMENT);
        app.wait_until_exit()?;
        println!("exited");
        Ok(())
    }

    fn exit_on_finish() {
        render(jsx! { <Counter limit={5} /> }).wait_until_exit()
    }

    fn exit_on_exit() {
        render(jsx! { <Exits how={|app| app.exit()} /> }).wait_until_exit()?;
        println!("exited");
        Ok(())
    }

    fn exit_on_exit_with_error() {
        print_error(render(jsx! { <Exits how={|app| app.exit_with_error(Error::new("errored"))} /> }))
    }

    fn exit_on_exit_with_custom_error() {
        let app = render(jsx! { <Exits how={|app| app.exit_with_error(CustomError("hello from error"))} /> });
        let error = app.wait_until_exit().unwrap_err();
        let CustomError(value) = error.downcast_ref().expect("the error is still the same");
        println!("{error}: {value}");
        Ok(())
    }

    fn exit_on_exit_with_result() {
        let app = render(jsx! { <Exits how={|app| app.exit_with("hello from ink")} /> });
        println!("result:{}", app.wait_for_result::<&str>()?.unwrap());
        Ok(())
    }

    fn exit_on_exit_with_object() {
        #[derive(Clone)]
        struct Message {
            text: String,
        }
        let how = |app: ink_tui::App| app.exit_with(Message { text: "hello from ink object".to_owned() });
        let app = render(jsx! { <Exits how={how} /> });
        println!("result:{}", app.wait_for_result::<Message>()?.unwrap().text);
        Ok(())
    }

    fn exit_raw_on_exit() {
        render(jsx! { <><RawMode /><Exits how={|app| app.exit()} /></> }).wait_until_exit()?;
        println!("exited");
        Ok(())
    }

    fn exit_raw_on_exit_with_error() {
        let how = |app: ink_tui::App| app.exit_with_error(Error::new("errored"));
        print_error(render(jsx! { <><RawMode /><Exits how={how} /></> }))
    }

    fn exit_raw_on_unmount() {
        let app = render(jsx! { <RawMode /> });
        let handle = app.clone();
        set_timeout(move || handle.unmount(), MOMENT);
        app.wait_until_exit()?;
        println!("exited");
        Ok(())
    }

    fn exit_with_thrown_error() {
        print_error(render(jsx! { <Broken /> }))
    }

    fn exit_double_raw_mode() {
        render(jsx! { <DoubleRawMode /> }).wait_until_exit()?;
        println!("exited");
        Ok(())
    }

    fn exit_with_static() {
        print_error(render(jsx! { <FailsWithStatic /> }))
    }

    fn ci() {
        render(jsx! { <Ci /> }).wait_until_exit()
    }

    fn ci_debug() {
        let options = RenderOptions { debug: true, ..RenderOptions::default() };
        render_with(jsx! { <Text>"Hello"</Text> }, options).wait_until_exit()
    }

    fn ci_debug_after_exit() {
        let options = RenderOptions { debug: true, ..RenderOptions::default() };
        let app = render_with(jsx! { <Text>"Hello"</Text> }, options);
        app.unmount();
        app.wait_until_exit()?;
        std::print!("DONE");
        Ok(())
    }

    fn default_streams() {
        let options =
            RenderOptions { stdin: None, stdout: None, stderr: None, patch_console: false, ..RenderOptions::default() };
        render_with(jsx! { <DefaultStreams /> }, options).wait_until_exit()
    }

    fn use_stdout() {
        render(jsx! { <WritesToStdout /> }).wait_until_exit()?;
        println!("exited");
        Ok(())
    }

    fn use_stderr() {
        render(jsx! { <WritesToStderr /> }).wait_until_exit()?;
        println!("exited");
        Ok(())
    }

    fn suspend_terminal() {
        render(jsx! { <Suspends /> }).wait_until_exit()
    }

    fn suspend_example() {
        render(jsx! { <suspend_example::Example /> }).wait_until_exit()
    }

    fn subprocess_lines() {
        show_output_of("print_lines")
    }

    fn subprocess_ansi() {
        show_output_of("print_ansi")
    }

    fn subprocess_unicode() {
        show_output_of("print_unicode")
    }

    fn subprocess_error() {
        let command = vec![MISSING_PROGRAM.to_owned()];
        render(jsx! { <subprocess_output::SubprocessOutput command={command} /> }).wait_until_exit()
    }

    fn print_lines() {
        print_slowly(["one\ntwo\nthree\nfour\nfi", "ve\nsix"].map(str::as_bytes))
    }

    fn print_ansi() {
        print_slowly(["\x1b[3", "1mRed\x1b[0", "m text"].map(str::as_bytes))
    }

    fn print_unicode() {
        print_slowly("한🙂".as_bytes().chunks(1))
    }

    fn cleanup_log() {
        prints_natively_during_unmount(false)
    }

    fn cleanup_log_on_alternate_screen() {
        prints_natively_during_unmount(true)
    }

    fn window_size() {
        let options = RenderOptions { stdout: Some(Rc::new(NoSize)), ..RenderOptions::default() };
        render_with(jsx! { <Rows /> }, options).wait_until_exit()
    }

    fn show_keys() {
        render(jsx! { <Keys /> }).wait_until_exit()?;
        println!("exited");
        Ok(())
    }

    fn show_size() {
        render(jsx! { <Size /> }).wait_until_exit()
    }
}

#[component]
fn PrintsOnCleanup() -> Element {
    use_effect(|| || println!("cleanup log"), ());
    jsx! { <Text>"Hello"</Text> }
}

/// Output that is printed while the app ends goes to the real stdout, like without an app.
fn prints_natively_during_unmount(alternate_screen: bool) -> Result {
    let options = RenderOptions { alternate_screen, ..RenderOptions::default() };
    let app = testing::render_with(jsx! { <PrintsOnCleanup /> }, options);
    testing::settle();
    println!("while running");
    assert!(app.stdout.output().contains("while running"));
    app.unmount();
    app.wait_until_exit()?;
    assert!(!app.stdout.output().contains("cleanup log"));
    Ok(())
}

fn print_error(app: Instance) -> Result {
    let error = app.wait_until_exit().unwrap_err();
    println!("{error}");
    Ok(())
}

/// Counts up quickly, forever or until some limit.
#[component]
fn Counter(limit: Option<u32>) -> Element {
    let (counter, set_counter) = use_state(|| 0);
    use_effect(
        move || {
            if limit == Some(counter) {
                return None;
            }
            let timer = set_timeout(move || set_counter.set(counter + 1), Duration::from_millis(10));
            Some(move || timer.clear())
        },
        counter,
    );
    jsx! { <Text>"Counter: " {counter}</Text> }
}

#[component]
fn Exits(how: Callback<fn(ink_tui::App)>) -> Element {
    let app = use_app();
    use_effect(
        move || {
            let timer = set_timeout(move || how.call(app), MOMENT);
            move || timer.clear()
        },
        (),
    );
    jsx! { <Text>"Testing"</Text> }
}

#[derive(Debug)]
struct CustomError(&'static str);

impl std::fmt::Display for CustomError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("errored")
    }
}

impl std::error::Error for CustomError {}

#[component]
fn RawMode() -> Element {
    let stdin = use_stdin();
    use_effect(move || stdin.set_raw_mode(true), ());
    jsx! { <Text>"Hello World"</Text> }
}

#[component]
fn Broken() -> Result<Element> {
    Err(Error::new("errored"))
}

/// Only raw mode keeps it running at first.
#[component]
fn DoubleRawMode() -> Element {
    let app = use_app();
    let stdin = use_stdin();
    let (is_started, set_started) = use_state(|| false);
    use_effect(
        move || {
            stdin.set_raw_mode(true)?;
            set_timeout(
                move || {
                    stdin.set_raw_mode(false).unwrap();
                    stdin.set_raw_mode(true).unwrap();
                    set_started.set(true);
                },
                MOMENT,
            );
            Ok::<_, Error>(())
        },
        (),
    );
    use_input_with(
        move |input, _| {
            if input == "q" {
                app.exit();
            }
        },
        InputOptions { is_active: is_started },
    );
    jsx! { <Text>{if is_started { "started" } else { "waiting" }}</Text> }
}

#[component]
fn FailsWithStatic() -> Element {
    let app = use_app();
    use_effect(move || app.exit_with_error(Error::new("errored")), ());
    jsx! {
        <>
            <Static items={["A", "B", "C"]}>{|item, _| jsx! { <Text key={item}>{item}</Text> }}</Static>
            <Text>"Dynamic"</Text>
        </>
    }
}

#[component]
fn Ci() -> Element {
    let (counter, set_counter) = use_state(|| 0);
    use_effect(
        move || {
            spawn(async move {
                for count in 1..=5 {
                    sleep(MOMENT).await;
                    set_counter.set(count);
                }
            });
        },
        (),
    );
    let items: Vec<String> = (1..=counter).map(|count| format!("#{count}")).collect();
    jsx! {
        <>
            <Static items={items}>{|item: String, _| jsx! { <Text key={&item}>{item}</Text> }}</Static>
            <Text>"Counter: " {counter}</Text>
        </>
    }
}

#[component]
fn DefaultStreams() -> Element {
    let is_terminal = |stream: Option<Rc<dyn OutputStream>>| stream.is_some_and(|stream| stream.is_tty());
    let is_default = use_stdin().stdin().is_some_and(|stdin| stdin.is_tty())
        && is_terminal(self::stdout())
        && is_terminal(ink_tui::use_stderr().stderr());
    jsx! { <Text>"Default streams: " {is_default.to_string()}</Text> }
}

fn stdout() -> Option<Rc<dyn OutputStream>> {
    ink_tui::use_stdout().stdout()
}

#[component]
fn WritesToStdout() -> Element {
    let stdout = ink_tui::use_stdout();
    use_effect(move || stdout.write("Hello from Ink to stdout\n"), ());
    jsx! { <Text>"Hello World"</Text> }
}

#[component]
fn WritesToStderr() -> Element {
    let stderr = ink_tui::use_stderr();
    use_effect(move || stderr.write("Hello from Ink to stderr\n"), ());
    jsx! { <Text>"Hello World"</Text> }
}

#[component]
fn Suspends() -> Element {
    let app = use_app();
    use_input(|_, _| {});
    use_effect(
        move || {
            spawn(async move {
                app.wait_until_render_flush().await;
                app.suspend_terminal(|| {
                    std::print!("CHILD_OUTPUT");
                    std::thread::sleep(MOMENT);
                    io::stdout().flush()
                })
                .unwrap()
                .unwrap();
                sleep(MOMENT).await;
                app.exit();
            });
        },
        (),
    );
    jsx! { <Text>"Ink frame"</Text> }
}

const MISSING_PROGRAM: &str = "ink-tui-no-such-program";

/// What the system says about a program that doesn't exist.
pub fn launch_error() -> String {
    std::process::Command::new(MISSING_PROGRAM).spawn().unwrap_err().to_string()
}

fn show_output_of(program: &str) -> Result {
    let executable = std::env::current_exe()?.display().to_string();
    let command = vec![executable, format!("{}{program}", crate::PROGRAM_ARGUMENT)];
    render(jsx! { <subprocess_output::SubprocessOutput command={command} /> }).wait_until_exit()
}

fn print_slowly<'a>(chunks: impl IntoIterator<Item = &'a [u8]>) -> Result {
    let mut stdout = io::stdout();
    for chunk in chunks {
        stdout.write_all(chunk)?;
        stdout.flush()?;
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

/// An output that doesn't know its size.
struct NoSize;

impl OutputStream for NoSize {
    fn write(&self, data: &str) -> io::Result<()> {
        std::print!("{data}");
        io::stdout().flush()
    }
}

#[component]
fn Rows() -> Element {
    jsx! { <Text>{use_window_size().rows}</Text> }
}

#[component]
fn Keys() -> Element {
    let (last, set_last) = use_state(|| "ready".to_owned());
    use_input(move |input, key| {
        let mut parts = Vec::new();
        for (is_pressed, name) in [
            (key.ctrl, "ctrl"),
            (key.meta, "meta"),
            (key.up_arrow, "up"),
            (key.left_arrow, "left"),
            (key.delete, "delete"),
            (key.tab, "tab"),
            (key.return_, "return"),
            (key.escape, "escape"),
        ] {
            if is_pressed {
                parts.push(name);
            }
        }
        if !input.is_empty() && !key.return_ {
            parts.push(input);
        }
        set_last.set(format!("[{}]", parts.join(" ")));
    });
    jsx! { <Text>{last}</Text> }
}

#[component]
fn Size() -> Element {
    let WindowSize { columns, rows } = use_window_size();
    use_input(|_, _| {});
    jsx! { <Text>{format!("[{columns}x{rows}]")}</Text> }
}
