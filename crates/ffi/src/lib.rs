//! The engine as the SwiftUI app sees it.
//!
//! Everything here blocks until it is done, so the app calls it off the main thread. Types are
//! spelled out instead of reusing the engine's, because Swift needs plain ones (`u64`, `String`).

use std::{
    fmt,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use chrono::{Local, NaiveDate, NaiveTime, TimeZone};
use devtally_core::{clean, config, network, project, scan, status};

uniffi::setup_scaffolding!();

/// Always a message fit for showing.
#[derive(Debug, uniffi::Error)]
#[uniffi(flat_error)]
pub enum EngineError {
    Failed(String),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Self::Failed(message) = self;
        f.write_str(message)
    }
}

impl std::error::Error for EngineError {}

impl From<anyhow::Error> for EngineError {
    fn from(error: anyhow::Error) -> Self {
        Self::Failed(format!("{error:#}"))
    }
}

/// Shared with a running scan to stop it.
#[derive(Default, uniffi::Object)]
pub struct CancelToken(AtomicBool);

#[uniffi::export]
impl CancelToken {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

// ---------------------------------------------------------------- preferences

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Appearance {
    System,
    Light,
    Dark,
}

/// How the main window's glass looks, in the words of System Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Finish {
    System,
    Clear,
    Tinted,
    Solid,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Preferences {
    pub roots: Vec<String>,
    pub emails: Vec<String>,
    pub session_gap_minutes: u32,
    pub menu_bar: bool,
    pub appearance: Appearance,
    pub finish: Finish,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct LoadedPreferences {
    pub preferences: Preferences,
    /// What went wrong while reading them, if anything.
    pub warning: Option<String>,
}

impl From<config::Config> for Preferences {
    fn from(c: config::Config) -> Self {
        Self {
            roots: c.roots.iter().map(text).collect(),
            emails: c.emails.into_iter().collect(),
            session_gap_minutes: c.session_gap_minutes,
            menu_bar: c.menu_bar,
            appearance: match c.appearance {
                config::Appearance::System => Appearance::System,
                config::Appearance::Light => Appearance::Light,
                config::Appearance::Dark => Appearance::Dark,
            },
            finish: match c.finish {
                config::Finish::System => Finish::System,
                config::Finish::Clear => Finish::Clear,
                config::Finish::Tinted => Finish::Tinted,
                config::Finish::Solid => Finish::Solid,
            },
        }
    }
}

impl From<Preferences> for config::Config {
    fn from(s: Preferences) -> Self {
        Self {
            roots: s.roots.into_iter().map(PathBuf::from).collect(),
            emails: s.emails.into_iter().collect(),
            session_gap_minutes: s.session_gap_minutes,
            menu_bar: s.menu_bar,
            appearance: match s.appearance {
                Appearance::System => config::Appearance::System,
                Appearance::Light => config::Appearance::Light,
                Appearance::Dark => config::Appearance::Dark,
            },
            finish: match s.finish {
                Finish::System => config::Finish::System,
                Finish::Clear => config::Finish::Clear,
                Finish::Tinted => config::Finish::Tinted,
                Finish::Solid => config::Finish::Solid,
            },
        }
    }
}

#[uniffi::export]
pub fn load_preferences() -> LoadedPreferences {
    let (config, warning) = match config::Config::default_path() {
        Some(path) => config::Config::load(&path),
        None => (
            config::Config::default(),
            Some("找不到使用者設定資料夾，設定不會保存".to_owned()),
        ),
    };
    LoadedPreferences {
        preferences: config.into(),
        warning,
    }
}

#[uniffi::export]
pub fn save_preferences(preferences: Preferences) -> Result<(), EngineError> {
    let path = config::Config::default_path()
        .ok_or_else(|| EngineError::Failed("找不到使用者設定資料夾".into()))?;
    Ok(config::Config::from(preferences).save(&path)?)
}

/// Adds a folder unless one already covers it, and drops folders the new one covers.
#[uniffi::export]
pub fn adding_root(preferences: Preferences, path: String) -> Preferences {
    let mut config = config::Config::from(preferences);
    config.add_root(path.into());
    config.into()
}

/// Adds an e-mail in the form it is compared in. Unusable input changes nothing.
#[uniffi::export]
pub fn adding_email(preferences: Preferences, email: String) -> Preferences {
    let mut config = config::Config::from(preferences);
    config.add_email(&email);
    config.into()
}

/// Whether a scan could turn out differently under these preferences.
#[uniffi::export]
pub fn needs_rescan(old: Preferences, new: Preferences) -> bool {
    !config::Config::from(old).scans_like(&new.into())
}

/// Folders on this Mac that commonly hold projects.
#[uniffi::export]
pub fn suggested_roots() -> Vec<String> {
    config::suggested_roots().iter().map(text).collect()
}

/// The addresses Git itself is set up to commit with.
#[uniffi::export]
pub fn git_emails() -> Vec<String> {
    project::git_emails().into_iter().collect()
}

// ---------------------------------------------------------------- projects

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ProjectSummary {
    pub path: String,
    pub name: String,
    /// `None` when HEAD is not on a branch.
    pub branch: Option<String>,
    pub last_commit: Option<SystemTime>,
    pub commits: u64,
    pub my_commits: u64,
    pub my_minutes: i64,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Language {
    pub name: String,
    pub code: u64,
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum ProjectEvent {
    /// Every project of this scan; any other on screen is stale.
    Found {
        paths: Vec<String>,
    },
    Read {
        summary: ProjectSummary,
    },
    Failed {
        path: String,
        message: String,
    },
    Measured {
        path: String,
        bytes: u64,
        languages: Vec<Language>,
    },
}

#[uniffi::export(rust, foreign)]
pub trait ProjectListener: Send + Sync {
    fn on_event(&self, event: ProjectEvent);
}

/// Returns when the scan is finished or cancelled. The listener is called from several threads.
#[uniffi::export]
pub fn scan_projects(
    preferences: Preferences,
    cancel: Arc<CancelToken>,
    listener: Arc<dyn ProjectListener>,
) {
    scan::run(&preferences.into(), &cancel.0, |event| {
        listener.on_event(match event {
            scan::ScanEvent::Found(paths) => ProjectEvent::Found {
                paths: paths.iter().map(text).collect(),
            },
            scan::ScanEvent::Summary(s) => ProjectEvent::Read {
                summary: ProjectSummary {
                    path: text(&s.path),
                    name: s.name,
                    branch: s.branch,
                    last_commit: s.last_commit.map(time),
                    commits: s.commits as u64,
                    my_commits: s.my_commits as u64,
                    my_minutes: s.my_minutes,
                },
            },
            scan::ScanEvent::Failed { path, error } => ProjectEvent::Failed {
                path: text(&path),
                message: error,
            },
            scan::ScanEvent::Measured {
                path,
                bytes,
                languages,
            } => ProjectEvent::Measured {
                path: text(&path),
                bytes,
                languages: plain(languages),
            },
            // The return of this function says so.
            scan::ScanEvent::Done => return,
        });
    });
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ProjectDetail {
    pub commits: u64,
    pub my_commits: u64,
    pub my_minutes: i64,
    pub my_added: u64,
    pub my_deleted: u64,
    /// Days with commits, oldest first; the whole history, whatever `days` was asked for.
    pub calendar: Vec<Day>,
    pub files: Vec<FileChanges>,
    pub people: Vec<Person>,
    pub languages: Vec<Language>,
    /// Set when only this many of the newest commits were compared line by line.
    pub diffed_only: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Day {
    /// Midnight at its start, local time.
    pub date: SystemTime,
    pub mine: u64,
    pub others: u64,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FileChanges {
    pub path: String,
    pub commits: u64,
    pub added: u64,
    pub deleted: u64,
    pub exists: bool,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Person {
    pub name: String,
    pub email: String,
    pub commits: u64,
    pub me: bool,
}

/// `days` of `None` covers the whole history.
#[uniffi::export]
pub fn project_detail(
    path: String,
    preferences: Preferences,
    days: Option<u32>,
) -> Result<ProjectDetail, EngineError> {
    let range = days.map_or(project::Range::All, project::Range::Days);
    let d = project::detail(Path::new(&path), &preferences.into(), range, Local::now())?;
    Ok(ProjectDetail {
        commits: d.commits as u64,
        my_commits: d.my_commits as u64,
        my_minutes: d.my_minutes,
        my_added: d.my_added as u64,
        my_deleted: d.my_deleted as u64,
        calendar: d
            .days
            .iter()
            .map(|day| Day {
                date: midnight(day.date),
                mine: day.mine as u64,
                others: day.others as u64,
            })
            .collect(),
        files: d
            .files
            .into_iter()
            .map(|f| FileChanges {
                path: f.path,
                commits: f.commits as u64,
                added: f.added as u64,
                deleted: f.deleted as u64,
                exists: f.exists,
            })
            .collect(),
        people: d
            .people
            .into_iter()
            .map(|p| Person {
                name: p.name,
                email: p.email,
                commits: p.commits as u64,
                me: p.me,
            })
            .collect(),
        languages: plain(d.languages),
        diffed_only: d.diffed_only.map(|n| n as u64),
    })
}

// ---------------------------------------------------------------- cleaning

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum CleanGroup {
    Projects,
    Xcode,
    Sdks,
    Caches,
}

/// What removing an item costs later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CleanCost {
    Rebuild,
    Download,
    Lost,
}

/// Exactly what the scan found, so that nothing else can be removed in its place.
#[derive(uniffi::Object)]
pub struct CleanTarget(clean::Item);

#[derive(Clone, uniffi::Record)]
pub struct CleanItem {
    pub group: CleanGroup,
    pub path: String,
    pub title: String,
    pub cost: CleanCost,
    /// Removed by the tool that owns it, without passing through the Trash.
    pub permanent: bool,
    pub bytes: u64,
    pub idle_days: Option<i64>,
    pub suggested: bool,
    /// Why it must not be removed.
    pub blocked: Option<String>,
    pub target: Arc<CleanTarget>,
}

#[uniffi::export(rust, foreign)]
pub trait CleanListener: Send + Sync {
    fn on_item(&self, item: CleanItem);
}

/// Returns when the scan is finished or cancelled. Changes nothing on disk.
#[uniffi::export]
pub fn scan_cleanable(
    preferences: Preferences,
    cancel: Arc<CancelToken>,
    listener: Arc<dyn CleanListener>,
) -> Result<(), EngineError> {
    clean::scan(&places()?, &preferences.into(), &cancel.0, |event| {
        if let clean::CleanEvent::Item(item) = event {
            listener.on_item(CleanItem {
                group: match item.group {
                    clean::Group::Projects => CleanGroup::Projects,
                    clean::Group::Xcode => CleanGroup::Xcode,
                    clean::Group::Sdks => CleanGroup::Sdks,
                    clean::Group::Caches => CleanGroup::Caches,
                },
                path: text(&item.path),
                title: item.title.clone(),
                cost: match item.cost {
                    clean::Cost::Rebuild => CleanCost::Rebuild,
                    clean::Cost::Download => CleanCost::Download,
                    clean::Cost::Lost => CleanCost::Lost,
                },
                permanent: matches!(item.action, clean::Action::Run(_)),
                bytes: item.bytes,
                idle_days: item.idle_days,
                suggested: item.suggested,
                blocked: item.blocked.clone(),
                target: Arc::new(CleanTarget(*item)),
            });
        }
    });
    Ok(())
}

/// Checks the item again, then moves it to the Trash or has its own tool remove it.
#[uniffi::export]
pub fn clean_item(target: Arc<CleanTarget>, preferences: Preferences) -> Result<(), EngineError> {
    Ok(clean::clean(
        &target.0,
        &places()?,
        &preferences.into(),
        clean::move_to_trash,
    )?)
}

fn places() -> Result<clean::Places, EngineError> {
    clean::Places::system().ok_or_else(|| EngineError::Failed("找不到個人資料夾".into()))
}

// ---------------------------------------------------------------- this Mac

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Machine {
    pub os: String,
    pub cpu: String,
    pub cores: u32,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Battery {
    pub charge: f32,
    pub health: f32,
    pub cycles: Option<u32>,
    pub charging: bool,
    pub on_battery: bool,
}

/// Percentages are 0–100, sizes are bytes, speeds are bytes per second.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Snapshot {
    pub cpu: f32,
    pub cores: Vec<f32>,
    pub cpu_temperature: Option<f32>,
    pub memory_used: u64,
    pub memory_total: u64,
    pub swap_used: u64,
    pub disk_free: u64,
    pub disk_total: u64,
    pub download: f64,
    pub upload: f64,
    pub downloaded: u64,
    pub uploaded: u64,
    pub battery: Option<Battery>,
    pub uptime_seconds: Option<u64>,
}

#[derive(uniffi::Object)]
pub struct SystemMonitor(Mutex<status::Monitor>);

#[uniffi::export]
impl SystemMonitor {
    #[uniffi::constructor]
    pub fn new() -> Result<Arc<Self>, EngineError> {
        Ok(Arc::new(Self(Mutex::new(status::Monitor::new()?))))
    }

    pub fn machine(&self) -> Machine {
        let m = self.0.lock().unwrap().machine();
        Machine {
            os: m.os,
            cpu: m.cpu,
            cores: m.cores as u32,
        }
    }

    /// CPU and network figures cover the time since the previous call.
    pub fn sample(&self) -> Snapshot {
        let s = self.0.lock().unwrap().sample();
        Snapshot {
            cpu: s.cpu,
            cores: s.cores,
            cpu_temperature: s.cpu_temperature,
            memory_used: s.memory_used,
            memory_total: s.memory_total,
            swap_used: s.swap_used,
            disk_free: s.disk_free,
            disk_total: s.disk_total,
            download: s.download,
            upload: s.upload,
            downloaded: s.downloaded,
            uploaded: s.uploaded,
            battery: s.battery.map(|b| Battery {
                charge: b.charge,
                health: b.health,
                cycles: b.cycles,
                charging: b.charging,
                on_battery: b.on_battery,
            }),
            uptime_seconds: s.uptime_seconds,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LocalAddress {
    pub interface: String,
    pub address: String,
}

#[uniffi::export]
pub fn local_addresses() -> Vec<LocalAddress> {
    network::local_addresses()
        .into_iter()
        .map(|(interface, address)| LocalAddress {
            interface,
            address: address.to_string(),
        })
        .collect()
}

#[uniffi::export]
pub fn system_proxy() -> Option<String> {
    network::system_proxy()
}

/// The only call that reaches the internet: asks api.ipify.org which address it sees.
#[uniffi::export]
pub fn public_ip(proxy: Option<String>) -> Result<String, EngineError> {
    Ok(network::public_ip(proxy.as_deref())?.to_string())
}

// ---------------------------------------------------------------- conversions

fn text(path: impl AsRef<Path>) -> String {
    path.as_ref().to_string_lossy().into_owned()
}

fn time(seconds: i64) -> SystemTime {
    let distance = Duration::from_secs(seconds.unsigned_abs());
    // Broken commits can claim any date; one that does not fit counts as 1970.
    let time = if seconds < 0 {
        UNIX_EPOCH.checked_sub(distance)
    } else {
        UNIX_EPOCH.checked_add(distance)
    };
    time.unwrap_or(UNIX_EPOCH)
}

fn midnight(day: NaiveDate) -> SystemTime {
    // Where a clock change skips midnight, noon still names the right day.
    let start = Local
        .from_local_datetime(&day.and_time(NaiveTime::MIN))
        .earliest();
    start
        .or_else(|| {
            Local
                .from_local_datetime(&day.and_hms_opt(12, 0, 0)?)
                .earliest()
        })
        .map_or(UNIX_EPOCH, Into::into)
}

fn plain(languages: Vec<project::Language>) -> Vec<Language> {
    languages
        .into_iter()
        .map(|l| Language {
            name: l.name,
            code: l.code as u64,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_the_trip_to_swift_and_back() {
        let mut config = config::Config {
            appearance: config::Appearance::Dark,
            finish: config::Finish::Tinted,
            menu_bar: false,
            ..Default::default()
        };
        config.add_root("/a".into());
        config.add_email("Me@Example.com");
        let preferences = Preferences::from(config.clone());
        assert_eq!(preferences.emails, ["me@example.com"]);
        assert_eq!(config::Config::from(preferences.clone()), config);

        assert_eq!(
            adding_root(preferences.clone(), "/a/b".into()),
            preferences,
            "already covered"
        );
        assert!(!needs_rescan(
            preferences.clone(),
            Preferences {
                menu_bar: true,
                ..preferences.clone()
            }
        ));
        assert!(needs_rescan(
            preferences.clone(),
            adding_email(preferences, "x@y.z".into())
        ));
    }

    #[test]
    fn dates_keep_their_day() {
        let monday = NaiveDate::from_ymd_opt(2026, 3, 2).unwrap();
        let back: chrono::DateTime<Local> = midnight(monday).into();
        assert_eq!(back.date_naive(), monday);
        assert_eq!(time(-5), UNIX_EPOCH - Duration::from_secs(5));
        let _ = time(i64::MAX);
    }

    #[test]
    fn a_scan_reaches_the_listener() {
        struct Seen(Mutex<Vec<ProjectEvent>>);
        impl ProjectListener for Seen {
            fn on_event(&self, event: ProjectEvent) {
                self.0.lock().unwrap().push(event);
            }
        }
        // This repository itself.
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let preferences = adding_root(config::Config::default().into(), text(&root));
        let seen = Arc::new(Seen(Mutex::default()));
        scan_projects(preferences.clone(), CancelToken::new(), seen.clone());
        let events = seen.0.lock().unwrap();
        assert!(
            matches!(&events[0], ProjectEvent::Found { paths } if paths.contains(&text(&root)))
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, ProjectEvent::Read { summary } if summary.commits > 0))
        );
        assert!(
            project_detail(text(&root), preferences.clone(), None)
                .unwrap()
                .commits
                > 0
        );
        let error = project_detail("/nowhere".into(), preferences, None).unwrap_err();
        assert!(error.to_string().contains("無法開啟 Git 倉庫"));
    }
}
