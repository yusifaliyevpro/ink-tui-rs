//! Port of Ink's `examples/suspend-terminal`.

use std::process::Command;

use ink_tui::prelude::*;

const PROMPT: &str = if cfg!(windows) {
    "echo Child process owns the terminal.& set /p line=Type something and press Enter: & call echo You typed: %line%"
} else {
    r#"printf "Child process owns the terminal.\nType something and press Enter: "; read -r line; printf "You typed: %s\n" "$line""#
};

/// The child takes over the terminal, so the app has to be suspended.
fn run_in_shell(command: &str) -> Result {
    let (shell, option) = if cfg!(windows) { ("cmd", "/C") } else { ("sh", "-c") };
    let status = Command::new(shell).args([option, command]).status()?;
    if status.success() { Ok(()) } else { Err(Error::new(format!("Child process ended with {status}"))) }
}

fn editor() -> String {
    std::env::var("EDITOR").unwrap_or_else(|_| if cfg!(windows) { "notepad" } else { "vi" }.to_owned())
}

#[component]
pub fn Example() -> Element {
    let app = use_app();
    let (counter, set_counter) = use_state(|| 0);
    let (status, set_status) = use_state(|| "ready".to_owned());

    use_input(move |input, _| match input {
        "q" => app.exit(),
        "+" => set_counter.update(|counter| counter + 1),
        "e" | "r" => {
            let command = if input == "e" { editor() } else { PROMPT.to_owned() };
            set_status.set("suspended — child owns the terminal".to_owned());
            set_status.set(match app.suspend_terminal(|| run_in_shell(&command)).flatten() {
                Ok(()) => "resumed — Ink redrew and the counter is preserved".to_owned(),
                Err(error) => format!("child failed: {error}"),
            });
        }
        _ => {}
    });

    jsx! {
        <Box flexDirection="column" borderStyle="round" paddingX={1}>
            <Text bold>"suspendTerminal() demo"</Text>
            <Text>"Counter: " <Text color="green">{counter}</Text></Text>
            <Text dimColor>{status}</Text>
            <Box marginTop={1} flexDirection="column">
                <Text>"e — open $EDITOR"</Text>
                <Text>"r — run a shell read prompt"</Text>
                <Text>"+ — increment the counter"</Text>
                <Text>"q — quit"</Text>
            </Box>
        </Box>
    }
}

fn main() -> Result {
    render(jsx! { <Example /> }).wait_until_exit()
}
