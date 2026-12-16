// Tests for suggest.rs: edit distance behind "did you mean?".
use super::*;

#[test]
fn levenshtein_identical_strings_is_zero() {
    assert_eq!(levenshtein("ls", "ls"), 0);
}

#[test]
fn levenshtein_counts_edits() {
    assert_eq!(levenshtein("kitten", "sitting"), 3);
    assert_eq!(levenshtein("gti", "git"), 2);
    assert_eq!(levenshtein("", "abc"), 3);
}
