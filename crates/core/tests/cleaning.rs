//! What must never be removed matters more here than what can be.

use std::{
    cell::RefCell,
    collections::BTreeMap,
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, atomic::AtomicBool},
    time::{Duration, SystemTime},
};

use devtally_core::{
    clean::{Action, CleanEvent, Cost, Item, Places, clean, scan},
    config::Config,
};
use tempfile::TempDir;

struct World {
    _tmp: TempDir,
    places: Places,
    config: Config,
}

impl World {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().canonicalize().unwrap();
        let root = home.join("Projects");
        fs::create_dir(&root).unwrap();
        Self {
            _tmp: tmp,
            places: Places { home },
            config: Config { roots: vec![root], ..Config::default() },
        }
    }

    fn at(&self, path: &str) -> PathBuf {
        self.places.home.join(path)
    }

    fn file(&self, path: &str) -> PathBuf {
        let path = self.at(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "content").unwrap();
        path
    }

    fn age(&self, path: &str, days: u64) {
        let time = SystemTime::now() - Duration::from_secs(days * 86_400 + 60);
        fs::File::open(self.at(path)).unwrap().set_modified(time).unwrap();
    }

    /// Items by path relative to the home folder.
    fn scan(&self) -> BTreeMap<String, Item> {
        let found = Mutex::new(BTreeMap::new());
        scan(&self.places, &self.config, &AtomicBool::new(false), |event| {
            if let CleanEvent::Item(item) = event {
                let key = item.path.strip_prefix(&self.places.home).unwrap().display().to_string();
                assert!(found.lock().unwrap().insert(key, *item).is_none(), "reported twice");
            }
        });
        found.into_inner().unwrap()
    }

    /// Cleans with a stand-in Trash and returns what went there.
    fn clean(&self, item: &Item) -> anyhow::Result<Vec<PathBuf>> {
        let trashed = RefCell::new(Vec::new());
        clean(item, &self.places, &self.config, |path: &Path| {
            trashed.borrow_mut().push(path.to_path_buf());
            Ok(())
        })?;
        Ok(trashed.into_inner())
    }
}

fn keys(items: &BTreeMap<String, Item>) -> Vec<&str> {
    items.keys().map(String::as_str).collect()
}

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git").current_dir(dir).args(args).output().unwrap().status.success();
    assert!(ok, "git {args:?}");
}

#[test]
fn finds_only_folders_a_project_can_recreate() {
    let w = World::new();
    for f in [
        "Projects/web/package.json",
        "Projects/web/node_modules/react/node_modules/inner/index.js",
        "Projects/web/node_modules/react/package.json",
        "Projects/web/packages/ui/package.json",
        "Projects/web/packages/ui/node_modules/x.js",
        "Projects/web/.next/cache/a",
        "Projects/engine/Cargo.toml",
        "Projects/engine/target/debug/engine",
        "Projects/py/.venv/pyvenv.cfg",
        "Projects/android/build.gradle.kts",
        "Projects/android/build/out.apk",
        // Same names, but nothing says they are generated.
        "Projects/archery/target/photo.jpg",
        "Projects/archery/build/plan.pdf",
        "Projects/loose/node_modules/x.js",
        "Projects/py2/venv/notes.txt",
        // Outside the configured folders.
        "Other/app/package.json",
        "Other/app/node_modules/x.js",
    ] {
        w.file(f);
    }
    symlink(w.at("Other/app"), w.at("Projects/linked")).unwrap();
    fs::create_dir(w.at("Projects/web2")).unwrap();
    w.file("Projects/web2/package.json");
    symlink(w.at("Projects/web/node_modules"), w.at("Projects/web2/node_modules")).unwrap();

    let items = w.scan();
    assert_eq!(keys(&items), [
        "Projects/android/build",
        "Projects/engine/target",
        "Projects/py/.venv",
        "Projects/web/.next",
        "Projects/web/node_modules",
        "Projects/web/packages/ui/node_modules",
    ]);
    assert!(items.values().all(|i| i.bytes > 0 && i.action == Action::Trash));
    assert_eq!(items["Projects/engine/target"].cost, Cost::Rebuild);
    assert_eq!(w.clean(&items["Projects/engine/target"]).unwrap(), [w.at("Projects/engine/target")]);
}

#[test]
fn suggests_only_projects_left_alone() {
    let w = World::new();
    for name in ["old", "fresh"] {
        w.file(&format!("Projects/{name}/package.json"));
        w.file(&format!("Projects/{name}/src/index.js"));
        w.file(&format!("Projects/{name}/node_modules/x.js"));
    }
    w.age("Projects/old/package.json", 90);
    w.age("Projects/old/src/index.js", 45);
    w.age("Projects/fresh/package.json", 90);
    let items = w.scan();
    // The newest file decides, and what is inside node_modules does not.
    assert_eq!(items["Projects/old/node_modules"].idle_days, Some(45));
    assert!(items["Projects/old/node_modules"].suggested);
    assert_eq!(items["Projects/fresh/node_modules"].idle_days, Some(0));
    assert!(!items["Projects/fresh/node_modules"].suggested);
}

#[test]
fn tracked_files_are_never_removed() {
    let w = World::new();
    w.file("Projects/app/package.json");
    w.file("Projects/app/node_modules/patched/index.js");
    git(&w.at("Projects/app"), &["init", "-q"]);
    let before = w.scan().remove("Projects/app/node_modules").unwrap();
    assert!(before.blocked.is_none());

    git(&w.at("Projects/app"), &["add", "-f", "node_modules"]);
    let after = w.scan().remove("Projects/app/node_modules").unwrap();
    assert!(after.blocked.is_some());
    assert!(w.clean(&after).is_err());
    assert!(w.clean(&before).is_err(), "an item found before the change is checked again");
}

#[test]
fn refuses_anything_that_changed_since_the_scan() {
    let w = World::new();
    w.file("Projects/app/package.json");
    w.file("Projects/app/node_modules/x.js");
    let item = || w.scan().remove("Projects/app/node_modules").unwrap();
    let path = w.at("Projects/app/node_modules");

    let found = item();
    fs::remove_file(w.at("Projects/app/package.json")).unwrap();
    assert!(w.clean(&found).is_err(), "no longer recognisable");
    w.file("Projects/app/package.json");
    assert!(w.clean(&found).is_ok());

    fs::rename(&path, w.at("moved")).unwrap();
    assert!(w.clean(&found).is_err(), "gone");
    symlink(w.at("moved"), &path).unwrap();
    assert!(w.clean(&found).is_err(), "replaced by a link");
    fs::remove_file(&path).unwrap();
    w.file("Projects/app/node_modules/other.js");
    assert!(w.clean(&found).is_err(), "replaced by another folder");
    assert!(w.clean(&item()).is_ok());

    let elsewhere = World { config: Config::default(), places: w.places.clone(), _tmp: TempDir::new().unwrap() };
    assert!(elsewhere.clean(&item()).is_err(), "its root was removed from the settings");
}

#[test]
fn never_removes_a_folder_that_holds_a_root() {
    let mut w = World::new();
    w.file("Projects/app/Cargo.toml");
    w.file("Projects/app/target/work/README.md");
    let item = w.scan().remove("Projects/app/target").unwrap();
    w.config.roots.push(w.at("Projects/app/target/work"));
    assert!(w.clean(&item).is_err());
}

#[test]
fn xcode_items_know_what_cannot_be_recreated() {
    let w = World::new();
    let base = "Library/Developer/Xcode";
    w.file(&format!("{base}/DerivedData/MyApp-gxkqnwvhzdyfobabcdefghijklmn/info.plist"));
    w.file(&format!("{base}/DerivedData/ModuleCache.noindex/a"));
    w.file(&format!("{base}/iOS DeviceSupport/18.1 (22B83)/Info.plist"));
    w.file(&format!("{base}/Archives/2025-01-02/Shop 1.0.xcarchive/Info.plist"));
    w.file(&format!("{base}/UserData/KeyBindings/mine.idekeybindings"));
    let items = w.scan();
    assert_eq!(items.len(), 4, "{:?}", keys(&items));
    let get = |p: &str| &items[&format!("{base}/{p}")];
    assert_eq!(get("DerivedData/MyApp-gxkqnwvhzdyfobabcdefghijklmn").title, "建置資料 · MyApp");
    let archive = get("Archives/2025-01-02/Shop 1.0.xcarchive");
    assert_eq!((archive.cost, archive.suggested), (Cost::Lost, false));
}

#[test]
fn sdks_in_use_are_blocked_and_rustup_removes_its_own() {
    let w = World::new();
    for v in ["v18.1.0", "v20.11.1", "v22.0.0"] {
        w.file(&format!(".nvm/versions/node/{v}/bin/node"));
    }
    fs::create_dir_all(w.at(".nvm/alias")).unwrap();
    fs::write(w.at(".nvm/alias/default"), "20").unwrap();
    for t in ["stable-aarch64-apple-darwin", "nightly-aarch64-apple-darwin", "1.70.0-aarch64-apple-darwin"] {
        w.file(&format!(".rustup/toolchains/{t}/bin/rustc"));
    }
    symlink(w.at("Projects"), w.at(".rustup/toolchains/custom")).unwrap();

    let toolchain = |name: &str| format!(".rustup/toolchains/{name}-aarch64-apple-darwin");
    let items = w.scan();
    assert_eq!(items.len(), 6, "a linked toolchain is not ours: {:?}", keys(&items));
    assert!(items[&toolchain("nightly")].blocked.is_some(), "unknown settings block everything");

    fs::write(
        w.at(".rustup/settings.toml"),
        "version = \"12\"\ndefault_toolchain = \"stable\"\n[overrides]\n\"/x\" = \"1.70.0-aarch64-apple-darwin\"\n",
    )
    .unwrap();
    let items = w.scan();
    let blocked: Vec<&str> =
        items.iter().filter(|(_, i)| i.blocked.is_some()).map(|(k, _)| k.as_str()).collect();
    assert_eq!(blocked, [
        ".nvm/versions/node/v20.11.1",
        ".rustup/toolchains/1.70.0-aarch64-apple-darwin",
        ".rustup/toolchains/stable-aarch64-apple-darwin",
    ]);
    assert!(items.values().all(|i| !i.suggested));

    let nightly = &items[&toolchain("nightly")];
    assert!(w.clean(nightly).is_err(), "no rustup to run");
    let rustup = w.file(".cargo/bin/rustup");
    fs::write(&rustup, format!("#!/bin/sh\necho \"$@\" > {}\n", w.at("called").display())).unwrap();
    fs::set_permissions(&rustup, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(w.clean(nightly).unwrap().is_empty(), "nothing goes to the Trash");
    let called = fs::read_to_string(w.at("called")).unwrap();
    assert_eq!(called.trim(), "toolchain uninstall nightly-aarch64-apple-darwin");
}

#[test]
fn caches_are_listed_and_unrelated_ones_are_not() {
    let w = World::new();
    w.file(".npm/_cacache/index");
    w.file(".npm/_logs/x.log");
    w.file("Library/Caches/go-build/00/a");
    w.file("Library/Caches/com.apple.Safari/a");
    w.file(".cargo/bin/tool");
    let items = w.scan();
    assert_eq!(keys(&items), [".npm/_cacache", "Library/Caches/go-build"]);
    assert!(items.values().all(|i| i.suggested && i.cost != Cost::Lost));
}
