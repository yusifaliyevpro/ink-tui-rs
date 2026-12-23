use crate::support::*;
use ink_tui::text::strip::strip_ansi;

#[component]
fn Test() -> Result<Element> {
    Err(Error::new("Oh no"))
}

const LINE: usize = 6;

fn start_app(element: Element) -> TestInstance {
    start_with(element, RenderOptions::default())
}

/// The text of everything that was written.
fn text(app: &TestInstance) -> String {
    strip_ansi(&app.stdout.output()).into_owned()
}

#[test]
fn catch_and_display_error() {
    let app = start_app(jsx! { <Test /> });
    let output = text(&app);
    let lines: Vec<&str> = output.lines().collect();
    let path = file!();
    assert_eq!(
        lines[..14],
        [
            "",
            "  ERROR  Oh no",
            "",
            &format!(" {path}:{LINE}:9"),
            "",
            " 3:",
            " 4: #[component]",
            " 5: fn Test() -> Result<Element> {",
            " 6:     Err(Error::new(\"Oh no\"))",
            " 7: }",
            " 8:",
            " 9: const LINE: usize = 6;",
            "",
            &format!(" - Test ({path}:{LINE}:9)"),
        ]
    );
}

/// An error that nobody asks for must not end the process.
#[test]
fn does_not_emit_unhandled_rejection_when_render_exits_with_an_error_and_wait_until_exit_is_unused() {
    let app = start_app(jsx! { <Test /> });
    settle();
    drop(app);
}

#[test]
fn error_boundary_catches_and_displays_nested_component_errors() {
    #[component]
    fn Nested() -> Result<Element> {
        Err(Error::new("Nested component error"))
    }
    #[component]
    fn Parent() -> Element {
        jsx! { <Text>"Before error"<Nested /></Text> }
    }
    let output = text(&start_app(jsx! { <Parent /> }));
    assert!(output.contains("ERROR"));
    assert!(output.contains("Nested component error"));
    assert!(output.contains(" - Nested ("));
    assert!(output.contains(" - Parent\n"));
}

#[test]
fn clean_up_raw_mode_when_error_is_thrown() {
    #[component]
    fn Fails() -> Element {
        let stdin = use_stdin();
        use_effect(
            move || -> Result {
                stdin.set_raw_mode(true)?;
                Err(Error::new("Error after raw mode enabled"))
            },
            (),
        );
        jsx! { <Text>"Test"</Text> }
    }
    let app = start_app(jsx! { <Fails /> });
    assert_eq!(app.wait_until_exit().unwrap_err().to_string(), "Error after raw mode enabled");
    assert_eq!(app.stdin.raw_mode_changes(), [true, false]);
}

/// Panics are the closest thing to throwing something that isn't an error.
fn shows_a_panic(panic: fn(), message: &str) {
    #[component]
    fn Panics(panic: fn()) -> Element {
        panic();
        jsx! {}
    }
    let app = start_app(jsx! { <Panics panic={panic} /> });
    assert_eq!(app.wait_until_exit().unwrap_err().to_string(), message);
    assert!(text(&app).contains(&format!("ERROR  {message}")));
}

cases! { shows_a_panic:
    fn display_thrown_strings_and_reject_wait_until_exit_with_the_original_message(
        || panic!("Unable to load configuration"),
        "Unable to load configuration",
    );
    fn display_thrown_undefined_and_reject_wait_until_exit(|| std::panic::panic_any(()), "Unknown panic");
}

#[test]
fn wait_until_exit_preserves_the_original_component_error() {
    #[component]
    fn Reads() -> Result<Element> {
        std::fs::read_to_string("does not exist")?;
        Ok(jsx! {})
    }
    let error = start_app(jsx! { <Reads /> }).wait_until_exit().unwrap_err();
    let original = error.downcast_ref::<std::io::Error>().expect("the original error");
    assert_eq!(original.kind(), std::io::ErrorKind::NotFound);
}
