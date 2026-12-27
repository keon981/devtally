use std::{
    sync::mpsc::{self, RecvTimeoutError},
    time::Duration,
};

use devtally_core::status::{Machine, Monitor, Snapshot};
use tokio::sync::mpsc::unbounded_channel;

pub enum Reading {
    Machine(Machine),
    Sample(Box<Snapshot>),
    Failed(String),
}

/// Samples the machine on a thread of its own until this future is dropped.
pub async fn watch(interval: Duration, mut handle: impl FnMut(Reading)) {
    let (tx, mut rx) = unbounded_channel();
    // Dropping the future drops `_alive`, which ends the thread.
    let (_alive, stopped) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        let mut monitor = match Monitor::new() {
            Ok(monitor) => monitor,
            Err(e) => {
                let _ = tx.send(Reading::Failed(format!("{e:#}")));
                return;
            }
        };
        let _ = tx.send(Reading::Machine(monitor.machine()));
        // The first figure needs two readings; do not make the user wait a full interval.
        let mut wait = Duration::from_millis(400);
        while let Err(RecvTimeoutError::Timeout) = stopped.recv_timeout(wait) {
            let _ = tx.send(Reading::Sample(Box::new(monitor.sample())));
            wait = interval;
        }
    });
    while let Some(reading) = rx.recv().await {
        handle(reading);
    }
}
