use std::{
    collections::HashSet,
    fs,
    os::unix::fs::MetadataExt,
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use rayon::prelude::*;

/// Space a folder takes on disk, like `du`: allocated blocks, hard links counted once, symlinks
/// not followed. Returns `None` when cancelled.
pub fn disk_usage(path: &Path, cancel: &AtomicBool) -> Option<u64> {
    let links = Mutex::new(HashSet::new());
    let own = fs::symlink_metadata(path).map_or(0, |m| m.blocks() * 512);
    let total = own + folder(path, &links, cancel);
    (!cancel.load(Ordering::Relaxed)).then_some(total)
}

fn folder(dir: &Path, links: &Mutex<HashSet<(u64, u64)>>, cancel: &AtomicBool) -> u64 {
    if cancel.load(Ordering::Relaxed) {
        return 0;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut total = 0;
    let mut subfolders = Vec::new();
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            subfolders.push(entry.path());
        } else if meta.nlink() > 1 && !links.lock().unwrap().insert((meta.dev(), meta.ino())) {
            continue;
        }
        total += meta.blocks() * 512;
    }
    total + subfolders.par_iter().map(|d| folder(d, links, cancel)).sum::<u64>()
}
