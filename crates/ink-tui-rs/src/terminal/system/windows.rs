use std::io;
use std::thread;
use std::time::Duration;

use async_io::os::windows::Waitable;
use crossterm_winapi::{Console, ConsoleMode, Handle, InputRecord, ScreenBuffer};

use super::{Target, before_exit, on_resize};

/// How often to check the window size, for which there is no event outside of raw mode.
const RESIZE_INTERVAL: Duration = Duration::from_millis(50);

const ENABLE_PROCESSED_INPUT: u32 = 0x0001;
const ENABLE_LINE_INPUT: u32 = 0x0002;
const ENABLE_ECHO_INPUT: u32 = 0x0004;
const ENABLE_VIRTUAL_TERMINAL_INPUT: u32 = 0x0200;
const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
const VK_MENU: u16 = 0x12;
/// How a process ends that doesn't handle Ctrl+C.
const STATUS_CONTROL_C_EXIT: u32 = 0xC000_013A;

/// Turn on escape sequences. Returns false when the output isn't a console after all.
pub fn prepare_output(_: Target) -> bool {
    let Ok(console) = Handle::current_out_handle().map(ConsoleMode::from) else { return false };
    let Ok(mode) = console.mode() else { return false };
    mode & ENABLE_VIRTUAL_TERMINAL_PROCESSING != 0
        || console.set_mode(mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING).is_ok()
}

pub fn output_size(target: Target) -> Option<(usize, usize)> {
    if target.is_terminal() { terminal_size() } else { None }
}

pub fn terminal_size() -> Option<(usize, usize)> {
    let size = ScreenBuffer::current().ok()?.info().ok()?.terminal_size();
    // The window's edges are both part of it.
    Some((usize::try_from(size.width).ok()? + 1, usize::try_from(size.height).ok()? + 1))
}

fn input_mode() -> io::Result<ConsoleMode> {
    Handle::current_in_handle().map(ConsoleMode::from)
}

pub fn is_input_supported() -> bool {
    input_mode().and_then(|console| console.mode()).is_ok()
}

/// Remembers the console's mode from before.
#[derive(Clone)]
pub struct RawMode(u32);

impl RawMode {
    pub fn enable() -> io::Result<Self> {
        let console = input_mode()?;
        let original = console.mode()?;
        let raw = original & !(ENABLE_PROCESSED_INPUT | ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT);
        console.set_mode(raw | ENABLE_VIRTUAL_TERMINAL_INPUT)?;
        Ok(Self(original))
    }

    pub fn disable(self) -> io::Result<()> {
        input_mode()?.set_mode(self.0)
    }
}

/// Pass on input as it arrives. Never ends by itself.
pub async fn read_input(mut on_input: impl FnMut(&[u8])) -> io::Result<()> {
    let console = Console::from(Handle::current_in_handle()?);
    let input = Waitable::new(io::stdin())?;
    // Characters outside of the basic plane come as two events.
    let mut high_surrogate = None;
    loop {
        input.ready().await?;
        let mut units: Vec<u16> = high_surrogate.take().into_iter().collect();
        for record in console.read_console_input()? {
            if let InputRecord::KeyEvent(key) = record {
                // Characters entered with Alt and the number pad come when Alt is released.
                if key.u_char != 0 && (key.key_down || key.virtual_key_code == VK_MENU) {
                    units.extend(std::iter::repeat_n(key.u_char, usize::from(key.repeat_count.max(1))));
                }
            }
        }
        high_surrogate = units.pop_if(|unit| matches!(unit, 0xd800..=0xdbff));
        if !units.is_empty() {
            on_input(String::from_utf16_lossy(&units).as_bytes());
        }
    }
}

pub fn watch() {
    thread::spawn(|| {
        let mut size = terminal_size();
        loop {
            thread::sleep(RESIZE_INTERVAL);
            let next = terminal_size();
            if next != size {
                size = next;
                on_resize();
            }
        }
    });
    // Fails when the app has a handler of its own, which is then in charge.
    let _ = ctrlc::try_set_handler(|| {
        before_exit();
        std::process::exit(STATUS_CONTROL_C_EXIT.cast_signed());
    });
}
