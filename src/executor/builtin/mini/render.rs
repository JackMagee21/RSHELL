//! Drawing mini's screen: the visible lines with highlighting, the status bar and the cursor.

use super::highlight::highlight_line;
use crossterm::{
    cursor, queue,
    style::Print,
    terminal::{self, ClearType},
};
use std::io::{self, Write};

/// Redraw the whole screen: the lines that fit around the cursor row, the status bar with the file name and position, then the cursor.
pub(super) fn render(
    stdout: &mut io::Stdout,
    lines: &[String],
    row: usize,
    col: usize,
    filename: &str,
    ext: &str,
) {
    let (term_cols, term_rows) = terminal::size().unwrap_or((80, 24));
    queue!(
        stdout,
        terminal::Clear(ClearType::All),
        cursor::MoveTo(0, 0)
    )
    .ok();

    // ── Header ────────────────────────────────────────────
    let header = format!(
        " mini — {}  (Ctrl+S save  Ctrl+Z undo  Ctrl+Q quit)",
        filename
    );
    let padded = format!("{:<width$}", header, width = term_cols as usize);
    let blank = format!("{:<width$}", "", width = term_cols as usize);
    queue!(stdout, Print(format!("\x1b[7m{}\x1b[0m\n", padded))).ok();
    queue!(stdout, Print(format!("\x1b[7m{}\x1b[0m\n", blank))).ok();

    // ── Line number gutter width ──────────────────────────
    let gutter = lines.len().to_string().len().max(3) + 1; // e.g. "  1 "
    let content_cols = (term_cols as usize).saturating_sub(gutter);

    // ── Content lines ─────────────────────────────────────
    let visible_rows = (term_rows as usize).saturating_sub(3); // 2 header + 1 status
    let start_line = row.saturating_sub(visible_rows / 2);

    for (i, line) in lines.iter().enumerate().skip(start_line).take(visible_rows) {
        let line_num = format!("{:>width$} ", i + 1, width = gutter - 1);
        let highlighted = highlight_line(line, ext);
        // Pad content area (use raw line for padding calculation, not highlighted which has escape codes)
        let padding = if line.len() < content_cols {
            " ".repeat(content_cols - line.len())
        } else {
            String::new()
        };

        if i == row {
            // Current line: dark background across full width
            queue!(
                stdout,
                Print(format!(
                    "\x1b[90m\x1b[48;5;236m{}\x1b[0m\x1b[48;5;236m{}{}\x1b[0m\n",
                    line_num, highlighted, padding
                ))
            )
            .ok();
        } else {
            queue!(
                stdout,
                Print(format!("\x1b[90m{}\x1b[0m{}\n", line_num, highlighted))
            )
            .ok();
        }
    }

    // ── Status bar (2 rows tall) ──────────────────────────
    // `col` is a byte offset; show and place the cursor by character.
    let char_col = lines[row][..col].chars().count();
    let status = format!(
        " Ln {}, Col {} | {} lines ",
        row + 1,
        char_col + 1,
        lines.len()
    );
    let padded_status = format!("{:<width$}", status, width = term_cols as usize);
    let blank_status = format!("{:<width$}", "", width = term_cols as usize);
    queue!(
        stdout,
        cursor::MoveTo(0, term_rows - 2),
        Print(format!("\x1b[7m{}\x1b[0m", blank_status)),
        cursor::MoveTo(0, term_rows - 1),
        Print(format!("\x1b[7m{}\x1b[0m", padded_status))
    )
    .ok();

    // ── Reposition cursor (offset by gutter) ──────────────
    let screen_row = (row.saturating_sub(start_line) + 2) as u16;
    let screen_col = (char_col + gutter) as u16;
    queue!(stdout, cursor::MoveTo(screen_col, screen_row)).ok();
    stdout.flush().ok();
}
