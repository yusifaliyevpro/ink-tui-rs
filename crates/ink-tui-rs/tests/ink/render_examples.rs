//! The part of Ink's `render.tsx` that runs the examples. The ones that start other programs are in
//! `tests/terminal`.

use crate::support::*;
use ink_tui::ansi::strip_ansi;

macro_rules! examples {
    ($($name:ident = $path:literal)+) => {$(
        #[allow(dead_code, reason = "`main` isn't used here")]
        #[path = $path]
        pub mod $name;
    )+};
}

examples! {
    alternate_screen = "../../examples/alternate_screen.rs"
    aria = "../../examples/aria.rs"
    chat = "../../examples/chat.rs"
    cursor_ime = "../../examples/cursor_ime.rs"
    incremental_rendering = "../../examples/incremental_rendering.rs"
    jest = "../../examples/jest.rs"
    scroll = "../../examples/scroll.rs"
    table = "../../examples/table.rs"
    terminal_resize = "../../examples/terminal_resize.rs"
    use_input = "../../examples/use_input.rs"
    use_stdout = "../../examples/use_stdout.rs"
    use_transition = "../../examples/use_transition.rs"
}

fn show(element: Element) -> TestInstance {
    start_with(element, RenderOptions::default())
}

fn show_on(columns: usize, rows: usize, element: Element, options: RenderOptions) -> TestInstance {
    let stdout = TestStdout::new(columns);
    stdout.set_size(Some(columns), Some(rows));
    let app = start_to(stdout, element, options);
    settle();
    app
}

/// What the app shows, without styles.
fn screen(app: &TestInstance) -> String {
    strip_ansi(&app.last_frame()).into_owned()
}

fn type_slowly(app: &TestInstance, input: &str) {
    app.stdin.write(input);
    wait(50);
}

fn resize(app: &TestInstance, columns: usize, rows: usize) {
    app.stdout.resize(columns, rows);
    wait(50);
}

/// Everything the app writes because of some input.
fn output_after(app: &TestInstance, input: &str) -> String {
    app.stdout.clear();
    app.stdin.write(input);
    wait(200);
    app.stdout.output()
}

#[track_caller]
fn assert_shows(app: &TestInstance, text: &str) {
    assert!(screen(app).contains(text), "{text:?} is missing in\n{}", screen(app));
}

#[test]
fn jest_example_announces_completion_only_after_all_results() {
    let app = show(jsx! { <jest::Jest /> });
    app.wait_until_exit().unwrap();
    let output = app.stdout.output();
    let all_results = output.find("10 total").unwrap();
    assert!(output.find("Ran all test suites.").unwrap() > all_results);
}

#[test]
fn ime_example_deletes_whole_graphemes_with_backspace() {
    let app = show(jsx! { <cursor_ime::CursorIme /> });
    type_slowly(&app, "A");
    for character in ["😀", "👩‍💻", "e\u{301}"] {
        type_slowly(&app, character);
        assert_shows(&app, &format!("> A{character}"));
        let output = output_after(&app, "\x7f");
        assert!(output.contains("> A\n"), "{output:?}");
        assert!(output.contains("\x1b[4G"), "{output:?}");
    }
}

#[test]
fn ime_example_ignores_enter_when_editing_text() {
    let app = show(jsx! { <cursor_ime::CursorIme /> });
    type_slowly(&app, "한글");
    assert_shows(&app, "> 한글");
    let output = output_after(&app, "\r\x1b[127u");
    assert!(output.contains("> 한\n") && !output.contains("> 한글"), "{output:?}");
    assert!(output.contains("\x1b[5G"), "{output:?}");
}

#[test]
fn ime_example_places_the_cursor_after_wrapped_input() {
    let app = show(jsx! { <cursor_ime::CursorIme /> });
    let output = output_after(&app, &"한".repeat(52));
    assert!(output.contains("\n한한한\n"), "{output:?}");
    assert!(output.contains("\x1b[1A\x1b[7G"), "{output:?}");
    let output = output_after(&app, "\x7f\x7f\x7f");
    assert!(output.contains(&"한".repeat(49)), "{output:?}");
    assert!(output.contains("\x1b[1G\x1b[?25h"), "{output:?}");
}

#[test]
fn table_example_keeps_all_columns_visible_in_narrow_terminals() {
    let app = show_on(40, 24, jsx! { <table::Table /> }, RenderOptions::default());
    let screen = screen(&app);
    let header = screen.lines().next().unwrap();
    assert_eq!(header.split_whitespace().collect::<Vec<_>>(), ["ID", "Name", "Email"]);
    assert!(header.len() <= 40);
}

#[test]
fn terminal_resize_example_stays_open_to_report_resized_dimensions() {
    let app = show(jsx! { <terminal_resize::TerminalResizeExample /> });
    assert_shows(&app, "Columns: 100\n Rows: 24");
    wait(100);
    resize(&app, 60, 20);
    assert_shows(&app, "Columns: 60\n Rows: 20");
}

#[test]
fn stdout_example_updates_displayed_dimensions_after_resize() {
    let app = show(jsx! { <use_stdout::Example /> });
    assert_shows(&app, "Width: 100\n  Height: 24");
    resize(&app, 60, 20);
    assert_shows(&app, "Width: 60\n  Height: 20");
}

fn search() -> TestInstance {
    start_with(
        jsx! { <use_transition::SearchApp /> },
        RenderOptions { concurrent: true, ..RenderOptions::default() },
    )
}

#[test]
fn transition_example_deletes_a_whole_grapheme_from_both_queries() {
    let app = search();
    assert_shows(&app, "Search: (type something)");
    app.stdin.write("Apple👩‍💻");
    wait(100);
    assert_shows(&app, "Results for \"Apple👩‍💻\":");
    app.stdin.write("\x7f");
    wait(100);
    assert_shows(&app, "Search: Apple\n");
    assert_shows(&app, "Results for \"Apple\":\nItem 1: Apple");
}

#[test]
fn transition_example_ignores_enter_in_the_search_query() {
    let app = search();
    app.stdin.write("Apple");
    wait(100);
    assert_shows(&app, "Results for \"Apple\":");
    app.stdin.write("\r\x1b[127u");
    wait(100);
    assert_shows(&app, "Search: Appl\n");
    assert_shows(&app, "Results for \"Appl\":\nItem 1: Apple");
}

fn toggles(count: usize) {
    let app = show(jsx! { <aria::AriaExample /> });
    app.stdin.write(&"\x1b[32u".repeat(count));
    wait(50);
    assert_shows(&app, if count.is_multiple_of(2) { "[ ]" } else { "[x]" });
}

cases! { toggles:
    fn aria_example_applies_1_consecutive_checkbox_toggles(1);
    fn aria_example_applies_2_consecutive_checkbox_toggles(2);
    fn aria_example_applies_3_consecutive_checkbox_toggles(3);
}

fn chat() -> TestInstance {
    let app = show(jsx! { <chat::ChatApp /> });
    assert_shows(&app, "Enter your message:");
    app
}

#[test]
fn chat_example_submits_intact_text_after_deleting_an_emoji() {
    let app = chat();
    type_slowly(&app, "Hi 👩‍💻");
    assert_shows(&app, "Enter your message: Hi 👩‍💻");
    type_slowly(&app, "\x7f");
    type_slowly(&app, "\r");
    assert_shows(&app, "User: Hi\n");
}

#[test]
fn chat_example_submits_pending_edits_from_the_same_input_chunk() {
    let app = chat();
    type_slowly(&app, "Hello");
    type_slowly(&app, "\x7f\r");
    assert_shows(&app, "User: Hell\n");
    type_slowly(&app, "A");
    assert_shows(&app, "Enter your message: A");
    type_slowly(&app, "\x7f\r");
    assert!(!screen(&app).contains("User: A"));
}

#[test]
fn chat_example_does_not_insert_modified_shortcuts_into_messages() {
    let app = chat();
    type_slowly(&app, "Hello");
    type_slowly(&app, "\x01\x1bb!");
    type_slowly(&app, "\r");
    assert_shows(&app, "User: Hello!\n");
}

#[test]
fn scroll_example_handles_consecutive_arrow_keys_in_one_input_chunk() {
    let app = show(jsx! { <scroll::Demo /> });
    wait(50);
    assert_shows(&app, "scrollTop=0/32");
    for (keys, expected) in [
        ("\x1b[B\x1b[B", "scrollTop=2/32"),
        ("\x1b[C\x1b[C", "scrollLeft=4/42"),
        ("\x1b[A\x1b[A", "scrollTop=0/32"),
        ("\x1b[D\x1b[D", "scrollLeft=0/42"),
    ] {
        type_slowly(&app, keys);
        assert_shows(&app, expected);
    }
}

#[test]
fn input_example_handles_consecutive_movement_keys() {
    let app = show(jsx! { <use_input::Robot /> });
    let face = || {
        let screen = screen(&app);
        let row = screen.lines().position(|line| line.contains("^_^")).unwrap();
        (row, screen.lines().nth(row).unwrap().find('^').unwrap())
    };
    assert_eq!(face(), (2, 1));
    type_slowly(&app, "\x1b[C\x1b[C\x1b[B\x1b[B");
    assert_eq!(face(), (4, 3));
    type_slowly(&app, "\x1b[D\x1b[D\x1b[A\x1b[A");
    assert_eq!(face(), (2, 1));
}

fn incremental(rows: usize) -> TestInstance {
    let options = RenderOptions { incremental_rendering: true, ..RenderOptions::default() };
    show_on(100, rows, jsx! { <incremental_rendering::IncrementalRendering /> }, options)
}

#[test]
fn incremental_example_keeps_its_selection_visible_after_resize() {
    let app = incremental(80);
    assert_shows(&app, "Selected: Server Authentication");
    type_slowly(&app, "\x1b[A");
    assert_shows(&app, "Selected: Recommendation Engine");
    resize(&app, 100, 30);
    assert_shows(&app, "System Services Monitor (10 of 30 services)");
    assert_shows(&app, "Selected: WebSocket Connection Manager");
    type_slowly(&app, "\x1b[B");
    assert_shows(&app, "Selected: Server Authentication");
    assert_shows(&app, "> Server Authentication");
}

#[test]
fn incremental_example_grows_its_logs_after_terminal_resize() {
    let app = incremental(30);
    assert_shows(&app, "Worker-3");
    assert!(!screen(&app).contains("Worker-12"));
    resize(&app, 100, 60);
    assert_shows(&app, "System Services Monitor (30 of 30 services)");
    assert_shows(&app, "Worker-12");
}

#[test]
fn snake_ignores_a_reversal_queued_between_ticks() {
    let options = RenderOptions { alternate_screen: true, ..RenderOptions::default() };
    let app = show_on(100, 30, jsx! { <alternate_screen::SnakeGame /> }, options);
    assert_shows(&app, "Arrow keys: move");
    app.stdin.write("\x1b[A\x1b[D");
    wait(200);
    assert_shows(&app, "Score:");
    assert_shows(&app, "Arrow keys: move");
    assert!(!screen(&app).contains("Game Over!"));
}
