//! Glob pattern matching for single names: `*` `?` `[abc]` `[a-z]` `[!abc]`.
//! Used by `find -name`. Word expansion globs paths with the `glob` crate
//! (see executor/expand.rs).

/// Whether the whole of `name` matches the glob `pattern`.
pub fn matches_pattern(name: &str, pattern: &str) -> bool {
    match_glob(name.as_bytes(), pattern.as_bytes())
}

fn match_glob(text: &[u8], pattern: &[u8]) -> bool {
    match (text, pattern) {
        ([], []) => true,
        (_, []) => false,
        (t, [b'*', rest @ ..]) => {
            for i in 0..=t.len() {
                if match_glob(&t[i..], rest) {
                    return true;
                }
            }
            false
        }
        ([], _) => false,
        (t, [b'[', rest @ ..]) => {
            let (matched, after_bracket) = match_bracket(t[0], rest);
            if matched {
                match_glob(&t[1..], after_bracket)
            } else {
                false
            }
        }
        ([_, t_rest @ ..], [b'?', p_rest @ ..]) => match_glob(t_rest, p_rest),
        ([tc, t_rest @ ..], [pc, p_rest @ ..]) => {
            if tc == pc {
                match_glob(t_rest, p_rest)
            } else {
                false
            }
        }
    }
}

fn match_bracket(ch: u8, pattern: &[u8]) -> (bool, &[u8]) {
    let (negate, pat) = if pattern.first() == Some(&b'!') {
        (true, &pattern[1..])
    } else {
        (false, pattern)
    };

    let mut matched = false;
    let mut i = 0;

    while i < pat.len() && pat[i] != b']' {
        if i + 2 < pat.len() && pat[i + 1] == b'-' && pat[i + 2] != b']' {
            if ch >= pat[i] && ch <= pat[i + 2] {
                matched = true;
            }
            i += 3;
        } else {
            if ch == pat[i] {
                matched = true;
            }
            i += 1;
        }
    }

    let remaining = if i < pat.len() {
        &pat[i + 1..]
    } else {
        &pat[i..]
    };
    (if negate { !matched } else { matched }, remaining)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_star() {
        assert!(matches_pattern("hello.rs", "*.rs"));
        assert!(!matches_pattern("main.py", "*.rs"));
    }

    #[test]
    fn test_question_mark() {
        assert!(matches_pattern("file1.rs", "file?.rs"));
        assert!(!matches_pattern("file10.rs", "file?.rs"));
    }

    #[test]
    fn test_bracket() {
        assert!(matches_pattern("file1.rs", "file[123].rs"));
        assert!(!matches_pattern("file4.rs", "file[123].rs"));
        assert!(matches_pattern("filea.rs", "file[a-z].rs"));
    }

    #[test]
    fn test_negate_bracket() {
        assert!(matches_pattern("file4.rs", "file[!123].rs"));
        assert!(!matches_pattern("file1.rs", "file[!123].rs"));
    }
}
