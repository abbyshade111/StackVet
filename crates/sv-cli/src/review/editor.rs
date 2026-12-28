//! Typing a line of words, and putting it right before it is signed (backlog 0992, at the owner's word, 28 December
//! 2026: "The edit function in sv review is very clunky - I couldn't go back and fix typos in several cases").
//!
//! Until then `edit` took a whole new line, typed from nothing, and the terminal's own line reading knows only
//! Backspace: an arrow key put `^[[D` in the words, and one wrong letter near the start meant typing it all again. Here
//! the words there now are put on the line, the arrow keys move in them, and Enter keeps what is shown. The keys are
//! read with the terminal told to hand each over as it is pressed, and it is put back as it was however this returns.
//!
//! Where that cannot be done (Windows, whose console edits a line itself; `TERM=dumb`; a test's pipe), the words there
//! now are shown above the question, and Enter keeps them.

use super::*;

/// A line being edited: its characters, and the one the cursor is before.
#[derive(Debug, Default, PartialEq, Eq)]
struct Line {
    text: Vec<char>,
    at: usize,
}

/// What a key asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Key {
    Char(char),
    Left,
    Right,
    WordLeft,
    WordRight,
    Home,
    End,
    Backspace,
    Delete,
    /// Ctrl-W: the word before the cursor.
    DeleteWord,
    /// Ctrl-U: all before the cursor.
    ClearBefore,
    /// Ctrl-K: all after it.
    ClearAfter,
    Enter,
    /// Ctrl-D: the end of input on an empty line, and Delete on any other, as a shell reads it.
    EndOfInput,
    Interrupt,
    /// A key with no meaning here.
    Nothing,
}

impl Line {
    fn of(start: &str) -> Line {
        let text: Vec<char> = start.chars().collect();
        Line {
            at: text.len(),
            text,
        }
    }

    fn before_word(&self) -> usize {
        let mut i = self.at;
        while i > 0 && self.text[i - 1].is_whitespace() {
            i -= 1;
        }
        while i > 0 && !self.text[i - 1].is_whitespace() {
            i -= 1;
        }
        i
    }

    fn after_word(&self) -> usize {
        let mut i = self.at;
        while i < self.text.len() && self.text[i].is_whitespace() {
            i += 1;
        }
        while i < self.text.len() && !self.text[i].is_whitespace() {
            i += 1;
        }
        i
    }

    fn press(&mut self, key: Key) {
        match key {
            Key::Char(c) => {
                self.text.insert(self.at, c);
                self.at += 1;
            }
            Key::Left => self.at = self.at.saturating_sub(1),
            Key::Right => self.at = (self.at + 1).min(self.text.len()),
            Key::WordLeft => self.at = self.before_word(),
            Key::WordRight => self.at = self.after_word(),
            Key::Home => self.at = 0,
            Key::End => self.at = self.text.len(),
            Key::Backspace if self.at > 0 => {
                self.at -= 1;
                self.text.remove(self.at);
            }
            Key::Delete | Key::EndOfInput if self.at < self.text.len() => {
                self.text.remove(self.at);
            }
            Key::DeleteWord => {
                let from = self.before_word();
                self.text.drain(from..self.at);
                self.at = from;
            }
            Key::ClearBefore => {
                self.text.drain(..self.at);
                self.at = 0;
            }
            Key::ClearAfter => self.text.truncate(self.at),
            _ => {}
        }
    }

    /// The rows the line fills on a screen `columns` wide, and the row and column the cursor is at. Each row starts two
    /// columns in, after `> ` on the first, and is broken here, so the terminal never breaks one itself.
    fn rows(&self, columns: usize) -> (Vec<String>, usize, usize) {
        let room = columns.max(12) - 3;
        let mut rows = vec![String::new()];
        let (mut used, mut cursor) = (0, (0, 0));
        for (i, &c) in self.text.iter().enumerate() {
            let wide = columns_of(c);
            if used + wide > room {
                rows.push(String::new());
                used = 0;
            }
            if i == self.at {
                cursor = (rows.len() - 1, used);
            }
            rows.last_mut().expect("one row at least").push(c);
            used += wide;
        }
        if self.at == self.text.len() {
            cursor = (rows.len() - 1, used);
        }
        (rows, cursor.0, cursor.1 + 2)
    }
}

/// How many columns a character takes: none for one drawn on the letter before it, two for the scripts and pictures a
/// terminal draws wide, and one for the rest.
fn columns_of(c: char) -> usize {
    match c as u32 {
        0x300..=0x36F | 0x200B..=0x200F | 0x20D0..=0x20FF | 0xFE00..=0xFE0F => 0,
        0x1100..=0x115F
        | 0x2E80..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE6F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x1F300..=0x1FAFF
        | 0x20000..=0x3FFFD => 2,
        _ => 1,
    }
}

/// Reads one key from `next`, which gives the next byte: when told to wait, whenever it comes, and otherwise only one
/// that came with the last, so the Escape key alone is told from an arrow, which starts with the same byte.
fn key(next: &mut dyn FnMut(bool) -> Result<Option<u8>>) -> Result<Key> {
    let Some(first) = next(true)? else {
        return Ok(Key::EndOfInput);
    };
    Ok(match first {
        b'\r' | b'\n' => Key::Enter,
        0x01 => Key::Home,
        0x02 => Key::Left,
        0x03 => Key::Interrupt,
        0x04 => Key::EndOfInput,
        0x05 => Key::End,
        0x06 => Key::Right,
        0x08 | 0x7F => Key::Backspace,
        0x0B => Key::ClearAfter,
        0x15 => Key::ClearBefore,
        0x17 => Key::DeleteWord,
        // A pasted tab is a space: the words are one line in a file and a report.
        b'\t' => Key::Char(' '),
        0x1B => match next(false)? {
            Some(b'b') => Key::WordLeft,
            Some(b'f') => Key::WordRight,
            Some(0x7F) => Key::DeleteWord,
            Some(b'[' | b'O') => {
                // The numbers of the sequence, then the letter that ends it.
                let mut numbers = Vec::new();
                loop {
                    match next(false)? {
                        Some(b @ (b'0'..=b'9' | b';')) => numbers.push(b),
                        Some(end) => break sequence(&numbers, end),
                        None => break Key::Nothing,
                    }
                }
            }
            _ => Key::Nothing,
        },
        0x00..=0x1F => Key::Nothing,
        _ => {
            let more = match first {
                0xC2..=0xDF => 1,
                0xE0..=0xEF => 2,
                0xF0..=0xF4 => 3,
                _ => 0,
            };
            let mut bytes = vec![first];
            for _ in 0..more {
                bytes.extend(next(true)?);
            }
            // A character that moves or hides what is on the screen is not taken: what is signed is what is seen.
            match std::str::from_utf8(&bytes)
                .ok()
                .and_then(|s| s.chars().next())
            {
                Some(c) if sv_report::one_line(&c.to_string()) == c.to_string() => Key::Char(c),
                _ => Key::Nothing,
            }
        }
    })
}

/// The key a sequence after Escape names, by its numbers and its last letter.
fn sequence(numbers: &[u8], end: u8) -> Key {
    // `1;3`, `1;5`, and their like: the arrow with Option or Control held.
    let held = numbers.contains(&b';');
    match (end, numbers) {
        (b'D', _) if held => Key::WordLeft,
        (b'C', _) if held => Key::WordRight,
        (b'D', _) => Key::Left,
        (b'C', _) => Key::Right,
        // The words are one line, however many rows it fills.
        (b'H' | b'A', _) | (b'~', b"1" | b"7") => Key::Home,
        (b'F' | b'B', _) | (b'~', b"4" | b"8") => Key::End,
        (b'~', b"3") => Key::Delete,
        _ => Key::Nothing,
    }
}

/// What the screen is sent to show the line again over what was drawn before, whose cursor was on row `was`.
fn drawn(line: &Line, was: usize, columns: usize) -> (String, usize) {
    let (rows, row, column) = line.rows(columns);
    let mut out = String::new();
    if was > 0 {
        out.push_str(&format!("\x1b[{was}A"));
    }
    out.push_str("\r\x1b[J");
    for (i, text) in rows.iter().enumerate() {
        out.push_str(if i == 0 { "> " } else { "\r\n  " });
        out.push_str(text);
    }
    let up = rows.len() - 1 - row;
    if up > 0 {
        out.push_str(&format!("\x1b[{up}A"));
    }
    out.push_str(&format!("\r\x1b[{column}C"));
    (out, row)
}

/// The end of what was typed.
#[derive(Debug, PartialEq, Eq)]
enum Ended {
    Kept(String),
    /// The input ended on an empty line.
    Input,
    Interrupted,
}

/// Goes through the keys until the line is kept, drawing it on `screen` after each.
fn edited(
    start: &str,
    next: &mut dyn FnMut(bool) -> Result<Option<u8>>,
    screen: &mut dyn Write,
    columns: &dyn Fn() -> usize,
) -> Result<Ended> {
    let mut line = Line::of(start);
    let mut row = 0;
    loop {
        let (shown, now) = drawn(&line, row, columns());
        row = now;
        screen.write_all(shown.as_bytes())?;
        screen.flush()?;
        let pressed = key(next)?;
        let ended = match pressed {
            Key::Enter => Some(Ended::Kept(
                line.text.iter().collect::<String>().trim().to_owned(),
            )),
            Key::Interrupt => Some(Ended::Interrupted),
            Key::EndOfInput if line.text.is_empty() => Some(Ended::Input),
            other => {
                line.press(other);
                None
            }
        };
        if let Some(ended) = ended {
            // Below the whole line, wherever in it the cursor was.
            line.press(Key::End);
            let (shown, _) = drawn(&line, row, columns());
            screen.write_all(shown.as_bytes())?;
            screen.write_all(b"\r\n")?;
            screen.flush()?;
            return Ok(ended);
        }
    }
}

/// Asks for a line of words, with `start` on the line to put right. Enter keeps what the line then says; `None` at the
/// end of input. An empty answer is the person leaving it, which they say by clearing the line.
pub(super) fn words(
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    asked: &str,
    start: &str,
) -> Result<Option<String>> {
    // The words there now may be the tool's, from a file: shown and edited with nothing in them that acts on the screen.
    let start = shown(start);
    #[cfg(unix)]
    if typed_ahead::ON.load(std::sync::atomic::Ordering::Relaxed)
        && std::env::var_os("TERM").is_none_or(|t| t != "dumb")
        && let Some(raw) = terminal::Raw::on(libc::STDIN_FILENO)
    {
        writeln!(
            out,
            "{asked}\n  (The arrow keys move, Backspace deletes, Ctrl-U clears, and Enter keeps the line as it is shown.)"
        )?;
        out.flush()?;
        typed_ahead::drop_if_on();
        // Bytes read and not yet used: a pasted line comes all at once. What follows the Enter in one is dropped.
        let mut read = std::collections::VecDeque::new();
        let mut next = |wait: bool| -> Result<Option<u8>> {
            if read.is_empty() && (wait || terminal::comes_soon(libc::STDIN_FILENO)) {
                let more = input.fill_buf()?.to_vec();
                input.consume(more.len());
                read.extend(more);
            }
            Ok(read.pop_front())
        };
        // Straight to the terminal: `out` writes an escape sequence out as text, and these are `sv`'s own.
        let ended = edited(&start, &mut next, &mut std::io::stdout(), &|| {
            terminal::columns(libc::STDOUT_FILENO)
        })?;
        drop(raw);
        return Ok(match ended {
            Ended::Kept(words) => Some(words),
            Ended::Input => None,
            Ended::Interrupted => {
                // As Ctrl-C at any other question: `sv` stops, and what was not signed is not recorded.
                // SAFETY: raises this process's own signal, with the terminal already put back.
                unsafe { libc::raise(libc::SIGINT) };
                // Still here, so whatever started `sv` had it ignore the signal. The person pressed it all the same.
                bail!("Stopped by Ctrl-C. What you had not signed is not recorded.");
            }
        });
    }
    if start.is_empty() {
        return ask(input, out, &format!("{asked}\n> "));
    }
    writeln!(out, "  It says now: \"{start}\"")?;
    Ok(
        ask(input, out, &format!("{asked} Press Enter to keep it.\n> "))?
            .map(|typed| if typed.is_empty() { start } else { typed }),
    )
}

/// The terminal itself: handing over each key as it is pressed, and how wide it is.
#[cfg(unix)]
pub(super) mod terminal {
    /// Puts the terminal back as it was when dropped, however the editing ends.
    pub struct Raw(libc::c_int, libc::termios);

    impl Raw {
        /// `None` when `fd` is not a terminal, or will not be told.
        pub fn on(fd: libc::c_int) -> Option<Raw> {
            // SAFETY: a zeroed termios is only written into by `tcgetattr`, and used only if that succeeds.
            let mut was: libc::termios = unsafe { std::mem::zeroed() };
            // SAFETY: a descriptor the caller holds open, and a `termios` of this function's own to fill in.
            if unsafe { libc::tcgetattr(fd, &mut was) } != 0 {
                return None;
            }
            let mut raw = was;
            raw.c_lflag &= !(libc::ICANON | libc::ECHO | libc::ISIG | libc::IEXTEN);
            raw.c_iflag &= !libc::IXON;
            raw.c_cc[libc::VMIN] = 1;
            raw.c_cc[libc::VTIME] = 0;
            // SAFETY: as above; `raw` is the terminal's own settings with those changed.
            (unsafe { libc::tcsetattr(fd, libc::TCSANOW, &raw) } == 0).then_some(Raw(fd, was))
        }
    }

    impl Drop for Raw {
        fn drop(&mut self) {
            // SAFETY: the terminal's own settings, read from the same descriptor.
            unsafe { libc::tcsetattr(self.0, libc::TCSANOW, &self.1) };
        }
    }

    /// Whether another byte comes within a twentieth of a second.
    pub fn comes_soon(fd: libc::c_int) -> bool {
        let mut poll = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one pollfd, for a descriptor the caller holds open.
        unsafe { libc::poll(&mut poll, 1, 50) > 0 }
    }

    /// How many columns the terminal has; 80 when it does not say.
    pub fn columns(fd: libc::c_int) -> usize {
        // SAFETY: a zeroed winsize is a valid one, and `ioctl` only writes into it.
        let mut size: libc::winsize = unsafe { std::mem::zeroed() };
        // SAFETY: a descriptor the caller holds open, and a `winsize` of this function's own to fill in.
        let told = unsafe { libc::ioctl(fd, libc::TIOCGWINSZ, &mut size) } == 0;
        if told && size.ws_col > 0 {
            usize::from(size.ws_col)
        } else {
            80
        }
    }
}

/// The name a person typed to sign with, once they have seen it as it will be written; `None` to go back to the
/// question. Any word was once taken as a name and signed at once, so `onwer` signed as a person called that.
pub(super) fn signing_name(
    typed: String,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<Option<String>> {
    let mut name = typed;
    loop {
        if name.eq_ignore_ascii_case(sv_check::design::OWNER) {
            return Ok(Some(name));
        }
        if is_tool(&name) {
            writeln!(
                out,
                "  The AI coding tool cannot sign. Type your own name, or `owner`."
            )?;
            return Ok(None);
        }
        // An arrow key pressed at a question leaves its own characters in what was typed.
        if shown(&name) != name {
            writeln!(
                out,
                "  That holds a key press that is not a letter. Type it again."
            )?;
            return Ok(None);
        }
        let Some(said) = ask(
            input,
            out,
            &format!(
                "  To be signed by \"{name}\", as typed. Type `yes` if that is right, or type your name again, or \
                 `owner`; Enter goes back.\n> "
            ),
        )?
        else {
            return Ok(None);
        };
        if said.eq_ignore_ascii_case("yes") {
            return Ok(Some(name));
        }
        if said.is_empty() || meaning::unsure(&said) {
            return Ok(None);
        }
        name = said;
    }
}

#[cfg(test)]
#[path = "editor_tests.rs"]
mod tests;
