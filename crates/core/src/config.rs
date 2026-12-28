use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

/// How the main window's glass looks, in the words of System Settings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Finish {
    #[default]
    System,
    Clear,
    Tinted,
    /// No glass behind the content at all.
    Solid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Folders searched for Git projects.
    pub roots: Vec<PathBuf>,
    /// Extra commit e-mails that count as "me", besides the ones in Git's own config.
    pub emails: BTreeSet<String>,
    /// Two commits closer than this belong to the same work session.
    pub session_gap_minutes: u32,
    /// Show live figures in the menu bar and keep running when the window is closed.
    pub menu_bar: bool,
    pub appearance: Appearance,
    pub finish: Finish,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            roots: Vec::new(),
            emails: BTreeSet::new(),
            session_gap_minutes: 120,
            menu_bar: true,
            appearance: Appearance::System,
            finish: Finish::default(),
        }
    }
}

impl Config {
    pub fn default_path() -> Option<PathBuf> {
        Some(dirs::config_dir()?.join("DevTally").join("config.json"))
    }

    /// A missing file means defaults. An unreadable one is set aside, never overwritten, and the
    /// returned message says so.
    pub fn load(path: &Path) -> (Self, Option<String>) {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Self::default(), None),
            Err(e) => return (Self::default(), Some(format!("無法讀取設定檔：{e}"))),
        };
        match serde_json::from_str(&text) {
            Ok(config) => (config, None),
            Err(e) => {
                let kept = path.with_extension("json.broken");
                let message = match fs::rename(path, &kept) {
                    Ok(()) => format!("設定檔損壞（{e}），已改用預設值，原檔保留在 {}", kept.display()),
                    Err(_) => format!("設定檔損壞（{e}），已改用預設值"),
                };
                (Self::default(), Some(message))
            }
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let dir = path.parent().context("設定檔路徑沒有上層資料夾")?;
        fs::create_dir_all(dir)?;
        // Write beside the target and rename, so a crash never leaves half a file.
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(&tmp, path)?;
        Ok(())
    }

    /// Whether a scan could turn out differently under these settings.
    pub fn scans_like(&self, other: &Self) -> bool {
        let of = |c: &Self| (c.roots.clone(), c.emails.clone(), c.session_gap_minutes);
        of(self) == of(other)
    }

    /// Adds a root unless an existing one already covers it, and drops roots the new one covers.
    pub fn add_root(&mut self, root: PathBuf) -> bool {
        if self.roots.iter().any(|r| root.starts_with(r)) {
            return false;
        }
        self.roots.retain(|r| !r.starts_with(&root));
        self.roots.push(root);
        true
    }

    pub fn add_email(&mut self, email: &str) -> bool {
        let email = email.trim().to_lowercase();
        email.contains('@') && self.emails.insert(email)
    }
}

/// Folders developers commonly keep projects in, offered on first launch.
pub fn suggested_roots() -> Vec<PathBuf> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = Vec::new();
    for name in [
        "Developer", "Projects", "projects", "Code", "code", "GitHub", "github", "dev", "src",
        "repos", "workspace", "Sites",
    ] {
        let path = home.join(name);
        // macOS folders are case-insensitive: "Projects" and "projects" are one folder.
        if let Ok(real) = path.canonicalize()
            && real.is_dir()
            && !found.contains(&real)
        {
            found.push(real);
        }
    }
    found
}
