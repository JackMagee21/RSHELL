//! Aliases and functions: alias, unalias, and functions (list defined functions).

use crate::shell::Shell;

/// `alias [k=v]`: Set or show aliases.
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

/// `unalias NAME`: Remove alias.
pub fn builtin_unalias(shell: &mut Shell, args: &[String]) -> i32 {
    for arg in &args[1..] {
        shell.aliases.remove(arg.as_str());
    }
    0
}

/// `functions`: List defined shell functions.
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
