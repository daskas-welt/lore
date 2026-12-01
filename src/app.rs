//! Application state: filtering, search, selection, and input handling.

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;
use ratatui::widgets::ListState;

use crate::config::Config;
use crate::editor::Editor;
use crate::loader::{LoadResult, load_all_entries};
use crate::model::{EntryType, LoreEntry};
use crate::theme::ThemeMode;

/// Screen regions recorded during the last draw, used for mouse hit-testing.
#[derive(Debug, Clone, Default)]
pub struct UiLayout {
    pub tabs: Vec<Rect>,
    pub search: Rect,
    pub list: Rect,
    pub content: Rect,
    pub help: Option<Rect>,
}

pub struct App {
    pub entries: Vec<LoreEntry>,
    pub warnings: Vec<String>,
    pub config: Config,
    pub filter: Option<EntryType>,
    pub query: String,
    pub search_mode: bool,
    pub selected: usize,
    pub list_state: ListState,
    pub content_scroll: u16,
    pub max_content_scroll: u16,
    pub theme: ThemeMode,
    pub should_quit: bool,
    pub show_help: bool,
    pub editor: Option<Editor>,
    pub status: Option<String>,
    pub layout: UiLayout,
}

impl App {
    pub fn new(config: Config) -> Self {
        let theme = config.theme();
        let LoadResult { entries, warnings } = load_all_entries(&config.content_dir());
        Self::with_config(entries, warnings, config, theme)
    }

    pub fn with_entries(entries: Vec<LoreEntry>) -> Self {
        let config = Config::at(std::env::temp_dir().join("lore-app-test"));
        Self::with_config(entries, Vec::new(), config, ThemeMode::Light)
    }

    pub fn with_config(
        entries: Vec<LoreEntry>,
        warnings: Vec<String>,
        config: Config,
        theme: ThemeMode,
    ) -> Self {
        let mut app = Self {
            entries,
            warnings,
            config,
            filter: None,
            query: String::new(),
            search_mode: false,
            selected: 0,
            list_state: ListState::default(),
            content_scroll: 0,
            max_content_scroll: 0,
            theme,
            should_quit: false,
            show_help: false,
            editor: None,
            status: None,
            layout: UiLayout::default(),
        };
        app.refresh();
        app
    }

    /// Indices into `entries` after the type filter and search query.
    ///
    /// A non-empty search always spans every entry type (spec FR-003) and
    /// ranks exact name matches ahead of substring and tag-only matches.
    pub fn filtered_indices(&self) -> Vec<usize> {
        let query = self.query.trim().to_lowercase();
        let mut matches: Vec<(usize, u8)> = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| {
                if query.is_empty() {
                    self.filter
                        .is_none_or(|filter| filter == entry.entry_type)
                        .then_some((index, 0))
                } else {
                    search_rank(entry, &query).map(|rank| (index, rank))
                }
            })
            .collect();

        matches.sort_by_key(|(_, rank)| *rank);
        matches.into_iter().map(|(index, _)| index).collect()
    }

    pub fn filtered_entries(&self) -> Vec<&LoreEntry> {
        self.filtered_indices()
            .into_iter()
            .filter_map(|index| self.entries.get(index))
            .collect()
    }

    pub fn selected_entry(&self) -> Option<&LoreEntry> {
        let indices = self.filtered_indices();
        indices
            .get(self.selected)
            .and_then(|index| self.entries.get(*index))
    }

    pub fn result_count(&self) -> usize {
        self.filtered_indices().len()
    }

    pub fn is_searching(&self) -> bool {
        self.search_mode
    }

    pub fn refresh(&mut self) {
        let len = self.result_count();
        if len == 0 {
            self.selected = 0;
            self.list_state.select(None);
        } else {
            self.selected = self.selected.min(len - 1);
            self.list_state.select(Some(self.selected));
        }
        self.content_scroll = 0;
        self.max_content_scroll = 0;
    }

    pub fn set_filter(&mut self, filter: Option<EntryType>) {
        self.filter = filter;
        self.query.clear();
        self.search_mode = false;
        self.refresh();
    }

    pub fn set_query(&mut self, query: impl Into<String>) {
        self.query = query.into();
        self.selected = 0;
        self.refresh();
    }

    pub fn push_query_char(&mut self, character: char) {
        self.query.push(character);
        self.selected = 0;
        self.refresh();
    }

    pub fn backspace_query(&mut self) {
        self.query.pop();
        self.selected = 0;
        self.refresh();
    }

    pub fn clear_query(&mut self) {
        self.query.clear();
        self.search_mode = false;
        self.selected = 0;
        self.refresh();
    }

    pub fn select(&mut self, index: usize) {
        let len = self.result_count();
        if len == 0 {
            return;
        }
        self.selected = index.min(len - 1);
        self.list_state.select(Some(self.selected));
        self.content_scroll = 0;
        self.max_content_scroll = 0;
    }

    pub fn select_next(&mut self) {
        let len = self.result_count();
        if len > 0 {
            self.select((self.selected + 1).min(len - 1));
        }
    }

    pub fn select_previous(&mut self) {
        self.select(self.selected.saturating_sub(1));
    }

    pub fn select_first(&mut self) {
        self.select(0);
    }

    pub fn select_last(&mut self) {
        let len = self.result_count();
        if len > 0 {
            self.select(len - 1);
        }
    }

    pub fn scroll_content(&mut self, delta: i32) {
        let next = self.content_scroll as i32 + delta;
        self.content_scroll = next.clamp(0, self.max_content_scroll as i32) as u16;
    }

    pub fn toggle_theme(&mut self) {
        self.theme = self.theme.toggle();
        if let Err(error) = self.config.set_theme(self.theme) {
            self.warnings
                .push(format!("could not save theme preference: {error}"));
        }
    }

    pub fn reload(&mut self) {
        self.reload_selecting(None);
        self.status = None;
    }

    fn reload_selecting(&mut self, select_path: Option<std::path::PathBuf>) {
        let LoadResult { entries, warnings } = load_all_entries(&self.config.content_dir());
        self.entries = entries;
        self.warnings = warnings;
        self.selected = 0;

        if let Some(path) = select_path
            && let Some(position) = self
                .filtered_indices()
                .iter()
                .position(|&index| self.entries[index].path == path)
        {
            self.selected = position;
        }

        self.refresh();
    }

    pub fn begin_edit(&mut self) {
        let Some(entry) = self.selected_entry().cloned() else {
            return;
        };

        match Editor::open(&entry) {
            Ok(editor) => {
                self.editor = Some(editor);
                self.search_mode = false;
                self.show_help = false;
                self.status = None;
            }
            Err(error) => self
                .warnings
                .push(format!("could not edit {}: {error}", entry.path.display())),
        }
    }

    pub fn save_editor(&mut self) {
        let result = {
            let Some(editor) = self.editor.as_mut() else {
                return;
            };
            match editor.save() {
                Ok(()) => Ok((editor.path.clone(), editor.name.clone())),
                Err(error) => {
                    editor.error = Some(error.to_string());
                    Err(())
                }
            }
        };

        if let Ok((path, name)) = result {
            self.editor = None;
            self.reload_selecting(Some(path));
            self.status = Some(format!("Saved {name}"));
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }

        if self.editor.is_some() {
            self.handle_editor_key(key);
            return;
        }

        self.status = None;

        if self.show_help {
            match key.code {
                KeyCode::Esc
                | KeyCode::Char('q')
                | KeyCode::Char('h')
                | KeyCode::Char('?')
                | KeyCode::F(1) => self.show_help = false,
                _ => {}
            }
            return;
        }

        if self.search_mode {
            self.handle_search_key(key);
            return;
        }

        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('/') => self.search_mode = true,
            KeyCode::Char('t') => self.toggle_theme(),
            KeyCode::Char('h') | KeyCode::Char('?') | KeyCode::F(1) => self.show_help = true,
            KeyCode::Char('r') => self.reload(),
            KeyCode::Char('e') => self.begin_edit(),
            KeyCode::Up | KeyCode::Char('k') => self.select_previous(),
            KeyCode::Down | KeyCode::Char('j') => self.select_next(),
            KeyCode::Home => self.select_first(),
            KeyCode::End => self.select_last(),
            KeyCode::PageUp => self.scroll_content(-8),
            KeyCode::PageDown => self.scroll_content(8),
            KeyCode::Esc => {
                if !self.query.is_empty() {
                    self.query.clear();
                    self.refresh();
                } else {
                    self.search_mode = false;
                }
            }
            _ => {}
        }
    }

    fn handle_editor_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            if key.code == KeyCode::Char('s') {
                self.save_editor();
            }
            return;
        }

        if key.code == KeyCode::Esc {
            let discard = match self.editor.as_mut() {
                Some(editor) if editor.dirty && !editor.confirm_discard => {
                    editor.confirm_discard = true;
                    false
                }
                _ => true,
            };
            if discard {
                self.editor = None;
                self.status = Some("Editing cancelled".to_string());
            }
            return;
        }

        let Some(editor) = self.editor.as_mut() else {
            return;
        };

        match key.code {
            KeyCode::Char(character) if !key.modifiers.contains(KeyModifiers::ALT) => {
                editor.insert_char(character);
            }
            KeyCode::Enter => editor.newline(),
            KeyCode::Backspace => editor.backspace(),
            KeyCode::Delete => editor.delete(),
            KeyCode::Left => editor.move_left(),
            KeyCode::Right => editor.move_right(),
            KeyCode::Up => editor.move_up(),
            KeyCode::Down => editor.move_down(),
            KeyCode::Home => editor.home(),
            KeyCode::End => editor.end(),
            KeyCode::PageUp => editor.page_up(),
            KeyCode::PageDown => editor.page_down(),
            KeyCode::Tab => editor.insert_str("    "),
            _ => {}
        }
    }

    fn handle_search_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                if self.query.is_empty() {
                    self.search_mode = false;
                } else {
                    self.query.clear();
                    self.selected = 0;
                    self.refresh();
                }
            }
            KeyCode::Enter => self.search_mode = false,
            KeyCode::Backspace => self.backspace_query(),
            KeyCode::Delete => self.clear_query(),
            KeyCode::Up => self.select_previous(),
            KeyCode::Down => self.select_next(),
            KeyCode::Char(character)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && !key.modifiers.contains(KeyModifiers::ALT) =>
            {
                self.push_query_char(character);
            }
            _ => {}
        }
    }

    pub fn handle_mouse(&mut self, mouse: MouseEvent) {
        if self.editor.is_some() {
            return;
        }
        self.status = None;

        match mouse.kind {
            MouseEventKind::ScrollUp => {
                if contains(self.layout.list, mouse.column, mouse.row) {
                    self.select_previous();
                } else {
                    self.scroll_content(-3);
                }
            }
            MouseEventKind::ScrollDown => {
                if contains(self.layout.list, mouse.column, mouse.row) {
                    self.select_next();
                } else {
                    self.scroll_content(3);
                }
            }
            MouseEventKind::Down(MouseButton::Left) => {
                if self.show_help {
                    self.show_help = false;
                    return;
                }
                if contains(self.layout.search, mouse.column, mouse.row) {
                    self.search_mode = true;
                    return;
                }
                if let Some(index) = self
                    .layout
                    .tabs
                    .iter()
                    .position(|tab| contains(*tab, mouse.column, mouse.row))
                {
                    self.set_filter(match index {
                        1 => Some(EntryType::Area),
                        2 => Some(EntryType::Npc),
                        3 => Some(EntryType::Group),
                        4 => Some(EntryType::Object),
                        _ => None,
                    });
                    return;
                }
                if contains(self.layout.list, mouse.column, mouse.row) {
                    let offset = self.list_state.offset();
                    let row = mouse.row.saturating_sub(self.layout.list.y) as usize + offset;
                    self.select(row);
                }
            }
            _ => {}
        }
    }
}

fn search_rank(entry: &LoreEntry, query: &str) -> Option<u8> {
    let name = entry.name.to_lowercase();
    if name == query {
        Some(0)
    } else if name.starts_with(query) {
        Some(1)
    } else if name.contains(query) {
        Some(2)
    } else if entry
        .tags
        .iter()
        .any(|tag| tag.to_lowercase().contains(query))
    {
        Some(3)
    } else {
        None
    }
}

fn contains(rect: Rect, column: u16, row: u16) -> bool {
    rect.width > 0
        && rect.height > 0
        && column >= rect.x
        && column < rect.x + rect.width
        && row >= rect.y
        && row < rect.y + rect.height
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::{KeyEventKind, KeyEventState};

    fn entry(name: &str, entry_type: EntryType, tags: &[&str], content: &str) -> LoreEntry {
        LoreEntry::new(name, entry_type)
            .unwrap()
            .with_tags(tags.iter().copied())
            .with_content(content)
    }

    fn app() -> App {
        App::with_entries(vec![
            entry(
                "The Whispering Forest",
                EntryType::Area,
                &["forest"],
                "Trees.",
            ),
            entry("Old Marcus", EntryType::Npc, &["merchant"], "A merchant."),
            entry("City Watch", EntryType::Group, &["guards"], "Guards."),
            entry("Dragon Slayer", EntryType::Object, &["weapon"], "A sword."),
        ])
    }

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent {
            code,
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
            state: KeyEventState::NONE,
        }
    }

    fn ctrl(code: KeyCode) -> KeyEvent {
        KeyEvent {
            code,
            modifiers: KeyModifiers::CONTROL,
            kind: KeyEventKind::Press,
            state: KeyEventState::NONE,
        }
    }

    fn app_with_file(contents: &str) -> (App, tempfile::TempDir, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let content_dir = tmp.path().join("content");
        std::fs::create_dir_all(content_dir.join("areas")).unwrap();
        let path = content_dir.join("areas/entry.md");
        std::fs::write(&path, contents).unwrap();
        let config = Config::at(tmp.path().join(".lore")).with_content_dir(&content_dir);
        (App::new(config), tmp, path)
    }

    #[test]
    fn starts_on_the_first_entry() {
        let app = app();
        assert_eq!(app.result_count(), 4);
        assert_eq!(app.selected_entry().unwrap().name, "The Whispering Forest");
    }

    #[test]
    fn type_filter_limits_entries() {
        let mut app = app();
        app.set_filter(Some(EntryType::Npc));
        assert_eq!(app.result_count(), 1);
        assert_eq!(app.selected_entry().unwrap().name, "Old Marcus");
    }

    #[test]
    fn search_matches_names_and_tags_case_insensitively() {
        let mut app = app();
        app.set_query("FOREST");
        assert_eq!(app.result_count(), 1);

        app.set_query("merchant");
        assert_eq!(app.result_count(), 1);
        assert_eq!(app.selected_entry().unwrap().name, "Old Marcus");
    }

    #[test]
    fn search_spans_all_types_even_when_filtered() {
        let mut app = app();
        app.set_filter(Some(EntryType::Area));
        app.set_query("dragon");
        assert_eq!(app.result_count(), 1);
        assert_eq!(app.selected_entry().unwrap().entry_type, EntryType::Object);
    }

    #[test]
    fn search_ranks_exact_names_first() {
        let mut app = App::with_entries(vec![
            entry("Forest of Whispers", EntryType::Area, &[], ""),
            entry("Forest", EntryType::Area, &[], ""),
        ]);
        app.set_query("forest");
        let results = app.filtered_entries();
        assert_eq!(results[0].name, "Forest");
        assert_eq!(results[1].name, "Forest of Whispers");
    }

    #[test]
    fn no_matches_has_no_selection() {
        let mut app = app();
        app.set_query("zzzz");
        assert_eq!(app.result_count(), 0);
        assert!(app.selected_entry().is_none());
    }

    #[test]
    fn clearing_search_restores_the_full_list() {
        let mut app = app();
        app.set_query("forest");
        assert_eq!(app.result_count(), 1);
        app.clear_query();
        assert_eq!(app.result_count(), 4);
    }

    #[test]
    fn keyboard_navigates_and_selects() {
        let mut app = app();
        app.handle_key(key(KeyCode::Down));
        assert_eq!(app.selected_entry().unwrap().name, "Old Marcus");
        app.handle_key(key(KeyCode::Down));
        assert_eq!(app.selected_entry().unwrap().name, "City Watch");
        app.handle_key(key(KeyCode::Up));
        assert_eq!(app.selected_entry().unwrap().name, "Old Marcus");
        app.handle_key(key(KeyCode::End));
        assert_eq!(app.selected_entry().unwrap().name, "Dragon Slayer");
        app.handle_key(key(KeyCode::Home));
        assert_eq!(app.selected_entry().unwrap().name, "The Whispering Forest");
    }

    #[test]
    fn slash_enters_search_and_typing_filters() {
        let mut app = app();
        app.handle_key(key(KeyCode::Char('/')));
        assert!(app.is_searching());
        for character in "marcus".chars() {
            app.handle_key(key(KeyCode::Char(character)));
        }
        assert_eq!(app.result_count(), 1);
        assert_eq!(app.selected_entry().unwrap().name, "Old Marcus");
    }

    #[test]
    fn escape_clears_search_then_leaves_search_mode() {
        let mut app = app();
        app.handle_key(key(KeyCode::Char('/')));
        app.handle_key(key(KeyCode::Char('f')));
        app.handle_key(key(KeyCode::Esc));
        assert_eq!(app.query, "");
        assert!(app.is_searching());
        app.handle_key(key(KeyCode::Esc));
        assert!(!app.is_searching());
    }

    #[test]
    fn type_filter_shortcuts_are_ignored() {
        let mut app = app();
        for character in ['1', '2', '3', '4', '5'] {
            app.handle_key(key(KeyCode::Char(character)));
            assert_eq!(app.filter, None);
        }
        app.handle_key(key(KeyCode::Tab));
        assert_eq!(app.filter, None);
        app.handle_key(key(KeyCode::BackTab));
        assert_eq!(app.filter, None);
    }

    #[test]
    fn edit_key_reports_missing_source_file() {
        let mut app = app();
        app.handle_key(key(KeyCode::Char('e')));
        assert!(app.editor.is_none());
        assert!(
            app.warnings
                .iter()
                .any(|warning| warning.contains("could not edit"))
        );
    }

    #[test]
    fn edit_mode_saves_and_reloads_the_entry() {
        let (mut app, _tmp, path) = app_with_file("---\nname: Entry\ntype: area\n---\nOld body.\n");

        app.handle_key(key(KeyCode::Char('e')));
        assert!(app.editor.is_some());
        app.handle_key(key(KeyCode::End));
        app.handle_key(key(KeyCode::Char('!')));
        assert!(app.editor.as_ref().unwrap().dirty);

        app.handle_key(ctrl(KeyCode::Char('s')));
        assert!(app.editor.is_none());

        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.contains("Old body.!"));
        assert!(raw.contains("name: Entry"));
        assert!(app.selected_entry().unwrap().content.contains("Old body.!"));
        assert!(app.status.as_deref().unwrap_or_default().contains("Saved"));
    }

    #[test]
    fn escape_requires_confirmation_before_discarding_edits() {
        let (mut app, _tmp, _path) =
            app_with_file("---\nname: Entry\ntype: area\n---\nOld body.\n");

        app.handle_key(key(KeyCode::Char('e')));
        app.handle_key(key(KeyCode::End));
        app.handle_key(key(KeyCode::Char('x')));
        app.handle_key(key(KeyCode::Esc));
        assert!(app.editor.is_some());
        assert!(app.editor.as_ref().unwrap().confirm_discard);

        app.handle_key(key(KeyCode::Esc));
        assert!(app.editor.is_none());
    }

    #[test]
    fn help_opens_and_closes() {
        let mut app = app();
        app.handle_key(key(KeyCode::Char('h')));
        assert!(app.show_help);
        app.handle_key(key(KeyCode::Esc));
        assert!(!app.show_help);
    }

    #[test]
    fn quit_key_sets_should_quit() {
        let mut app = app();
        app.handle_key(key(KeyCode::Char('q')));
        assert!(app.should_quit);
    }

    #[test]
    fn scroll_is_clamped_to_render_bounds() {
        let mut app = app();
        app.max_content_scroll = 10;
        app.scroll_content(4);
        assert_eq!(app.content_scroll, 4);
        app.scroll_content(100);
        assert_eq!(app.content_scroll, 10);
        app.scroll_content(-100);
        assert_eq!(app.content_scroll, 0);
    }

    #[test]
    fn mouse_click_selects_a_row() {
        let mut app = app();
        app.layout.list = Rect::new(0, 5, 30, 10);
        app.handle_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: 2,
            row: 6,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.selected, 1);
        assert_eq!(app.selected_entry().unwrap().name, "Old Marcus");
    }

    #[test]
    fn mouse_click_on_tabs_switches_filter() {
        let mut app = app();
        app.layout.tabs = vec![
            Rect::new(0, 1, 10, 1),
            Rect::new(10, 1, 10, 1),
            Rect::new(20, 1, 10, 1),
        ];
        app.handle_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: 21,
            row: 1,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.filter, Some(EntryType::Npc));
    }
}
