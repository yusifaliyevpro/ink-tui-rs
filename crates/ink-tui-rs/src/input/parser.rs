//! Port of Ink's `input-parser`: splits raw terminal input into key presses and pastes.

const ESC: u8 = 0x1b;
const PASTE_START: &str = "\x1b[200~";
const PASTE_END: &str = "\x1b[201~";

/// Something the user did.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum InputEvent {
    /// One key, or text that arrived in one piece.
    Key(String),
    /// Text was pasted.
    Paste(String),
}

/// Where a sequence ends, or that more input is needed to tell.
enum Sequence {
    End(usize),
    Pending,
}

fn is_csi_final(byte: u8) -> bool {
    matches!(byte, 0x40..=0x7e)
}

fn parse_csi(input: &[u8], payload: usize) -> Option<Sequence> {
    for (index, &byte) in input.iter().enumerate().skip(payload) {
        // Old terminals send function keys as `ESC[[A` and `ESC[[5~`.
        if byte == b'[' && index == payload {
            continue;
        }
        // With shift, rxvt ends editing keys in `$`, which is an intermediate byte otherwise.
        let is_rxvt_shift_key = byte == b'$'
            && index == payload + 1
            && matches!(input[payload], b'2' | b'3' | b'5' | b'6' | b'7' | b'8');
        if is_rxvt_shift_key || is_csi_final(byte) {
            return Some(Sequence::End(index + 1));
        }
        if !matches!(byte, 0x20..=0x3f) {
            return None;
        }
    }
    Some(Sequence::Pending)
}

fn parse_ss3(input: &[u8], payload: usize) -> Option<Sequence> {
    for (index, &byte) in input.iter().enumerate().skip(payload) {
        if is_csi_final(byte) {
            return Some(Sequence::End(index + 1));
        }
        // Modifiers are numbers separated by semicolons.
        if byte != b';' && !byte.is_ascii_digit() {
            return None;
        }
    }
    Some(Sequence::Pending)
}

/// Parse the CSI or SS3 sequence whose type is at `index`, just after one or two `ESC`.
fn parse_control(input: &[u8], index: usize) -> Option<Sequence> {
    match input.get(index) {
        None => Some(Sequence::Pending),
        Some(b'[') => parse_csi(input, index + 1),
        Some(b'O') => parse_ss3(input, index + 1),
        Some(_) => None,
    }
}

/// Whether `input` is exactly one complete CSI or SS3 sequence.
pub fn is_complete_control_sequence(input: &str) -> bool {
    let bytes = input.as_bytes();
    if bytes.first() != Some(&ESC) {
        return false;
    }
    let index = if bytes.get(1) == Some(&ESC) { 2 } else { 1 };
    matches!(parse_control(bytes, index), Some(Sequence::End(end)) if end == bytes.len())
}

/// Parse a sequence at the start of `input`, which begins with `ESC`.
fn parse_escape(input: &str) -> Sequence {
    let bytes = input.as_bytes();
    match bytes.get(1) {
        None => Sequence::Pending,
        Some(&ESC) if bytes.len() == 2 => Sequence::Pending,
        Some(&ESC) => parse_control(bytes, 2).unwrap_or(Sequence::End(2)),
        Some(_) => parse_control(bytes, 1).unwrap_or_else(|| {
            let char_len = input[1..].chars().next().map_or(0, char::len_utf8);
            Sequence::End(1 + char_len)
        }),
    }
}

/// Holding backspace sends many bytes at once, and Ctrl+C has to be noticed in the middle of text.
/// Both become events of their own. Tabs and line breaks don't, as they can be part of pasted text.
fn split_control_bytes(text: &str, events: &mut Vec<InputEvent>) {
    let mut rest = text;
    while let Some(index) = rest.find(['\x7f', '\x08', '\x03']) {
        if index > 0 {
            events.push(InputEvent::Key(rest[..index].to_owned()));
        }
        events.push(InputEvent::Key(rest[index..=index].to_owned()));
        rest = &rest[index + 1..];
    }
    if !rest.is_empty() {
        events.push(InputEvent::Key(rest.to_owned()));
    }
}

/// Keeps incomplete sequences until the rest arrives.
#[derive(Default)]
pub struct InputParser {
    pending: String,
}

impl InputParser {
    /// Take what the terminal sent, and return what is complete.
    pub fn push(&mut self, chunk: &str) -> Vec<InputEvent> {
        let mut buffer = std::mem::take(&mut self.pending);
        buffer.push_str(chunk);
        let mut input = buffer.as_str();
        let mut events = Vec::new();
        while !input.is_empty() {
            let Some(escape) = input.find('\x1b') else {
                split_control_bytes(input, &mut events);
                break;
            };
            split_control_bytes(&input[..escape], &mut events);
            input = &input[escape..];

            let Sequence::End(end) = parse_escape(input) else {
                input.clone_into(&mut self.pending);
                break;
            };
            if &input[..end] == PASTE_START {
                let Some(len) = input[end..].find(PASTE_END) else {
                    input.clone_into(&mut self.pending);
                    break;
                };
                events.push(InputEvent::Paste(input[end..end + len].to_owned()));
                input = &input[end + len + PASTE_END.len()..];
                continue;
            }
            events.push(InputEvent::Key(input[..end].to_owned()));
            input = &input[end..];
        }
        events
    }

    /// Whether the pending input could also be a complete key, such as escape. Pastes never are.
    pub fn has_pending_escape(&self) -> bool {
        !self.pending.is_empty() && !self.pending.starts_with(PASTE_START) && self.pending != "\x1b[200"
    }

    /// Give up on waiting for the rest.
    pub fn flush_pending_escape(&mut self) -> Option<String> {
        (!self.pending.is_empty()).then(|| std::mem::take(&mut self.pending))
    }

    /// Forget incomplete input.
    pub fn reset(&mut self) {
        self.pending.clear();
    }
}
