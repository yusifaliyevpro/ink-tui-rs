//! Ink's tests that run a program in a real terminal. The program is this file again, which then runs
//! one of the functions in `programs.rs`.

mod programs;
mod terminal;

use std::time::Duration;

use libtest_mimic::{Arguments, Trial};
use terminal::Terminal;

const PROGRAM_ARGUMENT: &str = "--program=";

/// Like `#[test]`, which doesn't work here because the test runner would print into the terminal.
macro_rules! tests {
    ($($(#[$meta:meta])* fn $name:ident() $body:block)+) => {
        $($(#[$meta])* fn $name() $body)+

        fn tests() -> Vec<Trial> {
            vec![$(Trial::test(stringify!($name), || {
                $name();
                Ok(())
            })),+]
        }
    };
}

fn main() {
    // An argument comes first, because programs that start another one pass on their environment.
    let argument =
        std::env::args().find_map(|argument| argument.strip_prefix(PROGRAM_ARGUMENT).map(str::to_owned));
    if let Some(program) = argument.or_else(|| std::env::var(terminal::PROGRAM).ok()) {
        return programs::run(&program);
    }
    libtest_mimic::run(&Arguments::from_args(), tests()).exit();
}

/// Run a program until it ends and return what is visible then.
#[track_caller]
fn run(program: &str) -> String {
    Terminal::start(program).wait()
}

#[track_caller]
fn assert_prints(program: &str, text: &str) {
    let output = run(program);
    assert!(output.contains(text), "{text:?} is missing in {output:?}");
}

/// The lines that aren't empty, without indentation.
fn lines(screen: &str) -> Vec<String> {
    screen.lines().map(|line| line.trim().to_owned()).filter(|line| !line.is_empty()).collect()
}

fn in_ci(program: &str) -> String {
    Terminal::start_with(program, &[("CI", "true")]).wait()
}

tests! {
    fn exit_normally_without_unmount_or_exit() {
        assert_prints("exit_normally", "exited");
    }

    fn exit_when_dev_is_set() {
        let output = Terminal::start_with("exit_normally", &[("DEV", "true")]).wait();
        assert!(output.contains("exited"));
    }

    fn exit_on_unmount() {
        assert_prints("exit_on_unmount", "exited");
    }

    fn exit_when_app_finishes_execution() {
        assert_prints("exit_on_finish", "Counter: 5");
    }

    fn exit_on_exit() {
        assert_prints("exit_on_exit", "exited");
    }

    fn exit_on_exit_with_error() {
        assert_prints("exit_on_exit_with_error", "errored");
    }

    fn exit_on_exit_with_error_with_value_property() {
        assert_prints("exit_on_exit_with_custom_error", "errored: hello from error");
    }

    fn exit_on_exit_with_result_value() {
        assert_prints("exit_on_exit_with_result", "result:hello from ink");
    }

    fn exit_on_exit_with_object_result() {
        assert_prints("exit_on_exit_with_object", "result:hello from ink object");
    }

    fn exit_on_exit_with_raw_mode() {
        assert_prints("exit_raw_on_exit", "exited");
    }

    fn exit_on_exit_with_raw_mode_with_error() {
        assert_prints("exit_raw_on_exit_with_error", "errored");
    }

    fn exit_on_unmount_with_raw_mode() {
        assert_prints("exit_raw_on_unmount", "exited");
    }

    fn exit_with_thrown_error() {
        assert_prints("exit_with_thrown_error", "errored");
    }

    fn don_t_exit_while_raw_mode_is_active() {
        let mut terminal = Terminal::start("exit_double_raw_mode");
        terminal.wait_for("started");
        std::thread::sleep(Duration::from_millis(500));
        assert!(terminal.is_running());
        terminal.write("q");
        assert!(terminal.wait().contains("exited"));
    }

    fn exit_on_exit_with_error_and_static_output() {
        let output = run("exit_with_static");
        let lines = lines(&output);
        assert!(output.contains("errored"), "{output:?}");
        for item in ["A", "B", "C"] {
            assert_eq!(lines.iter().filter(|line| *line == item).count(), 1, "{lines:?}");
        }
    }

    fn render_only_last_frame_when_run_in_ci() {
        let output = in_ci("ci");
        for count in 0..5 {
            assert!(!output.contains(&format!("Counter: {count}")), "{output:?}");
        }
        assert!(output.contains("Counter: 5"), "{output:?}");
    }

    fn render_all_frames_if_ci_environment_variable_equals_false() {
        // Terminals on Windows only pass on what changed, so look at the screen every time.
        let terminal = Terminal::start("ci");
        for count in 0..=5 {
            terminal.wait_for(&format!("Counter: {count}"));
        }
        let output = terminal.wait();
        for item in 1..=5 {
            assert!(output.contains(&format!("#{item}")), "{output:?}");
        }
    }

    fn debug_mode_in_ci_does_not_replay_final_frame_during_unmount_teardown() {
        assert_eq!(in_ci("ci_debug").matches("Hello").count(), 2);
    }

    fn debug_mode_in_ci_keeps_final_newline_separation_after_wait_until_exit() {
        assert_eq!(lines(&in_ci("ci_debug_after_exit")), ["HelloHello", "DONE"]);
    }

    fn undefined_stream_options_use_the_default_streams() {
        let output = in_ci("default_streams");
        assert!(output.contains("Default streams: true"), "{output:?}");
    }

    fn use_stdout_write_to_stdout() {
        assert_eq!(lines(&run("use_stdout")), ["Hello from Ink to stdout", "Hello World", "exited"]);
    }

    fn use_stderr_write_to_stderr() {
        assert_eq!(lines(&run("use_stderr")), ["Hello from Ink to stderr", "Hello World", "exited"]);
    }

    fn suspend_terminal_hands_the_terminal_to_a_child_process_then_redraws_pty() {
        let (screen, output) = Terminal::start("suspend_terminal").wait_for_exit();
        let (_, after) = output.split_once("CHILD_OUTPUT").expect("the child printed something");
        assert!(output.contains("\x1b[?25h"));
        assert!(after.contains("\x1b[?25l"), "{after:?}");
        assert_eq!(lines(&screen), ["CHILD_OUTPUTInk frame"]);
    }

    fn suspend_example_reports_the_result_of_false() {
        runs_the_editor("exit 1", "child failed:", "");
    }

    fn suspend_example_reports_the_result_of_true() {
        runs_the_editor("exit 0", "resumed", "");
    }

    fn suspend_example_reports_the_result_of_printf_editor_command_ran() {
        runs_the_editor("echo editor-command-ran", "resumed", "editor-command-ran");
    }

    fn subprocess_example_retains_recent_lines_across_chunks() {
        let expected = ["Command output:", "two", "three", "four", "five", "six"];
        assert_eq!(lines(&in_ci("subprocess_lines")), expected);
    }

    fn subprocess_example_strips_ansi_sequences_across_chunks() {
        assert_eq!(lines(&in_ci("subprocess_ansi")), ["Command output:", "Red text"]);
    }

    fn subprocess_example_displays_command_launch_errors() {
        let lines = lines(&in_ci("subprocess_error"));
        assert_eq!(lines[0], "Command output:");
        assert_eq!(lines[1], programs::launch_error());
    }

    fn subprocess_example_decodes_utf_8_across_chunks() {
        assert_eq!(lines(&in_ci("subprocess_unicode")), ["Command output:", "한🙂"]);
    }

    // In a process of their own, because other tests' apps would catch what is printed here.
    fn primary_screen_cleanup_console_output_follows_the_native_console_during_unmount() {
        assert_eq!(lines(&Terminal::pipe("cleanup_log", &[])), ["cleanup log"]);
    }

    fn alternate_screen_cleanup_console_output_follows_the_native_console_during_unmount() {
        assert_eq!(lines(&Terminal::pipe("cleanup_log_on_alternate_screen", &[])), ["cleanup log"]);
    }

    fn use_window_size_falls_back_to_terminal_size_rows_when_stdout_rows_is_missing() {
        // Without a terminal, the size comes from the environment.
        let output = Terminal::pipe("window_size", &[("COLUMNS", "123"), ("LINES", "45")]);
        assert_eq!(output.trim(), "45");
    }

    /// Real keys, one after another, through everything between the keyboard and the app.
    fn reads_keys_from_the_terminal() {
        let terminal = Terminal::start("show_keys");
        terminal.wait_for("ready");
        for (input, expected) in [
            ("a", "[a]"),
            ("한", "[한]"),
            ("👩‍💻", "[👩‍💻]"),
            ("\x1b[A", "[up]"),
            ("\x1b[3~", "[delete]"),
            ("\x1b[1;5D", "[ctrl left]"),
            ("\t", "[tab]"),
            ("\r", "[return]"),
            ("\x1bb", "[meta b]"),
        ] {
            terminal.write(input);
            terminal.wait_for(expected);
        }
        terminal.write("\x1b");
        terminal.wait_for("[escape]");
        terminal.write("\x03");
        assert!(terminal.wait().contains("exited"));
    }

    fn notices_when_the_terminal_is_resized() {
        let terminal = Terminal::start("show_size");
        terminal.wait_for("[100x24]");
        terminal.resize(60, 20);
        terminal.wait_for("[60x20]");
        terminal.write("\x03");
        terminal.wait();
    }
}

fn runs_the_editor(command: &str, status: &str, printed: &str) {
    let terminal = Terminal::start_with("suspend_example", &[("EDITOR", command)]);
    terminal.wait_for("ready");
    terminal.write("e");
    terminal.wait_for(status);
    terminal.wait_for_output(printed);
    terminal.write("+");
    terminal.wait_for("Counter: 1");
    terminal.write("q");
    terminal.wait();
}
