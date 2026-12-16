//! Installed-package metadata (meta.json in each package folder): what was installed and which shims it created.

use crate::executor::builtin::pkg::registry::BinEntry;
use std::path::Path;

/// What was installed for one package: its name, version and the binaries it shims.
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct Meta {
    pub name: String,
    pub version: String,
    pub bins: Vec<BinEntry>,
}

/// Save `meta` as `meta.json` in the package folder `dir`.
pub fn write_meta(dir: &Path, meta: &Meta) -> anyhow::Result<()> {
    let path = dir.join("meta.json");
    let contents = serde_json::to_string_pretty(meta)?;
    std::fs::write(path, contents)?;
    Ok(())
}

/// Load `meta.json` from the package folder `dir`.
pub fn read_meta(dir: &Path) -> anyhow::Result<Meta> {
    let path = dir.join("meta.json");
    let contents = std::fs::read_to_string(path)?;
    let meta = serde_json::from_str(&contents)?;
    Ok(meta)
}

#[cfg(test)]
mod tests;
