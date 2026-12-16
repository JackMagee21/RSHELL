use super::*;

fn texts(text: &str) -> Vec<String> {
    split_commands(text).0.into_iter().map(|c| c.text).collect()
}

#[test]
fn one_command_per_line() {
    assert_eq!(texts("echo a\necho b\n"), vec!["echo a", "echo b"]);
}

#[test]
fn skips_blank_lines_comments_and_shebang() {
    let (chunks, open) = split_commands("#!/usr/bin/env rSHELL\n\n# note\necho hi\n");
    assert_eq!(open, None);
    assert_eq!(
        chunks,
        vec![Chunk {
            line: 4,
            text: "echo hi".into()
        }]
    );
}

#[test]
fn keeps_blocks_together_with_start_line() {
    let (chunks, _) = split_commands("echo start\nif true; then\n  echo yes\nfi\necho end");
    assert_eq!(chunks.len(), 3);
    assert_eq!(chunks[1].line, 2);
    assert_eq!(chunks[1].text, "if true; then\n  echo yes\nfi");
    assert_eq!(chunks[2].line, 5);
}

#[test]
fn keeps_multi_line_functions_together() {
    assert_eq!(
        texts("greet() {\n  echo hi\n}\ngreet"),
        vec!["greet() {\n  echo hi\n}", "greet"]
    );
}

#[test]
fn comment_lines_inside_blocks_are_dropped() {
    assert_eq!(
        texts("for x in a b; do\n  # say it\n  echo $x\ndone"),
        vec!["for x in a b; do\n  echo $x\ndone"]
    );
}

#[test]
fn backslash_newline_joins_lines() {
    assert_eq!(texts("echo one \\\n  two"), vec!["echo one   two"]);
}

#[test]
fn escaped_backslash_at_end_is_not_a_continuation() {
    assert_eq!(texts("echo a\\\\\necho b"), vec!["echo a\\\\", "echo b"]);
}

#[test]
fn quoted_text_keeps_its_newlines_and_hashes() {
    assert_eq!(
        texts("echo 'a\n# not a comment\nb'"),
        vec!["echo 'a\n# not a comment\nb'"]
    );
}

#[test]
fn trailing_pipe_continues_on_next_line() {
    assert_eq!(texts("ls |\n  sort"), vec!["ls |\n  sort"]);
}

#[test]
fn multi_line_substitutions_stay_together() {
    assert_eq!(
        texts("x=$(echo a\necho b)\necho $x"),
        vec!["x=$(echo a\necho b)", "echo $x"]
    );
    assert_eq!(texts("x=`echo a\necho b`"), vec!["x=`echo a\necho b`"]);
    assert!(!is_incomplete("echo $((1 + (2 * 3)))"));
    assert!(!is_incomplete("echo \"$(echo \")\")\""));
    assert!(!is_incomplete("x=\"$(true)\""));
    assert!(!is_incomplete("echo \"[$(echo \"in ner\")]\""));
    assert!(!is_incomplete("echo `echo \"a\"`"));
    assert!(!is_incomplete("echo $(echo ')')"));
    assert!(is_incomplete("x=\"$(echo a"));
    assert!(is_incomplete("echo $(echo \"a)\""));
}

// ── Failure cases

#[test]
fn unterminated_block_is_reported_with_its_start_line() {
    let (chunks, open) = split_commands("echo ok\nif true; then\n  echo never");
    assert_eq!(chunks.len(), 1);
    assert_eq!(open, Some(2));
}

#[test]
fn unterminated_quote_is_reported() {
    let (_, open) = split_commands("echo 'oops\necho more");
    assert_eq!(open, Some(1));
}

#[test]
fn empty_text_has_no_commands() {
    assert_eq!(split_commands(""), (vec![], None));
    assert_eq!(split_commands("\n# only a comment\n"), (vec![], None));
}

#[test]
fn non_ascii_text_does_not_panic() {
    assert!(!is_incomplete("echo héllo wörld"));
    assert_eq!(texts("echo héllo \\\nwörld"), vec!["echo héllo wörld"]);
    assert!(is_incomplete("for x in é ü; do"));
}

#[test]
fn trailing_comments_are_ignored() {
    assert_eq!(
        texts("export EDITOR=vim  # user's editor\necho one # do it\necho two"),
        vec![
            "export EDITOR=vim  # user's editor",
            "echo one # do it",
            "echo two"
        ]
    );
    // `$#` is not a comment, so the quote after it still counts as open
    assert!(is_incomplete("echo $# 'open"));
    assert!(is_incomplete("echo \"# not a comment"));
}

#[test]
fn quoted_lines_keep_trailing_spaces() {
    assert_eq!(texts("echo 'a   \nb'"), vec!["echo 'a   \nb'"]);
    assert_eq!(texts("echo a\r\necho b\r\n"), vec!["echo a", "echo b"]);
}

#[test]
fn odd_input_never_panics_the_line_splitter() {
    use crate::test_inputs::{assert_no_panic, inputs, SHELL_TOKENS};
    assert_no_panic(&inputs(SHELL_TOKENS, 3, 20_000), |s| {
        let _ = is_incomplete(s);
        let _ = split_commands(s);
    });
}

// What users type at the prompt: run now, or wait for more lines (`...`)?
const COMPLETE: &[&str] = &[
    "",
    "   ",
    "echo hi",
    "echo 'a'",
    "echo \"a\"",
    "echo a\\\\",
    "echo $(echo a)",
    "echo `a`",
    "echo $((1+2))",
    "echo ${x}",
    "echo a; echo b",
    "echo a | cat",
    "echo a && echo b",
    "echo '#'",
    "echo \"it's\"",
    "echo 'say \"hi\"'",
    "echo a # it's",
    "echo $(echo ')')",
    "x=\"$(echo \"a b\")\"",
    "if true; then echo; fi",
    "if true; then if true; then echo; fi; fi",
    "for x in a; do echo; done",
    "while false; do echo; done",
    "f() { echo; }",
    "{ echo a; }",
    "echo 🦀",
];

const INCOMPLETE: &[&str] = &[
    "echo 'a",
    "echo \"a",
    "echo `a",
    "echo a |",
    "echo a &&",
    "echo a ||",
    "echo a \\",
    "echo $(",
    "echo $(echo a",
    "echo \"$(echo a\"",
    "x=$((1 +",
    "if true; then",
    "if true; then echo",
    "if true; then if true; then echo; fi",
    "for x in a; do",
    "while true; do echo",
    "f() {",
    "{ echo a",
];

#[test]
fn prompt_input_that_is_complete() {
    let wrong: Vec<_> = COMPLETE.iter().filter(|s| is_incomplete(s)).collect();
    assert!(wrong.is_empty(), "treated as incomplete: {wrong:?}");
}

#[test]
fn prompt_input_that_continues() {
    let wrong: Vec<_> = INCOMPLETE.iter().filter(|s| !is_incomplete(s)).collect();
    assert!(wrong.is_empty(), "treated as complete: {wrong:?}");
}

// ── Known bugs: run with `cargo test -- --ignored`

#[test]
#[ignore = "known bug: keywords count anywhere on the line"]
fn keywords_as_plain_words_are_complete() {
    for s in ["echo done", "echo then", "echo do it", "echo fi {"] {
        assert!(!is_incomplete(s), "{s:?}");
    }
}

#[test]
#[ignore = "known bug: `if`/`for`/`while` without `then`/`do` yet"]
fn block_heads_wait_for_their_keyword() {
    for s in ["if true", "for x in a b", "while true"] {
        assert!(is_incomplete(s), "{s:?}");
    }
}
