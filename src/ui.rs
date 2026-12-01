//! Ratatui rendering for Lore.

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap};
use unicode_width::UnicodeWidthStr;

use crate::app::App;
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
    let palette = Palette::for_mode(app.theme);
    frame.render_widget(
        Block::default().style(
            Style::default()
                .bg(palette.background)
                .fg(palette.foreground),
        ),
        frame.area(),
    );

    let [header_area, tabs_area, main_area, footer_area] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    draw_header(frame, header_area, palette);
    draw_tabs(frame, tabs_area, app, palette);

    let [sidebar_area, content_area] =
        Layout::horizontal([Constraint::Percentage(38), Constraint::Min(24)]).areas(main_area);

    draw_sidebar(frame, sidebar_area, app, palette);
    draw_content(frame, content_area, app, palette);
    draw_footer(frame, footer_area, app, palette);

    if app.show_help {
        draw_help(frame, app, palette);
    }
}

fn draw_header(frame: &mut Frame, area: Rect, palette: Palette) {
    let line = Line::from(vec![
        Span::styled(
            " Lore ",
            Style::default()
                .fg(palette.primary_foreground)
                .bg(palette.primary)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("  read-aloud companion", Style::default().fg(palette.muted)),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

fn draw_tabs(frame: &mut Frame, area: Rect, app: &mut App, palette: Palette) {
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
        frame.render_widget(
            Paragraph::new(*label)
                .style(style)
                .alignment(Alignment::Center),
            areas[index],
        );
    }
}

fn draw_sidebar(frame: &mut Frame, area: Rect, app: &mut App, palette: Palette) {
    let [search_area, list_area] =
        Layout::vertical([Constraint::Length(3), Constraint::Min(0)]).areas(area);

    app.layout.search = search_area;
    let search_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(palette.border))
        .title(Span::styled(
            " / Search ",
            Style::default().fg(if app.search_mode {
                palette.accent
            } else {
                palette.muted
            }),
        ));
    let search_inner = search_block.inner(search_area);
    frame.render_widget(search_block, search_area);

    if app.query.is_empty() {
        frame.render_widget(
            Paragraph::new("type to filter by name or tag")
                .style(
                    Style::default()
                        .fg(palette.muted)
                        .add_modifier(Modifier::ITALIC),
                )
                .wrap(Wrap { trim: true }),
            search_inner,
        );
    } else {
        frame.render_widget(
            Paragraph::new(app.query.as_str()).style(Style::default().fg(palette.foreground)),
            search_inner,
        );
    }

    if app.search_mode && search_inner.height > 0 {
        let offset = UnicodeWidthStr::width(app.query.as_str()) as u16;
        let x = (search_inner.x + offset).min(search_inner.right().saturating_sub(1));
        frame.set_cursor_position((x, search_inner.y));
    }

    let count = app.result_count();
    let list_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(palette.border))
        .title(Span::styled(
            format!(" Entries · {count} "),
            Style::default().fg(palette.muted),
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
        .highlight_symbol("› ");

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

    let lines = render_markdown(&markdown, palette);

    let read_height = read_aloud
        .map(|text| {
            wrapped_height(text, area.width.saturating_sub(2).max(1))
                .saturating_add(2)
                .clamp(3, (area.height / 3).max(3))
        })
        .unwrap_or(0);

    let dm_height = if dm_sections.is_empty() {
        0
    } else {
        let column_width = area.width / dm_sections.len() as u16;
        let inner_width = column_width.saturating_sub(2).max(1);
        let max_lines = dm_sections
            .iter()
            .map(|(_, text)| wrapped_height(text, inner_width))
            .max()
            .unwrap_or(1);
        max_lines.saturating_add(2).clamp(3, 7)
    };

    let [title_area, read_area, body_area, dm_area] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(read_height),
        Constraint::Min(0),
        Constraint::Length(dm_height),
    ])
    .areas(area);

    let mut title_lines = vec![Line::from(vec![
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

    if let Some(text) = read_aloud {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(palette.gold))
            .title(Span::styled(
                " 📖 Read-Aloud ",
                Style::default()
                    .fg(palette.gold)
                    .add_modifier(Modifier::BOLD),
            ));
        let read_lines = render_markdown(text, palette);
        frame.render_widget(
            Paragraph::new(read_lines)
                .style(
                    Style::default()
                        .fg(palette.foreground)
                        .add_modifier(Modifier::ITALIC),
                )
                .wrap(Wrap { trim: true })
                .block(block),
            read_area,
        );
    }

    if body_area.height > 0 && body_area.width > 2 {
        let body_inner = Rect {
            x: body_area.x + 1,
            y: body_area.y,
            width: body_area.width - 2,
            height: body_area.height,
        };
        let total_lines = wrapped_markdown_height(&lines, body_inner.width);
        app.max_content_scroll = (total_lines.saturating_sub(body_inner.height as usize)) as u16;
        app.content_scroll = app.content_scroll.min(app.max_content_scroll);

        frame.render_widget(
            Paragraph::new(lines)
                .style(Style::default().fg(palette.foreground))
                .wrap(Wrap { trim: false })
                .scroll((app.content_scroll, 0)),
            body_inner,
        );
    }

    if !dm_sections.is_empty() {
        let columns = Layout::horizontal(
            std::iter::repeat_n(Constraint::Fill(1), dm_sections.len()).collect::<Vec<_>>(),
        )
        .split(dm_area);
        for (index, (key, text)) in dm_sections.iter().enumerate() {
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(palette.border))
                .title(Span::styled(
                    format!(" {key} "),
                    Style::default().fg(palette.muted),
                ));
            frame.render_widget(
                Paragraph::new(render_markdown(text, palette))
                    .style(Style::default().fg(palette.foreground))
                    .wrap(Wrap { trim: true })
                    .block(block),
                columns[index],
            );
        }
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
                    "Press r to reload · h for help · q to quit",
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
    let mut spans = vec![
        Span::styled(" q ", Style::default().fg(palette.accent)),
        Span::styled("Quit  ", Style::default().fg(palette.muted)),
        Span::styled("/ ", Style::default().fg(palette.accent)),
        Span::styled("Search  ", Style::default().fg(palette.muted)),
        Span::styled("↑↓ ", Style::default().fg(palette.accent)),
        Span::styled("Move  ", Style::default().fg(palette.muted)),
        Span::styled("PgUp/PgDn ", Style::default().fg(palette.accent)),
        Span::styled("Scroll  ", Style::default().fg(palette.muted)),
        Span::styled("t ", Style::default().fg(palette.accent)),
        Span::styled("Theme  ", Style::default().fg(palette.muted)),
        Span::styled("h ", Style::default().fg(palette.accent)),
        Span::styled("Help", Style::default().fg(palette.muted)),
    ];

    if app.theme == crate::theme::ThemeMode::Dark {
        spans.push(Span::styled("  · dark", Style::default().fg(palette.muted)));
    }
    if !app.warnings.is_empty() {
        spans.push(Span::styled(
            format!("  ! {} warning(s)", app.warnings.len()),
            Style::default().fg(palette.warning),
        ));
    }

    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(palette.selection)),
        area,
    );
}

fn draw_help(frame: &mut Frame, app: &mut App, palette: Palette) {
    let area = centered(frame.area(), 72, 26);
    app.layout.help = Some(area);

    frame.render_widget(Clear, area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(palette.primary))
        .title(Span::styled(
            " Lore — Help ",
            Style::default()
                .fg(palette.primary)
                .add_modifier(Modifier::BOLD),
        ))
        .style(Style::default().bg(palette.background));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = vec![
        Line::from(Span::styled(
            "Navigation",
            Style::default()
                .fg(palette.accent)
                .add_modifier(Modifier::BOLD),
        )),
        help_line("↑ / ↓ or j / k", "select entry", palette),
        help_line("click", "select entry", palette),
        help_line("/", "search by name or tag across all types", palette),
        help_line("Enter / Esc", "leave search / clear search", palette),
        help_line(
            "1-5 or click",
            "All / Areas / NPCs / Groups / Objects",
            palette,
        ),
        help_line("Tab / Shift+Tab", "cycle type filters", palette),
        help_line("PgUp / PgDn", "scroll the read-aloud text", palette),
        Line::default(),
        Line::from(Span::styled(
            "General",
            Style::default()
                .fg(palette.accent)
                .add_modifier(Modifier::BOLD),
        )),
        help_line("t", "toggle light/dark theme", palette),
        help_line("r", "reload content from disk", palette),
        help_line("h / ? / F1", "toggle this help", palette),
        help_line("q / Ctrl+C", "quit", palette),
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
