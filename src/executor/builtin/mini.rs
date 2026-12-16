//! mini: a small terminal text editor. This file opens the file and runs the key loop;
//! drawing, highlighting and buffer helpers live in `mini/`.

mod buffer;
mod highlight;
mod render;

use buffer::{
    floor_char_boundary, next_char_boundary, prev_char_boundary, save, LineEndings, UndoStack,
};
use crossterm::{
    event::{self, Event, KeyCode, KeyModifiers},
    execute,
    terminal::{self},
};
use render::render;
use std::fs;
use std::io::{self, Write};

#[cfg(test)]
mod tests;

// ── Cursor helpers ────────────────────────────────────────────────────────────
//
// The cursor column is a byte offset into the line, so it must always sit on
// a character boundary or String::insert/remove will panic.

// ── Entry point ───────────────────────────────────────────────────────────────

/// `mini FILE`: Open file in built-in text editor.
pub fn builtin_mini(args: &[String]) -> i32 {
    let filename = match args.get(1) {
        Some(f) => f.clone(),
        None => {
            eprintln!("mini: usage: mini <filename>");
            return 1;
        }
    };

    // Detect file extension for syntax highlighting
    let ext = std::path::Path::new(&filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_string();

    // mini draws a full-screen UI, so it needs a real terminal. Inside a
    // pipeline stdout is captured, and the editor would hang the shell.
    use std::io::IsTerminal;
    if !io::stdout().is_terminal() {
        eprintln!("mini: stdout is not a terminal (mini can't run in a pipeline)");
        return 1;
    }

    // Load the file, or start empty if it doesn't exist yet. Any other read
    // error (permissions, not UTF-8) must stop us: opening it as empty and
    // saving would wipe the file.
    let initial = match fs::read_to_string(&filename) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => {
            eprintln!("mini: {filename}: {e}");
            return 1;
        }
    };
    let endings = LineEndings {
        crlf: initial.contains("\r\n"),
        // New files get a final newline, like most editors.
        final_newline: initial.is_empty() || initial.ends_with('\n'),
    };
    let mut lines: Vec<String> = if initial.is_empty() {
        vec![String::new()]
    } else {
        initial.lines().map(String::from).collect()
    };

    let mut row: usize = 0;
    let mut col: usize = 0;
    let mut undo = UndoStack::new();

    let mut stdout = io::stdout();
    terminal::enable_raw_mode().ok();
    execute!(stdout, terminal::EnterAlternateScreen).ok();
    stdout.flush().ok();

    render(&mut stdout, &lines, row, col, &filename, &ext);

    loop {
        if let Ok(Event::Key(key)) = event::read() {
            if key.kind != event::KeyEventKind::Press {
                continue;
            }

            match (key.modifiers, key.code) {
                // ── Save ──────────────────────────────────────
                (KeyModifiers::CONTROL, KeyCode::Char('s')) => {
                    save(&mut stdout, &filename, &lines, &endings);
                }

                // ── Undo ──────────────────────────────────────
                (KeyModifiers::CONTROL, KeyCode::Char('z')) => {
                    if let Some((prev_lines, prev_row, prev_col)) = undo.pop() {
                        lines = prev_lines;
                        row = prev_row;
                        col = prev_col;
                    }
                }

                // ── Quit ──────────────────────────────────────
                (KeyModifiers::CONTROL, KeyCode::Char('q')) => break,

                // ── Navigation ────────────────────────────────
                (_, KeyCode::Up) => {
                    if row > 0 {
                        row -= 1;
                        col = floor_char_boundary(&lines[row], col);
                    }
                }
                (_, KeyCode::Down) => {
                    if row + 1 < lines.len() {
                        row += 1;
                        col = floor_char_boundary(&lines[row], col);
                    }
                }
                (_, KeyCode::Left) => {
                    if col > 0 {
                        col = prev_char_boundary(&lines[row], col);
                    } else if row > 0 {
                        row -= 1;
                        col = lines[row].len();
                    }
                }
                (_, KeyCode::Right) => {
                    if col < lines[row].len() {
                        col = next_char_boundary(&lines[row], col);
                    } else if row + 1 < lines.len() {
                        row += 1;
                        col = 0;
                    }
                }
                (_, KeyCode::Home) => col = 0,
                (_, KeyCode::End) => col = lines[row].len(),

                // ── Editing (all push undo before mutating) ───
                (_, KeyCode::Enter) => {
                    undo.push(&lines, row, col);
                    let rest = lines[row].split_off(col);
                    lines.insert(row + 1, rest);
                    row += 1;
                    col = 0;
                }
                (_, KeyCode::Backspace) => {
                    undo.push(&lines, row, col);
                    if col > 0 {
                        col = prev_char_boundary(&lines[row], col);
                        lines[row].remove(col);
                    } else if row > 0 {
                        let cur = lines.remove(row);
                        row -= 1;
                        col = lines[row].len();
                        lines[row].push_str(&cur);
                    }
                }
                (_, KeyCode::Delete) => {
                    undo.push(&lines, row, col);
                    if col < lines[row].len() {
                        lines[row].remove(col);
                    } else if row + 1 < lines.len() {
                        let next = lines.remove(row + 1);
                        lines[row].push_str(&next);
                    }
                }

                // ── Typing ────────────────────────────────────
                (KeyModifiers::NONE | KeyModifiers::SHIFT, KeyCode::Char(c)) => {
                    undo.push(&lines, row, col);
                    lines[row].insert(col, c);
                    col += c.len_utf8();
                }

                _ => {}
            }
            render(&mut stdout, &lines, row, col, &filename, &ext);
        }
    }

    execute!(stdout, terminal::LeaveAlternateScreen).ok();
    terminal::disable_raw_mode().ok();
    while event::poll(std::time::Duration::from_millis(0)).unwrap_or(false) {
        let _ = event::read();
    }
    0
}
