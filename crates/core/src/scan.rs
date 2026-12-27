use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

use rayon::prelude::*;

use crate::{
    config::Config,
    discover::discover,
    project::{self, Summary},
    size,
};

#[derive(Debug, Clone)]
pub enum ScanEvent {
    /// Every project of this scan; anything else on screen is stale.
    Found(Vec<PathBuf>),
    Summary(Box<Summary>),
    Failed { path: PathBuf, error: String },
    Size { path: PathBuf, bytes: u64 },
    Done,
}

/// Runs a whole scan on the calling thread (and rayon's), reporting as results arrive. Sizes come
/// last because they are by far the slowest part.
pub fn run(config: &Config, cancel: &AtomicBool, report: impl Fn(ScanEvent) + Sync) {
    let paths = discover(&config.roots);
    report(ScanEvent::Found(paths.clone()));

    let stopped = || cancel.load(Ordering::Relaxed);
    paths.par_iter().for_each(|path| {
        if stopped() {
            return;
        }
        match project::summarize(path, config) {
            Ok(summary) => report(ScanEvent::Summary(Box::new(summary))),
            Err(e) => report(ScanEvent::Failed {
                path: path.clone(),
                error: format!("{e:#}"),
            }),
        }
    });
    for path in &paths {
        if let Some(bytes) = size::disk_usage(path, cancel) {
            report(ScanEvent::Size { path: path.clone(), bytes });
        }
    }
    if !stopped() {
        report(ScanEvent::Done);
    }
}
