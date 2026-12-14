//! Game settings: the campaign rules. The campaign is this installation of
//! the game (user decision), so its rules live in one settings file on the
//! computer, not in scenarios. A save keeps the settings it was played with.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// House rule (Purple Sorcerer's "minimum total ability bonus"): a new
    /// 0-level PC whose six ability modifiers total less than this rolls
    /// all six again. -18 turns it off (DCC by the book).
    pub min_total_modifier: i32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            min_total_modifier: crate::party::MIN_TOTAL_MODIFIER,
        }
    }
}

/// Written the first time the game runs, so the file is there to edit.
pub const DEFAULT_FILE: &str = "\
# znh game settings: the campaign rules for every scenario played here.
# A save keeps the settings it started with; changes apply to new games.

# A new 0-level PC whose six ability modifiers add up to less than this
# rerolls all six (3d6 in order). House rule, not DCC. From -18 (off) to 5.
min_total_modifier: 0
";

impl Settings {
    /// Where the settings file lives: `ZNH_SETTINGS`, else
    /// `%APPDATA%\\znh\\settings.yaml` on Windows, else
    /// `$XDG_CONFIG_HOME/znh/settings.yaml` or `~/.config/znh/settings.yaml`.
    pub fn default_path() -> Option<PathBuf> {
        if let Some(p) = std::env::var_os("ZNH_SETTINGS") {
            return Some(PathBuf::from(p));
        }
        let base = if cfg!(windows) {
            std::env::var_os("APPDATA").map(PathBuf::from)
        } else {
            std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".config")))
        }?;
        Some(base.join("znh").join("settings.yaml"))
    }

    pub fn parse(text: &str) -> Result<Settings, String> {
        if text.trim().is_empty()
            || text
                .lines()
                .all(|l| l.trim_start().starts_with('#') || l.trim().is_empty())
        {
            return Ok(Settings::default());
        }
        let s: Settings = serde_yaml::from_str(text).map_err(|e| e.to_string())?;
        // Purple Sorcerer stops at +5; much higher can take thousands of rerolls.
        if !(-18..=5).contains(&s.min_total_modifier) {
            return Err(format!(
                "min_total_modifier must be between -18 and 5, not {}",
                s.min_total_modifier
            ));
        }
        Ok(s)
    }

    /// Read the settings file; create it with the defaults when missing.
    pub fn load(path: &Path) -> Result<Settings, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => Settings::parse(&text).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                // Best effort: a read-only home still plays with the defaults.
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = std::fs::write(path, DEFAULT_FILE);
                Ok(Settings::default())
            }
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_file_reads_as_the_defaults() {
        assert_eq!(Settings::parse(DEFAULT_FILE).unwrap(), Settings::default());
        assert_eq!(Settings::parse("").unwrap(), Settings::default());
        assert_eq!(
            Settings::parse("min_total_modifier: -2")
                .unwrap()
                .min_total_modifier,
            -2
        );
        assert!(Settings::parse("min_total: 1").is_err(), "typos are errors");
        assert!(Settings::parse("min_total_modifier: 6").is_err());
    }
}
