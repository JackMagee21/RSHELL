//! mini's text buffer helpers: undo history, line endings, saving, and keeping the cursor on character boundaries.

use crossterm::{
    cursor, execute,
    terminal::{self},
};
use std::fs;
use std::io::{self, Write};

/// Snapshots of the whole buffer and cursor, newest last, capped at 100.
pub(super) struct UndoStack {
    stack: Vec<(Vec<String>, usize, usize)>, // (lines, row, col)
}

/// How the file being edited separates and ends its lines, so saving
/// writes it back the same way.
pub(super) struct LineEndings {
    pub(super) crlf: bool,
    pub(super) final_newline: bool,
}

/// Write `lines` to `filename` with the original line endings; shows an error on the status line if it fails.
pub(super) fn save(
    stdout: &mut io::Stdout,
    filename: &str,
    lines: &[String],
    endings: &LineEndings,
) {
    let eol = if endings.crlf { "\r\n" } else { "\n" };
    let mut content = lines.join(eol);
    if endings.final_newline {
        content.push_str(eol);
    }
    match fs::write(filename, &content) {
        Ok(_) => {}
        Err(e) => {
            let row = terminal::size().unwrap_or((80, 24)).1 - 1;
            execute!(stdout, cursor::MoveTo(0, row)).ok();
            print!("\x1b[7m Save failed: {} \x1b[0m", e);
            stdout.flush().ok();
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
}

/// The largest char boundary in `line` at or before `col`.
pub(super) fn floor_char_boundary(line: &str, col: usize) -> usize {
    let mut col = col.min(line.len());
    while !line.is_char_boundary(col) {
        col -= 1;
    }
    col
}

/// The start of the character before `col`.
pub(super) fn prev_char_boundary(line: &str, col: usize) -> usize {
    line[..col]
        .chars()
        .next_back()
        .map_or(0, |c| col - c.len_utf8())
}

/// The start of the character after the one at `col`.
pub(super) fn next_char_boundary(line: &str, col: usize) -> usize {
    line[col..]
        .chars()
        .next()
        .map_or(col, |c| col + c.len_utf8())
}

#[cfg(test)]
mod tests;

impl UndoStack {
    /// An empty undo history.
    pub(super) fn new() -> Self {
        Self { stack: Vec::new() }
    }

    /// Record the buffer and cursor before an edit, dropping the oldest snapshot past 100.
    pub(super) fn push(&mut self, lines: &[String], row: usize, col: usize) {
        self.stack.push((lines.to_vec(), row, col));
        // Cap undo history at 100 states
        if self.stack.len() > 100 {
            self.stack.remove(0);
        }
    }

    /// The most recent snapshot, removed from the history.
    pub(super) fn pop(&mut self) -> Option<(Vec<String>, usize, usize)> {
        self.stack.pop()
    }
}
