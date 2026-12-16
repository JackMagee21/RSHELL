//! "command not found" errors, with a "did you mean?" suggestion from builtins and PATH.

/// Print "command not found" for `cmd`, plus the closest builtin or PATH name if one is within 3 edits.
pub fn command_not_found(cmd: &str) {
    eprintln!("\x1b[31mmyshell: command not found: {}\x1b[0m", cmd);
    if let Some(s) = find_closest_command(cmd) {
        eprintln!("\x1b[33m  did you mean: {}\x1b[0m", s);
    }
}

fn find_closest_command(cmd: &str) -> Option<String> {
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    let mut best: Option<(String, usize)> = None;
    let mut candidates: Vec<String> = super::all_names().map(String::from).collect();
    for dir in std::env::split_paths(&path_var) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                candidates.push(entry.file_name().to_string_lossy().to_string());
            }
        }
    }
    for candidate in &candidates {
        let dist = levenshtein(cmd, candidate);
        if dist <= 3 {
            match &best {
                None => best = Some((candidate.clone(), dist)),
                Some((_, d)) if dist < *d => best = Some((candidate.clone(), dist)),
                _ => {}
            }
        }
    }
    best.map(|(s, _)| s)
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (m, n) = (a.len(), b.len());
    let mut dp = vec![vec![0usize; n + 1]; m + 1];
    for (i, row) in dp.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in dp[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=m {
        for j in 1..=n {
            dp[i][j] = if a[i - 1] == b[j - 1] {
                dp[i - 1][j - 1]
            } else {
                1 + dp[i - 1][j].min(dp[i][j - 1]).min(dp[i - 1][j - 1])
            };
        }
    }
    dp[m][n]
}

#[cfg(test)]
mod tests;
