//! Integration tests for the Ratatui interface using a headless backend.

use std::fs;

use lore::app::App;
use lore::config::Config;
use lore::model::{EntryType, LoreEntry};
use lore::theme::ThemeMode;
use lore::{ui, ui::wrapped_height};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::style::Color;

fn entry(name: &str, entry_type: EntryType, tags: &[&str], content: &str) -> LoreEntry {
    LoreEntry::new(name, entry_type)
        .unwrap()
        .with_tags(tags.iter().copied())
        .with_content(content)
}

fn sample() -> Vec<LoreEntry> {
    vec![
        entry(
            "The Whispering Forest",
            EntryType::Area,
            &["forest", "dangerous"],
            "# The Whispering Forest\n\nAncient trees with silver-grey bark.\n\n**Read-Aloud**: A cold wind rustles through the canopy.\n\n**Atmosphere**: Eerie silence.\n",
        ),
        entry(
            "Old Marcus",
            EntryType::Npc,
            &["merchant", "friendly"],
            "A wizened merchant with a knowing smile.",
        )
        .with_variants([("happy", "Hello, friend!"), ("grumpy", "Go away.")]),
        entry(
            "City Watch",
            EntryType::Group,
            &["guards", "city"],
            "Blue-cloaked guards patrolling the streets.",
        ),
        entry(
            "Dragon Slayer",
            EntryType::Object,
            &["weapon", "legendary"],
            "A bastard sword of ancient make.",
        ),
    ]
}

fn app() -> App {
    App::with_entries(sample())
}

fn render(app: &mut App) -> String {
    render_sized(app, 120, 40)
}

fn render_sized(app: &mut App, width: u16, height: u16) -> String {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| ui::draw(frame, app)).unwrap();
    buffer_text(terminal.backend().buffer())
}

fn buffer_text(buffer: &Buffer) -> String {
    let mut output = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            output.push_str(buffer[(x, y)].symbol());
        }
        output.push('\n');
    }
    output
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn ctrl(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::CONTROL)
}

fn app_with_file(contents: &str) -> (App, tempfile::TempDir, std::path::PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let content_dir = tmp.path().join("content");
    fs::create_dir_all(content_dir.join("areas")).unwrap();
    let path = content_dir.join("areas/forest.md");
    fs::write(&path, contents).unwrap();
    let config = Config::at(tmp.path().join(".lore")).with_content_dir(&content_dir);
    (App::new(config), tmp, path)
}

fn click(app: &mut App, column: u16, row: u16) {
    app.handle_mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    });
}

#[test]
fn renders_tabs_and_entry_list() {
    let mut app = app();
    let screen = render(&mut app);

    assert!(screen.contains("Lore"));
    assert!(screen.contains("All"));
    assert!(screen.contains("Areas"));
    assert!(screen.contains("NPCs"));
    assert!(screen.contains("The Whispering Forest"));
    assert!(screen.contains("Old Marcus"));
    assert!(screen.contains("City Watch"));
    assert!(screen.contains("Dragon Slayer"));
}

#[test]
fn renders_selected_entry_with_read_aloud_callout() {
    let mut app = app();
    let screen = render(&mut app);

    assert!(screen.contains("Read-Aloud"));
    assert!(screen.contains("A cold wind rustles through the canopy."));
    assert!(screen.contains("#forest"));
    assert!(screen.contains("Atmosphere"));
    assert!(screen.contains("Eerie silence."));
}

#[test]
fn variants_render_as_a_labeled_section() {
    let mut app = app();
    app.select(1);
    let screen = render(&mut app);

    assert!(screen.contains("Old Marcus"));
    assert!(screen.contains("Variants"));
    assert!(screen.contains("Happy"));
    assert!(screen.contains("Hello, friend!"));
}

#[test]
fn search_filters_the_visible_list() {
    let mut app = app();
    app.handle_key(key(KeyCode::Char('/')));
    for character in "forest".chars() {
        app.handle_key(key(KeyCode::Char(character)));
    }

    let screen = render(&mut app);
    assert!(screen.contains("The Whispering Forest"));
    assert!(!screen.contains("Old Marcus"));
    assert!(!screen.contains("Dragon Slayer"));
}

#[test]
fn search_spans_all_types_even_with_a_type_filter() {
    let mut app = app();
    app.set_filter(Some(EntryType::Area));
    app.set_query("dragon");
    let screen = render(&mut app);

    assert!(screen.contains("Dragon Slayer"));
    assert!(!screen.contains("The Whispering Forest"));
}

#[test]
fn no_matches_shows_a_helpful_empty_state() {
    let mut app = app();
    app.set_query("zzzz");
    let screen = render(&mut app);

    assert!(screen.contains("No matches"));
    assert!(screen.contains("Nothing matches \"zzzz\""));
    assert!(screen.contains("Press Esc to clear the search."));
}

#[test]
fn empty_content_directory_explains_where_to_put_files() {
    let tmp = tempfile::tempdir().unwrap();
    let config = Config::at(tmp.path());
    let mut app = App::with_config(Vec::new(), Vec::new(), config.clone(), ThemeMode::Light);
    let screen = render(&mut app);

    assert!(screen.contains("No content found"));
    assert!(screen.contains("areas/"));
    assert!(screen.contains(&config.content_dir().display().to_string()));
}

#[test]
fn mouse_click_selects_a_list_row() {
    let mut app = app();
    render(&mut app);
    let list = app.layout.list;

    click(&mut app, list.x + 1, list.y + 1);
    assert_eq!(app.selected_entry().unwrap().name, "Old Marcus");

    let screen = render(&mut app);
    assert!(screen.contains("A wizened merchant"));
}

#[test]
fn mouse_click_on_a_tab_changes_the_filter() {
    let mut app = app();
    render(&mut app);
    let tab = app.layout.tabs[2];

    click(&mut app, tab.x + tab.width / 2, tab.y);
    assert_eq!(app.filter, Some(EntryType::Npc));

    let screen = render(&mut app);
    assert!(screen.contains("Old Marcus"));
    assert!(!screen.contains("The Whispering Forest"));
}

#[test]
fn help_overlay_is_rendered_and_closes_with_escape() {
    let mut app = app();
    app.handle_key(key(KeyCode::Char('?')));
    let screen = render(&mut app);
    assert!(screen.contains("Lore — Help"));
    assert!(screen.contains("Navigation"));
    assert!(screen.contains("Tab / Shift+Tab"));
    assert!(screen.contains("edit the selected entry"));
    assert!(screen.contains("toggle light/dark theme"));
    assert!(!screen.contains("1-5 or click"));

    app.handle_key(key(KeyCode::Esc));
    assert!(!app.show_help);
}

#[test]
fn inline_editing_saves_to_the_source_file() {
    let (mut app, _tmp, path) =
        app_with_file("---\nname: Forest\ntype: area\ntags: [old, quiet]\n---\nOld body.\n");

    let screen = render(&mut app);
    assert!(screen.contains("Old body."));

    app.handle_key(key(KeyCode::Char('e')));
    let screen = render(&mut app);
    assert!(screen.contains("Editing"));
    assert!(screen.contains("Ctrl+S save"));

    app.handle_key(key(KeyCode::End));
    for character in " Updated.".chars() {
        app.handle_key(key(KeyCode::Char(character)));
    }
    app.handle_key(ctrl(KeyCode::Char('s')));
    app.wait_for_background();
    assert!(app.editor.is_none());

    let raw = fs::read_to_string(&path).unwrap();
    assert!(raw.contains("Old body. Updated."));
    assert!(raw.contains("tags: [old, quiet]"));

    let screen = render(&mut app);
    assert!(screen.contains("Old body. Updated."));
    assert!(screen.contains("Saved Forest"));
}

#[test]
fn editing_cancel_requires_confirmation_when_dirty() {
    let (mut app, _tmp, _path) = app_with_file("---\nname: Forest\ntype: area\n---\nOld body.\n");

    app.handle_key(key(KeyCode::Char('e')));
    app.handle_key(key(KeyCode::Char('x')));
    app.handle_key(key(KeyCode::Esc));
    assert!(app.editor.is_some());
    assert!(app.editor.as_ref().unwrap().confirm_discard);

    app.handle_key(key(KeyCode::Esc));
    assert!(app.editor.is_none());
}

#[test]
fn theme_toggle_persists_to_config() {
    let tmp = tempfile::tempdir().unwrap();
    let config = Config::at(tmp.path());
    let mut app = App::with_config(sample(), Vec::new(), config.clone(), ThemeMode::Light);

    app.toggle_theme();
    assert_eq!(app.theme, ThemeMode::Dark);
    assert_eq!(config.theme(), ThemeMode::Dark);

    app.toggle_theme();
    assert_eq!(app.theme, ThemeMode::Light);
    assert_eq!(config.theme(), ThemeMode::Light);

    let raw = fs::read_to_string(config.config_file()).unwrap();
    assert!(raw.contains("light"));
}

#[test]
fn warnings_are_surfaced_in_help_and_footer() {
    let mut app = App::with_config(
        sample(),
        vec!["bad.md: invalid frontmatter".to_string()],
        Config::at(std::env::temp_dir().join("lore-warning-test")),
        ThemeMode::Light,
    );

    let screen = render(&mut app);
    assert!(screen.contains("1 warning(s)"));

    app.handle_key(key(KeyCode::Char('?')));
    let screen = render(&mut app);
    assert!(screen.contains("Skipped files"));
    assert!(screen.contains("bad.md: invalid frontmatter"));
}

#[test]
fn long_read_aloud_and_dm_sections_are_reachable_by_scrolling() {
    let read_aloud = format!(
        "**Read-Aloud**: {} READALOUD-END",
        "The corridor stretches onward into the dark. ".repeat(80)
    );
    let atmosphere = format!(
        "**Atmosphere**: {} ATMOSPHERE-END",
        "Cold air moves through the stone. ".repeat(60)
    );
    let body = format!("{read_aloud}\n\n{atmosphere}\n");
    let mut app = App::with_entries(vec![entry("Long Callout", EntryType::Area, &[], &body)]);

    let initial = render_sized(&mut app, 80, 24);
    assert!(!initial.contains("READALOUD-END"));
    assert!(!initial.contains("ATMOSPHERE-END"));

    let mut saw_read_aloud_end = false;
    let mut saw_atmosphere_end = false;
    for _ in 0..200 {
        let screen = render_sized(&mut app, 80, 24);
        saw_read_aloud_end |= screen.contains("READALOUD-END");
        saw_atmosphere_end |= screen.contains("ATMOSPHERE-END");
        if saw_read_aloud_end && saw_atmosphere_end {
            break;
        }
        app.scroll_content(5);
    }

    assert!(saw_read_aloud_end, "read-aloud tail should be reachable");
    assert!(saw_atmosphere_end, "atmosphere tail should be reachable");
}

#[test]
fn content_scrolls_with_page_keys() {
    let long_body = (0..80)
        .map(|index| format!("Paragraph {index}: the corridor stretches onward."))
        .collect::<Vec<_>>()
        .join("\n\n");
    let mut app = App::with_entries(vec![entry("Long Hall", EntryType::Area, &[], &long_body)]);

    render(&mut app);
    let max_scroll = app.max_content_scroll;
    assert!(max_scroll > 0);

    app.handle_key(key(KeyCode::PageDown));
    assert_eq!(app.content_scroll, max_scroll.min(8));

    app.handle_key(key(KeyCode::PageUp));
    assert_eq!(app.content_scroll, 0);
}

#[test]
fn wrapped_height_helper_matches_word_wrapping() {
    assert_eq!(wrapped_height("one two three", 20), 1);
    assert_eq!(wrapped_height("one two three four", 10), 2);
}

#[test]
fn compact_layout_opens_detail_on_enter_and_closes_on_escape() {
    let mut app = app();
    let list = render_sized(&mut app, 40, 24);
    assert!(list.contains("‹ All ›"));
    assert!(!list.contains("Read-Aloud"));
    assert!(list.contains("Enter Open"));

    app.handle_key(key(KeyCode::Enter));
    let detail = render_sized(&mut app, 40, 24);
    assert!(detail.contains("Read-Aloud"));
    assert!(detail.contains("Esc Back"));

    app.handle_key(key(KeyCode::Esc));
    let back = render_sized(&mut app, 40, 24);
    assert!(!back.contains("Read-Aloud"));
}

#[test]
fn wide_layout_has_a_two_row_footer() {
    let mut app = app();
    let screen = render_sized(&mut app, 120, 40);
    assert!(screen.contains("? Help"));
    assert!(screen.contains("Tab Pane"));
    assert!(screen.contains("Top/Bottom"));
    assert!(screen.contains("List focused"));
}

#[test]
fn layout_renders_across_sizes_without_overflow() {
    for (width, height) in [(40, 24), (60, 20), (80, 24), (120, 40), (200, 60)] {
        let mut app = app();
        let screen = render_sized(&mut app, width, height);
        let lines: Vec<&str> = screen.lines().collect();
        assert_eq!(
            lines.len(),
            height as usize,
            "row count at {width}x{height}"
        );
        for line in lines {
            // `buffer_text` emits one symbol per cell; wide glyphs occupy one
            // symbol plus a trailing cell, so count symbols rather than display
            // width here.
            assert!(
                line.chars().count() <= width as usize,
                "line overflow at {width}x{height}: {line:?}"
            );
        }
    }
}

#[test]
fn pane_rects_stay_fixed_across_interactions() {
    let mut app = app();
    render_sized(&mut app, 120, 40);
    let list = app.layout.list;
    let content = app.layout.content;

    app.handle_key(key(KeyCode::Char('t')));
    render_sized(&mut app, 120, 40);
    assert_eq!(app.layout.list, list);
    assert_eq!(app.layout.content, content);

    app.handle_key(key(KeyCode::Char('/')));
    render_sized(&mut app, 120, 40);
    assert_eq!(app.layout.list, list);
    assert_eq!(app.layout.content, content);

    app.handle_key(key(KeyCode::Esc));
    app.handle_key(key(KeyCode::Char('?')));
    render_sized(&mut app, 120, 40);
    assert_eq!(app.layout.list, list);
    assert_eq!(app.layout.content, content);
}

#[test]
fn monochrome_mode_uses_no_indexed_colors() {
    let mut app = app();
    app.monochrome = true;

    let backend = TestBackend::new(120, 40);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    let buffer = terminal.backend().buffer();

    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            let cell = &buffer[(x, y)];
            assert!(!matches!(cell.fg, Color::Indexed(_)));
            assert!(!matches!(cell.bg, Color::Indexed(_)));
        }
    }
}
