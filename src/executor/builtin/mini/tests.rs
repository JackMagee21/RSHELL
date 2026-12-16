// Tests for mini.rs: the entry point.
use super::*;

// ── Failure cases

#[test]
fn mini_refuses_to_run_without_a_terminal() {
    // `cargo test` captures stdout, so it is not a terminal here.
    use std::io::IsTerminal;
    if std::io::stdout().is_terminal() {
        return;
    }
    assert_eq!(builtin_mini(&["mini".into(), "whatever.txt".into()]), 1);
}
