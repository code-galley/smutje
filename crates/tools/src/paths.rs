// SPDX-License-Identifier: AGPL-3.0-or-later
//! Safe path resolution inside the workspace root.

use std::path::{Component, Path, PathBuf};

use crate::ToolError;

/// Resolves a model-supplied path inside `root`.
///
/// Rejects absolute paths and any `..` component. Existing ancestors (including
/// the target itself) are canonicalized so symlinks cannot be used to escape
/// the root.
pub(crate) fn resolve_path(root: &Path, path: &str) -> Result<PathBuf, ToolError> {
    let requested = Path::new(path);
    if requested.is_absolute() {
        return Err(ToolError::InvalidInput(format!(
            "absolute paths are not allowed: {path}"
        )));
    }

    let mut relative = PathBuf::new();
    for component in requested.components() {
        match component {
            Component::Normal(part) => {
                if part == ".jj" || part == ".git" {
                    return Err(ToolError::InvalidInput(format!(
                        "paths inside .jj or .git are not accessible: {path}"
                    )));
                }
                relative.push(part);
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(ToolError::InvalidInput(format!(
                    "path escapes the project root: {path}"
                )));
            }
        }
    }

    let resolved = root.join(relative);
    ensure_inside(root, &resolved, path)?;
    Ok(resolved)
}

fn ensure_inside(root: &Path, candidate: &Path, original: &str) -> Result<(), ToolError> {
    let canonical_root = root.canonicalize()?;
    let mut probe = candidate.to_path_buf();

    loop {
        match probe.canonicalize() {
            Ok(canonical) => {
                if canonical.starts_with(&canonical_root) {
                    return Ok(());
                }
                return Err(ToolError::InvalidInput(format!(
                    "path escapes the project root: {original}"
                )));
            }
            Err(_) => {
                if !probe.pop() {
                    break;
                }
            }
        }
    }

    Err(ToolError::InvalidInput(format!(
        "path escapes the project root: {original}"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_absolute_and_parent_paths() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            resolve_path(dir.path(), "/etc/passwd"),
            Err(ToolError::InvalidInput(_))
        ));
        assert!(matches!(
            resolve_path(dir.path(), "../secret"),
            Err(ToolError::InvalidInput(_))
        ));
        assert!(matches!(
            resolve_path(dir.path(), "a/../../secret"),
            Err(ToolError::InvalidInput(_))
        ));
    }

    #[test]
    fn rejects_vcs_internals() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            resolve_path(dir.path(), ".jj/repo/store"),
            Err(ToolError::InvalidInput(_))
        ));
        assert!(matches!(
            resolve_path(dir.path(), ".git/config"),
            Err(ToolError::InvalidInput(_))
        ));
    }

    #[test]
    fn resolves_relative_paths() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            resolve_path(dir.path(), "a/b.txt").unwrap(),
            dir.path().join("a/b.txt")
        );
        assert_eq!(resolve_path(dir.path(), ".").unwrap(), dir.path());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_escape() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("link")).unwrap();
        assert!(matches!(
            resolve_path(root.path(), "link/secret.txt"),
            Err(ToolError::InvalidInput(_))
        ));
    }
}
