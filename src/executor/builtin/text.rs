//! Text output and processing: echo, head, tail, wc, sort, uniq.

/// `head [-n N] FILE`: Show first N lines (default 10).
pub fn builtin_head(args: &[String]) -> i32 {
    let mut lines = 10usize;
    let mut files = Vec::new();

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-n" => {
                i += 1;
                if let Some(n) = args.get(i) {
                    lines = n.parse().unwrap_or(10);
                }
            }
            s if s.starts_with("-n") => {
                lines = s[2..].parse().unwrap_or(10);
            }
            s if s.starts_with('-') && s[1..].chars().all(|c| c.is_ascii_digit()) => {
                lines = s[1..].parse().unwrap_or(10);
            }
            _ => files.push(args[i].clone()),
        }
        i += 1;
    }

    if files.is_empty() {
        eprintln!("usage: head [-n N] <file> [file2 ...]");
        return 1;
    }
    let multiple = files.len() > 1;
    let mut code = 0;
    for file in &files {
        let content = match std::fs::read_to_string(file) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("head: {}: {}", file, e);
                code = 1;
                continue;
            }
        };
        if multiple {
            println!("==> {} <==", file);
        }
        for line in content.lines().take(lines) {
            println!("{}", line);
        }
        if multiple {
            println!();
        }
    }
    code
}

/// `tail [-n N] FILE`: Show last N lines (default 10).
pub fn builtin_tail(args: &[String]) -> i32 {
    let mut lines = 10usize;
    let mut files = Vec::new();

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-n" => {
                i += 1;
                if let Some(n) = args.get(i) {
                    lines = n.parse().unwrap_or(10);
                }
            }
            s if s.starts_with("-n") => {
                lines = s[2..].parse().unwrap_or(10);
            }
            s if s.starts_with('-') && s[1..].chars().all(|c| c.is_ascii_digit()) => {
                lines = s[1..].parse().unwrap_or(10);
            }
            _ => files.push(args[i].clone()),
        }
        i += 1;
    }

    if files.is_empty() {
        eprintln!("usage: tail [-n N] <file> [file2 ...]");
        return 1;
    }
    let multiple = files.len() > 1;
    let mut code = 0;
    for file in &files {
        let content = match std::fs::read_to_string(file) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("tail: {}: {}", file, e);
                code = 1;
                continue;
            }
        };
        if multiple {
            println!("==> {} <==", file);
        }
        let all_lines: Vec<&str> = content.lines().collect();
        let start = all_lines.len().saturating_sub(lines);
        for line in &all_lines[start..] {
            println!("{}", line);
        }
        if multiple {
            println!();
        }
    }
    code
}

/// `wc [-lwc] FILE`: Count lines (-l), words (-w), chars (-c).
pub fn builtin_wc(args: &[String]) -> i32 {
    let mut count_lines = false;
    let mut count_words = false;
    let mut count_chars = false;
    let mut files = Vec::new();

    for arg in &args[1..] {
        if arg.starts_with('-') {
            for ch in arg.chars().skip(1) {
                match ch {
                    'l' => count_lines = true,
                    'w' => count_words = true,
                    'c' | 'm' => count_chars = true,
                    _ => {}
                }
            }
        } else {
            files.push(arg.clone());
        }
    }

    if !count_lines && !count_words && !count_chars {
        count_lines = true;
        count_words = true;
        count_chars = true;
    }

    if files.is_empty() {
        eprintln!("usage: wc [-lwc] <file> [file2 ...]");
        return 1;
    }

    let mut total_l = 0usize;
    let mut total_w = 0usize;
    let mut total_c = 0usize;
    let mut code = 0;
    let multiple = files.len() > 1;

    for file in &files {
        let content = match std::fs::read_to_string(file) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("wc: {}: {}", file, e);
                code = 1;
                continue;
            }
        };
        let l = content.lines().count();
        let w = content.split_whitespace().count();
        let c = content.chars().count();
        total_l += l;
        total_w += w;
        total_c += c;
        print_wc(l, w, c, count_lines, count_words, count_chars, file);
    }
    if multiple {
        print_wc(
            total_l,
            total_w,
            total_c,
            count_lines,
            count_words,
            count_chars,
            "total",
        );
    }
    code
}

fn print_wc(l: usize, w: usize, c: usize, cl: bool, cw: bool, cc: bool, label: &str) {
    let mut parts = Vec::new();
    if cl {
        parts.push(format!("{:>8}", l));
    }
    if cw {
        parts.push(format!("{:>8}", w));
    }
    if cc {
        parts.push(format!("{:>8}", c));
    }
    println!("{} {}", parts.join(""), label);
}

/// `sort [-rn] FILE`: Sort lines (-r reverse, -n numeric).
pub fn builtin_sort(args: &[String]) -> i32 {
    let mut reverse = false;
    let mut unique = false;
    let mut numeric = false;
    let mut files = Vec::new();

    for arg in &args[1..] {
        if arg.starts_with('-') {
            for ch in arg.chars().skip(1) {
                match ch {
                    'r' => reverse = true,
                    'u' => unique = true,
                    'n' => numeric = true,
                    _ => {}
                }
            }
        } else {
            files.push(arg.clone());
        }
    }

    if files.is_empty() {
        eprintln!("usage: sort [-rnu] <file> [file2 ...]");
        return 1;
    }

    let mut all = String::new();
    for file in &files {
        match std::fs::read_to_string(file) {
            Ok(c) => all.push_str(&c),
            Err(e) => {
                eprintln!("sort: {}: {}", file, e);
                return 1;
            }
        }
    }

    let mut lines: Vec<&str> = all.lines().collect();
    if numeric {
        lines.sort_by(|a, b| {
            let an: f64 = a.trim().parse().unwrap_or(0.0);
            let bn: f64 = b.trim().parse().unwrap_or(0.0);
            an.partial_cmp(&bn).unwrap_or(std::cmp::Ordering::Equal)
        });
    } else {
        lines.sort();
    }
    if reverse {
        lines.reverse();
    }
    if unique {
        lines.dedup();
    }
    for line in lines {
        println!("{}", line);
    }
    0
}

/// `uniq [-c] FILE`: Remove duplicate lines (-c count).
pub fn builtin_uniq(args: &[String]) -> i32 {
    let mut count = false;
    let mut unique_only = false;
    let mut repeated_only = false;
    let mut files = Vec::new();

    for arg in &args[1..] {
        if arg.starts_with('-') {
            for ch in arg.chars().skip(1) {
                match ch {
                    'c' => count = true,
                    'u' => unique_only = true,
                    'd' => repeated_only = true,
                    _ => {}
                }
            }
        } else {
            files.push(arg.clone());
        }
    }

    if files.is_empty() {
        eprintln!("usage: uniq [-cud] <file>");
        return 1;
    }

    let content = match std::fs::read_to_string(&files[0]) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("uniq: {}: {}", files[0], e);
            return 1;
        }
    };

    let lines: Vec<&str> = content.lines().collect();
    if lines.is_empty() {
        return 0;
    }

    let mut groups: Vec<(&str, usize)> = Vec::new();
    for line in &lines {
        if let Some(last) = groups.last_mut() {
            if last.0 == *line {
                last.1 += 1;
                continue;
            }
        }
        groups.push((line, 1));
    }

    for (line, n) in groups {
        if unique_only && n > 1 {
            continue;
        }
        if repeated_only && n == 1 {
            continue;
        }
        if count {
            println!("{:>7} {}", n, line);
        } else {
            println!("{}", line);
        }
    }
    0
}

/// `echo [-n] [args]`: Print text (-n no newline).
pub fn builtin_echo(args: &[String]) -> i32 {
    let mut no_newline = false;
    let mut start = 1;
    if args.get(1).map(|s| s.as_str()) == Some("-n") {
        no_newline = true;
        start = 2;
    }
    let output = args[start..]
        .join(" ")
        .replace("\\n", "\n")
        .replace("\\t", "\t");
    if no_newline {
        print!("{}", output);
    } else {
        println!("{}", output);
    }
    0
}
