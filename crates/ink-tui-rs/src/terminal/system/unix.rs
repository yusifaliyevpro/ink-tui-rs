use std::fs::File;
use std::io;
use std::os::fd::AsFd;
use std::thread;

use async_io::Async;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::termios::{
    ControlModes, InputModes, LocalModes, OptionalActions, OutputModes, SpecialCodeIndex, Termios, tcgetattr,
    tcgetwinsize, tcsetattr,
};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM, SIGWINCH};
use signal_hook::iterator::Signals;
use signal_hook::low_level::emulate_default_handler;

use super::{Target, before_exit, on_resize};

pub fn prepare_output(_: Target) -> bool {
    true
}

fn window_size(terminal: impl AsFd) -> Option<(usize, usize)> {
    let size = tcgetwinsize(terminal).ok()?;
    (size.ws_col > 0 && size.ws_row > 0).then_some((usize::from(size.ws_col), usize::from(size.ws_row)))
}

pub fn output_size(target: Target) -> Option<(usize, usize)> {
    match target {
        Target::Stdout => window_size(io::stdout()),
        Target::Stderr => window_size(io::stderr()),
    }
}

pub fn terminal_size() -> Option<(usize, usize)> {
    window_size(File::open("/dev/tty").ok()?)
}

pub fn is_input_supported() -> bool {
    true
}

/// Remembers the terminal's settings from before.
#[derive(Clone)]
pub struct RawMode(Termios);

impl RawMode {
    /// The same settings as in Node, so line breaks still return to the first column.
    pub fn enable() -> io::Result<Self> {
        let original = tcgetattr(io::stdin())?;
        let mut raw = original.clone();
        raw.input_modes -= InputModes::BRKINT
            | InputModes::ICRNL
            | InputModes::INPCK
            | InputModes::ISTRIP
            | InputModes::IXON;
        raw.output_modes |= OutputModes::ONLCR;
        raw.control_modes |= ControlModes::CS8;
        raw.local_modes -= LocalModes::ECHO | LocalModes::ICANON | LocalModes::IEXTEN | LocalModes::ISIG;
        raw.special_codes[SpecialCodeIndex::VMIN] = 1;
        raw.special_codes[SpecialCodeIndex::VTIME] = 0;
        tcsetattr(io::stdin(), OptionalActions::Drain, &raw)?;
        Ok(Self(original))
    }

    pub fn disable(self) -> io::Result<()> {
        Ok(tcsetattr(io::stdin(), OptionalActions::Drain, &self.0)?)
    }
}

/// Whether reading would return right away.
fn is_ready(terminal: impl AsFd) -> bool {
    let mut fds = [PollFd::new(&terminal, PollFlags::IN)];
    matches!(poll(&mut fds, Some(&Timespec::default())), Ok(count) if count > 0)
}

/// Pass on input as it arrives, until its end.
pub async fn read_input(mut on_input: impl FnMut(&[u8])) -> io::Result<()> {
    // Stays in blocking mode, which other programs that share the terminal rely on.
    let input = Async::new_nonblocking(io::stdin().as_fd().try_clone_to_owned()?)?;
    let mut buffer = [0; 4096];
    loop {
        input.readable().await?;
        while is_ready(&input) {
            let len = rustix::io::read(&input, &mut buffer)?;
            if len == 0 {
                return Ok(());
            }
            on_input(&buffer[..len]);
        }
    }
}

pub fn watch() {
    let Ok(mut signals) = Signals::new([SIGWINCH, SIGINT, SIGTERM, SIGHUP]) else { return };
    thread::spawn(move || {
        for signal in signals.forever() {
            if signal == SIGWINCH {
                on_resize();
                continue;
            }
            before_exit();
            let _ = emulate_default_handler(signal);
        }
    });
}
