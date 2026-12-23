use crate::support::*;
use ink_tui::println;

fn screen_reader() -> RenderOptions {
    RenderOptions { is_screen_reader_enabled: Some(true), ..RenderOptions::default() }
}

fn check_both(element: Element, for_screen_reader: &str, visible: &str) {
    assert_eq!(render_debug_for_screen_reader(100, element.clone()), for_screen_reader);
    assert_eq!(render_debug(100, element), visible);
}

fn uppercase(text: &str, _: usize) -> String {
    text.to_uppercase()
}

cases! { check_both:
    fn preserve_nested_transform_accessibility_labels_for_screen_readers(
        jsx! {
            <Text>
                "Status: "
                <Transform accessibilityLabel="Ready" transform={|text, _| "*".repeat(text.len())}>
                    <Text>"ready"</Text>
                </Transform>
            </Text>
        },
        "Status: Ready",
        "Status: *****",
    );
    fn honor_empty_transform_accessibility_labels_for_screen_readers(
        jsx! {
            <Text>
                <Transform accessibilityLabel="" transform={uppercase}><Text>"decorative"</Text></Transform>
                "Ready"
            </Text>
        },
        "Ready",
        "DECORATIVEReady",
    );
    fn render_accessibility_label_only_transform_for_screen_readers(
        jsx! { <Transform accessibilityLabel="Screen-reader only" transform={uppercase} /> },
        "Screen-reader only",
        "",
    );
}

#[component]
fn Writer(stdout: Slot<ink_tui::Stdout>, stderr: Slot<ink_tui::Stderr>) -> Element {
    stdout.set(use_stdout());
    stderr.set(use_stderr());
    jsx! { <Text>"Hello"</Text> }
}

const BEGIN: &str = "\x1b[?2026h";
const END: &str = "\x1b[?2026l";

fn restores_output(to_stderr: bool) {
    let (stdout, stderr) = (Slot::new(), Slot::new());
    let app = start_with(jsx! { <Writer stdout={stdout} stderr={stderr} /> }, screen_reader());
    assert_eq!(app.stdout.writes(), [BEGIN, "", "Hello", END]);
    app.stdout.clear();
    if to_stderr {
        stderr.get().write("External\n");
        assert_eq!(app.stderr.writes(), ["External\n"]);
        assert_eq!(app.stdout.writes(), [BEGIN, "\x1b[2K\x1b[G", "Hello", END]);
    } else {
        stdout.get().write("External\n");
        assert_eq!(app.stdout.writes(), [BEGIN, "\x1b[2K\x1b[G", "External\n", "Hello", END]);
    }
}

cases! { restores_output:
    fn restore_screen_reader_output_after_stdout_writes_without_touching_the_cursor(false);
    fn restore_screen_reader_output_after_stderr_writes_without_touching_the_cursor(true);
}

#[test]
fn restore_screen_reader_output_after_console_log_without_touching_the_cursor() {
    let app = testing::render_with(jsx! { <Text>"Hello"</Text> }, screen_reader());
    settle();
    app.stdout.clear();
    println!("External");
    assert_eq!(app.stdout.writes(), [BEGIN, "\x1b[2K\x1b[G", "External\n", "Hello", END]);
}
