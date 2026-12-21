//! Persistent user configuration and active-category state.

use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;

/// Default active category state.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    pub active_category: Option<String>,
    /// True once the first-run bootstrap installed the binary and configured the shell.
    #[serde(default)]
    pub installed: bool,
}

/// Return the directory where COM stores user configuration.
///
/// Resolution order:
/// 1. `COM_CONFIG_DIR` environment variable.
/// 2. `$XDG_CONFIG_HOME/com`.
/// 3. `$HOME/.config/com`.
pub fn config_dir() -> PathBuf {
    if let Ok(dir) = env::var("COM_CONFIG_DIR") {
        let dir = dir.trim();
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
        let xdg = xdg.trim();
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("com");
        }
    }
    if let Ok(home) = env::var("HOME") {
        let home = home.trim();
        if !home.is_empty() {
            return PathBuf::from(home).join(".config").join("com");
        }
    }
    PathBuf::from(".com")
}

/// Path of the persisted state file.
pub fn state_path() -> PathBuf {
    config_dir().join("state.json")
}

/// Load the persisted state, returning defaults when the file is missing or invalid.
pub fn load_state() -> State {
    let path = state_path();
    match fs::read_to_string(&path) {
        Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
        Err(_) => State::default(),
    }
}

/// Persist the state file, creating the configuration directory if needed.
pub fn save_state(state: &State) -> Result<(), String> {
    let dir = config_dir();
    fs::create_dir_all(&dir)
        .map_err(|e| format!("cannot create config directory {}: {e}", dir.display()))?;
    let path = state_path();
    let content =
        serde_json::to_string_pretty(state).map_err(|e| format!("cannot serialize state: {e}"))?;
    fs::write(&path, format!("{content}\n"))
        .map_err(|e| format!("cannot write state file {}: {e}", path.display()))
}

/// Set the active category and persist it.
pub fn set_active_category(category: &str) -> Result<(), String> {
    let mut state = load_state();
    state.active_category = Some(category.to_string());
    save_state(&state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_serializes_active_category() {
        let state = State {
            active_category: Some("git".to_string()),
            installed: true,
        };
        let json = serde_json::to_string(&state).unwrap();
        let parsed: State = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.active_category.as_deref(), Some("git"));
        assert!(parsed.installed);
    }

    #[test]
    fn state_defaults_when_fields_missing() {
        let parsed: State = serde_json::from_str("{}").unwrap();
        assert!(parsed.active_category.is_none());
        assert!(!parsed.installed);
    }
}
