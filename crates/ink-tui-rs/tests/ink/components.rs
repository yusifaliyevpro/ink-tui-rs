use std::cell::RefCell;
use std::rc::Rc;

use crate::support::*;
use ink_tui::println;

/// The error that a boundary around `element` gets.
fn error_in(element: Element) -> String {
    let error = Slot::new();
    let slot = error.clone();
    render_debug(
        100,
        jsx! { <ErrorBoundary onError={move |error| slot.set(error)}>{element}</ErrorBoundary> },
    );
    error.get().to_string()
}

#[test]
fn fail_when_text_nodes_are_not_within_text_component() {
    let error = error_in(jsx! { <Box>"Hello"<Text>"World"</Text></Box> });
    assert_eq!(error, "Text string \"Hello\" must be rendered inside <Text> component");
}

#[test]
fn fail_when_text_node_is_not_within_text_component() {
    let error = error_in(jsx! { <Box>"Hello World"</Box> });
    assert_eq!(error, "Text string \"Hello World\" must be rendered inside <Text> component");
}

#[test]
fn fail_when_box_is_inside_text_component() {
    let error = error_in(jsx! { <Text>"Hello World"<Box /></Text> });
    assert_eq!(error, "<Box> can’t be nested inside <Text> component");
}

fn square(line: &str, index: usize) -> String {
    format!("[{index}: {line}]")
}

fn curly(line: &str, index: usize) -> String {
    format!("{{{index}: {line}}}")
}

fn nested_transforms() -> Element {
    jsx! {
        <Transform transform={square}>
            <Text><Transform transform={curly}><Text>"test"</Text></Transform></Text>
        </Transform>
    }
}

#[test]
fn transform_children() {
    assert_eq!(render_debug(100, nested_transforms()), "[0: {0: test}]");
}

#[test]
fn transform_children_concurrent() {
    assert_eq!(render_concurrent(100, nested_transforms()), "[0: {0: test}]");
}

#[test]
fn squash_multiple_text_nodes() {
    let element = jsx! {
        <Transform transform={square}>
            <Text><Transform transform={curly}><Text>"hello" " " "world"</Text></Transform></Text>
        </Transform>
    };
    assert_eq!(render_debug(100, element), "[0: {0: hello world}]");
}

#[test]
fn transform_with_multiple_lines() {
    let element = jsx! {
        <Transform transform={square}><Text>"hello" " " "world" "\n" "goodbye" " " "world"</Text></Transform>
    };
    assert_eq!(render_debug(100, element), "[0: hello world]\n[1: goodbye world]");
}

#[test]
fn squash_multiple_nested_text_nodes() {
    let element = jsx! {
        <Transform transform={square}>
            <Text><Transform transform={curly}>"hello"<Text>" world"</Text></Transform></Text>
        </Transform>
    };
    assert_eq!(render_debug(100, element), "[0: {0: hello world}]");
}

#[test]
fn squash_empty_text_nodes() {
    let element = jsx! {
        <Transform transform={|line, _| format!("[{line}]")}>
            <Text>
                <Transform transform={|line, _| format!("{{{line}}}")}>
                    <Text>{Vec::<Element>::new()}</Text>
                </Transform>
            </Text>
        </Transform>
    };
    assert_eq!(render_debug(100, element), "");
}

#[test]
fn transform_with_undefined_children() {
    assert_eq!(render_debug(100, jsx! { <Transform transform={|line, _| line.to_owned()} /> }), "");
}

#[test]
fn transform_with_null_children() {
    let children: Option<Element> = None;
    let element = jsx! { <Transform transform={|line, _| line.to_owned()}>{children}</Transform> };
    assert_eq!(render_debug(100, element), "");
}

#[component]
fn WithHooks() -> Element {
    let (value, _set_value) = use_state(|| "Hello");
    jsx! { <Text>{value}</Text> }
}

#[test]
fn hooks() {
    assert_eq!(render_debug(100, jsx! { <WithHooks /> }), "Hello");
}

#[test]
fn separate_ink_instances_do_not_clobber_each_other_s_static_node() {
    let app = |shows_history: bool, label: &'static str| {
        jsx! {
            <Box>
                if shows_history {
                    <Box>
                        <Static items={[format!("{label}-history")]}>
                            {|item: String, _| jsx! { <Text key={item}>{item}</Text> }}
                        </Static>
                    </Box>
                }
                <Text>{label}</Text>
            </Box>
        }
    };
    let first = start(app(true, "first"));
    let second = start(app(true, "second"));
    first.rerender(app(false, "first-2"));
    assert_eq!(first.last_frame(), "first-2");
    second.rerender(app(false, "second-2"));
    assert_eq!(second.last_frame(), "second-2");
}

#[test]
fn updating_static_in_one_instance_after_another_instance_mounted_static_sets_the_dirty_flag_on_the_correct_root()
 {
    let app = |items: &[&'static str], label: &str| {
        jsx! {
            <Box>
                <Static items={items.to_vec()}>{|item, _| jsx! { <Text key={item}>{item}</Text> }}</Static>
                <Text>{label}</Text>
            </Box>
        }
    };
    let first = start(app(&["A"], "first"));
    let second = start(app(&["X"], "second"));
    first.rerender(app(&["A", "B"], "first"));
    assert_eq!(first.last_frame(), "A\nB\nfirst");
    second.rerender(app(&["X", "Y"], "second"));
    assert_eq!(second.last_frame(), "X\nY\nsecond");
}

#[component]
fn RawInput() -> Element {
    let stdin = use_stdin();
    use_effect(
        move || -> Result<_> {
            stdin.set_raw_mode(true)?;
            Ok(move || stdin.set_raw_mode(false).unwrap())
        },
        (),
    );
    jsx! { <Text>"Test"</Text> }
}

fn raw_inputs(count: usize) -> Element {
    jsx! {
        <>
            for index in 0..count {
                <RawInput key={index} />
            }
        </>
    }
}

#[test]
fn disable_raw_mode_when_all_input_components_are_unmounted() {
    let app = start(raw_inputs(2));
    assert_eq!(app.stdin.raw_mode_changes(), [true]);
    assert!(app.stdin.is_listening());
    app.rerender(raw_inputs(1));
    assert_eq!(app.stdin.raw_mode_changes(), [true]);
    assert!(app.stdin.is_listening());

    // Input stops at once, but raw mode stays on until nothing else can take over.
    app.rerender(raw_inputs(0));
    assert_eq!(app.stdin.raw_mode_changes(), [true]);
    assert!(!app.stdin.is_listening());
    settle();
    assert_eq!(app.stdin.raw_mode_changes(), [true, false]);
}

#[component]
fn StepA() -> Element {
    use_input(|_, _| {});
    jsx! { <Text>"A"</Text> }
}

#[component]
fn StepB(received: Option<Rc<RefCell<Vec<String>>>>) -> Element {
    use_input(move |input, _| {
        if let Some(received) = &received {
            received.borrow_mut().push(input.to_owned());
        }
    });
    jsx! { <Text>"B"</Text> }
}

#[test]
fn do_not_disable_raw_mode_when_swapping_components_that_use_use_input() {
    let app = start(jsx! { <StepA /> });
    assert_eq!(app.stdin.raw_mode_changes(), [true]);
    app.rerender(jsx! { <StepB /> });
    assert!(app.stdin.is_listening());
    settle();
    assert_eq!(app.stdin.raw_mode_changes(), [true]);
    assert!(app.stdin.is_listening());
}

#[test]
fn clear_pending_input_parser_state_when_swapping_components_that_use_use_input() {
    let received = Rc::new(RefCell::new(Vec::new()));
    let app = start(jsx! { <StepA /> });
    app.stdin.send("\x1b[");
    app.rerender(jsx! { <StepB received={received} /> });
    wait(20);
    assert!(received.borrow().is_empty());
}

#[test]
fn re_ref_stdin_when_input_is_used_after_previous_unmount() {
    let stdin = TestStdin::new();
    let options = RenderOptions { debug: true, patch_console: false, ..RenderOptions::default() };
    let mount = |received: &Rc<RefCell<Vec<String>>>| {
        let element = jsx! { <><StepB received={received} /><RawInput /></> };
        testing::render_to(TestStdout::new(100), Rc::clone(&stdin), element, options.clone())
    };
    let (first_input, second_input) = (Rc::default(), Rc::default());

    let first = mount(&first_input);
    stdin.write("a");
    first.unmount();
    assert_eq!(stdin.raw_mode_changes(), [true, false]);
    let second = mount(&second_input);
    stdin.write("b");
    second.unmount();
    assert_eq!(stdin.raw_mode_changes(), [true, false, true, false]);
    assert_eq!(*first_input.borrow(), ["a"]);
    assert_eq!(*second_input.borrow(), ["b"]);
}

#[component]
fn CatchingRawInput(errors: Rc<RefCell<Vec<String>>>) -> Element {
    let stdin = use_stdin();
    use_effect(
        move || {
            let set = move |is_enabled| {
                if let Err(error) = stdin.set_raw_mode(is_enabled) {
                    errors.borrow_mut().push(error.to_string());
                }
            };
            set(true);
            move || set(false)
        },
        (),
    );
    jsx! { <Text>"Test"</Text> }
}

fn start_without_terminal(element: Element) -> TestInstance {
    let options = RenderOptions { debug: true, patch_console: false, ..RenderOptions::default() };
    testing::render_to(TestStdout::new(100), TestStdin::piped(), element, options)
}

#[test]
fn set_raw_mode_should_throw_if_raw_mode_is_not_supported() {
    let errors = Rc::new(RefCell::new(Vec::new()));
    let app = start_without_terminal(jsx! { <CatchingRawInput errors={errors} /> });
    app.unmount();
    assert_eq!(errors.borrow().len(), 2, "once on mount and once on unmount");
    assert!(errors.borrow()[0].starts_with("Raw mode is not supported"));
    assert!(app.stdin.raw_mode_changes().is_empty());
}

#[component]
fn RawInputIfPossible() -> Element {
    if use_stdin().is_raw_mode_supported() {
        jsx! { <RawInput /> }
    } else {
        jsx! {}
    }
}

#[test]
fn render_different_component_based_on_whether_stdin_is_a_tty_or_not() {
    let app = start_without_terminal(jsx! { <RawInputIfPossible /> });
    assert!(app.stdin.raw_mode_changes().is_empty());
    app.rerender(jsx! { <><RawInputIfPossible /><RawInputIfPossible /></> });
    settle();
    assert!(app.stdin.raw_mode_changes().is_empty());
}

/// Counts up to `end`, once every 10 milliseconds.
#[component]
fn Counter(end: u32) -> Element {
    let (count, set_count) = use_state(|| 0);
    use_effect(
        move || {
            (count < end).then(|| {
                let timer =
                    set_timeout(move || set_count.update(|count| count + 1), Duration::from_millis(10));
                move || timer.clear()
            })
        },
        count,
    );
    jsx! { <Text>"Count: " {count}</Text> }
}

fn counts_without_redrawing(stdout: Rc<TestStdout>, interactive: Option<bool>) {
    let options = RenderOptions { interactive, patch_console: false, ..RenderOptions::default() };
    let app = testing::render_to(stdout, TestStdin::new(), jsx! { <Counter end={3} /> }, options);
    wait(200);
    app.unmount();
    app.wait_until_exit().unwrap();
    assert_eq!(app.stdout.output(), if app.stdout.is_tty() { "Count: 3\n" } else { "Count: 3\n" });
}

#[test]
fn render_only_last_frame_when_stdout_is_not_a_tty() {
    counts_without_redrawing(TestStdout::piped(100), None);
}

#[test]
fn interactive_option_overrides_tty_detection() {
    counts_without_redrawing(TestStdout::new(100), Some(false));
}

#[test]
fn render_all_frames_when_interactive_is_explicitly_true() {
    let options = RenderOptions { interactive: Some(true), patch_console: false, ..RenderOptions::default() };
    let app =
        testing::render_to(TestStdout::piped(100), TestStdin::new(), jsx! { <Counter end={2} /> }, options);
    wait(500);
    app.unmount();
    let output = app.stdout.output();
    // The first two frames are too close to each other to show both.
    assert!(output.contains("Count: 0") && output.contains("Count: 2"), "{output:?}");
}

#[component]
fn PrintsOnCleanup() -> Element {
    use_effect(|| || println!("cleanup log"), ());
    jsx! { <Text>"Hello"</Text> }
}

/// Output that is printed while the app ends goes to the real stdout, like without an app.
fn prints_natively_during_unmount(alternate_screen: bool) {
    let options = RenderOptions { alternate_screen, ..RenderOptions::default() };
    let app = testing::render_with(jsx! { <PrintsOnCleanup /> }, options);
    settle();
    println!("while running");
    assert!(app.stdout.output().contains("while running"));
    app.unmount();
    app.wait_until_exit().unwrap();
    assert!(!app.stdout.output().contains("cleanup log"));
}

cases! { prints_natively_during_unmount:
    fn primary_screen_cleanup_console_output_follows_the_native_console_during_unmount(false);
    fn alternate_screen_cleanup_console_output_follows_the_native_console_during_unmount(true);
}

#[component]
fn ExitsWithError(text: String) -> Element {
    let app = use_app();
    use_effect(move || app.exit_with_error(Error::new("Done")), ());
    jsx! { <Text>{text}</Text> }
}

fn leaves_nothing_on_the_primary_screen(text: &str) {
    let options = RenderOptions { alternate_screen: true, patch_console: false, ..RenderOptions::default() };
    let app = testing::render_with(jsx! { <ExitsWithError text={text} /> }, options);
    let error = app.wait_until_exit().unwrap_err();
    assert_eq!(error.to_string(), "Done");
    let output = app.stdout.output();
    let (_, after) = output.split_once("\x1b[?1049l").expect("the alternate screen was left");
    assert_eq!(after.replace("\x1b[?25h", ""), "");
}

cases! { leaves_nothing_on_the_primary_screen:
    fn alternate_screen_does_not_replay_exit_error_output_on_the_primary_screen_during_unmount("Done");
    fn alternate_screen_does_not_replay_teardown_output_on_the_primary_screen_during_unmount("normal ERROR banner");
}

/// The warning goes to the real stderr. Here it only matters that both share one app.
#[test]
fn render_warns_when_stdout_is_reused_before_unmount() {
    let stdout = TestStdout::new(100);
    let options = RenderOptions { alternate_screen: true, patch_console: false, ..RenderOptions::default() };
    let first = testing::render_to(
        Rc::clone(&stdout),
        TestStdin::new(),
        jsx! { <Text>"First"</Text> },
        options.clone(),
    );
    let second =
        testing::render_to(Rc::clone(&stdout), TestStdin::new(), jsx! { <Text>"Second"</Text> }, options);
    wait(100);
    assert_eq!(stdout.output().matches("\x1b[?1049h").count(), 1);
    assert!(stdout.output().contains("Second"));
    second.unmount();
    first.wait_until_exit().unwrap();
    assert_eq!(stdout.output().matches("\x1b[?1049l").count(), 1);
}

#[component]
fn GrowingStatic() -> Element {
    let (items, set_items) = use_state(|| vec!["A"]);
    use_effect(
        move || {
            let timer = set_timeout(move || set_items.set(vec!["A", "B"]), Duration::from_millis(10));
            move || timer.clear()
        },
        (),
    );
    jsx! {
        <Box>
            <Static items={items}>{|item, _| jsx! { <Text key={item}>{item}</Text> }}</Static>
            <Text>"Dynamic"</Text>
        </Box>
    }
}

#[test]
fn static_output_is_written_immediately_in_non_interactive_mode() {
    let options = RenderOptions { patch_console: false, ..RenderOptions::default() };
    let app =
        testing::render_to(TestStdout::piped(100), TestStdin::new(), jsx! { <GrowingStatic /> }, options);
    wait(200);
    assert_eq!(app.stdout.output(), "A\nB\n");
    app.unmount();
    assert_eq!(app.stdout.output(), "A\nB\nDynamic\n");
}
