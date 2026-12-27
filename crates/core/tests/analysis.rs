//! Every figure is checked against the real `git` and `du`, not against our own arithmetic.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, atomic::AtomicBool},
};

use chrono::{DateTime, Local, TimeZone};
use devtally_core::{
    config::{Appearance, Config},
    discover::discover,
    project::{self, Range, detail, estimate_minutes, summarize},
    scan::{self, ScanEvent},
    size::disk_usage,
};
use tempfile::TempDir;

const ME: &str = "me@example.com";
const OTHER: &str = "other@example.com";
/// 2026-01-05 12:00 UTC, a Monday.
const T0: i64 = 1_767_614_400;
const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;

fn git(dir: &Path, args: &[&str]) -> String {
    git_as(dir, ME, T0, args)
}

fn git_as(dir: &Path, email: &str, time: i64, args: &[&str]) -> String {
    let date = format!("{time} +0000");
    let out = Command::new("git")
        .current_dir(dir)
        .args(["-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main"])
        .args(["-c", "protocol.file.allow=always"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_AUTHOR_NAME", email.split('@').next().unwrap())
        .env("GIT_AUTHOR_EMAIL", email)
        .env("GIT_COMMITTER_NAME", "c")
        .env("GIT_COMMITTER_EMAIL", email)
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

fn commit(dir: &Path, email: &str, time: i64, file: &str, content: &str) {
    let path = dir.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
    git(dir, &["add", "-A"]);
    git_as(dir, email, time, &["commit", "-qm", file]);
}

fn lines(n: usize, tag: &str) -> String {
    (0..n).map(|i| format!("{tag} line {i}\n")).collect()
}

fn config() -> Config {
    Config { emails: BTreeSet::from([ME.to_owned()]), ..Config::default() }
}

fn now() -> DateTime<Local> {
    Local.timestamp_opt(T0 + 30 * DAY, 0).unwrap()
}

/// Two authors, a rename, a deleted file, a merged and an unmerged branch, a lock file, a binary.
fn sample_repo() -> TempDir {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();
    git(dir, &["init", "-q"]);
    commit(dir, ME, T0, "src/old.rs", &lines(100, "a"));
    commit(dir, ME, T0 + HOUR, "src/old.rs", &(lines(100, "a") + &lines(20, "b")));
    commit(dir, OTHER, T0 + 2 * HOUR, "README.md", &lines(5, "readme"));
    commit(dir, ME, T0 + 3 * DAY, "Cargo.lock", &lines(5000, "lock"));
    fs::write(dir.join("logo.png"), [0u8, 159, 146, 150, 0, 1, 2]).unwrap();
    git(dir, &["add", "-A"]);
    git_as(dir, ME, T0 + 3 * DAY + HOUR, &["commit", "-qm", "binary"]);
    git(dir, &["mv", "src/old.rs", "src/new.rs"]);
    git_as(dir, ME, T0 + 8 * DAY, &["commit", "-qm", "rename"]);
    commit(dir, ME, T0 + 8 * DAY + HOUR, "src/new.rs", &(lines(90, "a") + &lines(20, "b")));

    git(dir, &["checkout", "-qb", "merged"]);
    commit(dir, OTHER, T0 + 9 * DAY, "gone.txt", &lines(7, "gone"));
    git(dir, &["checkout", "-q", "main"]);
    commit(dir, ME, T0 + 10 * DAY, "side.txt", &lines(3, "side"));
    git_as(dir, ME, T0 + 11 * DAY, &["merge", "-q", "--no-ff", "-m", "merge", "merged"]);
    git(dir, &["rm", "-q", "gone.txt"]);
    git_as(dir, OTHER, T0 + 12 * DAY, &["commit", "-qm", "delete"]);
    git(dir, &["checkout", "-qb", "unmerged"]);
    commit(dir, ME, T0 + 13 * DAY, "wip.txt", &lines(4, "wip"));
    git(dir, &["checkout", "-q", "main"]);
    tmp
}

#[test]
fn summary_matches_git_log() {
    let repo = sample_repo();
    let dir = repo.path();
    let summary = summarize(dir, &config()).unwrap();

    let count = |extra: &[&str]| -> usize {
        let args = [&["rev-list", "--count", "--branches", "HEAD"], extra].concat();
        git(dir, &args).trim().parse().unwrap()
    };
    assert_eq!(summary.commits, count(&[]));
    assert_eq!(summary.my_commits, count(&[&format!("--author=<{ME}>")]));
    let newest = git(dir, &["log", "-1", "--branches", "--format=%ct"]);
    assert_eq!(summary.last_commit, Some(newest.trim().parse().unwrap()));
    assert_eq!(summary.branch.as_deref(), Some("main"));
}

#[test]
fn line_totals_match_git_numstat() {
    let repo = sample_repo();
    let dir = repo.path();
    let detail = detail(dir, &config(), Range::All, now()).unwrap();

    let numstat = |author: &[&str]| -> (usize, usize) {
        let args =
            [&["log", "--branches", "HEAD", "--no-merges", "-M", "--numstat", "--format="], author]
                .concat();
        git(dir, &args)
            .lines()
            .filter(|l| !l.is_empty() && !l.contains("Cargo.lock") && !l.starts_with('-'))
            .map(|l| {
                let mut parts = l.split('\t').map(|n| n.parse().unwrap_or(0));
                (parts.next().unwrap(), parts.next().unwrap())
            })
            .fold((0, 0), |(a, d), (x, y)| (a + x, d + y))
    };
    let all = detail.files.iter().fold((0, 0), |(a, d), f| (a + f.added, d + f.deleted));
    assert_eq!(all, numstat(&[]));
    assert_eq!((detail.my_added, detail.my_deleted), numstat(&[&format!("--author=<{ME}>")]));
    assert!(all.0 > 100, "the comparison must not be between two empty results");
}

#[test]
fn the_calendar_matches_git_log() {
    let repo = sample_repo();
    let dir = repo.path();
    let days = detail(dir, &config(), Range::Days(1), now()).unwrap().days;

    let log = git(dir, &["log", "--branches", "HEAD", "--date=format-local:%Y-%m-%d", "--format=%ad %ae"]);
    let mut expected = std::collections::BTreeMap::<String, (usize, usize)>::new();
    for line in log.lines() {
        let (day, email) = line.split_once(' ').unwrap();
        let count = expected.entry(day.to_owned()).or_default();
        if email == ME { count.0 += 1 } else { count.1 += 1 }
    }
    let found: Vec<_> = days.iter().map(|d| (d.date.to_string(), (d.mine, d.others))).collect();
    assert_eq!(found, expected.into_iter().collect::<Vec<_>>());
    assert!(found.len() > 5 && found[0].1 == (2, 1));
}

#[test]
fn a_renamed_file_keeps_its_history() {
    let repo = sample_repo();
    let detail = detail(repo.path(), &config(), Range::All, now()).unwrap();
    let file = |path: &str| detail.files.iter().find(|f| f.path == path);

    let renamed = &detail.files[0];
    assert_eq!(renamed.path, "src/new.rs");
    assert_eq!((renamed.commits, renamed.added, renamed.deleted), (4, 120, 10));
    assert!(renamed.exists);
    assert!(file("src/old.rs").is_none());
    assert!(!file("gone.txt").unwrap().exists);
    assert!(file("Cargo.lock").is_none() && file("logo.png").is_none());
}

#[test]
fn range_limits_everything_but_the_calendar_and_languages() {
    let repo = sample_repo();
    // 18 days back from day 30 leaves day 12 onwards: the delete and the unmerged commit.
    let recent = detail(repo.path(), &config(), Range::Days(18), now()).unwrap();
    assert_eq!((recent.commits, recent.my_commits), (2, 1));

    let all = detail(repo.path(), &config(), Range::All, now()).unwrap();
    assert_eq!(recent.days, all.days);
    assert_eq!(recent.languages, all.languages);
    assert_eq!(all.languages.iter().find(|l| l.name == "Rust").unwrap().code, 110);
    assert_eq!(all.people.iter().map(|p| (p.me, p.commits)).collect::<Vec<_>>(), [
        (true, all.my_commits),
        (false, 3)
    ]);
}

#[test]
fn sessions_are_split_on_long_pauses() {
    let m = 60;
    assert_eq!(estimate_minutes(vec![], 120), 0);
    assert_eq!(estimate_minutes(vec![T0], 120), 30);
    // Two sessions, given out of order: (30 + 60) and (30 + 10).
    let times = vec![T0 + 600 * m, T0, T0 + 60 * m, T0 + 610 * m];
    assert_eq!(estimate_minutes(times, 120), 130);
    // Exactly at the limit still counts as one session.
    assert_eq!(estimate_minutes(vec![T0, T0 + 120 * m], 120), 150);
}

#[test]
fn odd_repositories_are_handled() {
    let tmp = TempDir::new().unwrap();
    let empty = tmp.path().join("empty");
    fs::create_dir(&empty).unwrap();
    git(&empty, &["init", "-q"]);
    let summary = summarize(&empty, &config()).unwrap();
    assert_eq!((summary.commits, summary.last_commit), (0, None));
    assert_eq!(summary.branch.as_deref(), Some("main"));
    assert_eq!(detail(&empty, &config(), Range::All, now()).unwrap().commits, 0);

    let source = sample_repo();
    let shallow = tmp.path().join("shallow");
    let url = format!("file://{}", source.path().display());
    git(tmp.path(), &["clone", "-q", "--depth", "1", &url, shallow.to_str().unwrap()]);
    let detail = detail(&shallow, &config(), Range::All, now()).unwrap();
    assert_eq!(detail.commits, 1);
    assert!(detail.files.is_empty(), "a shallow edge must not count the project as new");

    git(&shallow, &["checkout", "-q", "--detach"]);
    assert_eq!(summarize(&shallow, &config()).unwrap().branch, None);
}

#[test]
fn finds_each_project_once() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let make = |rel: &str| {
        let dir = root.join(rel);
        fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q"]);
        dir
    };
    let app = make("app");
    commit(&app, ME, T0, "a.txt", "a");
    let nested = make("clients/acme/site");
    make("app/vendored");
    make("app2/node_modules/pkg");
    make(".hidden/repo");
    git(&app, &["worktree", "add", "-q", "../app-worktree"]);
    std::os::unix::fs::symlink(&root, root.join("loop")).unwrap();

    assert_eq!(discover(std::slice::from_ref(&root)), [app.clone(), nested.clone()]);
    // Overlapping roots do not duplicate, and a root that is itself a project is included.
    assert_eq!(discover(&[root.join("clients"), root.clone()]), [app.clone(), nested]);
    assert!(discover(std::slice::from_ref(&app)).contains(&app));
    assert!(discover(&[PathBuf::from("/does/not/exist")]).is_empty());
}

#[test]
fn size_matches_du() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path().join("p");
    fs::create_dir_all(dir.join("deep/er")).unwrap();
    fs::write(dir.join("a.bin"), vec![1u8; 300_000]).unwrap();
    fs::write(dir.join("deep/er/b.bin"), vec![1u8; 12_345]).unwrap();
    fs::hard_link(dir.join("a.bin"), dir.join("deep/link.bin")).unwrap();
    fs::write(tmp.path().join("outside.bin"), vec![1u8; 900_000]).unwrap();
    std::os::unix::fs::symlink(tmp.path().join("outside.bin"), dir.join("symlink")).unwrap();

    let du = Command::new("du").args(["-sk", dir.to_str().unwrap()]).output().unwrap();
    let du: u64 = String::from_utf8(du.stdout).unwrap().split('\t').next().unwrap().parse().unwrap();
    assert_eq!(disk_usage(&dir, &AtomicBool::new(false)).unwrap() / 1024, du);
    assert_eq!(disk_usage(&dir, &AtomicBool::new(true)), None);
}

#[test]
fn a_scan_reports_good_and_broken_projects() {
    let tmp = TempDir::new().unwrap();
    let good = tmp.path().join("good");
    fs::create_dir(&good).unwrap();
    git(&good, &["init", "-q"]);
    fs::create_dir_all(tmp.path().join("broken/.git")).unwrap();

    let events = Mutex::new(Vec::new());
    let config = Config { roots: vec![tmp.path().to_path_buf()], ..config() };
    scan::run(&config, &AtomicBool::new(false), |e| events.lock().unwrap().push(e));
    let events = events.into_inner().unwrap();

    let count = |f: fn(&ScanEvent) -> bool| events.iter().filter(|e| f(e)).count();
    assert!(matches!(&events[0], ScanEvent::Found(paths) if paths.len() == 2));
    assert_eq!(count(|e| matches!(e, ScanEvent::Summary(s) if s.name == "good")), 1);
    assert_eq!(count(|e| matches!(e, ScanEvent::Failed { path, .. } if path.ends_with("broken"))), 1);
    assert_eq!(count(|e| matches!(e, ScanEvent::Measured { .. })), 2);
    assert!(matches!(events.last(), Some(ScanEvent::Done)));
}

#[test]
fn config_survives_damage_and_overlap() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("sub/config.json");
    assert_eq!(Config::load(&path), (Config::default(), None));

    let mut config = Config::default();
    assert!(config.add_root("/a/b".into()));
    assert!(!config.add_root("/a/b/c".into()), "already covered");
    assert!(config.add_root("/a".into()));
    assert_eq!(config.roots, [PathBuf::from("/a")]);
    assert!(config.add_email("  Me@Example.com "));
    assert!(!config.add_email("me@example.com") && !config.add_email("nonsense"));
    config.save(&path).unwrap();
    assert_eq!(Config::load(&path), (config, None));

    // Settings saved before an option existed keep working, and looks do not cause a new scan.
    fs::write(&path, r#"{"roots":["/a"],"menu_bar":false}"#).unwrap();
    let (old, warning) = Config::load(&path);
    assert_eq!((old.appearance, old.menu_bar, warning), (Appearance::System, false, None));
    let dark = Config { appearance: Appearance::Dark, menu_bar: true, ..old.clone() };
    assert!(dark.scans_like(&old));
    assert!(!Config { session_gap_minutes: 60, ..old.clone() }.scans_like(&old));

    fs::write(&path, "{ not json").unwrap();
    let (loaded, warning) = Config::load(&path);
    assert_eq!(loaded, Config::default());
    assert!(warning.is_some());
    assert_eq!(fs::read_to_string(path.with_extension("json.broken")).unwrap(), "{ not json");
}

#[test]
fn live_status_is_plausible() {
    let mut monitor = devtally_core::status::Monitor::new().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    let s = monitor.sample();
    assert!((0.0..=100.0).contains(&s.cpu));
    assert_eq!(s.cores.len(), monitor.machine().cores);
    assert!(s.memory_used > 0 && s.memory_used < s.memory_total);
    assert!(s.disk_free > 0 && s.disk_free < s.disk_total);
    assert!(s.uptime_seconds.unwrap() > 0);
    let _ = project::git_emails();
}
