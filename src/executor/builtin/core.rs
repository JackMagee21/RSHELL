// src/executor/builtin/core.rs
use crate::shell::Shell;
use std::path::PathBuf;

pub fn builtin_cd(shell: &mut Shell, args: &[String]) -> i32 {
    let target: PathBuf = match args.get(1).map(|s| s.as_str()) {
        None | Some("~") => match dirs::home_dir() {
            Some(h) => h,
            None => {
                eprintln!("cd: cannot find home directory");
                return 1;
            }
        },
        Some("-") => match &shell.prev_dir {
            Some(p) => p.clone(),
            None => {
                eprintln!("cd: no previous directory");
                return 1;
            }
        },
        Some(path) => {
            if path.starts_with("~/") || path.starts_with("~\\") {
                dirs::home_dir().unwrap_or_default().join(&path[2..])
            } else {
                shell.cwd.join(path)
            }
        }
    };

    let target = match target.canonicalize() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("cd: {}: {}", args.get(1).unwrap_or(&String::new()), e);
            return 1;
        }
    };

    match std::env::set_current_dir(&target) {
        Ok(_) => {
            shell.prev_dir = Some(shell.cwd.clone());
            shell.cwd = target;
            0
        }
        Err(e) => {
            eprintln!("cd: {e}");
            1
        }
    }
}

pub fn builtin_pwd(shell: &Shell) -> i32 {
    println!("{}", shell.cwd.display());
    0
}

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

pub fn builtin_export(shell: &mut Shell, args: &[String]) -> i32 {
    // Handle set -e / set +e
    if args.get(1).map(|s| s.as_str()) == Some("-e") {
        shell.exit_on_error = true;
        return 0;
    }
    if args.get(1).map(|s| s.as_str()) == Some("+e") {
        shell.exit_on_error = false;
        return 0;
    }

    if args.len() == 1 {
        for (k, v) in &shell.env {
            println!("{}={}", k, v);
        }
        return 0;
    }
    for arg in &args[1..] {
        if let Some((k, v)) = arg.split_once('=') {
            let v = v.trim_matches('"').trim_matches('\'').to_string();
            shell.env.insert(k.to_string(), v.clone());
            unsafe {
                std::env::set_var(k, &v);
            }
        }
    }
    0
}

pub fn builtin_unset(shell: &mut Shell, args: &[String]) -> i32 {
    for arg in &args[1..] {
        shell.env.remove(arg);
        unsafe {
            std::env::remove_var(arg);
        }
    }
    0
}

pub fn builtin_alias(shell: &mut Shell, args: &[String]) -> i32 {
    if args.len() == 1 {
        for (k, v) in &shell.aliases {
            println!("alias {}='{}'", k, v);
        }
        return 0;
    }

    // Rejoin all args after "alias" — handles cases where the shell
    // splits "myls=ls -la" into ["myls=ls", "-la"]
    let joined = args[1..].join(" ");

    if let Some((k, v)) = joined.split_once('=') {
        let k = k.trim().trim_matches('"').trim_matches('\'').to_string();
        let v = v.trim().trim_matches('"').trim_matches('\'').to_string();
        if k.is_empty() {
            eprintln!("alias: invalid syntax");
            return 1;
        }
        shell.aliases.insert(k, v);
        shell.save_aliases();
        return 0;
    }

    // No = found — just show existing alias
    for arg in &args[1..] {
        if let Some(v) = shell.aliases.get(arg.as_str()) {
            println!("alias {}='{}'", arg, v);
        } else {
            eprintln!("alias: {}: not found", arg);
        }
    }
    0
}

pub fn builtin_unalias(shell: &mut Shell, args: &[String]) -> i32 {
    for arg in &args[1..] {
        shell.aliases.remove(arg.as_str());
    }
    0
}

pub fn builtin_history(shell: &Shell) -> i32 {
    for (i, line) in shell.history.iter().enumerate() {
        println!("{:4}  {}", i + 1, line);
    }
    0
}

/// `exit [N]`: exit with status N, or the last command's status.
pub fn builtin_exit(shell: &mut Shell, args: &[String]) -> i32 {
    let code = match args.get(1) {
        None => shell.last_exit_code,
        Some(n) => match n.parse::<i64>() {
            // Like other shells, only the low 8 bits reach the parent.
            Ok(n) => (n & 0xff) as i32,
            Err(_) => {
                eprintln!("exit: {n}: numeric argument required");
                2
            }
        },
    };
    if shell.subshell {
        // Inside $(…): end the subshell only; execution unwinds from here.
        shell.exit_requested = Some(code);
        return code;
    }
    std::process::exit(code)
}

pub fn builtin_source(shell: &mut Shell, args: &[String]) -> i32 {
    if args.len() < 2 {
        eprintln!("source: filename required");
        return 1;
    }
    let path = shell.cwd.join(&args[1]);
    match std::fs::read_to_string(&path) {
        Ok(content) => shell.run_script(&content, &args[1]),
        Err(e) => {
            eprintln!("source: {}: {e}", args[1]);
            1
        }
    }
}

pub fn builtin_clear() -> i32 {
    print!("\x1B[2J\x1B[H");
    use std::io::Write;
    std::io::stdout().flush().ok();
    0
}

pub fn builtin_sleep(args: &[String]) -> i32 {
    if args.len() < 2 {
        eprintln!("usage: sleep <seconds>");
        return 1;
    }
    match args[1].parse::<f64>() {
        Ok(secs) => {
            std::thread::sleep(std::time::Duration::from_secs_f64(secs));
            0
        }
        Err(_) => {
            eprintln!("sleep: invalid time: {}", args[1]);
            1
        }
    }
}

pub fn builtin_functions(shell: &Shell) -> i32 {
    if shell.functions.is_empty() {
        println!("No functions defined.");
        return 0;
    }
    for (name, func) in &shell.functions {
        println!("function {}() {{", name);
        for line in &func.body {
            println!("  {}", line);
        }
        println!("}}");
    }
    0
}

// ── which ─────────────────────────────────────────────────────────────────────

pub fn builtin_which(args: &[String]) -> i32 {
    if args.len() < 2 {
        eprintln!("usage: which <command> [command2 ...]");
        return 1;
    }

    let path_var = std::env::var_os("PATH").unwrap_or_default();
    let mut code = 0;

    for name in &args[1..] {
        if super::is_builtin(name) {
            println!("{}: shell builtin", name);
            continue;
        }

        let mut found = false;
        'outer: for dir in std::env::split_paths(&path_var) {
            let base = dir.join(name);
            let candidates = if cfg!(windows) {
                vec![base.clone(), dir.join(format!("{}.exe", name))]
            } else {
                vec![base]
            };
            for candidate in candidates {
                if candidate.exists() {
                    println!("{}", candidate.display().to_string().replace('\\', "/"));
                    found = true;
                    break 'outer;
                }
            }
        }

        if !found {
            eprintln!("{}: not found", name);
            code = 1;
        }
    }
    code
}

// ── pushd / popd / dirs ───────────────────────────────────────────────────────

pub fn builtin_pushd(shell: &mut Shell, args: &[String]) -> i32 {
    match args.get(1) {
        Some(dir) => {
            shell.dir_stack.push(shell.cwd.clone());
            let cd_args = vec!["cd".to_string(), dir.clone()];
            let result = builtin_cd(shell, &cd_args);
            if result != 0 {
                shell.dir_stack.pop();
                return result;
            }
        }
        None => match shell.dir_stack.pop() {
            Some(top) => {
                shell.dir_stack.push(shell.cwd.clone());
                let dir_str = top.display().to_string();
                let cd_args = vec!["cd".to_string(), dir_str];
                if builtin_cd(shell, &cd_args) != 0 {
                    shell.dir_stack.pop();
                    return 1;
                }
            }
            None => {
                eprintln!("pushd: directory stack empty");
                return 1;
            }
        },
    }
    print_dir_stack(shell);
    0
}

pub fn builtin_popd(shell: &mut Shell) -> i32 {
    match shell.dir_stack.pop() {
        Some(dir) => {
            let dir_str = dir.display().to_string();
            let cd_args = vec!["cd".to_string(), dir_str];
            let result = builtin_cd(shell, &cd_args);
            if result == 0 {
                print_dir_stack(shell);
            }
            result
        }
        None => {
            eprintln!("popd: directory stack empty");
            1
        }
    }
}

pub fn builtin_dirs(shell: &Shell) -> i32 {
    let home = dirs::home_dir()
        .map(|h| h.display().to_string())
        .unwrap_or_default();
    let cwd = shell.cwd.display().to_string();
    let cwd = if cwd.starts_with(&home) {
        cwd.replacen(&home, "~", 1)
    } else {
        cwd
    };
    print!("{}", cwd);
    for dir in shell.dir_stack.iter().rev() {
        let d = dir.display().to_string();
        let d = if d.starts_with(&home) {
            d.replacen(&home, "~", 1)
        } else {
            d
        };
        print!("  {}", d);
    }
    println!();
    0
}

fn print_dir_stack(shell: &Shell) {
    let home = dirs::home_dir()
        .map(|h| h.display().to_string())
        .unwrap_or_default();
    let cwd = shell.cwd.display().to_string();
    let cwd = if cwd.starts_with(&home) {
        cwd.replacen(&home, "~", 1)
    } else {
        cwd
    };
    print!("{}", cwd);
    for dir in shell.dir_stack.iter().rev() {
        let d = dir.display().to_string();
        let d = if d.starts_with(&home) {
            d.replacen(&home, "~", 1)
        } else {
            d
        };
        print!("  {}", d);
    }
    println!();
}

pub fn builtin_help_topic(args: &[String]) -> i32 {
    let topic = args.get(1).map(|s| s.as_str()).unwrap_or("overview");
    help_topic(topic)
}

fn help_topic(topic: &str) -> i32 {
    use super::table::Category;

    match topic {
        "overview" | "help" => print_help_overview(),
        "scripting" | "script" => print_help_scripting(),
        "all" => {
            for category in Category::ALL {
                print_help_category(category);
            }
            print_help_scripting();
        }
        _ => match Category::ALL
            .into_iter()
            .find(|c| c.topics().contains(&topic))
        {
            Some(category) => print_help_category(category),
            None => {
                eprintln!(
                    "help: unknown topic '{}' — type 'help' for a list of topics",
                    topic
                );
                return 1;
            }
        },
    }
    0
}

fn print_help_overview() {
    use super::table::{in_category, Category};

    println!(
        r#"
╔══════════════════════════════════════════════╗
║          rshell  —  Built-in Commands        ║
╚══════════════════════════════════════════════╝

  Type 'help <topic>' for details on a topic.

  Topics:"#
    );
    for category in Category::ALL {
        let examples: Vec<&str> = in_category(category).map(|b| b.names[0]).take(3).collect();
        let more = if in_category(category).count() > 3 {
            " ..."
        } else {
            ""
        };
        println!(
            "    help {:<12} {:<12}({}{})",
            category.topics()[0],
            category.title(),
            examples.join(", "),
            more
        );
    }
    println!("    help scripting    Scripting   (if, for, $VAR, globs ...)");
    println!("    help all          Show everything at once");
    println!();
}

fn print_help_category(category: super::table::Category) {
    println!();
    println!("  {}:", category.title());
    for builtin in super::table::in_category(category) {
        println!("    {:<26} {}", builtin.usage, builtin.summary);
    }
    let notes = category.notes();
    if !notes.is_empty() {
        println!();
        print!("{}", notes);
    }
    println!();
}

fn print_help_scripting() {
    println!(
        r#"
  Scripting:
    Control flow:
      if CMD; then ... fi
      if CMD; then ... else ... fi
      for VAR in ITEMS; do ... done
      while CMD; do ... done
      function name() {{ ... }}

    Expansion:
      $VAR / ${{VAR}}      variable
      $((2 + 2))         arithmetic
      $(command)         command substitution
      $#                 number of arguments
      $@  $*             all arguments
      $?                 last exit code
      $$                 current process id

    Globs:
      *                  match any characters
      ?                  match one character
      [abc]              match character class
      [a-z]              match character range

  Operators:
    |   pipe      &&  and    ||  or    ;  sequence   &  background
    >   stdout    >>  append  <  stdin  2>  stderr
"#
    );
}
