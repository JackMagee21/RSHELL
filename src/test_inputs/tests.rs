use super::*;

#[test]
fn generates_every_combination_then_random_ones() {
    assert_eq!(
        inputs(&["a", "b"], 2, 0),
        ["", "a", "b", "aa", "ab", "ba", "bb"]
    );
    let with_random = inputs(&["a", "b"], 2, 5);
    assert_eq!(with_random.len(), 12);
    assert!(with_random[7..].iter().all(|s| s.len() > 2));
    assert_eq!(with_random, inputs(&["a", "b"], 2, 5), "same on every run");
}

#[test]
#[should_panic(expected = "boom")]
fn reports_a_panicking_input() {
    assert_no_panic(&inputs(&["a", "b"], 2, 0), |s| {
        if s == "ba" {
            panic!("boom");
        }
    });
}
