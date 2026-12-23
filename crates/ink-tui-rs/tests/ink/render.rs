use std::cell::{Cell, RefCell};
use std::io;
use std::rc::Rc;

use crate::screen::Screen;
use crate::support::*;
use ink_tui::{App, InputListener, InputStream, println};

const BEGIN: &str = "\x1b[?2026h";
const END: &str = "\x1b[?2026l";
const FULL_CLEAR: &str = "\x1b[1;1H\x1b[J";
const ERASE_LINE: &str = "\x1b[2K";

// ── Streams ──────────────────────────────────────────────────────────

/// An output that implements only what it has to.
struct Minimal;

impl OutputStream for Minimal {
    fn write(&self, _: &str) -> io::Result<()> {
        Ok(())
    }
}

/// A terminal that may lack raw mode.
#[derive(Default)]
struct MinimalInput {
    has_raw_mode: bool,
    raw_mode_changes: RefCell<Vec<bool>>,
    listener: RefCell<Option<InputListener>>,
}

impl InputStream for MinimalInput {
    fn is_tty(&self) -> bool {
        true
    }

    fn is_raw_mode_supported(&self) -> bool {
        self.has_raw_mode
    }

    fn set_raw_mode(&self, is_enabled: bool) -> io::Result<()> {
        self.raw_mode_changes.borrow_mut().push(is_enabled);
        Ok(())
    }

    fn set_listener(&self, listener: Option<InputListener>) {
        *self.listener.borrow_mut() = listener;
    }
}

fn render_minimal(element: Element, stdin: Rc<MinimalInput>, interactive: bool) -> Instance {
    let options = RenderOptions {
        stdout: Some(Rc::new(Minimal)),
        stderr: Some(Rc::new(Minimal)),
        stdin: Some(stdin),
        interactive: Some(interactive),
        patch_console: false,
        ..RenderOptions::default()
    };
    render_with(element, options)
}

#[test]
fn accepts_standard_node_streams_without_stream_specific_assertions() {
    let app = render_minimal(jsx! { <Text>"Hello"</Text> }, Rc::default(), true);
    app.unmount();
    app.wait_until_exit().unwrap();
}

#[test]
fn reports_raw_mode_as_unavailable_when_a_tty_input_stream_lacks_raw_mode() {
    #[component]
    fn Test(is_supported: Slot<bool>) -> Element {
        is_supported.set(use_stdin().is_raw_mode_supported());
        jsx! { <Text>"Hello"</Text> }
    }
    let is_supported = Slot::new();
    let _app = render_minimal(jsx! { <Test isSupported={is_supported} /> }, Rc::default(), false);
    assert!(!is_supported.get());
}

#[test]
fn handles_input_without_requiring_process_ref_methods() {
    #[component]
    fn Test(received: Slot<String>) -> Element {
        use_input(move |input, _| received.set(input.to_owned()));
        jsx! { <Text>"Hello"</Text> }
    }
    let received = Slot::new();
    let stdin = Rc::new(MinimalInput { has_raw_mode: true, ..MinimalInput::default() });
    let app = render_minimal(jsx! { <Test received={received} /> }, Rc::clone(&stdin), false);
    assert_eq!(*stdin.raw_mode_changes.borrow(), [true]);
    let listener = stdin.listener.borrow().clone().unwrap();
    listener("a");
    assert_eq!(received.get(), "a");
    app.unmount();
    settle();
    assert_eq!(*stdin.raw_mode_changes.borrow(), [true, false]);
}

// ── Updating full screens ────────────────────────────────────────────

fn terminal(rows: usize) -> Rc<TestStdout> {
    let stdout = TestStdout::new(100);
    stdout.set_size(Some(100), Some(rows));
    stdout
}

/// Run an app on a terminal with some rows until it ends by itself.
fn run(rows: usize, element: Element) -> String {
    let app = start_to(terminal(rows), element, RenderOptions::default());
    app.wait_until_exit().unwrap();
    app.stdout.output()
}

fn letters(letters: &[&str]) -> Element {
    jsx! {
        <Box flexDirection="column">
            for letter in letters { <Text key={letter}>{letter}</Text> }
        </Box>
    }
}

fn assert_contains(output: &str, parts: &[&str]) {
    for part in parts {
        assert!(output.contains(part), "{part} is missing in {output:?}");
    }
}

#[test]
fn do_not_erase_screen() {
    let output = run(4, letters(&["A", "B", "C"]));
    assert!(!output.contains(FULL_CLEAR));
    assert_contains(&output, &["A", "B", "C"]);
}

#[test]
fn do_not_erase_screen_where_static_is_taller_than_viewport() {
    let output = run(
        4,
        jsx! {
            <>
                <Static items={["A", "B", "C"]}>{|item, _| jsx! { <Text key={item}>{item}</Text> }}</Static>
                {letters(&["D", "E", "F"])}
            </>
        },
    );
    assert!(!output.contains(FULL_CLEAR));
    assert_contains(&output, &["A", "B", "C", "D", "E", "F"]);
}

/// The live part grows past the screen, shrinks again and changes once more, one frame each.
#[component]
fn FullClearAccounting() -> Element {
    let app = use_app();
    let (state, set_state) = use_state(|| (1, "live"));
    use_effect(
        move || {
            spawn(async move {
                for next in [(5, "live"), (1, "live"), (1, "LIVE")] {
                    app.wait_until_render_flush().await;
                    set_state.set(next);
                    sleep(Duration::ZERO).await;
                }
                app.wait_until_render_flush().await;
                app.exit();
            });
        },
        (),
    );
    let (lines, label) = state;
    jsx! {
        <>
            <Static items={["A", "B", "C", "D", "E", "F"]}>
                {|item, _| jsx! { <Text key={item}>{item}</Text> }}
            </Static>
            <Box flexDirection="column">
                for index in 0..lines { <Text key={index}>{label} "-" {index}</Text> }
            </Box>
        </>
    }
}

#[test]
fn last_line_of_static_survives_a_full_clear_accounting_frame_related_to_973() {
    let output = run(4, jsx! { <FullClearAccounting /> });
    let mut screen = Screen::new(4);
    screen.write(&output);
    let lines = screen.lines();
    assert!(lines.contains(&"LIVE-0".to_owned()), "{lines:?}");
    assert!(lines.contains(&"F".to_owned()), "{lines:?}");
    // Every step was a frame of its own.
    let (before, last) = output.rsplit_once(FULL_CLEAR).expect("the live part filled the screen");
    assert!(before.contains("live-4") && !last.contains("live-4"));
    assert_contains(last, &["live-0", "LIVE-0"]);
}

fn erases_the_screen() {
    let output = run(3, letters(&["A", "B", "C"]));
    assert!(output.contains(FULL_CLEAR));
    assert_contains(&output, &["A", "B", "C"]);
}

cases! { erases_the_screen:
    fn erase_screen();
    fn erase_screen_where_static_exists_but_interactive_part_is_taller_than_viewport();
}

#[component]
fn Disappearing() -> Element {
    let (is_shown, set_shown) = use_state(|| true);
    use_effect(
        move || {
            let timer = set_timeout(move || set_shown.set(false), Duration::ZERO);
            move || timer.clear()
        },
        (),
    );
    jsx! { <Box flexDirection="column">if is_shown { {letters(&["A", "B", "C"])} }</Box> }
}

fn erases_when_the_state_changes(rows: usize) {
    let mut screen = Screen::new(rows);
    screen.write(&run(rows, jsx! { <Disappearing /> }));
    assert!(screen.lines().is_empty(), "{:?}", screen.lines());
}

cases! { erases_when_the_state_changes:
    fn erase_screen_where_state_changes(4);
    fn erase_screen_where_state_changes_in_small_viewport(3);
}

/// Exits after 100 milliseconds.
#[component]
fn ExitsLater(children: Children) -> Element {
    let app = use_app();
    use_effect(
        move || {
            let timer = set_timeout(move || app.exit(), Duration::from_millis(100));
            move || timer.clear()
        },
        (),
    );
    children
}

fn fills_the_screen_exactly(width: Option<usize>, bottom: &str) {
    let output = run(
        5,
        jsx! {
            <ExitsLater>
                <Box width={width} height={5} flexDirection="column">
                    <Box flexGrow={1}><Text>"top"</Text></Box>
                    <Text>{bottom}</Text>
                </Box>
            </ExitsLater>
        },
    );
    let (_, last) = output.rsplit_once(FULL_CLEAR).unwrap();
    let last = last.split('\x1b').next().unwrap();
    assert_eq!(last, format!("top\n\n\n\n{bottom}"));
}

cases! { fills_the_screen_exactly:
    fn fullscreen_mode_should_not_add_extra_newline_at_the_bottom(None, "Bottom line (should be usable)");
    fn test_442_full_terminal_size_box_should_not_add_an_extra_scroll_line(Some(100), "#442 bottom");
}

type Height = fn(usize, usize) -> usize;

/// Changes its height from frame to frame, and writes a marker before it ends.
#[component]
fn Rerenders(
    rows: usize,
    height: Height,
    frames: usize,
    has_static: bool,
    label: fn(usize) -> String,
) -> Element {
    let app = use_app();
    let stdout = use_stdout();
    let (frame, set_frame) = use_state(|| 0);
    use_effect(
        move || {
            let timer = if frame >= frames {
                let finish = move || {
                    stdout.stdout().unwrap().write(MARKER).unwrap();
                    app.exit();
                };
                set_timeout(finish, Duration::ZERO)
            } else {
                set_timeout(move || set_frame.update(|frame| frame + 1), Duration::from_millis(100))
            };
            move || timer.clear()
        },
        frame,
    );
    jsx! {
        <>
            if has_static {
                <Static items={["#450 static line"]}>{|item, _| jsx! { <Text key={item}>{item}</Text> }}</Static>
            }
            <Box height={height(rows, frame)} flexDirection="column">
                <Text>"#450 top"</Text>
                <Box flexGrow={1}><Text>{label(frame)}</Text></Box>
                <Text>"#450 bottom"</Text>
            </Box>
        </>
    }
}

const MARKER: &str = "__DONE__";

fn frame_label(frame: usize) -> String {
    format!("frame {frame}")
}

/// The output of [`Rerenders`] on 6 rows, before and after the marker.
fn rerender_frames(height: Height, has_static: bool) -> (String, String) {
    let element =
        jsx! { <Rerenders rows={6} height={height} frames={8} hasStatic={has_static} label={frame_label} /> };
    let output = run(6, element);
    let (before, after) = output.split_once(MARKER).unwrap();
    assert!(before.contains("frame 8"));
    (before.to_owned(), after.to_owned())
}

/// `clears` counts how often the whole screen is cleared, before the app ends and in total.
fn clears_the_screen(height: Height, has_static: bool, clears: (usize, usize)) {
    let (before, after) = rerender_frames(height, has_static);
    assert_eq!(before.matches(FULL_CLEAR).count(), clears.0);
    assert_eq!(before.matches(FULL_CLEAR).count() + after.matches(FULL_CLEAR).count(), clears.1);
    assert!(before.contains(ERASE_LINE));
    assert_eq!(before.contains("#450 static line"), has_static);
}

cases! { clears_the_screen:
    fn test_450_full_height_rerenders_should_not_repeatedly_clear_terminal(|rows, _| rows, false, (0, 1));
    fn test_450_full_height_rerenders_should_not_clear_before_unmount(|rows, _| rows, false, (0, 1));
    fn test_450_control_rows_1_rerenders_should_avoid_a_full_clear(|rows, _| rows - 1, false, (0, 0));
    fn test_450_full_height_rerenders_with_static_should_not_repeatedly_clear_terminal(|rows, _| rows, true, (0, 0));
    fn test_450_grow_from_rows_1_to_full_height_should_not_clear_before_unmount(
        |rows, frame| if frame < 2 { rows - 1 } else { rows }, false, (0, 1)
    );
    fn test_450_shrink_from_full_height_to_rows_1_should_clear_exactly_once(
        |rows, frame| if frame < 2 { rows } else { rows - 1 }, false, (1, 1)
    );
    fn test_450_shrink_from_overflow_to_rows_1_should_clear_exactly_once(
        |rows, frame| if frame == 0 { rows + 1 } else { rows - 1 }, false, (1, 1)
    );
    fn test_450_static_with_shrink_from_full_height_should_clear_exactly_once(
        |rows, frame| if frame < 2 { rows } else { rows - 1 }, true, (1, 1)
    );
}

#[test]
fn test_969_full_height_rerenders_on_windows_should_clear_terminal_between_frames() {
    use_windows();
    let (before, _) = rerender_frames(|rows, _| rows, false);
    assert!(before.matches(FULL_CLEAR).count() >= 2);
}

fn first_frame_does_not_clear(lines: usize) {
    let element = jsx! {
        <Box flexDirection="column">for line in 0..lines { <Text key={line}>"line " {line}</Text> }</Box>
    };
    let app = start_to(terminal(3), element, RenderOptions::default());
    wait(100);
    assert!(!app.stdout.output().contains(FULL_CLEAR));
}

cases! { first_frame_does_not_clear:
    fn test_450_initial_overflowing_frame_should_not_clear_terminal(4);
    fn test_450_initial_full_height_frame_should_not_clear_terminal(3);
}

#[test]
fn test_935_overflowing_rerenders_must_not_erase_terminal_scrollback() {
    // One label is longer, so it would shine through if the screen wasn't cleared.
    let label = |frame| if frame == 7 { "frame 7 STALE-ROW".to_owned() } else { frame_label(frame) };
    let element = jsx! { <Rerenders rows={6} height={|rows, _| rows + 1} frames={8} label={label} /> };
    let output = run(6, element);
    assert!(output.matches(FULL_CLEAR).count() >= 2);
    assert!(!output.contains("\x1b[3J") && !output.contains("\x1b[2J"));
    let mut screen = Screen::new(6);
    for line in 0..6 {
        screen.write(&format!("scrollback {line}\n"));
    }
    screen.write(&output.replace(MARKER, ""));
    let lines = screen.lines();
    for line in 0..6 {
        assert!(lines.contains(&format!("scrollback {line}")), "{lines:?}");
    }
    assert!(lines[lines.len() - 6..].contains(&"frame 8".to_owned()), "{lines:?}");
    assert!(!lines.iter().any(|line| line.contains("STALE-ROW")), "{lines:?}");
}

/// Outputs that aren't terminals never get sequences that clear them.
fn never_clears_without_a_terminal(rows: usize, heights: &[usize]) {
    let stdout = TestStdout::piped(100);
    stdout.set_size(Some(100), Some(rows));
    let frame = |height: usize| jsx! { <Box height={height} flexDirection="column"><Text>"top"</Text></Box> };
    let options = RenderOptions { interactive: Some(true), ..RenderOptions::default() };
    let app = start_to(stdout, frame(heights[0]), options);
    for height in &heights[1..] {
        app.rerender(frame(*height));
        wait(100);
    }
    app.unmount();
    assert!(!app.stdout.output().contains(FULL_CLEAR));
}

cases! { never_clears_without_a_terminal:
    fn test_450_non_tty_full_height_rerenders_should_never_clear_terminal(6, &[6, 6, 6]);
    fn test_450_non_tty_overflow_transitions_should_never_clear_terminal(3, &[2, 4]);
    fn test_450_non_tty_grow_to_overflow_rerender_should_not_clear_terminal(3, &[2, 4]);
}

#[test]
fn test_450_viewport_shrink_into_overflow_should_clear_once() {
    let element = jsx! { <Box height={6} flexDirection="column"><Text>"#450 top"</Text></Box> };
    let app = start_to(terminal(6), element, RenderOptions::default());
    app.stdout.clear();
    app.stdout.resize(100, 5);
    assert_eq!(app.stdout.output().matches(FULL_CLEAR).count(), 1);
}

// ── Apps without a terminal ──────────────────────────────────────────

#[test]
fn test_725_non_tty_child_process_output_is_flushed() {
    #[component]
    fn Test() -> Element {
        let is_supported = use_stdin().is_raw_mode_supported();
        jsx! { <Text>{if is_supported { "ready" } else { "ready-stdin-not-tty" }}</Text> }
    }
    let options = RenderOptions { patch_console: false, ..RenderOptions::default() };
    let app = testing::render_to(TestStdout::piped(100), TestStdin::piped(), jsx! { <Test /> }, options);
    app.wait_until_exit().unwrap();
    assert_eq!(app.stdout.output(), "ready-stdin-not-tty\n");
}

#[component]
fn Spinner() -> Element {
    let options = AnimationOptions { interval: Duration::from_millis(8), is_active: true };
    let frame = use_animation_with(options).frame;
    let app = use_app();
    use_effect(
        move || {
            if frame >= 3 {
                app.exit()
            }
        },
        frame,
    );
    jsx! { <Text>{frame}</Text> }
}

fn animation_ends_the_app(stdout: Rc<TestStdout>, interactive: Option<bool>) {
    let app =
        start_to(stdout, jsx! { <Spinner /> }, RenderOptions { interactive, ..RenderOptions::default() });
    app.wait_until_exit().unwrap();
    assert!(app.stdout.output().ends_with('\n'));
}

cases! { animation_ends_the_app:
    fn use_animation_can_drive_non_interactive_process_exit(TestStdout::piped(100), None);
    fn use_animation_can_drive_explicitly_non_interactive_process_exit(TestStdout::new(100), Some(false));
}

// ── Clearing and static output ───────────────────────────────────────

#[test]
fn clear_output() {
    let app = start_with(letters(&["A", "B", "C"]), RenderOptions::default());
    app.clear();
    let mut screen = Screen::new(10);
    screen.write(&app.stdout.output());
    assert!(screen.lines().is_empty());
}

fn preserves_history(options: RenderOptions) {
    let app = start_with(jsx! { <Text>"First\nSecond"</Text> }, options);
    app.wait_until_render_flush();
    let visible = || {
        let mut screen = Screen::new(100);
        screen.write("History\n").write(&app.stdout.output());
        screen.lines()
    };
    app.clear();
    assert_eq!(visible(), ["History"]);
    app.clear();
    assert_eq!(visible(), ["History"]);
    app.rerender(jsx! { <Text>"Updated"</Text> });
    app.wait_until_render_flush();
    assert_eq!(visible(), ["History", "Updated"]);
}

fn incremental(incremental_rendering: bool) -> RenderOptions {
    RenderOptions { incremental_rendering, ..RenderOptions::default() }
}

fn screen_reader() -> RenderOptions {
    RenderOptions { is_screen_reader_enabled: Some(true), ..RenderOptions::default() }
}

cases! { preserves_history:
    fn preserve_terminal_history_when_rerendering_after_clear_standard(incremental(false));
    fn preserve_terminal_history_when_rerendering_after_clear_incremental(incremental(true));
    fn preserve_terminal_history_when_rerendering_after_clear_screen_reader(screen_reader());
}

const STATICS: [&str; 3] = ["S1", "S2", "S3"];

/// Some static items, above a live part with some lines.
fn static_history(statics: usize, lines: usize, tick: usize) -> Element {
    jsx! {
        <>
            <Static items={STATICS[..statics].to_vec()}>{|item, _| jsx! { <Text key={item}>{item}</Text> }}</Static>
            <Box flexDirection="column">
                for line in 0..lines { <Text key={line}>{format!("live {line} tick {tick}")}</Text> }
            </Box>
        </>
    }
}

/// Render several versions after each other and return the output.
fn show_each(rows: usize, options: RenderOptions, versions: &[(usize, usize)]) -> String {
    let element = |tick: usize| static_history(versions[tick].0, versions[tick].1, tick);
    let app = start_to(terminal(rows), element(0), options);
    app.wait_until_render_flush();
    for tick in 1..versions.len() {
        app.rerender(element(tick));
        app.wait_until_render_flush();
    }
    app.stdout.output()
}

fn on_screen(rows: usize, output: &str) -> Vec<String> {
    let mut screen = Screen::new(rows);
    screen.write(output);
    screen.lines()
}

fn does_not_replay_statics(is_incremental: bool) {
    let output = show_each(4, incremental(is_incremental), &[(3, 6), (3, 6), (3, 6), (3, 1)]);
    assert!(output.matches(FULL_CLEAR).count() >= 3);
    let lines = on_screen(4, &format!("History\n{output}"));
    assert_eq!(lines[..4], ["History", "S1", "S2", "S3"]);
    for item in STATICS {
        assert_eq!(lines.iter().filter(|line| *line == item).count(), 1, "{lines:?}");
    }
    assert_eq!(lines.last().unwrap(), "live 0 tick 3");
}

cases! { does_not_replay_statics:
    fn full_clears_do_not_replay_static_output_into_scrollback_standard(false);
    fn full_clears_do_not_replay_static_output_into_scrollback_incremental(true);
}

fn keeps_statics_when_growing(is_incremental: bool) {
    let output = show_each(3, incremental(is_incremental), &[(3, 1), (3, 5)]);
    assert!(!output.contains(FULL_CLEAR));
    let live = (0..5).map(|line| format!("live {line} tick 1"));
    let expected: Vec<String> =
        ["History", "S1", "S2", "S3"].into_iter().map(str::to_owned).chain(live).collect();
    assert_eq!(on_screen(3, &format!("History\n{output}")), expected);
}

cases! { keeps_statics_when_growing:
    fn growing_into_an_overflowing_frame_keeps_static_rows_that_are_still_in_the_viewport_standard(false);
    fn growing_into_an_overflowing_frame_keeps_static_rows_that_are_still_in_the_viewport_incremental(true);
}

fn writes_new_statics_once(is_incremental: bool) {
    let output = show_each(4, incremental(is_incremental), &[(1, 6), (2, 6), (3, 6)]);
    assert!(output.matches(FULL_CLEAR).count() >= 2);
    let mut lines = on_screen(4, &output);
    lines.retain(|line| line.starts_with('S'));
    assert_eq!(lines, STATICS);
}

cases! { writes_new_statics_once:
    fn static_items_added_while_the_frame_overflows_are_written_once_standard(false);
    fn static_items_added_while_the_frame_overflows_are_written_once_incremental(true);
}

fn replays_statics_on_the_alternate_screen(is_incremental: bool, versions: &[(usize, usize)]) {
    let options = RenderOptions { alternate_screen: true, ..incremental(is_incremental) };
    let output = show_each(5, options, versions);
    let frames: Vec<&str> = output.split(FULL_CLEAR).skip(1).collect();
    assert!(!frames.is_empty());
    for frame in &frames {
        let statics: Vec<&str> = frame.lines().filter(|line| line.starts_with('S')).collect();
        assert_eq!(statics, STATICS[..statics.len()], "each item once and in order");
    }
    let last_live = format!("live 0 tick {}", versions.len() - 1);
    assert_eq!(on_screen(5, frames.last().unwrap()), ["S1", "S2", "S3", &last_live]);
}

cases! { replays_statics_on_the_alternate_screen:
    fn alternate_screen_replays_static_output_when_the_frame_shrinks_after_overflowing_standard(false, &[(3, 1), (3, 7), (3, 1)]);
    fn alternate_screen_replays_static_output_when_the_frame_shrinks_after_overflowing_incremental(true, &[(3, 1), (3, 7), (3, 1)]);
    fn alternate_screen_replays_static_items_added_while_the_frame_overflows_once_standard(false, &[(1, 7), (2, 7), (3, 7), (3, 1)]);
    fn alternate_screen_replays_static_items_added_while_the_frame_overflows_once_incremental(true, &[(1, 7), (2, 7), (3, 7), (3, 1)]);
}

// ── Screen readers ───────────────────────────────────────────────────

#[component]
fn Writer(stdout: Slot<ink_tui::Stdout>, text: String) -> Element {
    stdout.set(use_stdout());
    jsx! { <Text>{text}</Text> }
}

fn start_reader(columns: usize, text: &str) -> (TestInstance, ink_tui::Stdout) {
    let slot = Slot::new();
    let app =
        start_to(TestStdout::new(columns), jsx! { <Writer stdout={slot} text={text} /> }, screen_reader());
    (app, slot.get())
}

fn visible(app: &TestInstance) -> Vec<String> {
    let mut lines = on_screen(100, &app.stdout.output());
    lines.retain(|line| !line.is_empty());
    lines
}

#[test]
fn clear_screen_reader_output() {
    let (app, _) = start_reader(10, "First line\nSecond line");
    assert_eq!(visible(&app), ["First line", "Second ", "line"]);
    app.clear();
    assert!(visible(&app).is_empty());
}

#[test]
fn preserve_screen_reader_output_around_stdout_writes() {
    let (app, stdout) = start_reader(100, "First line\nSecond line");
    stdout.write("Log message\n");
    assert_eq!(visible(&app), ["Log message", "First line", "Second line"]);
}

#[test]
fn replace_restored_screen_reader_output_after_clear_and_stdout_write() {
    let (app, stdout) = start_reader(10, "First Second Third");
    app.clear();
    stdout.write("Log\n");
    app.rerender(jsx! { <Text>"Updated"</Text> });
    app.wait_until_render_flush();
    assert_eq!(visible(&app), ["Log", "Updated"]);
}

#[test]
fn replace_screen_reader_output_ending_in_a_newline_after_stdout_write() {
    let (app, stdout) = start_reader(100, "First\n");
    stdout.write("Log\n");
    app.rerender(jsx! { <Text>"Updated"</Text> });
    app.wait_until_render_flush();
    assert_eq!(visible(&app), ["Log", "Updated"]);
}

#[test]
fn preserve_static_history_when_screen_reader_output_resizes() {
    let element = jsx! {
        <>
            <Static items={["History"]}>{|item, _| jsx! { <Text key={item}>{item}</Text> }}</Static>
            <Text>"First line\nSecond line"</Text>
        </>
    };
    let app = start_to(TestStdout::new(20), element, screen_reader());
    app.stdout.resize(10, 24);
    assert_eq!(visible(&app), ["History", "First line", "Second ", "line"]);
}

#[test]
fn rewrap_screen_reader_output_when_the_terminal_gets_wider() {
    let (app, _) = start_reader(10, "Hello world");
    assert_eq!(visible(&app), ["Hello ", "world"]);
    app.stdout.resize(20, 24);
    assert_eq!(visible(&app), ["Hello world"]);
}

// ── Printing, resizing and throttling ────────────────────────────────

fn intercepts_printing(options: RenderOptions) {
    let app = testing::render_with(jsx! { <Text>"Hello World"</Text> }, options);
    println!("First log");
    app.unmount();
    println!("Second log");
    // The second one goes to the real output.
    assert_eq!(visible(&app), ["First log", "Hello World"]);
}

cases! { intercepts_printing:
    fn intercept_console_methods_with_omitted_patch_console_option(RenderOptions::default());
    fn intercept_console_methods_with_undefined_patch_console_option(
        RenderOptions { patch_console: true, ..RenderOptions::default() }
    );
}

/// What was written, without sequences for the cursor and synchronization.
fn content(app: &TestInstance) -> Vec<String> {
    let mut writes = app.stdout.writes();
    writes.retain(|write| !write.is_empty() && !write.starts_with("\x1b[?"));
    writes
}

fn text_of(write: &str) -> String {
    ink_tui::text::strip::strip_ansi(write).into_owned()
}

#[test]
fn update_trailing_newline_when_unchanged_output_becomes_fullscreen() {
    let app = start_with(jsx! { <Text>"First\nSecond"</Text> }, RenderOptions::default());
    assert_eq!(content(&app).last().unwrap(), "First\nSecond\n");
    app.stdout.resize(100, 2);
    app.wait_until_render_flush();
    assert_eq!(text_of(content(&app).last().unwrap()), "First\nSecond");
}

#[test]
fn rerender_on_resize() {
    let element = jsx! { <Box borderStyle="round"><Text>"Test"</Text></Box> };
    let app = start_to(TestStdout::new(10), element, RenderOptions::default());
    assert_eq!(content(&app)[0], "╭────────╮\n│Test    │\n╰────────╯\n");
    assert!(app.stdout.has_resize_listener());
    app.stdout.resize(8, 24);
    wait(100);
    assert_eq!(text_of(content(&app).last().unwrap()), "╭──────╮\n│Test  │\n╰──────╯\n");
    app.unmount();
    assert!(!app.stdout.has_resize_listener());
}

fn text(text: &str) -> Element {
    jsx! { <Text>{text}</Text> }
}

fn once_per_second() -> RenderOptions {
    RenderOptions { max_fps: 1, ..RenderOptions::default() }
}

#[test]
fn throttle_renders_to_max_fps() {
    let app = start_with(text("Hello"), once_per_second());
    assert_eq!(content(&app), ["Hello\n"]);
    app.rerender(text("World"));
    wait(999);
    assert_eq!(content(&app).len(), 1);
    wait(1);
    assert_eq!(content(&app).len(), 2);
    assert_eq!(text_of(&content(&app)[1]), "World\n");
}

#[test]
fn outputs_render_time_when_on_render_is_passed() {
    #[component]
    fn Test(children: Children) -> Element {
        let (text, set_text) = use_state(|| "Test".to_owned());
        use_input(move |input, _| set_text.set(input.to_owned()));
        jsx! { <Box borderStyle="round"><Text>{text}</Text>{children}</Box> }
    }
    let times = Rc::new(Cell::new(0));
    let counter = Rc::clone(&times);
    let options = RenderOptions {
        on_render: Some(Rc::new(move |metrics| {
            assert!(metrics.render_time < Duration::from_secs(1));
            counter.set(counter.get() + 1);
        })),
        ..RenderOptions::default()
    };
    let app = start_with(jsx! { <Test /> }, options);
    assert_eq!(times.get(), 1);
    app.rerender(jsx! { <Test><Text>"Updated"</Text></Test> });
    wait(100);
    assert_eq!(times.get(), 2);
    app.stdin.write("a");
    wait(100);
    assert_eq!(times.get(), 3);
}

#[test]
fn no_throttled_renders_after_unmount() {
    let app = start_with(text("Foo"), RenderOptions::default());
    app.rerender(text("Bar"));
    app.rerender(text("Baz"));
    app.unmount();
    let writes = app.stdout.writes();
    wait(1000);
    assert_eq!(app.stdout.writes(), writes);
}

#[test]
fn unmount_forces_pending_throttled_render() {
    let app = start_with(text("Hello"), once_per_second());
    app.rerender(text("Final"));
    assert_eq!(content(&app), ["Hello\n"]);
    app.unmount();
    assert!(app.stdout.output().contains("Final"));
}

// ── Waiting ──────────────────────────────────────────────────────────

#[test]
fn should_reject_wait_until_exit_when_app_exits_during_synchronous_render_error_handling() {
    #[component]
    fn Fails() -> Result<Element> {
        Err(Error::new("Synchronous render error"))
    }
    #[component]
    fn Test() -> Element {
        let app = use_app();
        jsx! { <ErrorBoundary onError={move |error| app.exit_with_error(error)}><Fails /></ErrorBoundary> }
    }
    let error = start_with(jsx! { <Test /> }, RenderOptions::default()).wait_until_exit().unwrap_err();
    assert_eq!(error.to_string(), "Synchronous render error");
}

/// An output over which text needs some time to arrive.
struct SlowStdout {
    stdout: Rc<TestStdout>,
    is_slow: fn(&str) -> bool,
    is_arriving: Cell<bool>,
    arrived: Rc<Cell<usize>>,
}

const DELAY: Duration = Duration::from_millis(150);

impl SlowStdout {
    fn new(is_slow: fn(&str) -> bool) -> Rc<Self> {
        let arrived = Rc::default();
        Rc::new(Self { stdout: TestStdout::new(100), is_slow, is_arriving: Cell::default(), arrived })
    }

    fn has_arrived(&self) -> bool {
        self.arrived.get() > 0
    }
}

impl OutputStream for SlowStdout {
    fn write(&self, data: &str) -> io::Result<()> {
        if (self.is_slow)(data) {
            self.is_arriving.set(true);
        }
        self.stdout.write(data)
    }

    fn is_tty(&self) -> bool {
        true
    }

    fn columns(&self) -> Option<usize> {
        Some(100)
    }

    fn rows(&self) -> Option<usize> {
        Some(24)
    }

    fn on_flushed(&self, callback: Box<dyn FnOnce()>) {
        if self.is_arriving.replace(false) {
            let arrived = Rc::clone(&self.arrived);
            set_timeout(
                move || {
                    arrived.set(arrived.get() + 1);
                    callback();
                },
                DELAY,
            );
        } else {
            ink_tui::event_loop::queue_microtask(callback);
        }
    }
}

fn render_slowly(stdout: &Rc<SlowStdout>, element: Element, concurrent: bool) -> Instance {
    ink_tui::event_loop::clock::freeze();
    let options = RenderOptions {
        stdout: Some(Rc::<SlowStdout>::clone(stdout)),
        stdin: Some(TestStdin::new()),
        interactive: Some(true),
        patch_console: false,
        concurrent,
        ..RenderOptions::default()
    };
    render_with(element, options)
}

fn any_content(data: &str) -> bool {
    data.contains("Hello")
}

fn has_world(data: &str) -> bool {
    data.contains("World")
}

#[test]
fn wait_until_exit_resolves_after_stdout_write_callback() {
    let stdout = SlowStdout::new(any_content);
    let app = render_slowly(&stdout, text("Hello"), false);
    app.unmount();
    app.wait_until_exit().unwrap();
    assert!(stdout.has_arrived());
}

fn flush_waits_for_content() {
    let stdout = SlowStdout::new(any_content);
    let app = render_slowly(&stdout, text("Hello"), false);
    assert!(!stdout.has_arrived());
    app.wait_until_render_flush();
    assert!(stdout.has_arrived());
}

cases! { flush_waits_for_content:
    fn wait_until_render_flush_waits_for_generic_stdout_write_callback();
    fn wait_until_render_flush_resolves_after_stdout_write_callback();
}

#[test]
fn create_delayed_write_callback_stdout_delays_only_the_first_matching_chunk() {
    let stdout = SlowStdout::new(any_content);
    ink_tui::event_loop::clock::freeze();
    let done = Rc::new(Cell::new(0));
    let write = |data: &str| {
        stdout.write(data).unwrap();
        let done = Rc::clone(&done);
        stdout.on_flushed(Box::new(move || done.set(done.get() + 1)));
        settle();
    };
    write("");
    assert_eq!(done.get(), 1);
    write("Hello");
    assert_eq!(done.get(), 1);
    advance(DELAY);
    assert_eq!(done.get(), 2);
    write("World");
    assert_eq!(done.get(), 3);
}

#[test]
fn wait_until_render_flush_flushes_pending_throttled_render() {
    let app = start_with(text("Hello"), once_per_second());
    app.rerender(text("World"));
    assert_eq!(content(&app).len(), 1);
    app.wait_until_render_flush();
    assert_eq!(content(&app).len(), 2);
    assert_eq!(text_of(&content(&app)[1]), "World\n");
}

#[test]
fn wait_until_render_flush_resolves_when_stdout_is_not_writable() {
    let app = start_with(text("Hello"), once_per_second());
    app.rerender(text("World"));
    app.stdout.close();
    app.wait_until_render_flush();
    assert_eq!(content(&app).len(), 1);
}

#[test]
fn wait_until_render_flush_waits_for_rerender_write_callback() {
    let stdout = SlowStdout::new(has_world);
    let app = render_slowly(&stdout, text("Hello"), false);
    app.wait_until_render_flush();
    app.rerender(text("World"));
    app.wait_until_render_flush();
    assert!(stdout.has_arrived());
}

#[test]
fn wait_until_render_flush_waits_for_concurrent_rerender_commit() {
    let stdout = SlowStdout::new(|_| false);
    let app = render_slowly(&stdout, text("Hello"), true);
    app.wait_until_render_flush();
    app.rerender(text("World"));
    app.wait_until_render_flush();
    assert!(stdout.stdout.output().contains("World"));
}

/// Waits for the output from two places at once, after changing the text.
#[component]
fn TwoWaiters(arrived: Rc<Cell<usize>>, results: Rc<RefCell<Vec<bool>>>) -> Element {
    let app = use_app();
    let (text, set_text) = use_state(|| "Hello");
    use_effect(
        move || {
            set_text.set("World");
            for _ in 0..2 {
                let (arrived, results) = (Rc::clone(&arrived), Rc::clone(&results));
                spawn(async move {
                    app.wait_until_render_flush().await;
                    results.borrow_mut().push(arrived.get() > 0);
                });
            }
        },
        (),
    );
    jsx! { <Text>{text}</Text> }
}

#[test]
fn wait_until_render_flush_waits_for_all_concurrent_waiters_on_the_same_rerender() {
    let stdout = SlowStdout::new(has_world);
    // Whoever asks second has nothing new to wait for, so the output has to say when it is done.
    let results: Rc<RefCell<Vec<bool>>> = Rc::default();
    let app = render_slowly(
        &stdout,
        jsx! { <TwoWaiters arrived={Rc::clone(&stdout.arrived)} results={results} /> },
        false,
    );
    wait(1000);
    assert_eq!(results.borrow().len(), 2);
    assert!(results.borrow()[1]);
    drop(app);
}

/// Exits once its text is on screen.
#[component]
fn ExitsAfterFlush(
    updates: bool,
    in_same_tick: bool,
    arrived: Rc<Cell<usize>>,
    result: Slot<bool>,
) -> Element {
    let app = use_app();
    let (text, set_text) = use_state(|| "Hello");
    let wait = move || {
        spawn(async move {
            app.wait_until_render_flush().await;
            result.set(arrived.get() > 0);
            app.exit();
        });
    };
    let is_ready = in_same_tick || !updates || text == "World";
    use_effect(
        move || {
            if updates {
                set_text.set("World");
            }
        },
        (),
    );
    use_effect(
        move || {
            if is_ready {
                wait()
            }
        },
        is_ready,
    );
    jsx! { <Text>{text}</Text> }
}

fn app_waits_for_flush(updates: bool, in_same_tick: bool, concurrent: bool) {
    let stdout = SlowStdout::new(if updates { has_world } else { any_content });
    let result = Slot::new();
    let element = jsx! {
        <ExitsAfterFlush updates={updates} inSameTick={in_same_tick} arrived={Rc::clone(&stdout.arrived)} result={result} />
    };
    render_slowly(&stdout, element, concurrent).wait_until_exit().unwrap();
    assert!(result.get(), "the text was on its way when the app stopped waiting");
}

cases! { app_waits_for_flush:
    fn use_app_wait_until_render_flush_resolves_after_the_first_frame_write_callback(false, false, false);
    fn use_app_wait_until_render_flush_waits_for_state_update_frame_flush(true, false, false);
    fn use_app_wait_until_render_flush_waits_for_state_update_queued_in_same_effect_tick(true, true, true);
}

#[test]
fn wait_until_render_flush_resolves_after_unmount() {
    let app = start_with(text("Hello"), RenderOptions::default());
    app.unmount();
    app.wait_until_exit().unwrap();
    app.wait_until_render_flush();
}

#[test]
fn wait_until_render_flush_waits_for_unmount_write_callback() {
    let stdout = SlowStdout::new(|data| data == "\x1b[?25h");
    let app = render_slowly(&stdout, text("Hello"), false);
    app.unmount();
    app.wait_until_render_flush();
    assert!(stdout.has_arrived());
}

#[component]
fn ExitsAtOnce(result: Option<&'static str>, again: bool, app: Option<Slot<App>>) -> Element {
    let own_app = use_app();
    if let Some(slot) = app {
        slot.set(own_app);
    }
    use_effect(
        move || {
            match result {
                Some(result) => own_app.exit_with(result),
                None => own_app.exit_with_error(Error::new("boom")),
            }
            if again {
                set_timeout(move || own_app.exit_with("second"), Duration::ZERO);
            }
        },
        (),
    );
    jsx! { <Text>"Hello"</Text> }
}

#[test]
fn wait_until_render_flush_resolves_after_exit_with_error() {
    let app = start_with(jsx! { <ExitsAtOnce /> }, RenderOptions::default());
    assert_eq!(app.wait_until_exit().unwrap_err().to_string(), "boom");
    app.wait_until_render_flush();
}

#[test]
fn issue_596_use_effect_can_run_before_the_first_frame_write_callback() {
    #[component]
    fn Test(did_run: Slot<bool>) -> Element {
        use_effect(move || did_run.set(true), ());
        jsx! { <Text>"Hello"</Text> }
    }
    let stdout = SlowStdout::new(any_content);
    let did_run = Slot::new();
    let app = render_slowly(&stdout, jsx! { <Test didRun={did_run} /> }, false);
    settle();
    assert!(did_run.get());
    assert!(!stdout.has_arrived());
    app.unmount();
    app.wait_until_exit().unwrap();
    assert!(stdout.has_arrived());
}

#[test]
fn wait_until_exit_resolves_first_exit_value_when_duplicate_exits_happen_during_teardown() {
    let stdout = SlowStdout::new(any_content);
    let app = render_slowly(&stdout, jsx! { <ExitsAtOnce result={"first"} again /> }, false);
    assert_eq!(app.wait_for_result::<&str>().unwrap(), Some("first"));
}

/// Calls `exit` again as soon as the app writes something while it ends.
struct Reentrant {
    stdout: Rc<TestStdout>,
    app: Slot<App>,
    is_armed: Cell<bool>,
}

impl OutputStream for Reentrant {
    fn write(&self, data: &str) -> io::Result<()> {
        if let Some(app) = self.app.try_get().filter(|_| !self.stdout.output().is_empty()) {
            if !self.is_armed.replace(false) {
                return self.stdout.write(data);
            }
            app.exit_with("second");
        }
        self.stdout.write(data)
    }

    fn is_tty(&self) -> bool {
        true
    }

    fn columns(&self) -> Option<usize> {
        Some(100)
    }

    fn rows(&self) -> Option<usize> {
        Some(24)
    }
}

fn keeps_the_first_result(options: RenderOptions) {
    let app = Slot::new();
    let stdout =
        Rc::new(Reentrant { stdout: TestStdout::new(100), app: app.clone(), is_armed: Cell::default() });
    #[component]
    fn Test(app: Slot<App>, stdout: Rc<Reentrant>) -> Element {
        let own_app = use_app();
        app.set(own_app);
        use_effect(
            move || {
                stdout.is_armed.set(true);
                own_app.exit_with("first");
            },
            (),
        );
        jsx! { <Text>"Hello"</Text> }
    }
    let options = RenderOptions {
        stdout: Some(Rc::<Reentrant>::clone(&stdout)),
        stdin: Some(TestStdin::new()),
        interactive: Some(true),
        patch_console: false,
        ..options
    };
    let instance = render_with(jsx! { <Test app={app} stdout={stdout} /> }, options);
    assert_eq!(instance.wait_for_result::<&str>().unwrap(), Some("first"));
    assert!(!stdout.is_armed.get(), "the app wrote something while it ended");
}

cases! { keeps_the_first_result:
    fn wait_until_exit_resolves_first_exit_value_when_exit_is_re_entered_during_unmount_writes(RenderOptions::default());
    fn wait_until_exit_resolves_first_exit_value_when_exit_is_re_entered_during_unmount_writes_in_debug_mode(
        RenderOptions { debug: true, ..RenderOptions::default() }
    );
    fn wait_until_exit_resolves_first_exit_value_when_exit_is_re_entered_during_unmount_writes_with_screen_reader(
        screen_reader()
    );
}

#[test]
fn exit_with_cross_realm_error_rejects_after_stdout_write_callback() {
    let stdout = SlowStdout::new(any_content);
    let app = render_slowly(&stdout, jsx! { <ExitsAtOnce /> }, false);
    assert_eq!(app.wait_until_exit().unwrap_err().to_string(), "boom");
    assert!(stdout.has_arrived());
}

fn writes_nothing_to_a_closed_output(rerenders: bool) {
    let app = start_with(text("Hello"), once_per_second());
    if rerenders {
        app.rerender(text("World"));
    }
    let writes = app.stdout.writes().len();
    app.stdout.close();
    app.unmount();
    wait(1000);
    app.wait_until_exit().unwrap();
    // Only the cleanup effect of the app still shows the cursor.
    assert_eq!(app.stdout.writes().len(), writes);
    assert_eq!(timer_count(), 0);
}

cases! { writes_nothing_to_a_closed_output:
    fn unmount_does_not_write_to_ended_stdout_stream(false);
    fn unmount_cancels_pending_throttled_log_writes_when_stdout_is_ended(true);
    fn unmount_cancels_pending_throttled_render_when_stdout_is_ended(true);
}

// ── Synchronized output ──────────────────────────────────────────────

fn does_not_synchronize_unchanged_frames(has_cursor: bool) {
    #[component]
    fn Test(has_cursor: bool) -> Element {
        let cursor = use_cursor();
        if has_cursor {
            cursor.set_cursor_position(CursorPosition { x: 0, y: 0 });
        }
        jsx! { <Text>"Hello"</Text> }
    }
    let app = start_with(jsx! { <Test hasCursor={has_cursor} /> }, once_per_second());
    assert!(app.stdout.output().contains(BEGIN));
    app.stdout.clear();
    app.rerender(jsx! { <Test hasCursor={has_cursor} /> });
    wait(1000);
    assert!(!app.stdout.output().contains(BEGIN) && !app.stdout.output().contains(END));
}

cases! { does_not_synchronize_unchanged_frames:
    fn no_bsu_esu_when_output_is_unchanged(false);
    fn no_bsu_esu_when_output_and_cursor_are_unchanged(true);
}

#[test]
fn bsu_esu_wraps_throttled_log_trailing_call() {
    let app = start_with(text("Hello"), once_per_second());
    assert_contains(&app.stdout.output(), &[BEGIN, END]);
    app.stdout.clear();
    app.rerender(text("World"));
    assert!(app.stdout.writes().is_empty());
    wait(1000);
    let writes = app.stdout.writes();
    assert_eq!((writes.first().unwrap().as_str(), writes.last().unwrap().as_str()), (BEGIN, END));
    assert!(writes[1].contains("World"));
}

#[test]
fn exit_rejects_on_cross_realm_error() {
    #[component]
    fn Test() -> Element {
        let app = use_app();
        use_effect(move || app.exit_with_error(io::Error::other("boom")), ());
        jsx! { <Text>"Hello"</Text> }
    }
    let app = start_with(jsx! { <Test /> }, RenderOptions::default());
    assert_eq!(app.wait_until_exit().unwrap_err().to_string(), "boom");
}

/// The whole tree goes away, together with what was passed to its components.
#[test]
fn unmount_frees_the_root_yoga_node() {
    #[component]
    fn Holder(value: Rc<()>) -> Element {
        jsx! { <Text>{Rc::strong_count(&value)}</Text> }
    }
    let value = Rc::new(());
    let app = start_with(jsx! { <Holder value={Rc::clone(&value)} /> }, RenderOptions::default());
    assert!(Rc::strong_count(&value) > 1);
    app.unmount();
    settle();
    assert_eq!(Rc::strong_count(&value), 1);
}
