//! Inline text editor for entry bodies.
//!
//! The editor changes only the entry body/description. Markdown frontmatter is
//! preserved; YAML and JSON documents keep their other keys and have
//! `description` (or `content`) replaced.

use std::fs;
use std::io;
use std::path::PathBuf;

use serde_json::Value;

use crate::model::LoreEntry;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DocumentKind {
    Markdown,
    Yaml,
    Json,
}

#[derive(Debug, thiserror::Error)]
pub enum EditorError {
    #[error("this entry has no source file to edit")]
    NoPath,
    #[error("could not read {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("could not write {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("unsupported file type: {path}")]
    Unsupported { path: PathBuf },
    #[error("invalid document in {path}: {message}")]
    Invalid { path: PathBuf, message: String },
}

#[derive(Clone)]
pub struct Editor {
    pub path: PathBuf,
    pub name: String,
    kind: DocumentKind,
    markdown_prefix: String,
    document: Option<Value>,
    pub lines: Vec<String>,
    pub row: usize,
    pub col: usize,
    pub scroll: usize,
    pub hscroll: u16,
    pub dirty: bool,
    pub confirm_discard: bool,
    pub error: Option<String>,
    undo_stack: Vec<(Vec<String>, usize, usize)>,
}

impl Editor {
    /// Open the editable body of an entry.
    pub fn open(entry: &LoreEntry) -> Result<Self, EditorError> {
        if entry.path.as_os_str().is_empty() {
            return Err(EditorError::NoPath);
        }

        let path = entry.path.clone();
        let raw = fs::read_to_string(&path).map_err(|source| EditorError::Read {
            path: path.clone(),
            source,
        })?;

        let extension = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();

        let (kind, prefix, document, body) = match extension.as_str() {
            "md" => {
                let (prefix, body) = split_markdown_prefix(&raw);
                (DocumentKind::Markdown, prefix, None, body)
            }
            "yaml" | "yml" => {
                let document =
                    serde_yaml::from_str::<Value>(&raw).map_err(|error| EditorError::Invalid {
                        path: path.clone(),
                        message: error.to_string(),
                    })?;
                let body = document_body(&document).to_string();
                (DocumentKind::Yaml, String::new(), Some(document), body)
            }
            "json" => {
                let document =
                    serde_json::from_str::<Value>(&raw).map_err(|error| EditorError::Invalid {
                        path: path.clone(),
                        message: error.to_string(),
                    })?;
                let body = document_body(&document).to_string();
                (DocumentKind::Json, String::new(), Some(document), body)
            }
            _ => {
                return Err(EditorError::Unsupported { path });
            }
        };

        Ok(Self::from_body(
            path,
            entry.name.clone(),
            kind,
            prefix,
            document,
            &body,
        ))
    }

    fn from_body(
        path: PathBuf,
        name: String,
        kind: DocumentKind,
        markdown_prefix: String,
        document: Option<Value>,
        body: &str,
    ) -> Self {
        let mut lines: Vec<String> = body
            .trim_end_matches(['\n', '\r'])
            .split('\n')
            .map(str::to_string)
            .collect();
        if lines.is_empty() {
            lines.push(String::new());
        }

        Self {
            path,
            name,
            kind,
            markdown_prefix,
            document,
            lines,
            row: 0,
            col: 0,
            scroll: 0,
            hscroll: 0,
            dirty: false,
            confirm_discard: false,
            error: None,
            undo_stack: Vec::new(),
        }
    }

    fn push_undo(&mut self) {
        if self.undo_stack.len() >= 100 {
            self.undo_stack.remove(0);
        }
        self.undo_stack
            .push((self.lines.clone(), self.row, self.col));
    }

    /// The current line, used as the copy/cut unit.
    pub fn current_line(&self) -> String {
        self.lines.get(self.row).cloned().unwrap_or_default()
    }

    /// Remove and return the current line.
    pub fn cut_current_line(&mut self) -> String {
        self.push_undo();
        if self.lines.len() <= 1 {
            let line = self.lines[0].clone();
            self.lines[0].clear();
            self.row = 0;
            self.col = 0;
            self.mark_dirty();
            return line;
        }

        let line = self.lines.remove(self.row);
        if self.row >= self.lines.len() {
            self.row = self.lines.len().saturating_sub(1);
        }
        self.col = self.col.min(self.line_char_count());
        self.mark_dirty();
        line
    }

    /// Insert clipboard text at the cursor, honoring embedded newlines.
    pub fn paste(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.push_undo();
        let mut parts = text.split('\n');
        if let Some(first) = parts.next() {
            self.insert_str_inner(first);
        }
        for part in parts {
            self.newline_inner();
            self.insert_str_inner(part);
        }
    }

    /// Restore the buffer to before the last edit.
    pub fn undo(&mut self) {
        if let Some((lines, row, col)) = self.undo_stack.pop() {
            self.lines = lines;
            self.row = row.min(self.lines.len().saturating_sub(1));
            self.col = col.min(self.line_char_count());
            self.dirty = true;
            self.confirm_discard = false;
            self.error = None;
        }
    }

    /// Persist the edited body back to the source file.
    pub fn save(&mut self) -> Result<(), EditorError> {
        let body = self.lines.join("\n");
        let output = match self.kind {
            DocumentKind::Markdown => {
                let mut output = self.markdown_prefix.clone();
                output.push_str(&body);
                if !body.is_empty() && !output.ends_with('\n') {
                    output.push('\n');
                }
                output
            }
            DocumentKind::Yaml | DocumentKind::Json => {
                let mut document = self.document.clone().ok_or_else(|| EditorError::Invalid {
                    path: self.path.clone(),
                    message: "document was not loaded".to_string(),
                })?;
                let Value::Object(ref mut map) = document else {
                    return Err(EditorError::Invalid {
                        path: self.path.clone(),
                        message: "expected a mapping/object at the top level".to_string(),
                    });
                };
                let key = if map.contains_key("content") && !map.contains_key("description") {
                    "content"
                } else {
                    "description"
                };
                map.insert(key.to_string(), Value::String(body));

                let mut serialized = match self.kind {
                    DocumentKind::Yaml => {
                        serde_yaml::to_string(&document).map_err(|error| EditorError::Invalid {
                            path: self.path.clone(),
                            message: error.to_string(),
                        })?
                    }
                    DocumentKind::Json => {
                        serde_json::to_string_pretty(&document).map_err(|error| {
                            EditorError::Invalid {
                                path: self.path.clone(),
                                message: error.to_string(),
                            }
                        })?
                    }
                    DocumentKind::Markdown => unreachable!(),
                };
                if !serialized.ends_with('\n') {
                    serialized.push('\n');
                }
                serialized
            }
        };

        fs::write(&self.path, output).map_err(|source| EditorError::Write {
            path: self.path.clone(),
            source,
        })?;

        self.dirty = false;
        self.confirm_discard = false;
        self.error = None;
        Ok(())
    }

    pub fn insert_char(&mut self, character: char) {
        self.push_undo();
        self.insert_char_inner(character);
    }

    fn insert_char_inner(&mut self, character: char) {
        let index = self.byte_index();
        self.lines[self.row].insert(index, character);
        self.col += 1;
        self.mark_dirty();
    }

    pub fn insert_str(&mut self, text: &str) {
        self.push_undo();
        self.insert_str_inner(text);
    }

    fn insert_str_inner(&mut self, text: &str) {
        for character in text.chars() {
            self.insert_char_inner(character);
        }
    }

    pub fn newline(&mut self) {
        self.push_undo();
        self.newline_inner();
    }

    fn newline_inner(&mut self) {
        let index = self.byte_index();
        let rest = self.lines[self.row].split_off(index);
        self.lines.insert(self.row + 1, rest);
        self.row += 1;
        self.col = 0;
        self.mark_dirty();
    }

    pub fn backspace(&mut self) {
        if self.col == 0 && self.row == 0 {
            return;
        }
        self.push_undo();
        if self.col > 0 {
            let index = self.byte_index_at(self.col - 1);
            let length = self.lines[self.row][index..]
                .chars()
                .next()
                .map(char::len_utf8)
                .unwrap_or(0);
            self.lines[self.row].replace_range(index..index + length, "");
            self.col -= 1;
            self.mark_dirty();
        } else if self.row > 0 {
            let current = self.lines.remove(self.row);
            self.row -= 1;
            self.col = self.line_char_count();
            self.lines[self.row].push_str(&current);
            self.mark_dirty();
        }
    }

    pub fn delete(&mut self) {
        if self.col == self.line_char_count() && self.row + 1 >= self.lines.len() {
            return;
        }
        self.push_undo();
        if self.col < self.line_char_count() {
            let index = self.byte_index();
            let length = self.lines[self.row][index..]
                .chars()
                .next()
                .map(char::len_utf8)
                .unwrap_or(0);
            self.lines[self.row].replace_range(index..index + length, "");
            self.mark_dirty();
        } else if self.row + 1 < self.lines.len() {
            let next = self.lines.remove(self.row + 1);
            self.lines[self.row].push_str(&next);
            self.mark_dirty();
        }
    }

    pub fn move_left(&mut self) {
        if self.col > 0 {
            self.col -= 1;
        } else if self.row > 0 {
            self.row -= 1;
            self.col = self.line_char_count();
        }
    }

    pub fn move_right(&mut self) {
        if self.col < self.line_char_count() {
            self.col += 1;
        } else if self.row + 1 < self.lines.len() {
            self.row += 1;
            self.col = 0;
        }
    }

    pub fn move_up(&mut self) {
        if self.row > 0 {
            self.row -= 1;
            self.col = self.col.min(self.line_char_count());
        }
    }

    pub fn move_down(&mut self) {
        if self.row + 1 < self.lines.len() {
            self.row += 1;
            self.col = self.col.min(self.line_char_count());
        }
    }

    pub fn home(&mut self) {
        self.col = 0;
    }

    pub fn end(&mut self) {
        self.col = self.line_char_count();
    }

    pub fn page_up(&mut self) {
        self.row = self.row.saturating_sub(10);
        self.col = self.col.min(self.line_char_count());
    }

    pub fn page_down(&mut self) {
        self.row = (self.row + 10).min(self.lines.len() - 1);
        self.col = self.col.min(self.line_char_count());
    }

    /// Keep the cursor visible in a viewport of `height` rows by `width` columns.
    pub fn ensure_visible(&mut self, height: u16, width: u16) {
        let height = height.max(1) as usize;
        if self.row < self.scroll {
            self.scroll = self.row;
        } else if self.row >= self.scroll + height {
            self.scroll = self.row + 1 - height;
        }
        let max_scroll = self.lines.len().saturating_sub(height);
        self.scroll = self.scroll.min(max_scroll);

        let width = width.max(1) as usize;
        let hscroll = self.hscroll as usize;
        if self.col < hscroll {
            self.hscroll = self.col.min(u16::MAX as usize) as u16;
        } else if self.col >= hscroll + width {
            self.hscroll = (self.col + 1 - width).min(u16::MAX as usize) as u16;
        }
    }

    fn mark_dirty(&mut self) {
        self.dirty = true;
        self.confirm_discard = false;
        self.error = None;
    }

    fn byte_index(&self) -> usize {
        self.byte_index_at(self.col)
    }

    fn byte_index_at(&self, col: usize) -> usize {
        self.lines[self.row]
            .char_indices()
            .nth(col)
            .map(|(index, _)| index)
            .unwrap_or_else(|| self.lines[self.row].len())
    }

    fn line_char_count(&self) -> usize {
        self.lines[self.row].chars().count()
    }
}

fn split_markdown_prefix(content: &str) -> (String, String) {
    let normalized = content.replace("\r\n", "\n");
    if let Some(rest) = normalized.strip_prefix("---\n")
        && let Some(end) = rest.find("\n---")
    {
        let mut body_start = 4 + end + 4;
        // Skip the blank separator between frontmatter and body so the
        // editor opens on the first real line. The prefix keeps the blank
        // line, so saving round-trips the file unchanged.
        while normalized[body_start..].starts_with('\n') {
            body_start += 1;
        }
        return (
            normalized[..body_start].to_string(),
            normalized[body_start..].to_string(),
        );
    }
    (String::new(), normalized)
}

fn document_body(document: &Value) -> &str {
    document
        .get("description")
        .or_else(|| document.get("content"))
        .and_then(Value::as_str)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::EntryType;
    use std::path::Path;

    fn entry_for(path: &Path) -> LoreEntry {
        LoreEntry::new("Entry", EntryType::Area)
            .unwrap()
            .with_path(path)
    }

    #[test]
    fn markdown_edit_preserves_frontmatter() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("forest.md");
        fs::write(
            &path,
            "---\nname: Forest\ntype: area\ntags: [old, quiet]\n---\nOld body.\n",
        )
        .unwrap();

        let mut editor = Editor::open(&entry_for(&path)).unwrap();
        assert_eq!(editor.lines, vec!["Old body."]);
        editor.end();
        editor.insert_str(" Changed.");
        editor.save().unwrap();

        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.starts_with("---\nname: Forest\ntype: area\ntags: [old, quiet]\n---\n"));
        assert!(raw.contains("Old body. Changed."));
    }

    #[test]
    fn yaml_edit_updates_description_and_keeps_other_keys() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("npc.yaml");
        fs::write(
            &path,
            "name: Marcus\ntype: npc\ntags:\n  - merchant\ndescription: Old body.\n",
        )
        .unwrap();

        let mut editor = Editor::open(&entry_for(&path)).unwrap();
        editor.end();
        editor.insert_str(" Changed.");
        editor.save().unwrap();

        let raw = fs::read_to_string(&path).unwrap();
        let value: Value = serde_yaml::from_str(&raw).unwrap();
        assert_eq!(value["name"], "Marcus");
        assert_eq!(value["type"], "npc");
        assert_eq!(value["tags"][0], "merchant");
        assert_eq!(value["description"], "Old body. Changed.");
    }

    #[test]
    fn json_edit_updates_content_when_content_key_is_used() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("object.json");
        fs::write(
            &path,
            r#"{"name":"Sword","type":"object","tags":["weapon"],"content":"Old body."}"#,
        )
        .unwrap();

        let mut editor = Editor::open(&entry_for(&path)).unwrap();
        editor.end();
        editor.insert_str(" Changed.");
        editor.save().unwrap();

        let raw = fs::read_to_string(&path).unwrap();
        let value: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(value["name"], "Sword");
        assert_eq!(value["tags"][0], "weapon");
        assert_eq!(value["content"], "Old body. Changed.");
        assert!(value.get("description").is_none());
    }

    #[test]
    fn editing_operations_handle_unicode_and_newlines() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("entry.md");
        fs::write(&path, "Café\n").unwrap();

        let mut editor = Editor::open(&entry_for(&path)).unwrap();
        editor.end();
        editor.insert_char('!');
        assert_eq!(editor.lines[0], "Café!");
        editor.backspace();
        assert_eq!(editor.lines[0], "Café");

        editor.home();
        editor.insert_str("A ");
        assert_eq!(editor.lines[0], "A Café");
        editor.end();
        editor.newline();
        editor.insert_str("Second");
        assert_eq!(editor.lines, vec!["A Café", "Second"]);
        assert_eq!((editor.row, editor.col), (1, 6));

        editor.backspace();
        assert_eq!(editor.lines, vec!["A Café", "Secon"]);
        editor.delete();
        assert_eq!(editor.lines, vec!["A Café", "Secon"]);

        editor.move_up();
        assert_eq!(editor.row, 0);
        editor.move_down();
        assert_eq!(editor.row, 1);
        editor.home();
        editor.delete();
        assert_eq!(editor.lines, vec!["A Café", "econ"]);
        assert!(editor.dirty);
    }

    #[test]
    fn editor_skips_blank_line_after_frontmatter() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("forest.md");
        fs::write(
            &path,
            "---\nname: Forest\ntype: area\n---\n\n# The Forest\n\nBody.\n",
        )
        .unwrap();

        let mut editor = Editor::open(&entry_for(&path)).unwrap();
        assert_eq!(editor.lines[0], "# The Forest");
        editor.save().unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("---\n\n# The Forest"));
    }

    #[test]
    fn undo_restores_the_previous_buffer() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("entry.md");
        fs::write(&path, "Original\n").unwrap();

        let mut editor = Editor::open(&entry_for(&path)).unwrap();
        editor.end();
        editor.insert_str(" changed");
        assert_eq!(editor.lines[0], "Original changed");

        editor.undo();
        assert_eq!(editor.lines[0], "Original");
        assert!(editor.dirty);
    }

    #[test]
    fn ensure_visible_scrolls_horizontally_for_long_lines() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("long.md");
        fs::write(&path, "x".repeat(100)).unwrap();

        let mut editor = Editor::open(&entry_for(&path)).unwrap();
        editor.end();
        editor.ensure_visible(10, 20);
        assert!(editor.hscroll > 0);

        editor.home();
        editor.ensure_visible(10, 20);
        assert_eq!(editor.hscroll, 0);
    }

    #[test]
    fn unsupported_and_missing_paths_are_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("entry.txt");
        fs::write(&path, "text").unwrap();
        assert!(matches!(
            Editor::open(&entry_for(&path)),
            Err(EditorError::Unsupported { .. })
        ));

        let entry = LoreEntry::new("No path", EntryType::Area).unwrap();
        assert!(matches!(Editor::open(&entry), Err(EditorError::NoPath)));
    }
}
