//! A terminal that isn't visible, with a program running in it.

use std::env::current_exe;
use std::io::{Read, Write};
use std::num::NonZero;
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

/// Names the program that a copy of this test should run.
pub const PROGRAM: &str = "INK_TUI_TEST_PROGRAM";

const TIMEOUT: Duration = Duration::from_secs(20);

struct Output {
    text: String,
    screen: vt100::Parser,
}

impl Output {
    /// What is visible, including what scrolled away.
    fn screen(&self) -> String {
        self.screen.screen().contents()
    }
}

type SharedOutput = Arc<(Mutex<Output>, Condvar)>;

fn nonzero(size: u16) -> NonZero<u16> {
    NonZero::new(size).expect("terminals have at least one cell")
}

pub struct Terminal {
    child: Box<dyn Child + Send + Sync>,
    master: Option<Box<dyn MasterPty + Send>>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    output: SharedOutput,
    reader: Option<thread::JoinHandle<()>>,
}

impl Terminal {
    pub fn start(program: &str) -> Self {
        Self::start_with(program, &[])
    }

    pub fn start_with(program: &str, variables: &[(&str, &str)]) -> Self {
        let size = PtySize { rows: 24, cols: 100, pixel_width: 0, pixel_height: 0 };
        let pair = native_pty_system().openpty(size).unwrap();
        let mut command = CommandBuilder::new(current_exe().unwrap());
        for (name, value) in [(PROGRAM, program), ("CI", "false"), ("TERM", "xterm-256color")] {
            command.env(name, value);
        }
        for (name, value) in variables {
            command.env(name, value);
        }
        let child = pair.slave.spawn_command(command).unwrap();

        let writer = Arc::new(Mutex::new(pair.master.take_writer().unwrap()));
        let output = Output {
            text: String::new(),
            screen: vt100::Parser::new(nonzero(size.rows), nonzero(size.cols), 0),
        };
        let output: SharedOutput = Arc::new((Mutex::new(output), Condvar::new()));
        let mut reader = pair.master.try_clone_reader().unwrap();
        let reader = thread::spawn({
            let (output, writer) = (Arc::clone(&output), Arc::clone(&writer));
            move || {
                let (mut bytes, mut buffer) = (Vec::new(), [0; 4096]);
                while let Ok(length @ 1..) = reader.read(&mut buffer) {
                    bytes.extend_from_slice(&buffer[..length]);
                    let valid = match std::str::from_utf8(&bytes) {
                        Ok(text) => text.len(),
                        Err(error) => error.valid_up_to(),
                    };
                    let text = String::from_utf8(bytes.drain(..valid).collect()).unwrap();
                    // Windows waits for the position of the cursor before it starts the program.
                    if text.contains("\x1b[6n") {
                        let _ = writer.lock().unwrap().write_all(b"\x1b[1;1R");
                    }
                    let mut shared = output.0.lock().unwrap();
                    shared.screen.process(text.as_bytes());
                    shared.text.push_str(&text);
                    output.1.notify_all();
                }
            }
        });
        Self { child, master: Some(pair.master), writer, output, reader: Some(reader) }
    }

    /// Run a program without any terminal and return what it printed.
    pub fn pipe(program: &str, variables: &[(&str, &str)]) -> String {
        let output = Command::new(current_exe().unwrap())
            .env(PROGRAM, program)
            .envs(variables.iter().copied())
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap()
    }

    pub fn write(&self, input: &str) {
        self.writer.lock().unwrap().write_all(input.as_bytes()).unwrap();
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        let size = PtySize { rows, cols, pixel_width: 0, pixel_height: 0 };
        self.output.0.lock().unwrap().screen.screen_mut().set_size(nonzero(rows), nonzero(cols));
        self.master.as_ref().unwrap().resize(size).unwrap();
    }

    /// Everything the program printed, with all escape sequences.
    pub fn output(&self) -> String {
        self.output.0.lock().unwrap().text.clone()
    }

    #[track_caller]
    fn wait_until(&self, what: &str, is_there: impl Fn(&Output) -> bool) {
        let (output, changed) = &*self.output;
        let output = output.lock().unwrap();
        let (output, result) =
            changed.wait_timeout_while(output, TIMEOUT, |output| !is_there(output)).unwrap();
        assert!(!result.timed_out(), "{what:?} never came, only\n{}\n{:?}", output.screen(), output.text);
    }

    /// Wait until some text is visible.
    #[track_caller]
    pub fn wait_for(&self, text: &str) {
        self.wait_until(text, |output| output.screen().contains(text));
    }

    /// Wait until the program printed something, which may be gone again.
    #[track_caller]
    pub fn wait_for_output(&self, text: &str) {
        self.wait_until(text, |output| output.text.contains(text));
    }

    pub fn is_running(&mut self) -> bool {
        self.child.try_wait().unwrap().is_none()
    }

    /// Wait until the program ends and return what is visible then.
    #[track_caller]
    pub fn wait(self) -> String {
        self.wait_for_exit().0
    }

    /// Wait until the program ends. Returns what is visible then, and everything it printed.
    #[track_caller]
    pub fn wait_for_exit(mut self) -> (String, String) {
        let start = Instant::now();
        let status = loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                break status;
            }
            assert!(start.elapsed() < TIMEOUT, "still running after {:?}", self.output());
            thread::sleep(Duration::from_millis(5));
        };
        // Closing the terminal sends the rest of the output.
        drop(self.master.take());
        self.reader.take().unwrap().join().unwrap();
        assert!(status.success(), "{status:?} after {:?}", self.output());
        let output = self.output.0.lock().unwrap();
        (output.screen(), output.text.clone())
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}
