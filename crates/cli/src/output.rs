//! Where `-o` puts a file and the line the commands print about it.

use std::path::{Path, PathBuf};

/// The absolute path `output` names, or `<cwd>/<default_name>` when none is given. An existing directory gets
/// `default_name` inside it.
pub fn target(output: Option<&Path>, default_name: &str) -> Result<PathBuf, String> {
    let cwd =
        std::env::current_dir().map_err(|e| format!("cannot read the current directory: {e}"))?;
    let mut path = match output {
        Some(p) if p.is_absolute() => p.to_path_buf(),
        Some(p) => cwd.join(p),
        None => cwd.join(default_name),
    };
    if path.is_dir() {
        path = path.join(default_name);
    }
    Ok(path)
}

pub fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
}
