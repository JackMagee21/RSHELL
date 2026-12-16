// Tests for mini/buffer.rs
use super::*;

#[test]
fn undo_stack_caps_at_100_entries() {
    let mut undo = UndoStack::new();
    for i in 0..150 {
        undo.push(&[format!("line{i}")], 0, 0);
    }
    assert_eq!(undo.stack.len(), 100);
    // Oldest entries should have been dropped — the first remaining entry is #50
    assert_eq!(undo.stack[0].0[0], "line50");
}

#[test]
fn undo_stack_pop_returns_last_pushed() {
    let mut undo = UndoStack::new();
    undo.push(&["a".to_string()], 1, 2);
    undo.push(&["b".to_string()], 3, 4);
    let (lines, row, col) = undo.pop().unwrap();
    assert_eq!(lines, vec!["b".to_string()]);
    assert_eq!((row, col), (3, 4));
}

#[test]
fn cursor_moves_by_whole_characters() {
    let line = "aé😀b"; // a=1 byte, é=2, 😀=4, b=1
    assert_eq!(next_char_boundary(line, 0), 1);
    assert_eq!(next_char_boundary(line, 1), 3);
    assert_eq!(next_char_boundary(line, 3), 7);
    assert_eq!(prev_char_boundary(line, 7), 3);
    assert_eq!(prev_char_boundary(line, 3), 1);
    assert_eq!(prev_char_boundary(line, 1), 0);
}

#[test]
fn floor_char_boundary_snaps_back_inside_multibyte_chars() {
    let line = "é😀";
    assert_eq!(floor_char_boundary(line, 1), 0);
    assert_eq!(floor_char_boundary(line, 4), 2);
    assert_eq!(floor_char_boundary(line, 99), line.len());
}

// ── Failure cases

#[test]
fn cursor_helpers_stay_put_at_line_edges() {
    assert_eq!(prev_char_boundary("abc", 0), 0);
    assert_eq!(next_char_boundary("abc", 3), 3);
    assert_eq!(next_char_boundary("", 0), 0);
}
