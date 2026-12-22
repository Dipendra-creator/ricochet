//! Settings kept between launches: theme, layout, recent workspaces, chosen environment.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppState {
    pub theme: String,
    pub side_by_side: bool,
    pub last_workspace: Option<PathBuf>,
    pub recent: Vec<PathBuf>,
    /// Environment chosen per workspace root.
    pub environments: BTreeMap<String, String>,
}

pub fn config_dir() -> PathBuf {
    if cfg!(target_os = "macos") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join("Library/Application Support/Ricochet");
        }
    }
    if cfg!(target_os = "windows") {
        if let Some(app) = std::env::var_os("APPDATA") {
            return PathBuf::from(app).join("Ricochet");
        }
    }
    if let Some(x) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(x).join("ricochet");
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".config/ricochet")
}

/// Where new workspaces go by default: ~/Ricochet.
pub fn default_workspaces_dir() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Ricochet")
}

impl AppState {
    pub fn load() -> Self {
        std::fs::read_to_string(config_dir().join("state.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let dir = config_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(dir.join("state.json"), t);
        }
    }

    pub fn remember_workspace(&mut self, root: &PathBuf) {
        self.last_workspace = Some(root.clone());
        self.recent.retain(|p| p != root);
        self.recent.insert(0, root.clone());
        self.recent.truncate(8);
    }
}
