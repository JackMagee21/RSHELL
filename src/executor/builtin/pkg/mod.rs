//! The built-in package manager: `pkg <subcommand>`, plus the `install` and `uninstall` shorthands.
//! Downloads packages from the registry on GitHub, extracts them into
//! `~/.rshell/packages/<name>/`, and creates shims in `~/.rshell/bin/`.
//! Subcommands live in `commands.rs`.

mod commands;
mod install;
mod meta;
mod paths;
mod progress;
mod registry;

pub use paths::rshell_bin_dir;

use commands::{cmd_install, cmd_list, cmd_search, cmd_uninstall, cmd_update, cmd_upgrade};

/// `pkg SUBCOMMAND`: list, search, install, uninstall, update, upgrade.
pub fn builtin_pkg(args: &[String]) -> i32 {
    match args.get(1).map(|s| s.as_str()) {
        Some("install") => cmd_install(args.get(2).map(|s| s.as_str())),
        Some("uninstall") => cmd_uninstall(args.get(2).map(|s| s.as_str())),
        Some("list") => cmd_list(),
        Some("update") => cmd_update(),
        Some("upgrade") => cmd_upgrade(args.get(2).map(|s| s.as_str())),
        Some("search") => cmd_search(args.get(2).map(|s| s.as_str())),
        _ => {
            println!("usage: pkg <command> [package]");
            println!();
            println!("commands:");
            println!("  pkg install <name>     install a package");
            println!("  pkg uninstall <name>   remove a package");
            println!("  pkg upgrade [name]     upgrade one or all packages");
            println!("  pkg list               show installed packages");
            println!("  pkg search [query]     search available packages");
            println!("  pkg update             refresh the package registry");
            1
        }
    }
}

/// `install PKG`: Download and install a package.
pub fn builtin_install(args: &[String]) -> i32 {
    cmd_install(args.get(1).map(|s| s.as_str()))
}

/// `uninstall PKG`: Remove an installed package.
pub fn builtin_uninstall(args: &[String]) -> i32 {
    cmd_uninstall(args.get(1).map(|s| s.as_str()))
}

// ── Commands ──────────────────────────────────────────────────────────────────
