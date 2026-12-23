//! Port of Ink's `examples/subprocess-output`.

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use ink_tui::ansi::strip_ansi;
use ink_tui::prelude::*;

/// Runs a command and shows the last lines it printed.
#[component]
pub fn SubprocessOutput(command: Vec<String>) -> Element {
    let (output, set_output) = use_state(String::new);

    use_effect(
        move || {
            spawn(async move {
                let child = Command::new(&command[0]).args(&command[1..]).stdout(Stdio::piped()).spawn();
                let mut child = match child {
                    Ok(child) => child,
                    Err(error) => return set_output.set(error.to_string()),
                };
                let mut lines = BufReader::new(child.stdout.take().expect("stdout is piped")).split(b'\n');

                // Reading blocks, so it happens on another thread.
                while let (Some(Ok(line)), rest) = spawn_blocking(move || (lines.next(), lines)).await {
                    lines = rest;
                    set_output.update(move |output| {
                        let output = format!("{output}\n{}", String::from_utf8_lossy(&line));
                        let recent: Vec<&str> = output.trim_start().lines().collect();
                        recent[recent.len().saturating_sub(5)..].join("\n")
                    });
                }
                let _ = child.wait();
            });
        },
        (),
    );

    jsx! {
        <Box flexDirection="column" padding={1}>
            <Text>"Command output:"</Text>
            <Box marginTop={1}>
                <Text>{strip_ansi(&output)}</Text>
            </Box>
        </Box>
    }
}

fn main() -> Result {
    let command = ["cargo", "run", "--quiet", "--example", "jest"].map(str::to_owned).to_vec();
    render(jsx! { <SubprocessOutput command={command} /> }).wait_until_exit()
}
