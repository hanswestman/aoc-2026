//! Locating files in the workspace `assets/` folder, no matter whether the app is started
//! with `cargo run`, from the VS Code debugger, or by double-clicking the exe.

use std::path::{Path, PathBuf};

/// Root of the Cargo workspace (two levels above this crate's manifest).
pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn candidate_dirs(sub: &str) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        dirs.push(cwd.join(sub));
    }
    dirs.push(workspace_root().join(sub));
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        dirs.push(exe_dir.join(sub));
    }
    dirs
}

fn resolve_in(sub: &str, path: impl AsRef<Path>) -> PathBuf {
    let path = path.as_ref();
    if path.is_absolute() {
        return path.to_path_buf();
    }
    candidate_dirs(sub)
        .into_iter()
        .map(|d| d.join(path))
        .find(|p| p.exists())
        .unwrap_or_else(|| workspace_root().join(sub).join(path))
}

/// Resolve a path relative to the `assets/` folder, e.g. `asset_path("textures/checker.png")`.
/// Absolute paths are returned unchanged.
pub fn asset_path(path: impl AsRef<Path>) -> PathBuf {
    resolve_in("assets", path)
}

/// Resolve a path relative to the `inputs/` folder (puzzle inputs).
pub fn input_path(path: impl AsRef<Path>) -> PathBuf {
    resolve_in("inputs", path)
}
