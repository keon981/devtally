use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use devtally_core::{
    Config,
    project::{Language, Summary},
    scan::{self, ScanEvent},
};
use dioxus::{core::spawn_forever, prelude::*};
use tokio::sync::mpsc::unbounded_channel;

#[derive(Debug, Clone, PartialEq)]
pub enum Page {
    Projects,
    Detail(PathBuf),
    Cleaning,
    Status,
    Settings,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub path: PathBuf,
    pub result: Result<Summary, String>,
    pub size: Option<u64>,
    pub languages: Vec<Language>,
}

#[derive(Debug, Clone, Default)]
pub struct Scan {
    pub running: bool,
    pub total: usize,
    pub read: usize,
    cancel: Arc<AtomicBool>,
}

/// Shared by every page. All fields are signals, so copies refer to the same state.
#[derive(Clone, Copy, PartialEq)]
pub struct App {
    pub page: Signal<Page>,
    pub config: Signal<Config>,
    pub rows: Signal<Vec<Row>>,
    pub scan: Signal<Scan>,
    pub notice: Signal<Option<String>>,
}

/// The settings as read at launch, and what went wrong with them.
#[derive(Clone)]
pub struct Loaded {
    pub config: Config,
    pub warning: Option<String>,
}

pub fn load() -> Loaded {
    let (config, warning) = match Config::default_path() {
        Some(path) => Config::load(&path),
        None => (Config::default(), Some("找不到使用者設定資料夾，設定不會保存".to_owned())),
    };
    Loaded { config, warning }
}

pub fn provide() -> App {
    let Loaded { config, warning } = use_context();
    App {
        page: use_signal(|| Page::Projects),
        config: use_signal(|| config),
        rows: use_signal(Vec::new),
        scan: use_signal(Scan::default),
        notice: use_signal(|| warning),
    }
}

impl App {
    pub fn go(mut self, page: Page) {
        self.page.set(page);
    }

    /// Changes the settings, saves them and scans again if that could change the results.
    pub fn change_config(mut self, change: impl FnOnce(&mut Config)) {
        let mut config = self.config.peek().clone();
        change(&mut config);
        if config == *self.config.peek() {
            return;
        }
        if let Some(path) = Config::default_path()
            && let Err(e) = config.save(&path)
        {
            self.notice.set(Some(format!("設定無法保存：{e}")));
        }
        let same = config.scans_like(&self.config.peek());
        self.config.set(config);
        if !same {
            self.rescan();
        }
    }

    pub fn add_folder_with_dialog(self) {
        // The dialog must be created on the main thread, which is where Dioxus runs this.
        spawn_forever(async move {
            let picked = rfd::AsyncFileDialog::new().set_title("選擇放專案的資料夾").pick_folder().await;
            if let Some(folder) = picked {
                self.change_config(|c| {
                    c.add_root(folder.path().to_path_buf());
                });
            }
        });
    }

    pub fn rescan(mut self) {
        self.scan.peek().cancel.store(true, Ordering::Relaxed);
        let config = self.config.peek().clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.scan.set(Scan { running: true, cancel: cancel.clone(), ..Scan::default() });

        let (tx, mut rx) = unbounded_channel();
        let stop = cancel.clone();
        std::thread::spawn(move || {
            scan::run(&config, &stop, |event| {
                let _ = tx.send(event);
            });
        });
        spawn_forever(async move {
            let mut events = Vec::new();
            // Taking whatever has piled up, at most ten times a second, keeps the window
            // responsive while hundreds of projects report in.
            while rx.recv_many(&mut events, usize::MAX).await > 0 {
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                self.apply(events.drain(..));
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        });
    }

    fn apply(mut self, events: impl Iterator<Item = ScanEvent>) {
        let mut rows = self.rows.write();
        let mut scan = self.scan.write();
        for event in events {
            match event {
                ScanEvent::Found(paths) => {
                    scan.total = paths.len();
                    rows.retain(|r| paths.contains(&r.path));
                }
                ScanEvent::Summary(summary) => {
                    scan.read += 1;
                    put(&mut rows, summary.path.clone(), Ok(*summary));
                }
                ScanEvent::Failed { path, error } => {
                    scan.read += 1;
                    put(&mut rows, path, Err(error));
                }
                ScanEvent::Measured { path, bytes, languages } => {
                    if let Some(row) = rows.iter_mut().find(|r| r.path == path) {
                        row.size = Some(bytes);
                        row.languages = languages;
                    }
                }
                ScanEvent::Done => scan.running = false,
            }
        }
    }
}

/// Replaces a project's result but keeps its last known measurements until new ones arrive.
fn put(rows: &mut Vec<Row>, path: PathBuf, result: Result<Summary, String>) {
    match rows.iter_mut().find(|r| r.path == path) {
        Some(row) => row.result = result,
        None => rows.push(Row { path, result, size: None, languages: Vec::new() }),
    }
}
