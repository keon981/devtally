use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

/// Deep enough for `~/Projects/client/team/repo`, shallow enough to stay fast.
const MAX_DEPTH: usize = 6;

/// Never hold projects of the user's own, and are slow to walk.
const SKIP: &[&str] = &[
    "node_modules", "target", "Library", "Applications", "Pods", "DerivedData", "venv",
    "__pycache__",
];

/// Finds Git working trees under `roots`. Repositories inside another project (submodules,
/// vendored checkouts) are left out unless the outer project is itself a root, and worktrees of
/// one repository are reported once.
pub fn discover(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    for root in roots {
        if let Ok(root) = root.canonicalize() {
            if has_git(&root) {
                candidates.push(root.clone());
            }
            walk(&root, 1, &mut candidates);
        }
    }
    // A `.git` folder is the main checkout; a `.git` file is a worktree or submodule. Main first,
    // so that it is the one kept.
    candidates.sort_by_key(|p| (!p.join(".git").is_dir(), p.clone()));

    let mut seen = HashSet::new();
    let mut projects: Vec<PathBuf> = candidates
        .into_iter()
        .filter(|path| match git2::Repository::open(path) {
            Ok(repo) => {
                let common = repo.commondir();
                seen.insert(common.canonicalize().unwrap_or_else(|_| common.to_path_buf()))
            }
            // Keep it: the scan then reports why it cannot be read.
            Err(_) => seen.insert(path.clone()),
        })
        .collect();
    projects.sort();
    projects
}

fn has_git(dir: &Path) -> bool {
    dir.join(".git").symlink_metadata().is_ok()
}

fn walk(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        // `file_type` does not follow symlinks, so loops are impossible.
        if !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || SKIP.contains(&name.as_ref()) {
            continue;
        }
        let path = entry.path();
        if has_git(&path) {
            found.push(path);
        } else if depth < MAX_DEPTH {
            walk(&path, depth + 1, found);
        }
    }
}
