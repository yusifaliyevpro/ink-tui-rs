use std::rc::Rc;

use crate::screen::Screen;
use crate::support::*;

#[component]
fn Size(first: Option<Slot<WindowSize>>) -> Element {
    let size = use_window_size();
    if let Some(first) = first.filter(|first| first.try_get().is_none()) {
        first.set(size);
    }
    jsx! { <Text>{size.columns} "x" {size.rows}</Text> }
}

fn start_on(columns: usize, rows: usize, element: Element, options: RenderOptions) -> TestInstance {
    let stdout = TestStdout::new(columns);
    stdout.set_size(Some(columns), Some(rows));
    let options = RenderOptions { patch_console: false, ..options };
    let app = testing::render_to(stdout, TestStdin::new(), element, options);
    app.wait_until_render_flush();
    app
}

#[test]
fn use_window_size_catches_resizes_before_its_subscription_is_installed() {
    #[component]
    fn Test(stdout: Rc<TestStdout>, first: Slot<WindowSize>) -> Element {
        use_layout_effect(move || stdout.resize(60, 20), ());
        jsx! { <Size first={first} /> }
    }
    let stdout = TestStdout::new(100);
    stdout.set_size(Some(100), Some(40));
    let first = Slot::new();
    let element = jsx! { <Test stdout={stdout} first={first} /> };
    let options = RenderOptions { debug: true, patch_console: false, ..RenderOptions::default() };
    let app = testing::render_to(Rc::clone(&stdout), TestStdin::new(), element, options);
    app.wait_until_render_flush();
    assert_eq!(first.get(), WindowSize { columns: 100, rows: 40 });
    assert_eq!(app.last_frame(), "60x20");
}

#[test]
fn use_window_size_returns_current_terminal_dimensions_and_updates_on_resize() {
    let app = start_on(100, 40, jsx! { <Size /> }, RenderOptions::default());
    assert!(app.stdout.output().contains("100x40"));
    app.stdout.resize(60, 20);
    wait(100);
    assert!(app.stdout.output().contains("60x20"));
}

#[test]
fn use_window_size_removes_resize_listener_on_unmount() {
    let app = start_on(100, 24, jsx! { <Size /> }, RenderOptions::default());
    assert!(app.stdout.has_resize_listener());
    app.unmount();
    assert!(!app.stdout.has_resize_listener());
}

#[test]
fn use_window_size_does_not_crash_when_resize_fires_after_unmount() {
    let app = start_on(100, 24, jsx! { <Size /> }, RenderOptions::default());
    app.unmount();
    app.stdout.emit_resize();
    wait(50);
}

#[test]
fn use_window_size_falls_back_to_a_positive_column_count_when_stdout_columns_is_0() {
    let size = Slot::new();
    let _app = start_on(0, 24, jsx! { <Size first={size} /> }, RenderOptions::default());
    assert!(size.get().columns > 0);
}

const LETTERS: [&str; 6] = ["A", "B", "C", "D", "E", "F"];
const SHELL: [&str; 3] = ["shell 0", "shell 1", "shell 2"];

#[component]
fn Frame(suffix: String, cursor_y: Option<usize>) -> Element {
    use_cursor().set_cursor_position(cursor_y.map(|y| CursorPosition { x: 0, y }));
    jsx! {
        <Box flexDirection="column">
            for letter in LETTERS { <Text key={letter}>{letter} {suffix}</Text> }
        </Box>
    }
}

/// Replays an app's writes on a terminal with 10 rows, below some lines from the shell. It shrinks
/// after the first `writes_before` writes.
fn screen_after_shrink(app: &TestInstance, writes_before: usize, rows: usize) -> Vec<String> {
    let mut screen = Screen::new(10);
    for line in SHELL {
        screen.write(line).write("\n");
    }
    for (index, write) in app.stdout.writes().iter().enumerate() {
        if index == writes_before {
            screen.shrink(rows);
        }
        screen.write(write);
    }
    screen.lines()
}

fn below_shell(suffix: &str) -> Vec<String> {
    SHELL.map(str::to_owned).into_iter().chain(LETTERS.map(|letter| format!("{letter}{suffix}"))).collect()
}

fn incremental(incremental_rendering: bool) -> RenderOptions {
    RenderOptions { incremental_rendering, ..RenderOptions::default() }
}

fn keeps_lines_above(cursor_y: usize, rows: usize, is_incremental: bool) {
    let frame = |suffix: &str| jsx! { <Frame suffix={suffix} cursorY={cursor_y} /> };
    let app = start_on(100, 10, frame(""), incremental(is_incremental));
    let writes_before = app.stdout.writes().len();
    app.stdout.resize(100, rows);
    app.wait_until_render_flush();
    assert_eq!(screen_after_shrink(&app, writes_before, rows), below_shell(""));
    app.rerender(frame("!"));
    app.wait_until_render_flush();
    assert_eq!(screen_after_shrink(&app, writes_before, rows), below_shell("!"));
}

cases! { keeps_lines_above:
    fn rows_shrink_with_a_cursor_above_the_output_bottom_keeps_lines_above_the_frame_cursor_row_0_8_rows(0, 8, false);
    fn rows_shrink_with_a_cursor_above_the_output_bottom_keeps_lines_above_the_frame_cursor_row_4_7_rows(4, 7, false);
    fn rows_shrink_with_a_cursor_above_the_output_bottom_keeps_lines_above_the_frame_cursor_row_0_8_rows_incremental(0, 8, true);
    fn rows_shrink_with_a_cursor_above_the_output_bottom_keeps_lines_above_the_frame_cursor_row_4_7_rows_incremental(4, 7, true);
}

fn shrinks_in_both_directions(is_incremental: bool) {
    let element = jsx! { <Frame suffix="" cursorY={0} /> };
    let app = start_on(100, 10, element, incremental(is_incremental));
    let writes_before = app.stdout.writes().len();
    app.stdout.resize(50, 6);
    app.wait_until_render_flush();
    assert_eq!(screen_after_shrink(&app, writes_before, 6), below_shell(""));
}

cases! { shrinks_in_both_directions:
    fn width_and_height_shrinking_together_keeps_lines_above_the_frame(false);
    fn width_and_height_shrinking_together_keeps_lines_above_the_frame_incremental(true);
}

fn shrinks_after_the_cursor_was_cleared(is_incremental: bool) {
    let app = start_on(100, 10, jsx! { <Frame suffix="" cursorY={0} /> }, incremental(is_incremental));
    // The new frame is still throttled, so the terminal shows the cursor when it shrinks.
    app.rerender(jsx! { <Frame suffix="" /> });
    let writes_before = app.stdout.writes().len();
    app.stdout.resize(100, 8);
    app.wait_until_render_flush();
    assert_eq!(screen_after_shrink(&app, writes_before, 8), below_shell(""));
}

cases! { shrinks_after_the_cursor_was_cleared:
    fn rows_shrink_right_after_a_commit_clears_the_cursor_keeps_lines_above_the_frame(false);
    fn rows_shrink_right_after_a_commit_clears_the_cursor_keeps_lines_above_the_frame_incremental(true);
}

fn shrinks_onto_the_frame(is_incremental: bool, first_cursor: usize, moved_cursor: Option<usize>) {
    // Windows consoles always clear the whole screen here. Ink fails its own test on Windows.
    if cfg!(windows) && moved_cursor.is_some() {
        return;
    }
    let app =
        start_on(40, 10, jsx! { <Frame suffix="" cursorY={first_cursor} /> }, incremental(is_incremental));
    let writes_before = app.stdout.writes().len();
    match moved_cursor {
        // The app renders again before it hears about the new size.
        Some(cursor_y) => {
            app.stdout.set_size(Some(40), Some(6));
            app.rerender(jsx! { <Frame suffix="" cursorY={cursor_y} /> });
        }
        None => app.stdout.resize(40, 6),
    }
    app.wait_until_render_flush();
    let mut lines = screen_after_shrink(&app, writes_before, 6);
    lines.retain(|line| !line.is_empty());
    assert_eq!(lines, below_shell(""));
}

cases! { shrinks_onto_the_frame:
    fn standard_rendering_keeps_content_above_the_frame_when_the_terminal_height_shrinks_onto_it_and_a_custom_cursor_sits_on_it(false, 0, None);
    fn standard_rendering_keeps_content_above_the_frame_when_the_terminal_height_shrinks_onto_it_and_the_same_render_moves_a_custom_cursor(false, 4, Some(2));
    fn incremental_rendering_keeps_content_above_the_frame_when_the_terminal_height_shrinks_onto_it_and_a_custom_cursor_sits_on_it(true, 0, None);
    fn incremental_rendering_keeps_content_above_the_frame_when_the_terminal_height_shrinks_onto_it_and_the_same_render_moves_a_custom_cursor(true, 4, Some(2));
}
