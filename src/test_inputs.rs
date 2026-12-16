//! Test-only generator of awkward user input, for "never panics" sweeps.
//!
//! Every string up to a few tokens long from a set of tricky tokens, plus a
//! fixed pseudo-random sample of longer ones (same strings on every run).

/// Characters and fragments that stress quoting, nesting and operators.
pub const SHELL_TOKENS: &[&str] = &[
    "'", "\"", "\\", "$", "(", ")", "{", "}", "|", "&", ";", "<", ">", "#", "`", " ", "\n", "a",
    "=", "*", "~", "é", "if ", "then ", "fi", "for ", "do ", "done", "$(", "${", "$((", "))",
    "2>&1",
];

/// All sequences of `tokens` up to `max_len` long, then `random` longer ones.
pub fn inputs(tokens: &[&str], max_len: usize, random: usize) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut layer = vec![String::new()];
    for _ in 0..max_len {
        layer = layer
            .iter()
            .flat_map(|s| tokens.iter().map(move |t| format!("{s}{t}")))
            .collect();
        all.extend(layer.iter().cloned());
    }
    let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed as usize
    };
    for _ in 0..random {
        let len = max_len + 1 + next() % 10;
        all.push((0..len).map(|_| tokens[next() % tokens.len()]).collect());
    }
    all
}

thread_local!(static QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// Run `f` on every input; fail naming the first input that panics.
pub fn assert_no_panic(inputs: &[String], f: impl Fn(&str)) {
    // One process-wide hook, muted per thread: swapping the hook races with parallel tests.
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !QUIET.get() {
                prev(info)
            }
        }));
    });
    QUIET.set(true);
    let bad = inputs
        .iter()
        .find(|input| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(input))).is_err());
    QUIET.set(false);
    if let Some(input) = bad {
        f(input); // panic again, now with the message
        unreachable!("{input:?} panicked once but not twice");
    }
}

#[cfg(test)]
mod tests;
