//! JSON command library model and loader.

use crate::state;
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// Default library shipped inside the binary.
pub const DEFAULT_LIBRARY_JSON: &str = include_str!("../alias.json");

/// A category of command templates, as stored in `alias.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub category: String,
    pub scripts: std::collections::BTreeMap<String, String>,
}

/// The full command library.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Library {
    pub categories: Vec<Category>,
}

/// A loaded library together with a human-readable description of its origin.
#[derive(Debug, Clone)]
pub struct LoadedLibrary {
    pub library: Library,
    pub source: String,
}

impl Library {
    /// Parse a library from JSON text.
    pub fn parse(json: &str) -> Result<Self, String> {
        let categories: Vec<Category> =
            serde_json::from_str(json).map_err(|e| format!("invalid library JSON: {e}"))?;
        Ok(Self { categories })
    }

    /// Find a category by exact name.
    pub fn category(&self, name: &str) -> Option<&Category> {
        self.categories.iter().find(|c| c.category == name)
    }

    /// Find a category by name, or by 1-based position when `selector` is numeric.
    pub fn category_by_selector(&self, selector: &str) -> Option<&Category> {
        if let Some(found) = self.category(selector) {
            return Some(found);
        }
        let index: usize = selector.parse().ok()?;
        if index >= 1 {
            self.categories.get(index - 1)
        } else {
            None
        }
    }

    /// Return the scripts of a category sorted by numeric identifier.
    pub fn sorted_scripts(category: &Category) -> Vec<(String, String)> {
        let mut scripts: Vec<(String, String)> = category
            .scripts
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        scripts.sort_by(|a, b| {
            let an = a.0.parse::<u64>().ok();
            let bn = b.0.parse::<u64>().ok();
            match (an, bn) {
                (Some(x), Some(y)) => x.cmp(&y).then_with(|| a.0.cmp(&b.0)),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => a.0.cmp(&b.0),
            }
        });
        scripts
    }

    /// Find a script template by category and identifier.
    ///
    /// Identifiers are matched literally first, then numerically so that
    /// `01` resolves to `1`.
    pub fn script(&self, category: &str, id: &str) -> Option<&str> {
        let cat = self.category(category)?;
        if let Some(script) = cat.scripts.get(id) {
            return Some(script.as_str());
        }
        let wanted: u64 = id.parse().ok()?;
        cat.scripts.iter().find_map(|(key, value)| {
            key.parse::<u64>()
                .ok()
                .filter(|n| *n == wanted)
                .map(|_| value.as_str())
        })
    }

    /// Case-insensitive search across category names and templates.
    pub fn search(&self, query: &str) -> Vec<SearchHit> {
        let needle = query.to_lowercase();
        let mut hits = Vec::new();
        for cat in &self.categories {
            let category_matches = cat.category.to_lowercase().contains(&needle);
            for (id, template) in Self::sorted_scripts(cat) {
                if category_matches || template.to_lowercase().contains(&needle) {
                    hits.push(SearchHit {
                        category: cat.category.clone(),
                        id,
                        template,
                    });
                }
            }
        }
        hits
    }

    /// Total number of command templates.
    pub fn total_commands(&self) -> usize {
        self.categories.iter().map(|c| c.scripts.len()).sum()
    }
}

/// A single search result.
#[derive(Debug, Clone)]
pub struct SearchHit {
    pub category: String,
    pub id: String,
    pub template: String,
}

/// Resolve the user library path in the configuration directory.
pub fn user_library_path() -> PathBuf {
    state::config_dir().join("alias.json")
}

/// Write the embedded default library to `path` so it can be edited.
///
/// Fails when the destination exists unless `overwrite` is true.
pub fn generate_default_library(path: &Path, overwrite: bool) -> Result<(), String> {
    if path.exists() && !overwrite {
        return Err(format!(
            "library already exists at {} (use --force to overwrite)",
            path.display()
        ));
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create directory {}: {e}", parent.display()))?;
        }
    }
    let mut content = DEFAULT_LIBRARY_JSON.to_string();
    if !content.ends_with('\n') {
        content.push('\n');
    }
    fs::write(path, content).map_err(|e| format!("cannot write library {}: {e}", path.display()))
}

/// Load a library.
///
/// Resolution order:
/// 1. Explicit path passed on the command line.
/// 2. `COM_LIBRARY` environment variable.
/// 3. `alias.json` inside the user's COM config directory, if present.
/// 4. Library embedded in the binary.
pub fn load_library(explicit: Option<&Path>) -> Result<LoadedLibrary, String> {
    if let Some(path) = explicit {
        return load_from_path(path);
    }
    if let Ok(env_path) = env::var("COM_LIBRARY") {
        let trimmed = env_path.trim();
        if !trimmed.is_empty() {
            return load_from_path(Path::new(trimmed));
        }
    }
    let user_path = user_library_path();
    if user_path.is_file() {
        return load_from_path(&user_path);
    }
    let library = Library::parse(DEFAULT_LIBRARY_JSON)?;
    Ok(LoadedLibrary {
        library,
        source: "embedded default library".to_string(),
    })
}

/// Load and parse a library from a specific path.
pub fn load_from_path(path: &Path) -> Result<LoadedLibrary, String> {
    let content = fs::read_to_string(path)
        .map_err(|e| format!("cannot read library {}: {e}", path.display()))?;
    let library = Library::parse(&content).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(LoadedLibrary {
        library,
        source: path.display().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_library_parses() {
        let library = Library::parse(DEFAULT_LIBRARY_JSON).unwrap();
        assert_eq!(library.categories.len(), 26);
        assert_eq!(library.total_commands(), 950);
    }

    #[test]
    fn scripts_are_sorted_numerically() {
        let library = Library::parse(DEFAULT_LIBRARY_JSON).unwrap();
        let cat = library.category("find").unwrap();
        let scripts = Library::sorted_scripts(cat);
        let ids: Vec<&str> = scripts.iter().take(4).map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, vec!["1", "2", "3", "4"]);
        assert_eq!(scripts.last().unwrap().0, "50");
    }

    #[test]
    fn script_lookup_normalizes_numeric_ids() {
        let library = Library::parse(DEFAULT_LIBRARY_JSON).unwrap();
        assert_eq!(library.script("git", "1"), Some("git init"));
        assert_eq!(library.script("git", "01"), Some("git init"));
        assert!(library.script("git", "999").is_none());
        assert!(library.script("missing", "1").is_none());
    }

    #[test]
    fn generate_default_library_creates_and_protects_existing_file() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("com-library-test-{}-{nanos}", std::process::id()));
        let path = dir.join("nested").join("alias.json");

        generate_default_library(&path, false).unwrap();
        let created = fs::read_to_string(&path).unwrap();
        assert!(created.contains("\"category\": \"find\""));
        Library::parse(&created).unwrap();

        let err = generate_default_library(&path, false).unwrap_err();
        assert!(err.contains("already exists"));

        fs::write(&path, "custom").unwrap();
        generate_default_library(&path, true).unwrap();
        let overwritten = fs::read_to_string(&path).unwrap();
        assert!(overwritten.contains("\"category\": \"git\""));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn search_matches_templates_and_categories() {
        let library = Library::parse(DEFAULT_LIBRARY_JSON).unwrap();
        let hits = library.search("sysctl");
        assert!(hits
            .iter()
            .any(|h| h.category == "kernel_and_hardware" && h.id == "14"));
        let cat_hits = library.search("tmux_and_screen");
        assert!(!cat_hits.is_empty());
    }
}
