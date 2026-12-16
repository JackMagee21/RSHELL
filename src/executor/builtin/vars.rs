//! Environment variables: export (also `set -e`/`set +e`), unset, and env.

use crate::shell::Shell;

/// `export [VAR=VAL]`: Set or show environment variables.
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

/// `unset VAR`: Remove environment variable.
pub fn builtin_unset(shell: &mut Shell, args: &[String]) -> i32 {
    for arg in &args[1..] {
        shell.env.remove(arg);
        unsafe {
            std::env::remove_var(arg);
        }
    }
    0
}

/// `env`: Show all environment variables.
pub fn builtin_env(args: &[String]) -> i32 {
    if args.len() == 1 {
        let mut vars: Vec<(String, String)> = std::env::vars().collect();
        vars.sort_by(|a, b| a.0.cmp(&b.0));
        for (k, v) in vars {
            println!("{}={}", k, v);
        }
        return 0;
    }
    let mut extra_vars: Vec<(String, String)> = Vec::new();
    let mut cmd_start = 1;
    for (i, arg) in args[1..].iter().enumerate() {
        if let Some((k, v)) = arg.split_once('=') {
            extra_vars.push((k.to_string(), v.to_string()));
            cmd_start = i + 2;
        } else {
            break;
        }
    }
    if cmd_start >= args.len() {
        let mut vars: Vec<(String, String)> = std::env::vars().collect();
        for (k, v) in &extra_vars {
            vars.retain(|(ek, _)| ek != k);
            vars.push((k.clone(), v.clone()));
        }
        vars.sort_by(|a, b| a.0.cmp(&b.0));
        for (k, v) in vars {
            println!("{}={}", k, v);
        }
        return 0;
    }
    let mut cmd = std::process::Command::new(&args[cmd_start]);
    cmd.args(&args[cmd_start + 1..]);
    for (k, v) in extra_vars {
        cmd.env(k, v);
    }
    match cmd.status() {
        Ok(status) => status.code().unwrap_or(0),
        Err(e) => {
            eprintln!("env: {}: {}", args[cmd_start], e);
            1
        }
    }
}
