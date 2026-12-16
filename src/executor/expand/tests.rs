// Tests for src/executor/expand.rs
use super::*;
use std::collections::HashMap;
use std::path::PathBuf;

fn mk_shell() -> Shell {
    Shell {
        env: HashMap::new(),
        cwd: PathBuf::from("."),
        prev_dir: None,
        history: Vec::new(),
        aliases: HashMap::new(),
        functions: HashMap::new(),
        last_exit_code: 0,
        jobs: HashMap::new(),
        dir_stack: Vec::new(),
        exit_on_error: false,
        persist: false,
        subshell: false,
        exit_requested: None,
    }
}

// ── eval_arithmetic ──────────────────────────────────────────────────────

#[test]
fn arithmetic_precedence_and_grouping() {
    assert_eq!(eval_arithmetic("2 + 3 * 4").unwrap(), 14);
    assert_eq!(eval_arithmetic("(2 + 3) * 4").unwrap(), 20);
    assert_eq!(eval_arithmetic("10 - 2 - 3").unwrap(), 5);
    assert_eq!(eval_arithmetic("2 * 3 + 4 * 5").unwrap(), 26);
}

#[test]
fn arithmetic_unary_minus() {
    assert_eq!(eval_arithmetic("-5 + 10").unwrap(), 5);
}

#[test]
fn arithmetic_division_and_modulo() {
    assert_eq!(eval_arithmetic("7 / 2").unwrap(), 3);
    assert_eq!(eval_arithmetic("7 % 2").unwrap(), 1);
}

// ── expand_word ──────────────────────────────────────────────────────────

fn words(shell: &Shell, raw: &str) -> Vec<String> {
    expand_word(shell, raw).unwrap()
}

#[test]
fn quotes_join_into_one_word_and_are_removed() {
    let shell = mk_shell();
    assert_eq!(words(&shell, r#"a"b"c'd'"#), vec!["abcd"]);
    assert_eq!(words(&shell, r#""a  b""#), vec!["a  b"]);
    assert_eq!(words(&shell, r#""""#), vec![""]);
}

#[test]
fn single_quotes_block_expansion() {
    let mut shell = mk_shell();
    shell.env.insert("HOME".into(), "/h".into());
    assert_eq!(words(&shell, "'$HOME'"), vec!["$HOME"]);
    assert_eq!(words(&shell, r#""$HOME""#), vec!["/h"]);
}

#[test]
fn backslash_escapes() {
    let shell = mk_shell();
    assert_eq!(words(&shell, r"\$HOME"), vec!["$HOME"]);
    assert_eq!(words(&shell, r#""a\"b""#), vec![r#"a"b"#]);
    // inside "…", a backslash before an ordinary char stays
    assert_eq!(
        words(
            &shell, r#""a
b""#
        ),
        vec![
            r"a
b"
        ]
    );
}

#[test]
fn variables_plain_braced_and_special() {
    let mut shell = mk_shell();
    shell.env.insert("FOO".into(), "bar".into());
    shell.last_exit_code = 42;
    assert_eq!(words(&shell, "${FOO}x"), vec!["barx"]);
    assert_eq!(words(&shell, "$FOO-$?"), vec!["bar-42"]);
    assert_eq!(words(&shell, "[$NOPE]"), vec!["[]"]);
    assert_eq!(words(&shell, "$"), vec!["$"]);
}

#[test]
fn unquoted_expansions_split_into_fields_quoted_do_not() {
    let mut shell = mk_shell();
    shell.env.insert("V".into(), "a  b c".into());
    assert_eq!(words(&shell, "$V"), vec!["a", "b", "c"]);
    assert_eq!(words(&shell, r#""$V""#), vec!["a  b c"]);
    // an empty unquoted expansion disappears; a quoted one stays
    assert_eq!(words(&shell, "$NOPE"), Vec::<String>::new());
    assert_eq!(words(&shell, r#""$NOPE""#), vec![""]);
}

#[test]
fn positional_parameters_and_quoted_at() {
    let mut shell = mk_shell();
    shell.env.insert("1".into(), "one two".into());
    shell.env.insert("2".into(), "three".into());
    assert_eq!(words(&shell, "$#"), vec!["2"]);
    assert_eq!(words(&shell, r#""$@""#), vec!["one two", "three"]);
    assert_eq!(words(&shell, "$@"), vec!["one", "two", "three"]);
    assert_eq!(words(&shell, r#""$*""#), vec!["one two three"]);
}

#[test]
fn arithmetic_with_dollar_and_bare_names() {
    let mut shell = mk_shell();
    shell.env.insert("x".into(), "10".into());
    assert_eq!(words(&shell, "$((x * 2 + 5))"), vec!["25"]);
    assert_eq!(words(&shell, "$(($x+1))"), vec!["11"]);
    assert_eq!(words(&shell, "n=$((unset_var + 1))"), vec!["n=1"]);
    assert_eq!(words(&shell, "$(( (1+2) * 3 ))"), vec!["9"]);
}

#[test]
fn tilde_expands_to_home_only_at_word_start() {
    let shell = mk_shell();
    let home = dirs::home_dir().unwrap().display().to_string();
    assert_eq!(words(&shell, "~"), vec![home.clone()]);
    assert_eq!(words(&shell, "~/x"), vec![format!("{home}/x")]);
    assert_eq!(words(&shell, "'~'"), vec!["~"]);
    assert_eq!(words(&shell, "a~"), vec!["a~"]);
}

#[test]
fn single_mode_keeps_one_string() {
    let mut shell = mk_shell();
    shell.env.insert("V".into(), "a  b *".into());
    assert_eq!(expand_word_single(&shell, "$V").unwrap(), "a  b *");
}

#[test]
fn globs_match_unquoted_patterns_only() {
    let dir = std::env::temp_dir().join("rshell_expand_globs_test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for f in ["a.rs", "b.rs", ".hidden.rs"] {
        std::fs::write(dir.join(f), "").unwrap();
    }
    let base = dir.display().to_string().replace('\\', "/");
    let shell = mk_shell();

    let got = words(&shell, &format!("{base}/*.rs"));
    assert_eq!(got, vec![format!("{base}/a.rs"), format!("{base}/b.rs")]);
    // quoted: literal
    assert_eq!(
        words(&shell, &format!("'{base}/*.rs'")),
        vec![format!("{base}/*.rs")]
    );
    // no match: literal pattern
    assert_eq!(
        words(&shell, &format!("{base}/*.zz")),
        vec![format!("{base}/*.zz")]
    );

    std::fs::remove_dir_all(&dir).unwrap();
}

// ── Failure cases

#[test]
fn arithmetic_division_by_zero_errors() {
    assert!(eval_arithmetic("1 / 0").is_err());
    assert!(eval_arithmetic("1 % 0").is_err());
    assert!(expand_word(&mk_shell(), "$((1/0))").is_err());
}

#[test]
fn arithmetic_rejects_garbage() {
    assert!(eval_arithmetic("abc").is_err());
    assert!(eval_arithmetic("1 2").is_err());
}

#[test]
fn arithmetic_overflow_is_an_error() {
    assert!(eval_arithmetic("9223372036854775807 + 1").is_err());
    assert!(eval_arithmetic("0 - 9223372036854775807 - 2").is_err());
    assert!(eval_arithmetic("9223372036854775807 * 2").is_err());
    assert!(eval_arithmetic("(0 - 9223372036854775807 - 1) / -1").is_err());
    assert!(eval_arithmetic("(0 - 9223372036854775807 - 1) % -1").is_err());
}

#[test]
fn arithmetic_unclosed_paren_is_error() {
    assert!(eval_arithmetic("(1 + 2").is_err());
}

#[test]
fn arithmetic_operator_without_operand_is_error() {
    assert!(eval_arithmetic("").is_err());
    assert!(eval_arithmetic("1 +").is_err());
    assert!(eval_arithmetic("* 3").is_err());
}

#[test]
fn unterminated_quotes_and_substitutions_are_errors() {
    let shell = mk_shell();
    assert!(expand_word(&shell, "'abc").is_err());
    assert!(expand_word(&shell, "$(echo").is_err());
    assert!(expand_word(&shell, "${FOO").is_err());
}

#[test]
fn odd_words_never_panic_expansion() {
    use crate::test_inputs::{assert_no_panic, inputs, SHELL_TOKENS};
    // No `(` or backtick: those would run commands.
    let tokens: Vec<&str> = SHELL_TOKENS
        .iter()
        .copied()
        .filter(|t| !t.contains('(') && !t.contains('`'))
        .collect();
    let mut shell = mk_shell();
    shell.env.insert("x".into(), "a b * ".into());
    assert_no_panic(&inputs(&tokens, 3, 5_000), |s| {
        let _ = expand_word(&shell, s);
        let _ = expand_word_single(&shell, s);
    });
}

#[test]
fn odd_arithmetic_never_panics() {
    use crate::test_inputs::{assert_no_panic, inputs};
    let tokens = [
        "9223372036854775807",
        "1",
        "0",
        "+",
        "-",
        "*",
        "/",
        "%",
        "(",
        ")",
        " ",
        "x",
        "$",
    ];
    assert_no_panic(&inputs(&tokens, 4, 20_000), |s| {
        let _ = eval_arithmetic(s);
    });
}
