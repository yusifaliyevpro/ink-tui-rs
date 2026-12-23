use crate::screen::Screen;
use crate::support::*;

const SHOW: &str = "\x1b[?25h";
const HIDE: &str = "\x1b[?25l";

#[component]
fn InputApp(#[prop(default = 0)] row: usize) -> Element {
    let (text, set_text) = use_state(String::new);
    let cursor = use_cursor();
    use_input(move |input, key| {
        if key.backspace || key.delete {
            set_text.update(|mut text| {
                text.pop();
                text
            });
        } else if !input.is_empty() && !key.ctrl && !key.meta {
            let input = input.to_owned();
            set_text.update(move |text| text + &input);
        }
    });
    cursor.set_cursor_position(CursorPosition { x: 2 + text.len(), y: row });
    jsx! {
        <Box flexDirection="column">
            if row > 0 { <Text>"Header"</Text> }
            <Text>{format!("> {text}")}</Text>
        </Box>
    }
}

fn start_app(element: Element) -> TestInstance {
    start_with(element, RenderOptions::default())
}

/// What the app writes while `run` runs.
fn output_of(app: &TestInstance, run: impl FnOnce()) -> String {
    app.stdout.clear();
    run();
    app.wait_until_render_flush();
    app.stdout.output()
}

#[test]
fn cursor_is_shown_at_specified_position_after_render() {
    let app = start_app(jsx! { <InputApp /> });
    assert!(app.stdout.output().contains(&format!("\x1b[3G{SHOW}")));
}

#[component(memo)]
fn MemoizedCursor(render_count: Slot<usize>) -> Element {
    render_count.set(render_count.try_get().unwrap_or(0) + 1);
    use_cursor().set_cursor_position(CursorPosition { x: 2, y: 0 });
    jsx! { <Text>"Input"</Text> }
}

fn memoized_cursor_survives(incremental_rendering: bool) {
    let render_count = Slot::new();
    let example = |status: &str| {
        jsx! {
            <Box flexDirection="column">
                <MemoizedCursor renderCount={render_count} />
                <Text>{status}</Text>
            </Box>
        }
    };
    let options = RenderOptions { incremental_rendering, ..RenderOptions::default() };
    let app = start_with(example("Waiting"), options);
    assert!(app.stdout.output().contains(SHOW));

    let output = output_of(&app, || app.rerender(example("Ready")));
    assert_eq!(render_count.get(), 1);
    assert!(output.contains("Ready"));
    assert!(output.contains(&format!("\x1b[3G{SHOW}")));
    assert!(output.rfind(SHOW) > output.rfind(HIDE));

    let output = output_of(&app, || app.rerender(jsx! { <Text>"Finished"</Text> }));
    assert!(output.contains("Finished"));
    assert!(output.contains(HIDE));
    assert!(!output.contains(SHOW));
}

cases! { memoized_cursor_survives:
    fn memoized_cursor_survives_sibling_updates_incremental_false(false);
    fn memoized_cursor_survives_sibling_updates_incremental_true(true);
}

#[test]
fn cursor_is_not_hidden_by_use_effect_after_first_render() {
    let app = start_app(jsx! { <InputApp /> });
    let output = app.stdout.output();
    assert!(output.rfind(SHOW) > output.rfind(HIDE));
}

#[test]
fn cursor_follows_text_input() {
    let app = start_app(jsx! { <InputApp /> });
    let output = output_of(&app, || app.stdin.write("a"));
    assert!(output.contains(&format!("\x1b[4G{SHOW}")));
}

#[test]
fn cursor_moves_on_space_input_even_when_output_is_identical() {
    let app = start_app(jsx! { <InputApp /> });
    app.stdin.write("a");
    app.wait_until_render_flush();
    // Spaces at the end are trimmed, so only the cursor moves.
    let output = output_of(&app, || app.stdin.write(" "));
    assert!(output.contains(&format!("\x1b[5G{SHOW}")));
}

#[component]
fn CursorChild() -> Element {
    use_cursor().set_cursor_position(CursorPosition { x: 5, y: 0 });
    jsx! { <Text>"child"</Text> }
}

#[component]
fn CursorParent() -> Element {
    let (shows_child, set_shows_child) = use_state(|| true);
    use_input(move |_, key| {
        if key.return_ {
            set_shows_child.set(false);
        }
    });
    jsx! {
        <Box>
            if shows_child { <CursorChild /> } else { <Text>"no cursor"</Text> }
        </Box>
    }
}

#[test]
fn cursor_is_cleared_when_component_using_use_cursor_unmounts() {
    let app = start_app(jsx! { <CursorParent /> });
    assert!(app.stdout.output().contains(SHOW));
    let output = output_of(&app, || app.stdin.write("\r"));
    assert!(output.contains(HIDE));
    assert!(!output.contains(SHOW));
}

#[component]
fn SuspendedCursor(data: Resource<()>) -> Result<Element> {
    use_cursor().set_cursor_position(CursorPosition { x: 5, y: 0 });
    data.read()?;
    Ok(jsx! { <Text>"loaded"</Text> })
}

#[test]
fn cursor_position_does_not_leak_from_suspended_concurrent_render_to_fallback() {
    let data = Resource::pending();
    let element = jsx! {
        <Suspense fallback={<Text>"loading"</Text>}><SuspendedCursor data={data} /></Suspense>
    };
    let app = start_with(element, RenderOptions { concurrent: true, ..RenderOptions::default() });
    assert!(app.stdout.output().contains("loading"));
    assert!(!app.stdout.output().contains(SHOW));
    let output = output_of(&app, || data.resolve(()));
    assert!(output.contains("loaded") && output.contains(SHOW));
}

#[test]
fn screen_does_not_scroll_up_on_subsequent_renders() {
    let app = start_app(jsx! { <InputApp row={1} /> });
    app.stdin.write("x");
    app.wait_until_render_flush();
    let mut screen = Screen::new(10);
    screen.write("shell\n").write(&app.stdout.output());
    assert_eq!(screen.lines(), ["shell", "Header", "> x"]);
}

/// Writes something in an effect, after changing its text if asked to.
#[component]
fn HookWriter(to_stderr: bool, updates: bool, has_cursor: bool) -> Element {
    let (text, set_text) = use_state(|| if updates { "Initial" } else { "Hello" });
    let cursor = use_cursor();
    if has_cursor {
        cursor.set_cursor_position(CursorPosition { x: 2, y: 0 });
    }
    let (stdout, stderr) = (use_stdout(), use_stderr());
    use_effect(
        move || {
            if updates {
                set_text.set("Updated");
            }
        },
        (),
    );
    use_effect(
        move || {
            if text == "Initial" {
            } else if to_stderr {
                stderr.write("from hook\n");
            } else {
                stdout.write("from hook\n");
            }
        },
        text,
    );
    jsx! { <Text>{text}</Text> }
}

fn cursor_remains_visible(to_stderr: bool) {
    let app = start_app(jsx! { <HookWriter hasCursor toStderr={to_stderr} /> });
    let output = app.stdout.output();
    let written = if to_stderr { app.stderr.output() } else { output.clone() };
    assert!(written.contains("from hook"));
    assert!(output.rfind(SHOW) > output.rfind(HIDE));
}

cases! { cursor_remains_visible:
    fn cursor_remains_visible_after_use_stdout_write(false);
    fn cursor_remains_visible_after_use_stderr_write(true);
}

fn replays_the_latest_frame(to_stderr: bool, updates: bool) {
    let app = start(jsx! { <HookWriter toStderr={to_stderr} updates={updates} /> });
    let text = if updates { "Updated" } else { "Hello" };
    let mut expected = vec![text.to_owned()];
    if updates {
        expected.insert(0, "Initial".to_owned());
    }
    if to_stderr {
        expected.push(text.to_owned());
        assert_eq!(app.stderr.writes(), ["from hook\n"]);
    } else {
        expected.push(format!("from hook\n{text}"));
        assert!(app.stderr.writes().is_empty());
    }
    assert_eq!(app.stdout.writes(), expected);
}

cases! { replays_the_latest_frame:
    fn debug_mode_use_stdout_write_replays_latest_frame(false, false);
    fn debug_mode_use_stdout_write_does_not_leak_into_stderr(false, false);
    fn debug_mode_use_stderr_write_replays_latest_frame_without_empty_writes(true, false);
    fn debug_mode_use_stdout_write_replays_rerendered_frame(false, true);
    fn debug_mode_use_stderr_write_replays_rerendered_frame(true, true);
}

#[component]
fn FullscreenCursor(line_count: usize, cursor_y: usize, marker: String) -> Element {
    use_cursor().set_cursor_position(CursorPosition { x: 3, y: cursor_y });
    jsx! {
        <Box flexDirection="column">
            for index in 0..line_count {
                <Text key={index}>"Line " {index} {(index == 1).then(|| marker.clone())}</Text>
            }
        </Box>
    }
}

fn start_fullscreen(line_count: usize, incremental_rendering: bool) -> TestInstance {
    let stdout = TestStdout::new(100);
    stdout.set_size(Some(100), Some(5));
    let element = jsx! { <FullscreenCursor lineCount={line_count} cursorY={2} marker="" /> };
    let options = RenderOptions { incremental_rendering, patch_console: false, ..RenderOptions::default() };
    let app = testing::render_to(stdout, TestStdin::new(), element, options);
    app.wait_until_render_flush();
    app
}

fn move_up(rows: usize) -> String {
    format!("\x1b[{rows}A\x1b[4G{SHOW}")
}

fn lands_across_updates(incremental: bool) {
    let app = start_fullscreen(5, incremental);
    let mut screen = Screen::new(5);
    screen.write(&app.stdout.output());
    // Without a line break at the end, the cursor is on the last row after writing.
    assert!(app.stdout.output().contains(&move_up(2)));

    let output = output_of(&app, || {
        app.rerender(jsx! { <FullscreenCursor lineCount={5} cursorY={2} marker="!" /> });
    });
    screen.write(&output);
    assert_eq!(screen.lines(), ["Line 0", "Line 1!", "Line 2", "Line 3", "Line 4"]);
    assert!(output.contains(&move_up(2)));

    let output = output_of(&app, || {
        app.rerender(jsx! { <FullscreenCursor lineCount={5} cursorY={0} marker="!" /> });
    });
    assert!(output.contains(&move_up(4)));
}

cases! { lands_across_updates:
    fn standard_rendering_fullscreen_cursor_lands_on_the_requested_row_across_rerender_and_cursor_only_update(false);
    fn incremental_rendering_fullscreen_cursor_lands_on_the_requested_row_across_rerender_and_cursor_only_update(true);
}

fn lands_after_a_full_clear(incremental: bool) {
    let app = start_fullscreen(6, incremental);
    let output = output_of(&app, || {
        app.rerender(jsx! { <FullscreenCursor lineCount={6} cursorY={2} marker="!" /> });
    });
    assert!(output.contains("\x1b[1;1H\x1b[J"));
    assert!(output.contains(&move_up(3)));
}

cases! { lands_after_a_full_clear:
    fn standard_rendering_fullscreen_cursor_lands_on_the_requested_row_on_the_sync_path(false);
    fn incremental_rendering_fullscreen_cursor_lands_on_the_requested_row_on_the_sync_path(true);
}
