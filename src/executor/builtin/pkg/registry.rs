//! Registry types, remote fetching with a 1-hour local cache,
//! and platform selection logic.

use crate::executor::builtin::pkg::paths::registry_cache_path;
use std::collections::HashMap;

/// The registry is read from `main` on GitHub, so local edits to registry.json only reach users once pushed.
pub const REGISTRY_URL: &str =
    "https://raw.githubusercontent.com/JackMagee21/RSHELL/main/registry/registry.json";

// ── Types ─────────────────────────────────────────────────────────────────────

/// The whole registry file: every package by name.
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct Registry {
    pub version: u32,
    pub packages: HashMap<String, Package>,
}

/// One package, with a download per OS (missing = not available there).
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct Package {
    pub description: String,
    pub version: String,
    pub windows: Option<PlatformPkg>,
    pub linux: Option<PlatformPkg>,
    pub macos: Option<PlatformPkg>,
}

/// The archive to download for one OS and the binaries inside it.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct PlatformPkg {
    pub url: String,
    pub bins: Vec<BinEntry>,
}

/// One binary: its `path` inside the archive and the `shim` name it is run by.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct BinEntry {
    pub path: String,
    pub shim: String,
}

// ── Fetching ──────────────────────────────────────────────────────────────────

/// Returns the registry, using a 1-hour on-disk cache to avoid hammering the
/// remote URL on every command.
pub fn fetch_registry() -> anyhow::Result<Registry> {
    let cache = registry_cache_path();

    // Use cache if it's less than an hour old
    if let Ok(meta) = std::fs::metadata(&cache) {
        if let Ok(modified) = meta.modified() {
            if modified.elapsed().unwrap_or_default().as_secs() < 3600 {
                if let Ok(content) = std::fs::read_to_string(&cache) {
                    if let Ok(registry) = serde_json::from_str(&content) {
                        return Ok(registry);
                    }
                }
            }
        }
    }

    // Fetch fresh copy
    let content = ureq::get(REGISTRY_URL).call()?.into_string()?;

    let _ = std::fs::create_dir_all(crate::executor::builtin::pkg::paths::rshell_dir());
    let _ = std::fs::write(&cache, &content);

    Ok(serde_json::from_str(&content)?)
}

/// Returns the `PlatformPkg` appropriate for the current OS, or `None` if the
/// package has no binary for this platform.
pub fn platform_pkg(pkg: &Package) -> Option<PlatformPkg> {
    #[cfg(windows)]
    return pkg.windows.clone();

    #[cfg(target_os = "macos")]
    return pkg.macos.clone().or_else(|| pkg.linux.clone());

    #[cfg(target_os = "linux")]
    return pkg.linux.clone();
}

#[cfg(test)]
mod tests;
