//! Finds things that can be removed and removes the ones the user picked.
//!
//! Scanning never changes anything. [`clean`] checks an item again right before touching it, since
//! minutes may have passed since the scan.

use std::{
    ffi::OsString,
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
    time::SystemTime,
};

use anyhow::{Context, Result, bail, ensure};
use rayon::prelude::*;
use serde::Deserialize;

use crate::{config::Config, size::disk_usage};

/// Untouched for this long, an item is offered as a suggestion.
const SUGGEST_AFTER_DAYS: i64 = 30;
const MAX_DEPTH: usize = 10;
/// Enough to date any real project without reading a huge one completely.
const MAX_FILES_DATED: usize = 50_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    Projects,
    Xcode,
    Sdks,
    Caches,
}

/// What removing an item costs later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cost {
    /// Made again by the next build.
    Rebuild,
    /// Has to be downloaded or installed again.
    Download,
    /// Holds something that exists nowhere else.
    Lost,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Trash,
    /// Tools that keep their own records must remove their own files. This is permanent.
    Run(Vec<OsString>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub group: Group,
    pub path: PathBuf,
    pub title: String,
    pub cost: Cost,
    pub action: Action,
    pub bytes: u64,
    /// Days since anything around it was changed, where that can be told.
    pub idle_days: Option<i64>,
    pub suggested: bool,
    /// Why it must not be removed. Shown instead of a checkbox.
    pub blocked: Option<String>,
    /// Device and inode, so that a folder swapped in after the scan is not mistaken for this one.
    identity: (u64, u64),
}

#[derive(Debug, Clone)]
pub enum CleanEvent {
    Item(Box<Item>),
    Done,
}

/// Where the tools keep their data. Fixed to the defaults, because an app opened from Finder does
/// not see variables set in the user's shell.
#[derive(Debug, Clone, PartialEq)]
pub struct Places {
    pub home: PathBuf,
}

impl Places {
    pub fn system() -> Option<Self> {
        Some(Self { home: dirs::home_dir()?.canonicalize().ok()? })
    }

    fn at(&self, relative: &str) -> PathBuf {
        self.home.join(relative)
    }
}

pub fn scan(places: &Places, config: &Config, cancel: &AtomicBool, report: impl Fn(CleanEvent) + Sync) {
    let mut found = projects(config);
    found.extend(xcode(places));
    found.extend(node_versions(places));
    found.extend(rust_toolchains(places));
    found.extend(caches(places));

    found.into_par_iter().for_each(|mut item| {
        if let Some(bytes) = disk_usage(&item.path, cancel)
            && bytes > 0
        {
            item.bytes = bytes;
            report(CleanEvent::Item(Box::new(item)));
        }
    });
    if !cancel.load(Ordering::Relaxed) {
        report(CleanEvent::Done);
    }
}

/// Removes one item. `trash` is a parameter so tests need no real Trash.
pub fn clean(
    item: &Item,
    places: &Places,
    config: &Config,
    trash: impl Fn(&Path) -> Result<()>,
) -> Result<()> {
    check(item, places, config)?;
    match &item.action {
        Action::Trash => trash(&item.path),
        Action::Run(command) => {
            let (program, arguments) = command.split_first().context("沒有指令")?;
            let out = Command::new(program)
                .args(arguments)
                .output()
                .with_context(|| format!("無法執行 {}", program.to_string_lossy()))?;
            ensure!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr).trim());
            Ok(())
        }
    }
}

pub fn move_to_trash(path: &Path) -> Result<()> {
    #[allow(unused_mut)]
    let mut context = trash::TrashContext::new();
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        // The default drives Finder by script, which needs a permission prompt of its own.
        context.set_delete_method(DeleteMethod::NsFileManager);
    }
    context.delete(path).context("無法移到垃圾桶")
}

fn check(item: &Item, places: &Places, config: &Config) -> Result<()> {
    if let Some(reason) = &item.blocked {
        bail!("{reason}");
    }
    let meta = fs::symlink_metadata(&item.path).context("已經不存在")?;
    ensure!(meta.is_dir(), "不是資料夾");
    ensure!((meta.dev(), meta.ino()) == item.identity, "掃描之後內容被換過，請重新掃描");
    ensure!(item.path.canonicalize()? == item.path, "路徑經過符號連結");

    let roots: Vec<PathBuf> = config.roots.iter().filter_map(|r| r.canonicalize().ok()).collect();
    ensure!(
        !places.home.starts_with(&item.path) && !roots.iter().any(|r| r.starts_with(&item.path)),
        "這個資料夾包含你的專案或個人資料夾"
    );
    match item.group {
        Group::Projects => {
            ensure!(roots.iter().any(|r| item.path.starts_with(r)), "不在設定的專案資料夾裡");
            ensure!(matching_rule(&item.path).is_some(), "已經認不出是可重建的資料夾");
            ensure!(!is_tracked(&item.path), "Git 正在追蹤裡面的檔案");
        }
        Group::Xcode => {
            ensure!(item.path.starts_with(places.at("Library")), "不在預期的位置");
            ensure!(!xcode_is_running(), "Xcode 正在執行，請先結束它");
        }
        Group::Sdks | Group::Caches => {
            ensure!(item.path.starts_with(&places.home), "不在預期的位置");
        }
    }
    Ok(())
}

fn item(group: Group, path: PathBuf, title: String, cost: Cost) -> Option<Item> {
    let meta = fs::symlink_metadata(&path).ok()?;
    meta.is_dir().then(|| Item {
        group,
        title,
        cost,
        action: Action::Trash,
        bytes: 0,
        idle_days: None,
        suggested: false,
        blocked: None,
        identity: (meta.dev(), meta.ino()),
        path,
    })
}

// ---------------------------------------------------------------- project folders

struct Rule {
    folder: &'static str,
    /// The folder counts only next to one of these files…
    beside: &'static [&'static str],
    /// …or with this file in it.
    inside: Option<&'static str>,
    cost: Cost,
    /// False where the project may not be able to recreate the folder exactly.
    suggest: bool,
}

const fn beside(folder: &'static str, beside: &'static [&'static str], cost: Cost) -> Rule {
    Rule { folder, beside, inside: None, cost, suggest: true }
}

const fn venv(folder: &'static str) -> Rule {
    // Packages installed by hand are recorded nowhere else.
    Rule { folder, beside: &[], inside: Some("pyvenv.cfg"), cost: Cost::Download, suggest: false }
}

const GRADLE: &[&str] =
    &["build.gradle", "build.gradle.kts", "settings.gradle", "settings.gradle.kts"];

const RULES: &[Rule] = &[
    beside("node_modules", &["package.json"], Cost::Download),
    beside("target", &["Cargo.toml", "pom.xml"], Cost::Rebuild),
    beside(".next", &["package.json"], Cost::Rebuild),
    beside(".nuxt", &["package.json"], Cost::Rebuild),
    beside(".turbo", &["package.json"], Cost::Rebuild),
    beside(".svelte-kit", &["package.json"], Cost::Rebuild),
    beside(".angular", &["package.json"], Cost::Rebuild),
    beside("Pods", &["Podfile"], Cost::Download),
    beside(".build", &["Package.swift"], Cost::Rebuild),
    beside(".gradle", GRADLE, Cost::Rebuild),
    beside("build", GRADLE, Cost::Rebuild),
    beside(".dart_tool", &["pubspec.yaml"], Cost::Rebuild),
    venv(".venv"),
    venv("venv"),
];

fn matching_rule(path: &Path) -> Option<&'static Rule> {
    let name = path.file_name()?.to_str()?;
    let parent = path.parent()?;
    RULES.iter().filter(|r| r.folder == name).find(|r| {
        r.beside.iter().any(|f| parent.join(f).is_file())
            || r.inside.is_some_and(|f| path.join(f).is_file())
    })
}

fn projects(config: &Config) -> Vec<Item> {
    let mut folders = Vec::new();
    for root in config.roots.iter().filter_map(|r| r.canonicalize().ok()) {
        find_artifacts(&root, 0, &mut folders);
    }
    folders.sort();
    folders.dedup();
    folders
        .into_par_iter()
        .filter_map(|path| {
            let rule = matching_rule(&path)?;
            let owner = path.parent()?;
            let project = enclosing_repository(owner).unwrap_or_else(|| owner.to_path_buf());
            let name = project.file_name()?.to_string_lossy().into_owned();
            let inner = path.strip_prefix(&project).unwrap_or(&path).display();
            let mut item = item(Group::Projects, path.clone(), format!("{name} · {inner}"), rule.cost)?;
            item.idle_days = days_since(newest_change(&project));
            item.suggested = rule.suggest && idle_enough(item.idle_days);
            if is_tracked(&path) {
                item.blocked = Some("Git 正在追蹤裡面的檔案".into());
            }
            Some(item)
        })
        .collect()
}

fn find_artifacts(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if matching_rule(&path).is_some() {
            found.push(path);
        } else if depth < MAX_DEPTH
            && !name.starts_with('.')
            // Without its package.json a node_modules is someone's oddity, not ours to judge.
            && !["node_modules", "Library", "Applications"].contains(&name.as_ref())
        {
            find_artifacts(&path, depth + 1, found);
        }
    }
}

fn enclosing_repository(dir: &Path) -> Option<PathBuf> {
    git2::Repository::discover(dir).ok()?.workdir()?.canonicalize().ok()
}

fn is_tracked(path: &Path) -> bool {
    let Some(repo) = path.parent().and_then(|p| git2::Repository::discover(p).ok()) else {
        return false;
    };
    let Some(root) = repo.workdir().and_then(|w| w.canonicalize().ok()) else {
        return false;
    };
    let Ok(relative) = path.strip_prefix(&root) else { return false };
    // An index that cannot be read must not pass as "nothing tracked".
    match repo.index() {
        Ok(index) => index.find_prefix(relative.join("")).is_ok(),
        Err(_) => true,
    }
}

/// Newest file in a project, its generated folders and Git's own files aside.
fn newest_change(project: &Path) -> Option<SystemTime> {
    let mut newest = None;
    let mut left = MAX_FILES_DATED;
    let mut folders = vec![project.to_path_buf()];
    while let Some(dir) = folders.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                if entry.file_name() != ".git" && matching_rule(&entry.path()).is_none() {
                    folders.push(entry.path());
                }
            } else {
                newest = newest.max(meta.modified().ok());
                left -= 1;
                if left == 0 {
                    return newest;
                }
            }
        }
    }
    newest
}

// ---------------------------------------------------------------- Xcode

fn xcode(places: &Places) -> Vec<Item> {
    let developer = places.at("Library/Developer/Xcode");
    let mut items = Vec::new();

    for path in subfolders(&developer.join("DerivedData")) {
        let name = file_name(&path);
        // "MyApp-gxkqnwvhzdyfob…": Xcode appends a hash of the project's location.
        let project = name.rsplit_once('-').filter(|(_, hash)| hash.len() == 28);
        let title = format!("建置資料 · {}", project.map_or(name.as_str(), |(p, _)| p));
        items.extend(dated(item(Group::Xcode, path, title, Cost::Rebuild)));
    }
    for platform in ["iOS", "watchOS", "tvOS", "visionOS", "macOS"] {
        for path in subfolders(&developer.join(format!("{platform} DeviceSupport"))) {
            let title = format!("裝置支援 · {platform} {}", file_name(&path));
            items.extend(dated(item(Group::Xcode, path, title, Cost::Download)));
        }
    }
    for day in subfolders(&developer.join("Archives")) {
        for path in subfolders(&day) {
            if path.extension().is_some_and(|e| e == "xcarchive") {
                let title = format!("封存 · {}", path.file_stem().unwrap_or_default().to_string_lossy());
                // Holds the symbols needed to read crash reports of a released build.
                items.extend(dated(item(Group::Xcode, path, title, Cost::Lost)));
            }
        }
    }
    for (path, title) in [
        ("Library/Caches/com.apple.dt.Xcode", "Xcode 快取"),
        ("Library/Developer/CoreSimulator/Caches", "模擬器快取"),
        ("Library/Developer/Xcode/UserData/Previews", "SwiftUI 預覽"),
    ] {
        items.extend(dated(item(Group::Xcode, places.at(path), title.into(), Cost::Rebuild)));
    }
    items.extend(simulators(places));

    if xcode_is_running() {
        for item in &mut items {
            item.blocked = Some("Xcode 正在執行".into());
            item.suggested = false;
        }
    }
    items
}

fn dated(item: Option<Item>) -> Option<Item> {
    let mut item = item?;
    item.idle_days = days_since(shallow_change(&item.path));
    item.suggested = item.cost != Cost::Lost && idle_enough(item.idle_days);
    Some(item)
}

fn xcode_is_running() -> bool {
    Command::new("/usr/bin/pgrep").args(["-x", "Xcode"]).output().is_ok_and(|o| o.status.success())
}

#[derive(Deserialize)]
struct SimctlList {
    devices: std::collections::BTreeMap<String, Vec<Simulator>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Simulator {
    udid: String,
    name: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    is_available: bool,
}

fn simulators(places: &Places) -> Vec<Item> {
    if !cfg!(target_os = "macos") {
        return Vec::new();
    }
    let list = Command::new("/usr/bin/xcrun").args(["simctl", "list", "devices", "--json"]).output();
    match list {
        Ok(out) if out.status.success() => simulator_items(places, &out.stdout),
        _ => Vec::new(),
    }
}

fn simulator_items(places: &Places, json: &[u8]) -> Vec<Item> {
    let Ok(list) = serde_json::from_slice::<SimctlList>(json) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for (runtime, devices) in list.devices {
        // "com.apple.CoreSimulator.SimRuntime.iOS-26-1" → "iOS 26.1"
        let runtime = runtime.rsplit('.').next().unwrap_or_default().replacen('-', " ", 1).replace('-', ".");
        // Apple's tools still use the working name.
        let runtime = runtime.replace("xrOS", "visionOS");
        for device in devices {
            let path = places.at("Library/Developer/CoreSimulator/Devices").join(&device.udid);
            let title = format!("模擬器 · {}（{runtime}）", device.name);
            let Some(mut item) = item(Group::Xcode, path, title, Cost::Lost) else { continue };
            // CoreSimulator keeps a list of devices, so deleting the folder alone would break it.
            let command = ["/usr/bin/xcrun", "simctl", "delete", &device.udid];
            item.action = Action::Run(command.map(OsString::from).to_vec());
            item.idle_days = days_since(shallow_change(&item.path.join("data")));
            if !device.is_available {
                item.title.push_str("，系統版本已移除，無法使用");
            }
            if device.state == "Booted" {
                item.blocked = Some("正在執行".into());
            }
            items.push(item);
        }
    }
    items
}

// ---------------------------------------------------------------- SDKs

fn node_versions(places: &Places) -> Vec<Item> {
    let nvm = places.at(".nvm");
    let mut versions: Vec<(Vec<u64>, PathBuf)> = subfolders(&nvm.join("versions/node"))
        .into_iter()
        .filter_map(|p| Some((version(&file_name(&p))?, p)))
        .collect();
    versions.sort();
    let newest = versions.last().map(|(v, _)| v.clone());
    let default = nvm_default(&nvm, &versions.iter().map(|(v, _)| v.clone()).collect::<Vec<_>>());

    versions
        .into_iter()
        .filter_map(|(v, path)| {
            let title = format!("Node.js {}（nvm，含全域套件）", file_name(&path));
            let mut item = item(Group::Sdks, path, title, Cost::Download)?;
            if default.as_ref() == Some(&v) {
                item.blocked = Some("nvm 的預設版本".into());
            } else if default.is_none() && newest.as_ref() == Some(&v) {
                item.blocked = Some("目前最新的版本".into());
            }
            Some(item)
        })
        .collect()
}

/// "v20.11.1" or "20" → [20, 11, 1] or [20].
fn version(text: &str) -> Option<Vec<u64>> {
    text.trim_start_matches('v').split('.').map(|n| n.parse().ok()).collect()
}

/// Follows nvm's alias files ("default" → "lts/*" → "lts/iron" → "v20.11.1") to an installed version.
fn nvm_default(nvm: &Path, installed: &[Vec<u64>]) -> Option<Vec<u64>> {
    let mut alias = "default".to_owned();
    for _ in 0..8 {
        if ["node", "stable"].contains(&alias.as_str()) {
            return installed.last().cloned();
        }
        if let Some(wanted) = version(&alias) {
            return installed.iter().rev().find(|v| v.starts_with(&wanted)).cloned();
        }
        alias = fs::read_to_string(nvm.join("alias").join(&alias)).ok()?.trim().to_owned();
    }
    None
}

fn rust_toolchains(places: &Places) -> Vec<Item> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Settings {
        default_toolchain: Option<String>,
        overrides: std::collections::BTreeMap<String, String>,
    }
    let rustup = places.at(".rustup");
    // Without readable settings the default is unknown, so everything stays blocked.
    let settings: Option<Settings> = fs::read_to_string(rustup.join("settings.toml"))
        .ok()
        .and_then(|text| toml::from_str(&text).ok());

    subfolders(&rustup.join("toolchains"))
        .into_iter()
        .filter_map(|path| {
            let name = file_name(&path);
            // Settings may say "stable" for "stable-aarch64-apple-darwin".
            let is = |wanted: &String| name == *wanted || name.starts_with(&format!("{wanted}-"));
            let mut item = item(Group::Sdks, path, format!("Rust {name}（rustup）"), Cost::Download)?;
            item.blocked = match &settings {
                None => Some("讀不到 rustup 設定，無法判斷是否使用中".into()),
                Some(s) if s.default_toolchain.is_none() => Some("rustup 沒有設定預設版本".into()),
                Some(s) if s.default_toolchain.as_ref().is_some_and(is) => {
                    Some("rustup 的預設版本".into())
                }
                Some(s) if s.overrides.values().any(is) => Some("有資料夾指定使用這個版本".into()),
                Some(_) => None,
            };
            item.action = Action::Run(vec![
                places.at(".cargo/bin/rustup").into(),
                "toolchain".into(),
                "uninstall".into(),
                name.into(),
            ]);
            Some(item)
        })
        .collect()
}

// ---------------------------------------------------------------- package and build caches

const CACHES: &[(&str, &str, Cost)] = &[
    (".npm/_cacache", "npm 下載快取", Cost::Download),
    ("Library/Caches/Yarn", "Yarn 下載快取", Cost::Download),
    (".bun/install/cache", "Bun 下載快取", Cost::Download),
    ("Library/Caches/pip", "pip 下載快取", Cost::Download),
    (".cache/uv", "uv 下載快取", Cost::Download),
    ("Library/Caches/Homebrew", "Homebrew 下載快取", Cost::Download),
    ("Library/Caches/CocoaPods", "CocoaPods 下載快取", Cost::Download),
    ("Library/Caches/org.swift.swiftpm", "Swift 套件快取", Cost::Download),
    (".cargo/registry/cache", "Cargo 下載快取", Cost::Download),
    (".cargo/registry/src", "Cargo 套件原始碼", Cost::Rebuild),
    (".gradle/caches", "Gradle 快取", Cost::Download),
    ("Library/Caches/go-build", "Go 建置快取", Cost::Rebuild),
];

fn caches(places: &Places) -> Vec<Item> {
    CACHES
        .iter()
        .filter_map(|&(path, title, cost)| {
            let mut item = item(Group::Caches, places.at(path), title.into(), cost)?;
            item.suggested = true;
            Some(item)
        })
        .collect()
}

// ---------------------------------------------------------------- helpers

/// Real folders only: a symlink's target may be anywhere.
fn subfolders(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect();
    found.sort();
    found
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// The folder's own date or that of anything directly in it.
fn shallow_change(path: &Path) -> Option<SystemTime> {
    let own = fs::symlink_metadata(path).ok()?.modified().ok();
    let children = fs::read_dir(path).ok()?.flatten().filter_map(|e| e.metadata().ok()?.modified().ok());
    children.max().max(own)
}

fn days_since(time: Option<SystemTime>) -> Option<i64> {
    // A date in the future counts as today.
    let elapsed = time?.elapsed().unwrap_or_default();
    Some((elapsed.as_secs() / 86_400) as i64)
}

fn idle_enough(days: Option<i64>) -> bool {
    days.is_some_and(|d| d >= SUGGEST_AFTER_DAYS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_simctl_output() {
        let home = tempfile::tempdir().unwrap();
        let places = Places { home: home.path().canonicalize().unwrap() };
        for udid in ["AAA", "BBB", "CCC", "DDD"] {
            fs::create_dir_all(places.at("Library/Developer/CoreSimulator/Devices").join(udid)).unwrap();
        }
        let json = br#"{"devices":{
            "com.apple.CoreSimulator.SimRuntime.iOS-26-1":[
                {"udid":"AAA","name":"iPhone 17","state":"Booted","isAvailable":true},
                {"udid":"BBB","name":"iPad","state":"Shutdown","isAvailable":true},
                {"udid":"GONE","name":"No folder","state":"Shutdown","isAvailable":true}],
            "com.apple.CoreSimulator.SimRuntime.iOS-17-0":[
                {"udid":"CCC","name":"Old","state":"Shutdown","isAvailable":false}],
            "com.apple.CoreSimulator.SimRuntime.xrOS-26-2":[
                {"udid":"DDD","name":"Apple Vision Pro","state":"Shutdown","isAvailable":true}]}}"#;
        let items = simulator_items(&places, json);
        let titles: Vec<&str> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, [
            "模擬器 · Old（iOS 17.0），系統版本已移除，無法使用",
            "模擬器 · iPhone 17（iOS 26.1）",
            "模擬器 · iPad（iOS 26.1）",
            "模擬器 · Apple Vision Pro（visionOS 26.2）"
        ]);
        assert!(items[1].blocked.is_some() && items[2].blocked.is_none());
        assert!(items.iter().all(|i| !i.suggested && matches!(i.action, Action::Run(_))));
        assert!(simulator_items(&places, b"xcrun: error").is_empty());
    }

    #[test]
    fn follows_nvm_aliases() {
        let nvm = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| {
            let path = nvm.path().join("alias").join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let installed = [vec![18, 1, 0], vec![20, 9, 0], vec![20, 11, 1], vec![22, 0, 0]];
        let default = || nvm_default(nvm.path(), &installed);
        assert_eq!(default(), None);
        write("default", "20\n");
        assert_eq!(default(), Some(vec![20, 11, 1]));
        write("default", "node");
        assert_eq!(default(), Some(vec![22, 0, 0]));
        write("default", "lts/*");
        write("lts/*", "lts/hydrogen");
        write("lts/hydrogen", "v18.1.0");
        assert_eq!(default(), Some(vec![18, 1, 0]));
        write("default", "v16.0.0");
        assert_eq!(default(), None);
        write("default", "default");
        assert_eq!(default(), None, "a loop must end");
    }
}
