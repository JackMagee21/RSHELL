// Tests for src/parser/tokenizer.rs
use super::*;

fn words(input: &str) -> Vec<String> {
    tokenize(input)
        .unwrap()
        .into_iter()
        .map(|t| match t {
            Token::Word(w) => w,
            other => panic!("expected Word, got {:?}", other),
        })
        .collect()
}

#[test]
fn plain_words_split_on_whitespace() {
    assert_eq!(words("echo hello world"), vec!["echo", "hello", "world"]);
}

#[test]
fn quoted_text_stays_in_one_raw_word() {
    assert_eq!(words("echo 'a b  c'"), vec!["echo", "'a b  c'"]);
    assert_eq!(words("echo a'b c'd"), vec!["echo", "a'b c'd"]);
    assert_eq!(words("echo 'a|b;c'"), vec!["echo", "'a|b;c'"]);
}

#[test]
fn double_quotes_with_escaped_quotes_stay_one_word() {
    assert_eq!(words(r#"echo "a \"b\" c""#), vec!["echo", r#""a \"b\" c""#]);
}

#[test]
fn substitutions_are_not_split_on_operators() {
    assert_eq!(
        words("echo $(ls | sort; echo x) $((1 + 2))"),
        vec!["echo", "$(ls | sort; echo x)", "$((1 + 2))"]
    );
    assert_eq!(
        words("echo \"$(echo \")\")\""),
        vec!["echo", "\"$(echo \")\")\""]
    );
    assert_eq!(
        words("echo `a | b` ${X}y"),
        vec!["echo", "`a | b`", "${X}y"]
    );
}

#[test]
fn escaped_space_keeps_one_word() {
    // Words keep their raw text; the expansion step removes the backslash.
    assert_eq!(words(r"echo foo\ bar"), vec!["echo", r"foo\ bar"]);
}

#[test]
fn comment_truncates_rest_of_line() {
    assert_eq!(words("echo hi # this is a comment"), vec!["echo", "hi"]);
}

#[test]
fn line_continuation_between_words_is_dropped() {
    // A '\' that starts a fresh token (i.e. after whitespace) triggers the
    // top-level line-continuation handling and disappears along with the
    // newline, leaving "a" and "b" as separate words.
    assert_eq!(words("echo a \\\nb"), vec!["echo", "a", "b"]);
}

#[test]
fn backslash_newline_inside_a_word_is_kept_raw() {
    // The word is `a`, backslash, newline, `b`; expansion removes the pair.
    assert_eq!(words("echo a\\\nb"), vec!["echo", "a\\\nb"]);
}

#[test]
fn pipe_vs_or() {
    let t = tokenize("a | b || c").unwrap();
    assert_eq!(
        t,
        vec![
            Token::Word("a".into()),
            Token::Pipe,
            Token::Word("b".into()),
            Token::Or,
            Token::Word("c".into()),
        ]
    );
}

#[test]
fn ampersand_vs_and() {
    let t = tokenize("a & b && c").unwrap();
    assert_eq!(
        t,
        vec![
            Token::Word("a".into()),
            Token::Ampersand,
            Token::Word("b".into()),
            Token::And,
            Token::Word("c".into()),
        ]
    );
}

#[test]
fn redirects() {
    let t = tokenize("a > b >> c < d").unwrap();
    assert_eq!(
        t,
        vec![
            Token::Word("a".into()),
            Token::RedirectOut,
            Token::Word("b".into()),
            Token::RedirectAppend,
            Token::Word("c".into()),
            Token::RedirectIn,
            Token::Word("d".into()),
        ]
    );
}

#[test]
fn stderr_redirects() {
    let t = tokenize("a 2> err 2>&1").unwrap();
    assert_eq!(
        t,
        vec![
            Token::Word("a".into()),
            Token::RedirectErr,
            Token::Word("err".into()),
            Token::RedirectErrOut,
        ]
    );
}

#[test]
fn digit_two_not_followed_by_redirect_is_a_word() {
    assert_eq!(words("echo 2plus2"), vec!["echo", "2plus2"]);
}

#[test]
fn semicolons_are_separate_tokens() {
    let t = tokenize("a;b").unwrap();
    assert_eq!(
        t,
        vec![
            Token::Word("a".into()),
            Token::Semicolon,
            Token::Word("b".into()),
        ]
    );
}

#[test]
fn tilde_is_left_for_expansion() {
    assert_eq!(tokenize("~").unwrap(), vec![Token::Word("~".into())]);
}

#[test]
fn comment_only_ends_its_own_line() {
    assert_eq!(
        words(
            "echo a # note
echo b"
        ),
        vec!["echo", "a", "echo", "b"]
    );
}

// ── Failure cases

#[test]
fn unterminated_quotes_and_substitutions_are_errors() {
    assert!(tokenize("echo 'abc").is_err());
    assert!(tokenize("echo \"abc").is_err());
    assert!(tokenize("echo $(ls").is_err());
    assert!(tokenize("echo ${X").is_err());
}

// ── Failure / edge cases ──────────────────────────────────────────────────────

#[test]
fn dangling_redirect_tokenizes_without_a_filename() {
    // tokenize() accepts this; the parser is what rejects a redirect with no target.
    let t = tokenize("cmd 2>").unwrap();
    assert_eq!(t, vec![Token::Word("cmd".into()), Token::RedirectErr]);
}

#[test]
fn trailing_backslash_does_not_panic() {
    assert!(tokenize("echo \\").is_ok());
}
