// Tests for arithmetic.rs: `$((…))` evaluation.
use super::*;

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

// ── Failure cases

#[test]
fn arithmetic_division_by_zero_errors() {
    assert!(eval_arithmetic("1 / 0").is_err());
    assert!(eval_arithmetic("1 % 0").is_err());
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
