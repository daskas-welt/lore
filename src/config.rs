//! Configuration and path management for Lore.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::model::EntryType;
use crate::theme::{PaletteName, ThemeMode};

/// Locations used by Lore. `root` is normally `~/.lore`.
#[derive(Debug, Clone)]
pub struct Config {
    root: PathBuf,
    content_dir: Option<PathBuf>,
    transparent: bool,
}

impl Config {
    /// Read `LORE_HOME` or fall back to `~/.lore`.
    pub fn from_env() -> Self {
        if let Some(root) = std::env::var_os("LORE_HOME") {
            return Self::at(PathBuf::from(root));
        }
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        Self::at(home.join(".lore"))
    }

    /// Use an explicit Lore root directory (useful in tests).
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            content_dir: None,
            transparent: false,
        }
    }

    /// Override the content directory while keeping the config directory.
    pub fn with_content_dir(mut self, content_dir: impl Into<PathBuf>) -> Self {
        self.content_dir = Some(content_dir.into());
        self
    }

    /// Leave the terminal background unpainted (`--transparent` or
    /// `"background": "terminal"` in config).
    pub fn with_transparent(mut self, transparent: bool) -> Self {
        self.transparent = transparent;
        self
    }

    pub fn transparent(&self) -> bool {
        if self.transparent {
            return true;
        }
        self.read_config_object()
            .and_then(|object| {
                object
                    .get("background")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .is_some_and(|value| value.eq_ignore_ascii_case("terminal"))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn content_dir(&self) -> PathBuf {
        self.content_dir
            .clone()
            .unwrap_or_else(|| self.root.join("content"))
    }

    pub fn config_file(&self) -> PathBuf {
        self.root.join("config.json")
    }

    /// Create the content directory and its four type subdirectories.
    pub fn ensure_content_dir(&self) -> io::Result<()> {
        let content = self.content_dir();
        fs::create_dir_all(&content)?;
        for entry_type in EntryType::ALL {
            fs::create_dir_all(content.join(entry_type.dir_name()))?;
        }
        Ok(())
    }

    /// Read the persisted theme. Missing or malformed config means the default.
    pub fn theme(&self) -> ThemeMode {
        let Ok(raw) = fs::read_to_string(self.config_file()) else {
            return ThemeMode::default();
        };
        let Ok(value) = serde_json::from_str::<Value>(&raw) else {
            return ThemeMode::default();
        };
        value
            .get("theme")
            .and_then(Value::as_str)
            .and_then(ThemeMode::parse)
            .unwrap_or_default()
    }

    /// Persist the theme, preserving unrelated config keys.
    pub fn set_theme(&self, mode: ThemeMode) -> io::Result<()> {
        fs::create_dir_all(&self.root)?;
        let mut object = self.read_config_object().unwrap_or_default();
        object.insert(
            "theme".to_string(),
            Value::String(mode.as_str().to_string()),
        );
        let pretty =
            serde_json::to_string_pretty(&Value::Object(object)).map_err(io::Error::other)?;
        fs::write(self.config_file(), format!("{pretty}\n"))
    }

    /// Read the persisted palette. Missing or malformed config means Default.
    pub fn palette(&self) -> PaletteName {
        let Ok(raw) = fs::read_to_string(self.config_file()) else {
            return PaletteName::default();
        };
        let Ok(value) = serde_json::from_str::<Value>(&raw) else {
            return PaletteName::default();
        };
        value
            .get("palette")
            .and_then(Value::as_str)
            .and_then(PaletteName::parse)
            .unwrap_or_default()
    }

    /// Persist the palette, preserving unrelated config keys.
    pub fn set_palette(&self, name: PaletteName) -> io::Result<()> {
        fs::create_dir_all(&self.root)?;
        let mut object = self.read_config_object().unwrap_or_default();
        object.insert(
            "palette".to_string(),
            Value::String(name.as_str().to_string()),
        );
        let pretty =
            serde_json::to_string_pretty(&Value::Object(object)).map_err(io::Error::other)?;
        fs::write(self.config_file(), format!("{pretty}\n"))
    }

    fn read_config_object(&self) -> Option<Map<String, Value>> {
        let raw = fs::read_to_string(self.config_file()).ok()?;
        match serde_json::from_str::<Value>(&raw).ok()? {
            Value::Object(object) => Some(object),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::EntryType;

    #[test]
    fn missing_config_defaults_to_dark() {
        let tmp = tempfile::tempdir().unwrap();
        let config = Config::at(tmp.path());
        assert_eq!(config.theme(), ThemeMode::Dark);
    }

    #[test]
    fn theme_round_trips_and_preserves_other_keys() {
        let tmp = tempfile::tempdir().unwrap();
        let config = Config::at(tmp.path());
        fs::write(
            config.config_file(),
            r#"{"theme":"light","other":"keep me"}"#,
        )
        .unwrap();

        config.set_theme(ThemeMode::Dark).unwrap();

        assert_eq!(config.theme(), ThemeMode::Dark);
        let raw = fs::read_to_string(config.config_file()).unwrap();
        assert!(raw.contains("keep me"));
    }

    #[test]
    fn malformed_config_defaults_to_dark() {
        let tmp = tempfile::tempdir().unwrap();
        let config = Config::at(tmp.path());
        fs::write(config.config_file(), "{not json").unwrap();
        assert_eq!(config.theme(), ThemeMode::Dark);
    }

    #[test]
    fn transparent_background_can_be_set_by_flag_or_config() {
        let tmp = tempfile::tempdir().unwrap();
        let config = Config::at(tmp.path());
        assert!(!config.transparent());
        assert!(config.clone().with_transparent(true).transparent());

        fs::write(config.config_file(), r#"{"background":"terminal"}"#).unwrap();
        assert!(config.transparent());
    }

    #[test]
    fn palette_round_trips_and_preserves_theme() {
        let tmp = tempfile::tempdir().unwrap();
        let config = Config::at(tmp.path());
        assert_eq!(config.palette(), PaletteName::Default);

        config.set_theme(ThemeMode::Dark).unwrap();
        config.set_palette(PaletteName::Amber).unwrap();

        assert_eq!(config.palette(), PaletteName::Amber);
        assert_eq!(config.theme(), ThemeMode::Dark);
        let raw = fs::read_to_string(config.config_file()).unwrap();
        assert!(raw.contains("amber"));
        assert!(raw.contains("dark"));
    }

    #[test]
    fn ensure_content_dir_creates_all_type_directories() {
        let tmp = tempfile::tempdir().unwrap();
        let config = Config::at(tmp.path());
        config.ensure_content_dir().unwrap();

        for entry_type in EntryType::ALL {
            assert!(config.content_dir().join(entry_type.dir_name()).is_dir());
        }
    }

    #[test]
    fn content_dir_can_be_overridden() {
        let tmp = tempfile::tempdir().unwrap();
        let content = tmp.path().join("elsewhere");
        let config = Config::at(tmp.path().join(".lore")).with_content_dir(&content);
        assert_eq!(config.content_dir(), content);
        assert_eq!(config.config_file(), tmp.path().join(".lore/config.json"));
    }
}
