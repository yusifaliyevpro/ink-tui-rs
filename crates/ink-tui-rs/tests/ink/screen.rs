//! A small terminal, to check what stays on screen after a series of writes. Port of Ink's
//! `reconstruct-terminal` helper. It only knows the sequences that Ink uses.

pub struct Screen {
    scrollback: Vec<String>,
    rows: Vec<Vec<char>>,
    row: usize,
    column: usize,
}

impl Screen {
    pub fn new(rows: usize) -> Self {
        Self { scrollback: Vec::new(), rows: vec![Vec::new(); rows], row: 0, column: 0 }
    }

    /// Drop rows below the cursor first, and scroll only once there are none left.
    pub fn shrink(&mut self, rows: usize) {
        while self.rows.len() > rows {
            if self.row + 1 < self.rows.len() {
                self.rows.pop();
            } else {
                self.scroll();
                self.row -= 1;
            }
        }
    }

    fn scroll(&mut self) {
        let row = self.rows.remove(0);
        self.scrollback.push(row.into_iter().collect());
    }

    fn line_feed(&mut self) {
        self.row += 1;
        if self.row == self.rows.len() {
            self.scroll();
            self.rows.push(Vec::new());
            self.row -= 1;
        }
    }

    fn put(&mut self, char: char) {
        let row = &mut self.rows[self.row];
        if row.len() <= self.column {
            row.resize(self.column + 1, ' ');
        }
        row[self.column] = char;
        self.column += 1;
    }

    /// Terminals in raw mode only move down for a line break, but apps don't turn that off.
    pub fn write(&mut self, data: &str) -> &mut Self {
        let mut rest = data;
        while let Some(char) = rest.chars().next() {
            if let Some(sequence) = rest.strip_prefix("\x1b[") {
                let end = sequence.find(|c: char| ('@'..='~').contains(&c)).expect("a complete sequence");
                self.control(&sequence[..end], sequence.as_bytes()[end]);
                rest = &sequence[end + 1..];
                continue;
            }
            match char {
                '\n' => {
                    self.line_feed();
                    self.column = 0;
                }
                '\r' => self.column = 0,
                _ => self.put(char),
            }
            rest = &rest[char.len_utf8()..];
        }
        self
    }

    fn control(&mut self, parameters: &str, command: u8) {
        let mut numbers = parameters.split(';').map(|number| number.parse::<usize>().ok());
        let first = numbers.next().flatten();
        let last_row = self.rows.len() - 1;
        let count = first.unwrap_or(1);
        match command {
            b'A' => self.row = self.row.saturating_sub(count),
            b'B' => self.row = (self.row + count).min(last_row),
            b'C' => self.column += count.max(1),
            b'E' => {
                self.row = (self.row + count).min(last_row);
                self.column = 0;
            }
            b'G' => self.column = count - 1,
            b'H' => {
                self.row = count - 1;
                self.column = numbers.next().flatten().unwrap_or(1) - 1;
            }
            b'J' => {
                self.rows[self.row].truncate(self.column);
                self.rows[self.row + 1..].fill(Vec::new());
            }
            b'K' if first == Some(2) => self.rows[self.row].clear(),
            b'K' => self.rows[self.row].truncate(self.column),
            _ => {}
        }
    }

    /// Everything that can be seen, with what was scrolled away, without empty rows at the end.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = self.scrollback.clone();
        lines.extend(self.rows.iter().map(|row| row.iter().collect::<String>()));
        while lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        lines
    }
}
