//! File parsing and entry loading.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::model::{EntryType, LoreEntry, ModelError};

/// Entries loaded from disk plus non-fatal warnings for skipped files.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct LoadResult {
    pub entries: Vec<LoreEntry>,
    pub warnings: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("could not read {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("invalid frontmatter in {path}: {message}")]
    Frontmatter { path: PathBuf, message: String },
    #[error("invalid entry in {path}: {source}")]
    Model {
        path: PathBuf,
        #[source]
        source: ModelError,
    },
    #[error("unsupported file type: {path}")]
    Unsupported { path: PathBuf },
}

/// Parse a single `.md`, `.yaml`, `.yml`, or `.json` file.
pub fn parse_file(path: &Path) -> Result<LoreEntry, LoadError> {
    let content = fs::read_to_string(path).map_err(|source| LoadError::Io {
        path: path.to_path_buf(),
        source,
    })?;

    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("md") => parse_markdown(&content, path),
        Some("yaml" | "yml") => parse_yaml(&content, path),
        Some("json") => parse_json(&content, path),
        _ => Err(LoadError::Unsupported {
            path: path.to_path_buf(),
        }),
    }
}

/// Parse markdown with optional YAML frontmatter.
pub fn parse_markdown(content: &str, path: &Path) -> Result<LoreEntry, LoadError> {
    let content = content.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let (frontmatter, body) =
        split_frontmatter(&content).map_err(|message| LoadError::Frontmatter {
            path: path.to_path_buf(),
            message,
        })?;

    let metadata = match frontmatter {
        Some(raw) if !raw.trim().is_empty() => {
            serde_yaml::from_str::<Value>(raw).map_err(|error| LoadError::Frontmatter {
                path: path.to_path_buf(),
                message: error.to_string(),
            })?
        }
        _ => Value::Object(Default::default()),
    };

    entry_from_value(metadata, path, Some(body))
}

/// Parse a YAML document with `name`, `type`, `tags`, `description`, `variants`.
pub fn parse_yaml(content: &str, path: &Path) -> Result<LoreEntry, LoadError> {
    let data = serde_yaml::from_str::<Value>(content).map_err(|error| LoadError::Frontmatter {
        path: path.to_path_buf(),
        message: error.to_string(),
    })?;
    entry_from_value(data, path, None)
}

/// Parse a JSON document with the same keys as YAML.
pub fn parse_json(content: &str, path: &Path) -> Result<LoreEntry, LoadError> {
    let data = serde_json::from_str::<Value>(content).map_err(|error| LoadError::Frontmatter {
        path: path.to_path_buf(),
        message: error.to_string(),
    })?;
    entry_from_value(data, path, None)
}

fn split_frontmatter(content: &str) -> Result<(Option<&str>, &str), String> {
    let Some(rest) = content.strip_prefix("---\n") else {
        return Ok((None, content));
    };
    let Some(end) = rest.find("\n---") else {
        return Err("frontmatter opened with '---' but never closed".to_string());
    };

    let frontmatter = &rest[..end];
    let mut body = &rest[end + 4..];
    body = body.strip_prefix('\n').unwrap_or(body);
    Ok((Some(frontmatter), body))
}

fn entry_from_value(
    data: Value,
    path: &Path,
    markdown_body: Option<&str>,
) -> Result<LoreEntry, LoadError> {
    let Value::Object(map) = data else {
        return Err(LoadError::Frontmatter {
            path: path.to_path_buf(),
            message: "expected a mapping/object at the top level".to_string(),
        });
    };

    let name = map
        .get("name")
        .or_else(|| map.get("title"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| markdown_body.and_then(heading_name))
        .or_else(|| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().to_string())
        })
        .unwrap_or_else(|| "Untitled".to_string());

    let entry_type = match map.get("type") {
        Some(Value::String(value)) => {
            EntryType::parse(value).map_err(|source| LoadError::Model {
                path: path.to_path_buf(),
                source,
            })?
        }
        Some(other) => {
            return Err(LoadError::Frontmatter {
                path: path.to_path_buf(),
                message: format!("type must be a string, found {other}"),
            });
        }
        None => EntryType::Area,
    };

    let tags = parse_tags(map.get("tags"));
    let variants = parse_variants(map.get("variants"));
    let content = match markdown_body {
        Some(body) => body.trim().to_string(),
        None => map
            .get("description")
            .or_else(|| map.get("content"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string(),
    };

    let entry = LoreEntry::new(name, entry_type)
        .map_err(|source| LoadError::Model {
            path: path.to_path_buf(),
            source,
        })?
        .with_tags(tags)
        .with_path(path)
        .with_content(content)
        .with_variants(variants);

    Ok(LoreEntry {
        frontmatter: Value::Object(map),
        ..entry
    })
}

fn heading_name(body: &str) -> Option<String> {
    body.lines()
        .map(str::trim)
        .find_map(|line| line.strip_prefix("# "))
        .map(str::trim)
        .filter(|heading| !heading.is_empty())
        .map(str::to_string)
}

fn parse_tags(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        Some(Value::String(tag)) if !tag.trim().is_empty() => vec![tag.trim().to_string()],
        _ => Vec::new(),
    }
}

fn parse_variants(value: Option<&Value>) -> BTreeMap<String, String> {
    let Some(Value::Object(variants)) = value else {
        return BTreeMap::new();
    };
    variants
        .iter()
        .map(|(key, value)| (key.clone(), value_as_text(value)))
        .collect()
}

fn value_as_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Load every supported file from one directory. Bad files become warnings.
pub fn load_entries_from_dir(directory: &Path) -> LoadResult {
    let mut result = LoadResult::default();
    for file in collect_files(directory) {
        match parse_file(&file) {
            Ok(entry) => result.entries.push(entry),
            Err(error) => result.warnings.push(format!("{}: {error}", file.display())),
        }
    }
    result
}

fn collect_files(directory: &Path) -> Vec<PathBuf> {
    let Ok(read_dir) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = read_dir
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_supported(path))
        .collect();
    files.sort();
    files
}

/// Load every entry below a content root.
pub fn load_all_entries(content_dir: &Path) -> LoadResult {
    load_all_entries_with_progress(content_dir, |_, _| {})
}

/// Load every entry below a content root, reporting `(done, total)` per file.
pub fn load_all_entries_with_progress(
    content_dir: &Path,
    mut progress: impl FnMut(usize, usize),
) -> LoadResult {
    let mut files = Vec::new();
    for entry_type in EntryType::ALL {
        files.extend(collect_files(&content_dir.join(entry_type.dir_name())));
    }

    let total = files.len();
    progress(0, total);
    let mut result = LoadResult::default();
    for (index, file) in files.into_iter().enumerate() {
        match parse_file(&file) {
            Ok(entry) => result.entries.push(entry),
            Err(error) => result.warnings.push(format!("{}: {error}", file.display())),
        }
        progress(index + 1, total);
    }
    result
}

/// Load entries of one type below a content root.
pub fn load_entries_by_type(content_dir: &Path, entry_type: EntryType) -> LoadResult {
    load_entries(content_dir, Some(entry_type))
}

fn load_entries(content_dir: &Path, entry_type: Option<EntryType>) -> LoadResult {
    let mut result = LoadResult::default();
    let types: &[EntryType] = match entry_type {
        Some(_) => &[],
        None => &EntryType::ALL,
    };

    if let Some(entry_type) = entry_type {
        let loaded = load_entries_from_dir(&content_dir.join(entry_type.dir_name()));
        result.entries.extend(loaded.entries);
        result.warnings.extend(loaded.warnings);
    } else {
        for entry_type in types {
            let loaded = load_entries_from_dir(&content_dir.join(entry_type.dir_name()));
            result.entries.extend(loaded.entries);
            result.warnings.extend(loaded.warnings);
        }
    }

    result
}

/// Find an entry by name: exact match, then substring, then filename.
pub fn find_entry_by_name(
    content_dir: &Path,
    query: &str,
    entry_type: Option<EntryType>,
) -> Option<LoreEntry> {
    let entries = match entry_type {
        Some(entry_type) => load_entries_by_type(content_dir, entry_type),
        None => load_all_entries(content_dir),
    }
    .entries;

    let query = query.to_lowercase();

    entries
        .iter()
        .find(|entry| entry.name.to_lowercase() == query)
        .or_else(|| {
            entries
                .iter()
                .find(|entry| entry.name.to_lowercase().contains(&query))
        })
        .or_else(|| {
            entries
                .iter()
                .find(|entry| entry.file_stem().to_lowercase().contains(&query))
        })
        .cloned()
}

fn is_supported(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("md" | "yaml" | "yml" | "json")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/content")
    }

    #[test]
    fn parses_markdown_with_frontmatter() {
        let entry = parse_file(&fixtures().join("areas/forest.md")).unwrap();
        assert_eq!(entry.name, "The Whispering Forest");
        assert_eq!(entry.entry_type, EntryType::Area);
        assert!(entry.tags.contains(&"forest".to_string()));
        assert!(entry.tags.contains(&"dangerous".to_string()));
        assert!(entry.content.contains("ancient"));
        assert!(entry.content.contains("Read-Aloud") || entry.content.contains("Atmosphere"));
    }

    #[test]
    fn parses_markdown_variants() {
        let entry = parse_file(&fixtures().join("npcs/merchant.md")).unwrap();
        assert_eq!(entry.name, "Old Marcus");
        assert!(entry.variants["happy"].len() > 10);
        assert!(entry.variants.contains_key("grumpy"));
    }

    #[test]
    fn parses_markdown_without_frontmatter() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("heading.md");
        fs::write(&path, "# Just a heading\n\nSome content.\n").unwrap();

        let entry = parse_file(&path).unwrap();
        assert_eq!(entry.name, "Just a heading");
        assert_eq!(entry.entry_type, EntryType::Area);
        assert_eq!(entry.content, "# Just a heading\n\nSome content.");
    }

    #[test]
    fn nonexistent_file_is_an_error() {
        assert!(parse_file(Path::new("does/not/exist.md")).is_err());
    }

    #[test]
    fn unclosed_frontmatter_is_an_error() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("broken.md");
        fs::write(&path, "---\nname: Broken\n").unwrap();
        assert!(matches!(
            parse_file(&path),
            Err(LoadError::Frontmatter { .. })
        ));
    }

    #[test]
    fn invalid_type_is_skipped_with_error() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("monster.md");
        fs::write(&path, "---\nname: Beast\ntype: monster\n---\nBody").unwrap();
        assert!(matches!(parse_file(&path), Err(LoadError::Model { .. })));
    }

    #[test]
    fn non_string_type_is_invalid_frontmatter() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("numeric-type.md");
        fs::write(&path, "---\nname: Beast\ntype: 123\n---\nBody").unwrap();

        assert!(matches!(
            parse_file(&path),
            Err(LoadError::Frontmatter { .. })
        ));

        let result = load_entries_from_dir(tmp.path());
        assert!(result.entries.is_empty());
        assert_eq!(result.warnings.len(), 1);
        assert!(result.warnings[0].contains("type must be a string"));
    }

    #[test]
    fn parses_yaml_and_yml_with_variants() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("npc.yaml");
        fs::write(
            &path,
            "name: Test NPC\ntype: npc\ntags: [test]\ndescription: A test NPC.\nvariants:\n  happy: Hi!\n  sad: Bye.\n",
        )
        .unwrap();

        let entry = parse_file(&path).unwrap();
        assert_eq!(entry.name, "Test NPC");
        assert_eq!(entry.entry_type, EntryType::Npc);
        assert_eq!(entry.tags, vec!["test"]);
        assert_eq!(entry.content, "A test NPC.");
        assert_eq!(entry.variants["happy"], "Hi!");
        assert_eq!(entry.variants["sad"], "Bye.");
    }

    #[test]
    fn parses_json() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("object.json");
        fs::write(
            &path,
            r#"{"name":"Test Object","type":"object","tags":["test"],"description":"A test object."}"#,
        )
        .unwrap();

        let entry = parse_file(&path).unwrap();
        assert_eq!(entry.name, "Test Object");
        assert_eq!(entry.entry_type, EntryType::Object);
        assert_eq!(entry.content, "A test object.");
    }

    #[test]
    fn tag_string_is_one_tag() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("tagged.json");
        fs::write(&path, r#"{"name":"Tagged","type":"area","tags":"solo"}"#).unwrap();
        let entry = parse_file(&path).unwrap();
        assert_eq!(entry.tags, vec!["solo"]);
    }

    #[test]
    fn load_reports_progress_per_file() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("areas")).unwrap();
        fs::create_dir_all(tmp.path().join("npcs")).unwrap();
        fs::write(tmp.path().join("areas/a.md"), "# A\n").unwrap();
        fs::write(tmp.path().join("npcs/b.md"), "# B\n").unwrap();

        let mut events = Vec::new();
        let result = load_all_entries_with_progress(tmp.path(), |done, total| {
            events.push((done, total));
        });

        assert_eq!(result.entries.len(), 2);
        assert_eq!(events.first(), Some(&(0, 2)));
        assert_eq!(events.last(), Some(&(2, 2)));
    }

    #[test]
    fn loads_entries_from_a_directory() {
        let entries = load_entries_from_dir(&fixtures().join("areas")).entries;
        assert!(!entries.is_empty());
        assert!(
            entries
                .iter()
                .all(|entry| entry.entry_type == EntryType::Area)
        );
        assert!(
            entries
                .iter()
                .any(|entry| entry.name == "The Whispering Forest")
        );
    }

    #[test]
    fn missing_directory_loads_empty() {
        let result = load_entries_from_dir(Path::new("does/not/exist"));
        assert!(result.entries.is_empty());
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn bad_file_becomes_a_warning() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("bad.md"), "---\nname: [unclosed\n---\nBody").unwrap();
        let result = load_entries_from_dir(tmp.path());
        assert!(result.entries.is_empty());
        assert_eq!(result.warnings.len(), 1);
    }

    #[test]
    fn loads_all_types_in_order() {
        let result = load_all_entries(&fixtures());
        let types: Vec<_> = result
            .entries
            .iter()
            .map(|entry| entry.entry_type)
            .collect();
        assert!(types.contains(&EntryType::Area));
        assert!(types.contains(&EntryType::Npc));
        assert!(types.contains(&EntryType::Group));
        assert!(types.contains(&EntryType::Object));
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn filters_by_type() {
        let result = load_entries_by_type(&fixtures(), EntryType::Npc);
        assert!(!result.entries.is_empty());
        assert!(
            result
                .entries
                .iter()
                .all(|entry| entry.entry_type == EntryType::Npc)
        );
    }

    #[test]
    fn finds_exact_then_substring_then_filename() {
        let content = fixtures();
        let exact = find_entry_by_name(&content, "The Whispering Forest", None).unwrap();
        assert_eq!(exact.name, "The Whispering Forest");

        let substring = find_entry_by_name(&content, "whisper", None).unwrap();
        assert!(substring.name.contains("Whisper"));

        let filename = find_entry_by_name(&content, "magic-sword", None);
        assert!(filename.is_some());

        assert!(find_entry_by_name(&content, "nonexistent", None).is_none());
    }

    #[test]
    fn find_respects_type_filter() {
        let content = fixtures();
        let npc = find_entry_by_name(&content, "Marcus", Some(EntryType::Npc)).unwrap();
        assert_eq!(npc.entry_type, EntryType::Npc);
        assert!(find_entry_by_name(&content, "Marcus", Some(EntryType::Area)).is_none());
    }
}
