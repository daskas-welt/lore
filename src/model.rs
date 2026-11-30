//! Core data model for Lore entries.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// The four kinds of content Lore knows about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EntryType {
    Area,
    Npc,
    Group,
    Object,
}

impl EntryType {
    /// Every entry type in display order.
    pub const ALL: [EntryType; 4] = [
        EntryType::Area,
        EntryType::Npc,
        EntryType::Group,
        EntryType::Object,
    ];

    /// Stable lower-case identifier, used in frontmatter and config.
    pub fn as_str(self) -> &'static str {
        match self {
            EntryType::Area => "area",
            EntryType::Npc => "npc",
            EntryType::Group => "group",
            EntryType::Object => "object",
        }
    }

    /// Directory name below the content root.
    pub fn dir_name(self) -> &'static str {
        match self {
            EntryType::Area => "areas",
            EntryType::Npc => "npcs",
            EntryType::Group => "groups",
            EntryType::Object => "objects",
        }
    }

    /// Human readable tab label.
    pub fn plural_label(self) -> &'static str {
        match self {
            EntryType::Area => "Areas",
            EntryType::Npc => "NPCs",
            EntryType::Group => "Groups",
            EntryType::Object => "Objects",
        }
    }

    /// Short marker shown next to entries in the list.
    pub fn icon(self) -> &'static str {
        match self {
            EntryType::Area => "⛰",
            EntryType::Npc => "☺",
            EntryType::Group => "⚔",
            EntryType::Object => "⚑",
        }
    }

    /// Parse a frontmatter/JSON type value.
    pub fn parse(value: &str) -> Result<Self, ModelError> {
        let normalized = value.trim().to_ascii_lowercase();
        match normalized.as_str() {
            "area" | "areas" => Ok(EntryType::Area),
            "npc" | "npcs" => Ok(EntryType::Npc),
            "group" | "groups" => Ok(EntryType::Group),
            "object" | "objects" => Ok(EntryType::Object),
            _ => Err(ModelError::InvalidType(value.to_string())),
        }
    }
}

impl fmt::Display for EntryType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A single lore entry (area, NPC, group, or object).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoreEntry {
    pub name: String,
    pub entry_type: EntryType,
    pub tags: Vec<String>,
    pub path: PathBuf,
    pub content: String,
    pub frontmatter: Value,
    pub variants: BTreeMap<String, String>,
}

impl LoreEntry {
    /// Create an entry. Names must not be blank.
    pub fn new(name: impl Into<String>, entry_type: EntryType) -> Result<Self, ModelError> {
        let name = name.into().trim().to_string();
        if name.is_empty() {
            return Err(ModelError::EmptyName);
        }
        Ok(Self {
            name,
            entry_type,
            tags: Vec::new(),
            path: PathBuf::new(),
            content: String::new(),
            frontmatter: Value::Object(Default::default()),
            variants: BTreeMap::new(),
        })
    }

    pub fn with_tags(mut self, tags: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.tags = tags.into_iter().map(Into::into).collect();
        self
    }

    pub fn with_path(mut self, path: impl AsRef<Path>) -> Self {
        self.path = path.as_ref().to_path_buf();
        self
    }

    pub fn with_content(mut self, content: impl Into<String>) -> Self {
        self.content = content.into();
        self
    }

    pub fn with_variants(
        mut self,
        variants: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
    ) -> Self {
        self.variants = variants
            .into_iter()
            .map(|(key, value)| (key.into(), value.into()))
            .collect();
        self
    }

    /// File stem, used as a last-resort search key.
    pub fn file_stem(&self) -> String {
        self.path
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_string())
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ModelError {
    #[error("entry name must not be empty")]
    EmptyName,
    #[error("invalid entry type '{0}': expected area, npc, group, or object")]
    InvalidType(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_entry_types_case_insensitively() {
        assert_eq!(EntryType::parse("area").unwrap(), EntryType::Area);
        assert_eq!(EntryType::parse("NPC").unwrap(), EntryType::Npc);
        assert_eq!(EntryType::parse(" Group ").unwrap(), EntryType::Group);
        assert_eq!(EntryType::parse("objects").unwrap(), EntryType::Object);
    }

    #[test]
    fn rejects_unknown_entry_type() {
        let err = EntryType::parse("monster").unwrap_err();
        assert!(err.to_string().contains("monster"));
    }

    #[test]
    fn rejects_blank_names() {
        assert_eq!(
            LoreEntry::new("   ", EntryType::Area).unwrap_err(),
            ModelError::EmptyName
        );
    }

    #[test]
    fn builder_trims_name_and_sets_fields() {
        let entry = LoreEntry::new("  Forest  ", EntryType::Area)
            .unwrap()
            .with_tags(["dark", "old"])
            .with_path("forest.md")
            .with_content("Trees.")
            .with_variants([("night", "Dark trees.")]);

        assert_eq!(entry.name, "Forest");
        assert_eq!(entry.tags, vec!["dark", "old"]);
        assert_eq!(entry.file_stem(), "forest");
        assert_eq!(entry.variants["night"], "Dark trees.");
    }
}
