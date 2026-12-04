//! Ratatui rendering for Lore.

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, BorderType, Borders, Clear, List, ListItem, Paragraph, Wrap};
use unicode_width::UnicodeWidthStr;

use crate::app::{App, BusyState, Focus};
use crate::content::{section, split_sections, strip_leading_heading};
use crate::markdown::render_markdown;
use crate::model::EntryType;
use crate::theme::Palette;

const TAB_LABELS: [&str; 5] = ["All", "Areas", "NPCs", "Groups", "Objects"];
const TAB_FILTERS: [Option<EntryType>; 5] = [
    None,
    Some(EntryType::Area),
    Some(EntryType::Npc),
    Some(EntryType::Group),
    Some(EntryType::Object),
];
const DM_KEYS: [&str; 4] = ["Atmosphere", "Hazards", "Hooks", "Sounds"];

pub fn draw(frame: &mut Frame, app: &mut App) {
    let mut palette = if app.monochrome {
        Palette::monochrome()
    } else {
        Palette::for_name(app.palette, app.theme)
    };
    if app.transparent {
        palette.background = ratatui::style::Color::Reset;
    }
    app.compact = frame.area().width < 80;
    if !app.compact {
        app.compact_detail = false;
    }
    frame.render_widget(
        Block::default().style(
            Style::default()
                .bg(palette.background)
                .fg(palette.foreground),
        ),
        frame.area(),
    );

    let footer_height = if frame.area().width >= 120 { 2 } else { 1 };
    let [header_area, tabs_area, main_area, footer_area] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(footer_height),
    ])
    .areas(frame.area());

    draw_header(frame, header_area, palette);
    draw_tabs(frame, tabs_area, app, palette);

    if app.compact {
        if app.compact_detail && app.selected_entry().is_some() {
            draw_compact_detail(frame, main_area, app, palette);
        } else {
            draw_sidebar(frame, main_area, app, palette);
        }
    } else {
        let [sidebar_area, content_area] =
            Layout::horizontal([Constraint::Percentage(38), Constraint::Min(24)]).areas(main_area);

        draw_sidebar(frame, sidebar_area, app, palette);
        draw_content(frame, content_area, app, palette);
    }
    draw_footer(frame, footer_area, app, palette);

    if app.show_help {
        draw_help(frame, app, palette);
    }
}

fn draw_header(frame: &mut Frame, area: Rect, palette: Palette) {
    let mut spans = vec![Span::styled(
        " Lore ",
        Style::default()
            .fg(palette.primary_foreground)
            .bg(palette.primary)
            .add_modifier(Modifier::BOLD),
    )];
    if area.width >= 60 {
        spans.push(Span::styled(
            "  read-aloud companion",
            Style::default().fg(palette.muted),
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn draw_tabs(frame: &mut Frame, area: Rect, app: &mut App, palette: Palette) {
    if area.width < 80 {
        let index = TAB_FILTERS
            .iter()
            .position(|filter| *filter == app.filter)
            .unwrap_or(0);
        app.layout.tabs = vec![area];
        let left = format!("‹ {} ›  {}/5", TAB_LABELS[index], index + 1);
        let right = "[ ]";
        let used =
            UnicodeWidthStr::width(left.as_str()) as u16 + UnicodeWidthStr::width(right) as u16;
        let pad = area.width.saturating_sub(used) as usize;
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    left,
                    Style::default()
                        .fg(palette.primary_foreground)
                        .bg(palette.primary)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(" ".repeat(pad), Style::default()),
                Span::styled(right, Style::default().fg(palette.muted)),
            ])),
            area,
        );
        return;
    }

    let areas = Layout::horizontal([Constraint::Fill(1); 5]).split(area);
    app.layout.tabs = areas.to_vec();

    for (index, label) in TAB_LABELS.iter().enumerate() {
        let active = app.filter == TAB_FILTERS[index];
        let style = if active {
            Style::default()
                .fg(palette.primary_foreground)
                .bg(palette.primary)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(palette.muted)
        };
        let text = if active {
            format!("[{label}]")
        } else {
            (*label).to_string()
        };
        frame.render_widget(
            Paragraph::new(text)
                .style(style)
                .alignment(Alignment::Center),
            areas[index],
        );
    }
}

fn draw_compact_detail(frame: &mut Frame, area: Rect, app: &mut App, palette: Palette) {
    frame.render_widget(Clear, area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(palette.primary))
        .title(Line::from(vec![
            Span::styled(
                " ▸ Detail ",
                Style::default()
                    .fg(palette.primary_foreground)
                    .bg(palette.primary)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("· Esc back ", Style::default().fg(palette.muted)),
        ]))
        .style(Style::default().bg(palette.background));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    draw_content(frame, inner, app, palette);
}

fn draw_sidebar(frame: &mut Frame, area: Rect, app: &mut App, palette: Palette) {
    let [search_area, list_area] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(area);

    app.layout.search = search_area;
    let mut search_spans = vec![Span::styled(
        "/ ",
        Style::default().fg(if app.search_mode {
            palette.accent
        } else {
            palette.muted
        }),
    )];
    if app.query.is_empty() {
        search_spans.push(Span::styled(
            "Search…",
            Style::default()
                .fg(palette.muted)
                .add_modifier(Modifier::ITALIC),
        ));
    } else {
        search_spans.push(Span::styled(
            app.query.clone(),
            Style::default().fg(palette.foreground),
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(search_spans)), search_area);

    if app.search_mode && search_area.height > 0 {
        let offset = 2 + UnicodeWidthStr::width(app.query.as_str()) as u16;
        let x = (search_area.x + offset).min(search_area.right().saturating_sub(1));
        frame.set_cursor_position((x, search_area.y));
    }

    let count = app.result_count();
    let focus_marker = if app.focus == Focus::List { "▸" } else { " " };
    let list_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if app.focus == Focus::List {
            palette.primary
        } else {
            palette.border
        }))
        .title(Span::styled(
            format!("{focus_marker} Entries · {count} "),
            Style::default().fg(if app.focus == Focus::List {
                palette.foreground
            } else {
                palette.muted
            }),
        ));
    let list_inner = list_block.inner(list_area);
    app.layout.list = list_inner;

    let items: Vec<ListItem<'static>> = app
        .filtered_entries()
        .into_iter()
        .map(|entry| {
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{} ", entry.entry_type.icon()),
                    Style::default().fg(palette.accent),
                ),
                Span::styled(entry.name.clone(), Style::default().fg(palette.foreground)),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(list_block)
        .highlight_style(
            Style::default()
                .fg(palette.primary_foreground)
                .bg(palette.primary)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▸ ");

    frame.render_stateful_widget(list, list_area, &mut app.list_state);

    if count == 0 && list_inner.height > 0 {
        frame.render_widget(
            Paragraph::new(if app.query.is_empty() {
                "no entries here"
            } else {
                "no matches"
            })
            .style(
                Style::default()
                    .fg(palette.muted)
                    .add_modifier(Modifier::ITALIC),
            )
            .alignment(Alignment::Center),
            list_inner,
        );
    }
}

fn draw_content(frame: &mut Frame, area: Rect, app: &mut App, palette: Palette) {
    app.layout.content = area;

    if app.editor.is_some() {
        draw_editor(frame, area, app, palette);
        return;
    }

    let Some(entry) = app.selected_entry().cloned() else {
        draw_placeholder(frame, area, app, palette);
        return;
    };

    let (intro, sections) = split_sections(&entry.content);
    let intro = strip_leading_heading(&intro, &entry.name);
    let read_aloud = section(&sections, "Read-Aloud");
    let dm_sections: Vec<(&str, &str)> = DM_KEYS
        .iter()
        .filter_map(|key| section(&sections, key).map(|text| (*key, text)))
        .collect();

    let mut markdown = intro;
    if !entry.variants.is_empty() {
        if !markdown.is_empty() {
            markdown.push_str("\n\n");
        }
        markdown.push_str("### Variants\n\n");
        for (key, value) in &entry.variants {
            markdown.push_str(&format!("**{}:** {}\n\n", title_case(key), value));
        }
    }

    let mut content_lines: Vec<Line<'static>> = Vec::new();

    if let Some(text) = read_aloud {
        content_lines.push(Line::from(Span::styled(
            "📖 Read-Aloud",
            Style::default()
                .fg(palette.gold)
                .add_modifier(Modifier::BOLD),
        )));
        content_lines.push(Line::default());
        content_lines.extend(italicize(render_markdown(text, palette)));
        content_lines.push(Line::default());
    }

    content_lines.extend(render_markdown(&markdown, palette));

    if !dm_sections.is_empty() {
        content_lines.push(Line::default());
        for (key, text) in dm_sections {
            content_lines.push(Line::from(Span::styled(
                format!("▸ {key}"),
                Style::default()
                    .fg(palette.muted)
                    .add_modifier(Modifier::BOLD),
            )));
            content_lines.extend(render_markdown(text, palette));
            content_lines.push(Line::default());
        }
    }

    let [title_area, body_area] =
        Layout::vertical([Constraint::Length(2), Constraint::Min(0)]).areas(area);

    let focus_marker = if app.focus == Focus::Detail {
        "▸ "
    } else {
        "  "
    };
    let mut title_lines = vec![Line::from(vec![
        Span::styled(
            focus_marker,
            Style::default()
                .fg(palette.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{}  ", entry.entry_type.icon()),
            Style::default().fg(palette.accent),
        ),
        Span::styled(
            entry.name.clone(),
            Style::default()
                .fg(palette.foreground)
                .add_modifier(Modifier::BOLD),
        ),
    ])];
    if entry.tags.is_empty() {
        title_lines.push(Line::default());
    } else {
        let mut tag_spans = Vec::new();
        for tag in &entry.tags {
            tag_spans.push(Span::styled(
                format!("#{tag} "),
                Style::default().fg(palette.muted),
            ));
        }
        title_lines.push(Line::from(tag_spans));
    }
    frame.render_widget(Paragraph::new(Text::from(title_lines)), title_area);

    if body_area.height > 0 && body_area.width > 2 {
        let body_inner = Rect {
            x: body_area.x + 1,
            y: body_area.y,
            width: body_area.width - 2,
            height: body_area.height,
        };
        let total_lines = wrapped_markdown_height(&content_lines, body_inner.width);
        app.max_content_scroll = (total_lines.saturating_sub(body_inner.height as usize)) as u16;
        app.content_scroll = app.content_scroll.min(app.max_content_scroll);

        frame.render_widget(
            Paragraph::new(content_lines)
                .style(Style::default().fg(palette.foreground))
                .wrap(Wrap { trim: false })
                .scroll((app.content_scroll, 0)),
            body_inner,
        );
    }
}

fn italicize(lines: Vec<Line<'static>>) -> Vec<Line<'static>> {
    lines
        .into_iter()
        .map(|line| {
            let spans = line
                .spans
                .into_iter()
                .map(|mut span| {
                    span.style = span.style.add_modifier(Modifier::ITALIC);
                    span
                })
                .collect::<Vec<_>>();
            Line::from(spans)
        })
        .collect()
}

fn draw_editor(frame: &mut Frame, area: Rect, app: &mut App, palette: Palette) {
    let saving = app.busy == Some(BusyState::Saving);
    let Some(editor) = app.editor.as_mut() else {
        return;
    };

    let has_message = editor.error.is_some() || editor.confirm_discard;
    let [editor_area, message_area] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(if has_message { 1 } else { 0 }),
    ])
    .areas(area);

    let dirty_marker = if saving {
        " ⠹ saving"
    } else if editor.dirty {
        " ●"
    } else {
        ""
    };
    let focus_marker = if app.focus == Focus::Detail {
        "▸ "
    } else {
        "  "
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(palette.accent))
        .title(Span::styled(
            format!(
                "{focus_marker}Editing · {}{} · Ctrl+S save · Esc cancel ",
                editor.name, dirty_marker
            ),
            Style::default()
                .fg(palette.accent)
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(editor_area);
    frame.render_widget(block, editor_area);

    editor.ensure_visible(inner.height, inner.width);
    let visible_lines: Vec<Line<'static>> = editor
        .lines
        .iter()
        .enumerate()
        .skip(editor.scroll)
        .take(inner.height as usize)
        .map(|(index, line)| {
            let style = if index == editor.row {
                Style::default()
                    .fg(palette.primary_foreground)
                    .bg(palette.primary)
            } else {
                Style::default().fg(palette.foreground)
            };
            Line::from(Span::styled(line.clone(), style))
        })
        .collect();
    frame.render_widget(
        Paragraph::new(visible_lines).scroll((0, editor.hscroll)),
        inner,
    );

    if inner.height > 0
        && editor.row >= editor.scroll
        && editor.row < editor.scroll + inner.height as usize
    {
        let column = editor.col.min(editor.lines[editor.row].chars().count());
        let start = (editor.hscroll as usize).min(column);
        let prefix: String = editor.lines[editor.row]
            .chars()
            .skip(start)
            .take(column - start)
            .collect();
        let x = inner.x + UnicodeWidthStr::width(prefix.as_str()) as u16;
        let y = inner.y + (editor.row - editor.scroll) as u16;
        frame.set_cursor_position((x.min(inner.right().saturating_sub(1)), y));
    }

    if let Some(error) = &editor.error {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                error.clone(),
                Style::default().fg(palette.error),
            ))),
            message_area,
        );
    } else if editor.confirm_discard {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "Unsaved changes — press Esc again to discard, Ctrl+S to save.",
                Style::default().fg(palette.warning),
            ))),
            message_area,
        );
    }
}

fn draw_placeholder(frame: &mut Frame, area: Rect, app: &App, palette: Palette) {
    let (title, lines): (&str, Vec<Line<'static>>) = if app.entries.is_empty() {
        (
            " No content found ",
            vec![
                Line::from(Span::styled(
                    format!("Add entries to {}", app.config.content_dir().display()),
                    Style::default().fg(palette.foreground),
                )),
                Line::default(),
                Line::from(Span::styled(
                    "areas/   npcs/   groups/   objects/",
                    Style::default().fg(palette.muted),
                )),
                Line::default(),
                Line::from(Span::styled(
                    "Formats: .md (YAML frontmatter), .yaml, .json",
                    Style::default().fg(palette.muted),
                )),
                Line::default(),
                Line::from(Span::styled(
                    "Press r to reload · ? for help · q to quit",
                    Style::default().fg(palette.muted),
                )),
            ],
        )
    } else if !app.query.trim().is_empty() {
        (
            " No matches ",
            vec![
                Line::from(Span::styled(
                    format!("Nothing matches \"{}\".", app.query.trim()),
                    Style::default().fg(palette.foreground),
                )),
                Line::default(),
                Line::from(Span::styled(
                    "Press Esc to clear the search.",
                    Style::default().fg(palette.muted),
                )),
            ],
        )
    } else {
        (
            " No entries ",
            vec![Line::from(Span::styled(
                "Pick a different tab or add content to this type.",
                Style::default().fg(palette.muted),
            ))],
        )
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(palette.border))
        .title(Span::styled(title, Style::default().fg(palette.muted)));
    frame.render_widget(
        Paragraph::new(Text::from(lines))
            .block(block)
            .style(Style::default().fg(palette.foreground))
            .wrap(Wrap { trim: true })
            .alignment(Alignment::Center),
        area,
    );
}

fn draw_footer(frame: &mut Frame, area: Rect, app: &App, palette: Palette) {
    let compact = area.width < 80;
    let wide = area.width >= 120;
    let mut actions = Vec::new();

    if app.editor.is_some() {
        actions.extend(key_pair("Ctrl+S", "Save", palette));
        actions.extend(key_pair("Esc", "Cancel", palette));
        actions.extend(key_pair("Ctrl+Z", "Undo", palette));
        actions.extend(key_pair("Ctrl+Q", "Quit", palette));
    } else if app.show_help {
        actions.extend(key_pair("Esc", "Close", palette));
        actions.extend(key_pair("?", "Close", palette));
    } else if compact && app.compact_detail {
        actions.extend(key_pair("?", "Help", palette));
        actions.extend(key_pair("↑↓", "Scroll", palette));
        actions.extend(key_pair("Esc", "Back", palette));
        actions.extend(key_pair("q", "Quit", palette));
    } else if compact {
        actions.extend(key_pair("?", "Help", palette));
        actions.extend(key_pair("/", "Search", palette));
        actions.extend(key_pair("Enter", "Open", palette));
        actions.extend(key_pair("q", "Quit", palette));
    } else {
        actions.extend(key_pair("?", "Help", palette));
        actions.extend(key_pair("/", "Search", palette));
        actions.extend(key_pair("e", "Edit", palette));
        actions.extend(key_pair("r", "Reload", palette));
        actions.extend(key_pair("t", "Theme", palette));
        if wide {
            actions.extend(key_pair("p", "Palette", palette));
        }
        actions.extend(key_pair("q", "Quit", palette));
        if wide {
            actions.extend(key_pair("Tab", "Pane", palette));
        }
    }

    let mut meta = Vec::new();
    if let Some(label) = app.busy_text() {
        meta.push(Span::styled(
            format!("  {}{label}", app.spinner()),
            Style::default().fg(palette.accent),
        ));
    }
    if app.editor.is_none() && !app.show_help && wide {
        meta.extend(key_pair("↑↓", "Move", palette));
        meta.extend(key_pair("PgUp/PgDn", "Scroll", palette));
        meta.extend(key_pair("g/G", "Top/Bottom", palette));
        meta.push(Span::styled(
            format!("  {} focused", focus_label(app.focus)),
            Style::default().fg(palette.muted),
        ));
        if app.theme == crate::theme::ThemeMode::Dark {
            meta.push(Span::styled("  · dark", Style::default().fg(palette.muted)));
        }
    }
    if let Some(status) = &app.status {
        meta.push(Span::styled(
            format!("  ✓ {status}"),
            Style::default().fg(palette.success),
        ));
    }
    if !app.warnings.is_empty() {
        meta.push(Span::styled(
            format!("  ! {} warning(s)", app.warnings.len()),
            Style::default().fg(palette.warning),
        ));
    }

    let mut lines = vec![Line::from(actions)];
    if area.height >= 2 {
        lines.push(Line::from(meta));
    } else if !meta.is_empty() {
        lines[0].spans.push(Span::styled("  ", Style::default()));
        lines[0].spans.extend(meta);
    }

    frame.render_widget(
        Paragraph::new(Text::from(lines)).style(Style::default().bg(palette.selection)),
        area,
    );
}

fn key_pair<'a>(key: &'a str, action: &'a str, palette: Palette) -> [Span<'a>; 2] {
    [
        Span::styled(format!("{key} "), Style::default().fg(palette.accent)),
        Span::styled(format!("{action}  "), Style::default().fg(palette.muted)),
    ]
}

fn focus_label(focus: Focus) -> &'static str {
    match focus {
        Focus::Tabs => "Tabs",
        Focus::List => "List",
        Focus::Detail => "Detail",
    }
}

fn draw_help(frame: &mut Frame, app: &mut App, palette: Palette) {
    let area = centered(frame.area(), 72, 30);
    app.layout.help = Some(area);

    for cell in &mut frame.buffer_mut().content {
        cell.modifier.insert(Modifier::DIM);
    }
    frame.render_widget(Clear, area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(palette.primary))
        .title_alignment(Alignment::Center)
        .title(Span::styled(
            " Lore — Help ",
            Style::default()
                .fg(palette.primary)
                .add_modifier(Modifier::BOLD),
        ))
        .style(Style::default().bg(palette.background));
    let block_inner = block.inner(area);
    let pad_y = u16::from(area.height >= 28);
    let inner = Rect::new(
        block_inner.x + 2,
        block_inner.y + pad_y,
        block_inner.width.saturating_sub(4),
        block_inner.height.saturating_sub(pad_y * 2),
    );
    frame.render_widget(block, area);

    let mut lines = vec![
        Line::from(Span::styled(
            "Navigation",
            Style::default()
                .fg(palette.accent)
                .add_modifier(Modifier::BOLD),
        )),
        help_line(
            "↑ / ↓ or j / k",
            "select entry when the list is focused",
            palette,
        ),
        help_line("h / l or [ / ]", "previous / next type tab", palette),
        help_line(
            "Tab / Shift+Tab",
            "move focus between tabs, list, detail",
            palette,
        ),
        help_line("g g / G", "top / bottom of the list", palette),
        help_line("Ctrl+D / Ctrl+U", "half-page scroll", palette),
        help_line("PgUp / PgDn", "scroll the selected entry", palette),
        Line::from(Span::styled(
            "Actions",
            Style::default()
                .fg(palette.accent)
                .add_modifier(Modifier::BOLD),
        )),
        help_line("/", "search by name or tag across all types", palette),
        help_line("Enter / Esc", "leave search / clear search", palette),
        help_line("e", "edit the selected entry", palette),
        help_line("r / F5", "reload content from disk", palette),
        help_line("t", "toggle light/dark theme", palette),
        help_line("p", "cycle the Mono named palette", palette),
        help_line("? / F1", "toggle this help", palette),
        help_line("q / Ctrl+Q", "quit", palette),
        help_line("Esc / F3", "clear search or go back", palette),
        Line::from(Span::styled(
            "Editing",
            Style::default()
                .fg(palette.accent)
                .add_modifier(Modifier::BOLD),
        )),
        help_line("Ctrl+S", "save changes to the source file", palette),
        help_line("Esc", "cancel editing (press twice to discard)", palette),
        help_line("Ctrl+Z", "undo", palette),
    ];

    if !app.warnings.is_empty() {
        lines.push(Line::default());
        lines.push(Line::from(Span::styled(
            "Skipped files",
            Style::default()
                .fg(palette.warning)
                .add_modifier(Modifier::BOLD),
        )));
        for warning in app.warnings.iter().take(4) {
            lines.push(Line::from(Span::styled(
                format!("  {warning}"),
                Style::default().fg(palette.muted),
            )));
        }
    }

    frame.render_widget(
        Paragraph::new(Text::from(lines))
            .style(Style::default().fg(palette.foreground))
            .wrap(Wrap { trim: true }),
        inner,
    );
}

fn help_line<'a>(key: &'a str, description: &'a str, palette: Palette) -> Line<'a> {
    Line::from(vec![
        Span::styled(
            format!("  {key:<18}"),
            Style::default()
                .fg(palette.foreground)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(description, Style::default().fg(palette.muted)),
    ])
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect::new(
        area.x + area.width.saturating_sub(width) / 2,
        area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    )
}

fn title_case(value: &str) -> String {
    let mut characters = value.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().collect::<String>() + characters.as_str(),
        None => String::new(),
    }
}

/// Approximate the number of terminal rows a plain string occupies.
pub fn wrapped_height(text: &str, width: u16) -> u16 {
    let width = width.max(1) as usize;
    let mut total = 0usize;

    for paragraph in text.lines() {
        let mut rows = 1usize;
        let mut line_width = 0usize;

        for word in paragraph.split_whitespace() {
            let word_width = UnicodeWidthStr::width(word);
            if line_width == 0 {
                line_width = word_width;
            } else if line_width + 1 + word_width <= width {
                line_width += 1 + word_width;
            } else {
                rows += 1;
                line_width = word_width;
            }
            while line_width > width {
                rows += 1;
                line_width -= width;
            }
        }
        total += rows;
    }

    total.max(1).min(u16::MAX as usize) as u16
}

fn wrapped_markdown_height(lines: &[Line<'_>], width: u16) -> usize {
    if width == 0 {
        return lines.len();
    }
    lines
        .iter()
        .map(|line| {
            let text = line
                .spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect::<String>();
            wrapped_height(&text, width) as usize
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapped_height_counts_word_wraps() {
        assert_eq!(wrapped_height("one two three", 20), 1);
        assert_eq!(wrapped_height("one two three four", 10), 2);
        assert_eq!(wrapped_height("line one\nline two", 20), 2);
        assert_eq!(wrapped_height("", 20), 1);
    }

    #[test]
    fn title_case_capitalizes_first_letter() {
        assert_eq!(title_case("happy"), "Happy");
        assert_eq!(title_case("on_duty"), "On_duty");
        assert_eq!(title_case(""), "");
    }
}
