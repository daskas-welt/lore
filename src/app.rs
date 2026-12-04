//! Application state: filtering, search, selection, and input handling.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;
use ratatui::widgets::ListState;

use crate::config::Config;
use crate::editor::Editor;
use crate::loader::{LoadResult, load_all_entries, load_all_entries_with_progress};
use crate::model::{EntryType, LoreEntry};
use crate::theme::{self, PaletteName, ThemeMode};

/// Screen regions recorded during the last draw, used for mouse hit-testing.
#[derive(Debug, Clone, Default)]
pub struct UiLayout {
    pub tabs: Vec<Rect>,
    pub search: Rect,
    pub list: Rect,
    pub content: Rect,
    pub help: Option<Rect>,
}

/// A background operation shown in the status strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusyState {
    Loading,
    Saving,
}

enum AppEvent {
    Progress {
        generation: u64,
        done: usize,
        total: usize,
    },
    Loaded {
        generation: u64,
        entries: Vec<LoreEntry>,
        warnings: Vec<String>,
        selected_path: Option<PathBuf>,
        status: Option<String>,
    },
    Saved {
        generation: u64,
        path: PathBuf,
        name: String,
        error: Option<String>,
    },
}

/// The single surface that owns keyboard input in the browse screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Focus {
    Tabs,
    #[default]
    List,
    Detail,
}

impl Focus {
    fn next(self) -> Self {
        match self {
            Focus::List => Focus::Detail,
            Focus::Detail => Focus::Tabs,
            Focus::Tabs => Focus::List,
        }
    }

    fn previous(self) -> Self {
        match self {
            Focus::List => Focus::Tabs,
            Focus::Tabs => Focus::Detail,
            Focus::Detail => Focus::List,
        }
    }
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
    pub palette: PaletteName,
    pub monochrome: bool,
    pub transparent: bool,
    pub should_quit: bool,
    pub show_help: bool,
    pub editor: Option<Editor>,
    pub status: Option<String>,
    pub clipboard: String,
    pub osc52: bool,
    pub focus: Focus,
    pub pending_g: bool,
    pub compact: bool,
    pub compact_detail: bool,
    pub busy: Option<BusyState>,
    pub progress: Option<(usize, usize)>,
    pub tick: u64,
    pub motion: bool,
    pub layout: UiLayout,
    load_generation: u64,
    save_generation: u64,
    tx: Sender<AppEvent>,
    rx: Receiver<AppEvent>,
}

impl App {
    pub fn new(config: Config) -> Self {
        let theme = config.theme();
        let LoadResult { entries, warnings } = load_all_entries(&config.content_dir());
        Self::with_config(entries, warnings, config, theme)
    }

    /// Start the TUI immediately and load content on a worker thread.
    pub fn new_loading(config: Config) -> Self {
        let theme = config.theme();
        let mut app = Self::with_config(Vec::new(), Vec::new(), config, theme);
        app.reload_async();
        app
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
        let (tx, rx) = mpsc::channel();
        let palette = config.palette();
        let transparent = config.transparent();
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
            palette,
            monochrome: palette == PaletteName::Monochrome || !theme::color_enabled(),
            transparent,
            should_quit: false,
            show_help: false,
            editor: None,
            status: None,
            clipboard: String::new(),
            osc52: !cfg!(test),
            focus: Focus::default(),
            pending_g: false,
            compact: false,
            compact_detail: false,
            busy: None,
            progress: None,
            tick: 0,
            motion: theme::motion_enabled(),
            layout: UiLayout::default(),
            load_generation: 0,
            save_generation: 0,
            tx,
            rx,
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
        self.compact_detail = false;
        self.refresh();
    }

    /// Move to the previous/next type tab, wrapping at both ends.
    pub fn cycle_filter(&mut self, delta: i32) {
        const FILTERS: [Option<EntryType>; 5] = [
            None,
            Some(EntryType::Area),
            Some(EntryType::Npc),
            Some(EntryType::Group),
            Some(EntryType::Object),
        ];
        let current = FILTERS
            .iter()
            .position(|filter| *filter == self.filter)
            .unwrap_or(0);
        let next = (current as i32 + delta).rem_euclid(FILTERS.len() as i32) as usize;
        self.set_filter(FILTERS[next]);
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

    pub fn cycle_palette(&mut self) {
        self.palette = self.palette.next();
        self.monochrome = self.palette == PaletteName::Monochrome || !theme::color_enabled();
        if let Err(error) = self.config.set_palette(self.palette) {
            self.warnings
                .push(format!("could not save palette preference: {error}"));
        }
        self.status = Some(format!("Palette: {}", self.palette.label()));
    }

    pub fn reload(&mut self) {
        self.reload_selecting(None);
        self.status = None;
    }

    /// Reload on a worker thread so the event loop stays responsive.
    pub fn reload_async(&mut self) {
        self.reload_async_selecting(None, Some("Reloaded".to_string()));
    }

    fn reload_async_selecting(&mut self, select_path: Option<PathBuf>, status: Option<String>) {
        self.load_generation = self.load_generation.wrapping_add(1);
        let generation = self.load_generation;
        self.busy = Some(BusyState::Loading);
        let directory = self.config.content_dir();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let progress_tx = tx.clone();
            let LoadResult { entries, warnings } =
                load_all_entries_with_progress(&directory, |done, total| {
                    let _ = progress_tx.send(AppEvent::Progress {
                        generation,
                        done,
                        total,
                    });
                });
            let _ = tx.send(AppEvent::Loaded {
                generation,
                entries,
                warnings,
                selected_path: select_path,
                status,
            });
        });
    }

    fn reload_selecting(&mut self, select_path: Option<PathBuf>) {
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

    pub fn is_busy(&self) -> bool {
        self.busy.is_some()
    }

    pub fn busy_label(&self) -> Option<&'static str> {
        match self.busy {
            Some(BusyState::Loading) => Some("Loading…"),
            Some(BusyState::Saving) => Some("Saving…"),
            None => None,
        }
    }

    pub fn busy_text(&self) -> Option<String> {
        match self.busy {
            Some(BusyState::Loading) => Some(match self.progress {
                Some((done, total)) => format!("Loading {done}/{total}…"),
                None => "Loading…".to_string(),
            }),
            Some(BusyState::Saving) => Some("Saving…".to_string()),
            None => None,
        }
    }

    pub fn spinner(&self) -> &'static str {
        if !self.motion {
            return "…";
        }
        const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
        FRAMES[(self.tick as usize) % FRAMES.len()]
    }

    pub fn advance_tick(&mut self) {
        if self.motion {
            self.tick = self.tick.wrapping_add(1);
        }
    }

    /// Drain completed background work. Call once per event-loop iteration.
    pub fn poll_background(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            self.handle_event(event);
        }
    }

    /// Block until the current background job finishes. Used by tests.
    pub fn wait_for_background(&mut self) {
        while self.busy.is_some() {
            match self.rx.recv_timeout(Duration::from_secs(5)) {
                Ok(event) => self.handle_event(event),
                Err(_) => break,
            }
        }
    }

    fn handle_event(&mut self, event: AppEvent) {
        match event {
            AppEvent::Progress {
                generation,
                done,
                total,
            } => {
                if generation == self.load_generation {
                    self.progress = Some((done, total));
                }
            }
            AppEvent::Loaded {
                generation,
                entries,
                warnings,
                selected_path,
                status,
            } => {
                if generation != self.load_generation {
                    return;
                }
                self.entries = entries;
                self.warnings = warnings;
                self.selected = 0;
                if let Some(path) = selected_path
                    && let Some(position) = self
                        .filtered_indices()
                        .iter()
                        .position(|&index| self.entries[index].path == path)
                {
                    self.selected = position;
                }
                self.refresh();
                self.busy = None;
                self.progress = None;
                if status.is_some() {
                    self.status = status;
                }
            }
            AppEvent::Saved {
                generation,
                path,
                name,
                error,
            } => {
                if generation != self.save_generation {
                    return;
                }
                self.busy = None;
                self.progress = None;
                match error {
                    None => {
                        self.editor = None;
                        self.focus = Focus::List;
                        self.status = Some(format!("Saved {name}"));
                        self.reload_async_selecting(Some(path), None);
                    }
                    Some(error) => {
                        if let Some(editor) = self.editor.as_mut() {
                            editor.error = Some(error);
                        }
                        self.status = Some("Save failed".to_string());
                    }
                }
            }
        }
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
                self.focus = Focus::Detail;
            }
            Err(error) => self
                .warnings
                .push(format!("could not edit {}: {error}", entry.path.display())),
        }
    }

    /// Save on a worker thread; the editor stays visible with a busy label.
    pub fn save_editor_async(&mut self) {
        let Some(editor) = self.editor.clone() else {
            return;
        };
        self.save_generation = self.save_generation.wrapping_add(1);
        let generation = self.save_generation;
        self.busy = Some(BusyState::Saving);
        self.status = None;
        let tx = self.tx.clone();
        let path = editor.path.clone();
        let name = editor.name.clone();
        thread::spawn(move || {
            let mut editor = editor;
            let error = editor.save().err().map(|error| error.to_string());
            let _ = tx.send(AppEvent::Saved {
                generation,
                path,
                name,
                error,
            });
        });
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
            self.focus = Focus::List;
            self.reload_selecting(Some(path));
            self.status = Some(format!("Saved {name}"));
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        // Ctrl+Q is the escape hatch from every layer, including text input.
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('q') {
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
                | KeyCode::Char('Q')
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

        if command_char(key.code) != Some('g') {
            self.pending_g = false;
        }

        match key.code {
            KeyCode::Char('q') | KeyCode::Char('Q') => self.should_quit = true,
            KeyCode::Char('/') => self.search_mode = true,
            KeyCode::Char('t') | KeyCode::Char('T') => self.toggle_theme(),
            KeyCode::Char('p') | KeyCode::Char('P') => self.cycle_palette(),
            KeyCode::Char('?') | KeyCode::F(1) => self.show_help = true,
            KeyCode::Char('r') | KeyCode::Char('R') | KeyCode::F(5) => self.reload_async(),
            KeyCode::Char('e') | KeyCode::Char('E') => self.begin_edit(),
            KeyCode::Up => match self.focus {
                Focus::Detail => self.scroll_content(-1),
                _ => self.select_previous(),
            },
            KeyCode::Down => match self.focus {
                Focus::Detail => self.scroll_content(1),
                _ => self.select_next(),
            },
            KeyCode::Left if self.focus == Focus::Tabs => self.cycle_filter(-1),
            KeyCode::Right if self.focus == Focus::Tabs => self.cycle_filter(1),
            KeyCode::Char('k') | KeyCode::Char('K') => self.select_previous(),
            KeyCode::Char('j') | KeyCode::Char('J') => self.select_next(),
            KeyCode::Home => self.select_first(),
            KeyCode::End => self.select_last(),
            KeyCode::Char('G') => self.select_last(),
            KeyCode::Char('g') => {
                if self.pending_g {
                    self.select_first();
                    self.pending_g = false;
                } else {
                    self.pending_g = true;
                }
            }
            KeyCode::PageUp | KeyCode::F(7) => self.scroll_content(-8),
            KeyCode::PageDown | KeyCode::F(8) => self.scroll_content(8),
            KeyCode::Char('u') | KeyCode::Char('U')
                if key.modifiers.contains(KeyModifiers::CONTROL) =>
            {
                self.scroll_content(-10);
            }
            KeyCode::Char('d') | KeyCode::Char('D')
                if key.modifiers.contains(KeyModifiers::CONTROL) =>
            {
                self.scroll_content(10);
            }
            KeyCode::Char('h') | KeyCode::Char('H') | KeyCode::Char('[') => self.cycle_filter(-1),
            KeyCode::Char('l') | KeyCode::Char('L') | KeyCode::Char(']') => self.cycle_filter(1),
            KeyCode::Tab => self.focus = self.focus.next(),
            KeyCode::BackTab => self.focus = self.focus.previous(),
            KeyCode::Enter => {
                if self.compact && !self.compact_detail {
                    self.compact_detail = true;
                    self.focus = Focus::Detail;
                }
            }
            KeyCode::Esc | KeyCode::F(3) => {
                if self.compact_detail {
                    self.compact_detail = false;
                    self.focus = Focus::List;
                } else if !self.query.is_empty() {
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
            match key.code {
                KeyCode::Char('s') if self.busy != Some(BusyState::Saving) => {
                    self.save_editor_async();
                }
                KeyCode::Char('z') => {
                    if let Some(editor) = self.editor.as_mut() {
                        editor.undo();
                    }
                }
                KeyCode::Char('c') | KeyCode::Insert => {
                    if let Some(editor) = self.editor.as_ref() {
                        let text = editor.current_line();
                        if !text.is_empty() {
                            self.clipboard = text.clone();
                            if self.osc52 {
                                write_osc52(&text);
                            }
                            self.status = Some("Copied line".to_string());
                        }
                    }
                }
                KeyCode::Char('x') => {
                    if let Some(editor) = self.editor.as_mut() {
                        let text = editor.cut_current_line();
                        if !text.is_empty() {
                            self.clipboard = text.clone();
                            if self.osc52 {
                                write_osc52(&text);
                            }
                            self.status = Some("Cut line".to_string());
                        }
                    }
                }
                KeyCode::Char('v') if !self.clipboard.is_empty() => {
                    let text = self.clipboard.clone();
                    if let Some(editor) = self.editor.as_mut() {
                        editor.paste(&text);
                    }
                    self.status = Some("Pasted".to_string());
                }
                _ => {}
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
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('c') | KeyCode::Insert => {
                    if !self.query.is_empty() {
                        self.clipboard = self.query.clone();
                        if self.osc52 {
                            write_osc52(&self.query);
                        }
                        self.status = Some("Copied search".to_string());
                    }
                }
                KeyCode::Char('x') => {
                    if !self.query.is_empty() {
                        self.clipboard = self.query.clone();
                        if self.osc52 {
                            write_osc52(&self.query);
                        }
                        self.query.clear();
                        self.selected = 0;
                        self.refresh();
                        self.status = Some("Cut search".to_string());
                    }
                }
                KeyCode::Char('v') if !self.clipboard.is_empty() => {
                    let text = self.clipboard.clone();
                    for character in text.chars().filter(|character| *character != '\n') {
                        self.push_query_char(character);
                    }
                    self.status = Some("Pasted".to_string());
                }
                _ => {}
            }
            return;
        }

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
            KeyCode::Enter => {
                self.search_mode = false;
                self.focus = Focus::List;
            }
            KeyCode::Tab => {
                self.search_mode = false;
                self.focus = Focus::List;
            }
            KeyCode::BackTab => {
                self.search_mode = false;
                self.focus = Focus::Tabs;
            }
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
                    self.focus = Focus::List;
                    self.search_mode = true;
                    return;
                }
                if let Some(index) = self
                    .layout
                    .tabs
                    .iter()
                    .position(|tab| contains(*tab, mouse.column, mouse.row))
                {
                    self.focus = Focus::Tabs;
                    if self.compact {
                        self.cycle_filter(1);
                        return;
                    }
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
                    self.focus = Focus::List;
                    let offset = self.list_state.offset();
                    let row = mouse.row.saturating_sub(self.layout.list.y) as usize + offset;
                    self.select(row);
                } else if contains(self.layout.content, mouse.column, mouse.row) {
                    self.focus = Focus::Detail;
                }
            }
            _ => {}
        }
    }
}

fn write_osc52(text: &str) {
    use std::io::Write;

    let encoded = base64_encode(text.as_bytes());
    let mut stdout = std::io::stdout();
    let _ = write!(stdout, "\x1b]52;c;{encoded}\x07");
    let _ = stdout.flush();
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::new();
    for chunk in bytes.chunks(3) {
        let first = chunk[0];
        output.push(TABLE[(first >> 2) as usize] as char);
        if chunk.len() > 1 {
            let second = chunk[1];
            output.push(TABLE[(((first & 0x03) << 4) | (second >> 4)) as usize] as char);
            if chunk.len() > 2 {
                let third = chunk[2];
                output.push(TABLE[(((second & 0x0f) << 2) | (third >> 6)) as usize] as char);
                output.push(TABLE[(third & 0x3f) as usize] as char);
            } else {
                output.push(TABLE[((second & 0x0f) << 2) as usize] as char);
                output.push('=');
            }
        } else {
            output.push(TABLE[((first & 0x03) << 4) as usize] as char);
            output.push('=');
            output.push('=');
        }
    }
    output
}

fn command_char(code: KeyCode) -> Option<char> {
    match code {
        KeyCode::Char(character) => Some(character.to_ascii_lowercase()),
        _ => None,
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
        app.wait_for_background();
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
        app.handle_key(key(KeyCode::Char('?')));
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
    fn h_and_l_cycle_type_tabs() {
        let mut app = app();
        app.handle_key(key(KeyCode::Char('l')));
        assert_eq!(app.filter, Some(EntryType::Area));
        app.handle_key(key(KeyCode::Char('h')));
        assert_eq!(app.filter, None);
        app.handle_key(key(KeyCode::Char('h')));
        assert_eq!(app.filter, Some(EntryType::Object));
    }

    #[test]
    fn uppercase_commands_are_case_insensitive() {
        let mut app = app();
        app.handle_key(key(KeyCode::Char('T')));
        assert_eq!(app.theme, ThemeMode::Dark);
    }

    #[test]
    fn p_cycles_and_persists_palette() {
        let tmp = tempfile::tempdir().unwrap();
        let config = Config::at(tmp.path());
        let mut app = App::with_config(Vec::new(), Vec::new(), config.clone(), ThemeMode::Dark);
        assert_eq!(app.palette, PaletteName::Default);

        app.handle_key(key(KeyCode::Char('p')));
        assert_eq!(app.palette, PaletteName::Monochrome);
        assert!(app.monochrome);
        assert_eq!(config.palette(), PaletteName::Monochrome);

        app.handle_key(key(KeyCode::Char('p')));
        assert_eq!(app.palette, PaletteName::Os2);
        assert!(!app.monochrome);
    }

    #[test]
    fn ctrl_c_does_not_quit_browse_or_search() {
        let mut app = app();
        app.handle_key(ctrl(KeyCode::Char('c')));
        assert!(!app.should_quit);

        app.handle_key(key(KeyCode::Char('/')));
        app.handle_key(ctrl(KeyCode::Char('c')));
        assert!(!app.should_quit);
        assert!(app.search_mode);
    }

    #[test]
    fn ctrl_q_quits_from_search() {
        let mut app = app();
        app.handle_key(key(KeyCode::Char('/')));
        app.handle_key(ctrl(KeyCode::Char('q')));
        assert!(app.should_quit);
    }

    #[test]
    fn tab_cycles_focus() {
        let mut app = app();
        assert_eq!(app.focus, Focus::List);
        app.handle_key(key(KeyCode::Tab));
        assert_eq!(app.focus, Focus::Detail);
        app.handle_key(key(KeyCode::Tab));
        assert_eq!(app.focus, Focus::Tabs);
        app.handle_key(key(KeyCode::BackTab));
        assert_eq!(app.focus, Focus::Detail);
    }

    #[test]
    fn gg_and_shift_g_jump_to_list_ends() {
        let mut app = app();
        app.select(2);
        app.handle_key(key(KeyCode::Char('g')));
        app.handle_key(key(KeyCode::Char('g')));
        assert_eq!(app.selected, 0);
        app.handle_key(key(KeyCode::Char('G')));
        assert_eq!(app.selected, app.result_count() - 1);
    }

    #[test]
    fn ctrl_d_and_ctrl_u_scroll_by_half_pages() {
        let mut app = app();
        app.max_content_scroll = 30;
        app.handle_key(ctrl(KeyCode::Char('d')));
        assert_eq!(app.content_scroll, 10);
        app.handle_key(ctrl(KeyCode::Char('u')));
        assert_eq!(app.content_scroll, 0);
    }

    #[test]
    fn async_reload_reports_busy_and_updates() {
        let mut app = app();
        app.reload_async();
        assert!(app.is_busy());
        app.wait_for_background();
        assert!(!app.is_busy());
        assert_eq!(app.status.as_deref(), Some("Reloaded"));
    }

    #[test]
    fn spinner_freezes_when_motion_is_disabled() {
        let mut app = app();
        app.motion = false;
        app.busy = Some(BusyState::Loading);
        assert_eq!(app.spinner(), "…");
        assert_eq!(app.busy_label(), Some("Loading…"));
    }

    #[test]
    fn busy_text_includes_load_progress() {
        let mut app = app();
        app.busy = Some(BusyState::Loading);
        app.progress = Some((3, 10));
        assert_eq!(app.busy_text().as_deref(), Some("Loading 3/10…"));
    }

    #[test]
    fn new_loading_starts_busy_and_then_loads() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = App::new_loading(Config::at(tmp.path()));
        assert!(app.is_busy());
        app.wait_for_background();
        assert!(!app.is_busy());
        assert_eq!(app.status.as_deref(), Some("Reloaded"));
    }

    #[test]
    fn base64_encodes_clipboard_text() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"hello"), "aGVsbG8=");
    }

    #[test]
    fn editor_clipboard_cut_and_paste_round_trip() {
        let (mut app, _tmp, _path) =
            app_with_file("---\nname: Entry\ntype: area\n---\nFirst\nSecond\n");
        app.handle_key(key(KeyCode::Char('e')));

        app.handle_key(ctrl(KeyCode::Char('x')));
        assert_eq!(app.clipboard, "First");
        assert!(!app.should_quit);

        app.handle_key(ctrl(KeyCode::Char('v')));
        assert_eq!(app.editor.as_ref().unwrap().lines[0], "FirstSecond");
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
