use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use chrono::{DateTime, Datelike, Days, Local, NaiveDate};
use git2::{Delta, Diff, DiffFindOptions, DiffOptions, ErrorCode, Patch, Repository, Sort};

use crate::config::Config;

/// Work done before a session's first commit leaves no trace, so each session gets this much.
const SESSION_LEAD_MINUTES: i64 = 30;

/// Diffing is the slow part; beyond this many commits the detail view says it stopped.
const MAX_DIFFED_COMMITS: usize = 5_000;

/// Written by tools, not people: one install would outweigh months of real edits.
const LOCK_FILES: &[&str] = &[
    "Cargo.lock", "package-lock.json", "npm-shrinkwrap.json", "yarn.lock", "pnpm-lock.yaml",
    "bun.lock", "bun.lockb", "deno.lock", "composer.lock", "Gemfile.lock", "Podfile.lock",
    "poetry.lock", "uv.lock", "Pipfile.lock", "go.sum", "Package.resolved", "pubspec.lock",
    "flake.lock",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub path: PathBuf,
    pub name: String,
    pub branch: Option<String>,
    /// Unix time of the newest commit on any local branch.
    pub last_commit: Option<i64>,
    pub commits: usize,
    pub my_commits: usize,
    /// Estimated from the gaps between my commits.
    pub my_minutes: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Range {
    Days(u32),
    All,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Detail {
    pub commits: usize,
    pub my_commits: usize,
    pub my_minutes: i64,
    pub my_added: usize,
    pub my_deleted: usize,
    /// Consecutive weeks (Mondays), oldest first, gaps filled with zeros.
    pub weeks: Vec<Week>,
    /// Most-changed first.
    pub files: Vec<FileChanges>,
    /// Most commits first.
    pub people: Vec<Person>,
    /// Lines of code in the working tree now, largest first; not limited by the range.
    pub languages: Vec<Language>,
    /// Set when there were too many commits to diff them all.
    pub diffed_only: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Week {
    pub monday: NaiveDate,
    pub mine: usize,
    pub others: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FileChanges {
    pub path: String,
    pub commits: usize,
    pub added: usize,
    pub deleted: usize,
    /// False once the file has been deleted from the working tree.
    pub exists: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Person {
    pub name: String,
    pub email: String,
    pub commits: usize,
    pub me: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Language {
    pub name: String,
    pub code: usize,
    pub files: usize,
}

pub fn summarize(path: &Path, config: &Config) -> Result<Summary> {
    let repo = open(path)?;
    let me = my_emails(&repo, config);
    let (mut last_commit, mut commits) = (None, 0);
    let mut my_times = Vec::new();
    each_commit(&repo, |commit| {
        commits += 1;
        last_commit = last_commit.max(Some(commit.time().seconds()));
        let author = commit.author();
        if is_me(&author, &me) {
            my_times.push(author.when().seconds());
        }
        Ok(())
    })?;
    Ok(Summary {
        path: path.to_path_buf(),
        name: display_name(path),
        branch: current_branch(&repo),
        last_commit,
        commits,
        my_commits: my_times.len(),
        my_minutes: estimate_minutes(my_times, config.session_gap_minutes),
    })
}

pub fn detail(path: &Path, config: &Config, range: Range, now: DateTime<Local>) -> Result<Detail> {
    let repo = open(path)?;
    let me = my_emails(&repo, config);
    let since = match range {
        Range::Days(days) => (now - Days::new(days.into())).timestamp(),
        Range::All => i64::MIN,
    };

    let mut commits = 0;
    let mut my_times = Vec::new();
    let mut by_week: HashMap<NaiveDate, (usize, usize)> = HashMap::new();
    let mut people: HashMap<String, Person> = HashMap::new();
    let mut to_diff = Vec::new();
    each_commit(&repo, |commit| {
        let author = commit.author();
        let time = author.when().seconds();
        if time < since {
            return Ok(());
        }
        commits += 1;
        let mine = is_me(&author, &me);
        if mine {
            my_times.push(time);
        }
        if let Some(monday) = monday_of(time) {
            let week = by_week.entry(monday).or_default();
            if mine { week.0 += 1 } else { week.1 += 1 }
        }
        let email = lossy(author.email_bytes()).to_lowercase();
        people
            .entry(email.clone())
            .or_insert_with(|| Person {
                name: lossy(author.name_bytes()),
                email,
                commits: 0,
                me: mine,
            })
            .commits += 1;
        // A merge repeats changes already counted on its branches.
        if commit.parent_count() <= 1 {
            to_diff.push((commit.id(), mine));
        }
        Ok(())
    })?;

    let diffed_only = (to_diff.len() > MAX_DIFFED_COMMITS).then_some(MAX_DIFFED_COMMITS);
    to_diff.truncate(MAX_DIFFED_COMMITS);
    let (files, my_added, my_deleted) = file_changes(&repo, path, &to_diff)?;

    let mut people: Vec<Person> = people.into_values().collect();
    people.sort_by(|a, b| b.commits.cmp(&a.commits).then_with(|| a.email.cmp(&b.email)));

    Ok(Detail {
        commits,
        my_commits: my_times.len(),
        my_minutes: estimate_minutes(my_times, config.session_gap_minutes),
        my_added,
        my_deleted,
        weeks: fill_weeks(&by_week, range, now),
        files,
        people,
        languages: languages(path),
        diffed_only,
    })
}

/// The e-mails Git itself would commit with, for showing in the settings.
pub fn git_emails() -> BTreeSet<String> {
    git2::Config::open_default()
        .and_then(|c| c.get_string("user.email"))
        .map(|e| e.trim().to_lowercase())
        .into_iter()
        .filter(|e| !e.is_empty())
        .collect()
}

/// Sums the time between commits that belong together; a longer pause starts a new session.
pub fn estimate_minutes(mut times: Vec<i64>, gap_minutes: u32) -> i64 {
    times.sort_unstable();
    let gap = i64::from(gap_minutes) * 60;
    let mut seconds = 0;
    let mut previous = None;
    for time in times {
        seconds += match previous {
            Some(p) if time - p <= gap => time - p,
            _ => SESSION_LEAD_MINUTES * 60,
        };
        previous = Some(time);
    }
    seconds / 60
}

fn open(path: &Path) -> Result<Repository> {
    Repository::open(path).context("無法開啟 Git 倉庫")
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn my_emails(repo: &Repository, config: &Config) -> BTreeSet<String> {
    let mut emails = config.emails.clone();
    // Includes the global config, with the repository's own setting winning.
    if let Ok(email) = repo.config().and_then(|c| c.get_string("user.email")) {
        emails.insert(email.trim().to_lowercase());
    }
    emails.extend(git_emails());
    emails
}

fn is_me(author: &git2::Signature, me: &BTreeSet<String>) -> bool {
    me.contains(&lossy(author.email_bytes()).to_lowercase())
}

fn current_branch(repo: &Repository) -> Option<String> {
    match repo.head() {
        Ok(_) if repo.head_detached().unwrap_or(false) => None,
        Ok(head) => Some(lossy(head.shorthand_bytes())),
        // No commit yet: HEAD names a branch that does not exist.
        Err(_) => {
            let head = repo.find_reference("HEAD").ok()?;
            let target = lossy(head.symbolic_target_bytes()?);
            Some(target.trim_start_matches("refs/heads/").to_owned())
        }
    }
}

/// Visits every commit reachable from a local branch or HEAD once, newest first.
fn each_commit(repo: &Repository, mut visit: impl FnMut(&git2::Commit) -> Result<()>) -> Result<()> {
    let mut walk = repo.revwalk()?;
    walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME)?;
    walk.push_glob("refs/heads")?;
    match repo.head() {
        Ok(_) => walk.push_head()?,
        Err(e) if matches!(e.code(), ErrorCode::UnbornBranch | ErrorCode::NotFound) => {}
        Err(e) => return Err(e.into()),
    }
    for oid in walk {
        visit(&repo.find_commit(oid?)?)?;
    }
    Ok(())
}

fn file_changes(
    repo: &Repository,
    root: &Path,
    commits: &[(git2::Oid, bool)],
) -> Result<(Vec<FileChanges>, usize, usize)> {
    let mut files: HashMap<String, FileChanges> = HashMap::new();
    // Commits come newest first, so a rename seen now tells what older commits' paths became.
    let mut renamed: HashMap<String, String> = HashMap::new();
    let (mut my_added, mut my_deleted) = (0, 0);

    for &(oid, mine) in commits {
        let commit = repo.find_commit(oid)?;
        let parent = match commit.parent(0) {
            Ok(parent) => Some(parent.tree()?),
            // The edge of a shallow clone looks parentless, though its header names a parent that
            // was never downloaded. Diffing it against nothing would count the project as new.
            Err(_) if commit.raw_header_bytes().windows(8).any(|w| w == b"\nparent ") => continue,
            Err(_) if commit.parent_count() == 0 => None,
            Err(e) => return Err(e.into()),
        };
        let mut options = DiffOptions::new();
        options.context_lines(0).ignore_submodules(true);
        let mut diff =
            repo.diff_tree_to_tree(parent.as_ref(), Some(&commit.tree()?), Some(&mut options))?;
        diff.find_similar(Some(DiffFindOptions::new().renames(true)))?;

        for change in changes_in(&diff)? {
            if let Some(old) = change.renamed_from {
                let current = renamed.get(&change.path).cloned().unwrap_or(change.path.clone());
                if old != current {
                    renamed.insert(old, current);
                }
            }
            if mine {
                my_added += change.added;
                my_deleted += change.deleted;
            }
            let path = renamed.get(&change.path).cloned().unwrap_or(change.path);
            let entry = files.entry(path.clone()).or_insert_with(|| FileChanges {
                exists: root.join(&path).symlink_metadata().is_ok(),
                path,
                commits: 0,
                added: 0,
                deleted: 0,
            });
            entry.commits += 1;
            entry.added += change.added;
            entry.deleted += change.deleted;
        }
    }

    let mut files: Vec<FileChanges> = files.into_values().collect();
    files.sort_by(|a, b| {
        (b.added + b.deleted)
            .cmp(&(a.added + a.deleted))
            .then_with(|| b.commits.cmp(&a.commits))
            .then_with(|| a.path.cmp(&b.path))
    });
    Ok((files, my_added, my_deleted))
}

struct Change {
    path: String,
    renamed_from: Option<String>,
    added: usize,
    deleted: usize,
}

/// One entry per changed text file, lock files left out.
fn changes_in(diff: &Diff) -> Result<Vec<Change>> {
    let mut changes = Vec::new();
    for index in 0..diff.deltas().len() {
        // `None` is a binary or unchanged file.
        let Some(patch) = Patch::from_diff(diff, index)? else {
            continue;
        };
        let delta = patch.delta();
        if delta.flags().is_binary() {
            continue;
        }
        let Some(path) = delta.new_file().path_bytes().or(delta.old_file().path_bytes()) else {
            continue;
        };
        let path = lossy(path);
        if LOCK_FILES.contains(&path.rsplit('/').next().unwrap_or(&path)) {
            continue;
        }
        let (_, added, deleted) = patch.line_stats()?;
        let renamed_from = (delta.status() == Delta::Renamed)
            .then(|| delta.old_file().path_bytes().map(lossy))
            .flatten();
        changes.push(Change { path, renamed_from, added, deleted });
    }
    Ok(changes)
}

fn monday_of(time: i64) -> Option<NaiveDate> {
    let day = DateTime::from_timestamp(time, 0)?.with_timezone(&Local).date_naive();
    day.checked_sub_days(Days::new(day.weekday().num_days_from_monday().into()))
}

fn fill_weeks(
    by_week: &HashMap<NaiveDate, (usize, usize)>,
    range: Range,
    now: DateTime<Local>,
) -> Vec<Week> {
    let this_week = monday_of(now.timestamp());
    let first = match range {
        Range::Days(days) => monday_of((now - Days::new(days.into())).timestamp()),
        Range::All => by_week.keys().min().copied(),
    };
    let (Some(mut monday), Some(last)) = (first, this_week) else {
        return Vec::new();
    };
    // A commit dated in the future (a wrong clock) must not be dropped silently.
    let last = by_week.keys().max().copied().map_or(last, |m| m.max(last));
    let mut weeks = Vec::new();
    while monday <= last {
        let (mine, others) = by_week.get(&monday).copied().unwrap_or_default();
        weeks.push(Week { monday, mine, others });
        monday = monday + Days::new(7);
    }
    weeks
}

/// Lines of code per language, largest first. Installed dependencies are left out.
pub fn languages(path: &Path) -> Vec<Language> {
    let mut found = tokei::Languages::new();
    found.get_statistics(
        &[path],
        &["node_modules", "target", "vendor", "Pods"],
        &tokei::Config::default(),
    );
    let mut languages: Vec<Language> = found
        .iter()
        .map(|(kind, stats)| Language {
            name: kind.name().to_owned(),
            code: stats.code,
            files: stats.reports.len(),
        })
        .filter(|l| l.code > 0)
        .collect();
    languages.sort_by(|a, b| b.code.cmp(&a.code).then_with(|| a.name.cmp(&b.name)));
    languages
}
