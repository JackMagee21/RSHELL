//! Centralised path resolution for the RShell user directory layout.
//!
//!   ~/.rshell/
//!     bin/                  shims / symlinks
//!     packages/NAME/        extracted package contents
//!     registry_cache.json   cached copy of the remote registry

use std::path::PathBuf;

/// `~/.rshell`, RShell's per-user folder (falls back to `./.rshell` without a home dir).
pub fn rshell_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".rshell")
}

/// `~/.rshell/bin`, where shims go; the shell puts it first in PATH.
pub fn rshell_bin_dir() -> PathBuf {
    rshell_dir().join("bin")
}

/// `~/.rshell/packages`, one folder per installed package.
pub fn rshell_packages_dir() -> PathBuf {
    rshell_dir().join("packages")
}

/// `~/.rshell/packages/<name>`.
pub fn package_dir(name: &str) -> PathBuf {
    rshell_packages_dir().join(name)
}

/// `~/.rshell/registry_cache.json`, the cached registry.
pub fn registry_cache_path() -> PathBuf {
    rshell_dir().join("registry_cache.json")
}
