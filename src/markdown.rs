//! Minimal markdown-to-ratatui renderer for the content pane.

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use crate::theme::Palette;

/// Render markdown into styled ratatui lines.
pub fn render_markdown(markdown: &str, palette: Palette) -> Vec<Line<'static>> {
    let mut renderer = Renderer::new(palette);
    let options =
        Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS;
    for event in Parser::new_ext(markdown, options) {
        renderer.event(event);
    }
    renderer.finish()
}

#[derive(Debug, Clone, Copy)]
enum ListKind {
    Unordered,
    Ordered(u64),
}

struct Renderer {
    palette: Palette,
    lines: Vec<Line<'static>>,
    spans: Vec<Span<'static>>,
    styles: Vec<Style>,
    lists: Vec<ListKind>,
    quote_depth: usize,
    code_block: Option<String>,
}

impl Renderer {
    fn new(palette: Palette) -> Self {
        Self {
            palette,
            lines: Vec::new(),
            spans: Vec::new(),
            styles: Vec::new(),
            lists: Vec::new(),
            quote_depth: 0,
            code_block: None,
        }
    }

    fn finish(mut self) -> Vec<Line<'static>> {
        if !self.spans.is_empty() {
            self.push_line();
        }
        while self.lines.last().is_some_and(|line| line_is_empty(line)) {
            self.lines.pop();
        }
        self.lines
    }

    fn event(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => {
                if let Some(buffer) = self.code_block.as_mut() {
                    buffer.push_str(&text);
                } else {
                    self.push_text(&text);
                }
            }
            Event::Code(code) => self.push_text_styled(
                &code,
                Style::default()
                    .fg(self.palette.accent)
                    .bg(self.palette.selection),
            ),
            Event::SoftBreak => self.push_text(" "),
            Event::HardBreak => self.push_line(),
            Event::Rule => {
                self.push_line();
                let rule: String = "─".repeat(48);
                self.spans
                    .push(Span::styled(rule, Style::default().fg(self.palette.muted)));
                self.push_line();
                self.blank();
            }
            Event::TaskListMarker(checked) => {
                self.push_text(if checked { "[x] " } else { "[ ] " });
            }
            Event::Html(_) | Event::InlineHtml(_) | Event::FootnoteReference(_) => {}
            _ => {}
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph => self.blank(),
            Tag::Heading { .. } => {
                self.blank();
                self.styles.push(
                    Style::default()
                        .fg(self.palette.accent)
                        .add_modifier(Modifier::BOLD),
                );
            }
            Tag::BlockQuote(_) => {
                self.blank();
                self.quote_depth += 1;
                self.styles
                    .push(Style::default().add_modifier(Modifier::ITALIC));
            }
            Tag::CodeBlock(kind) => {
                self.blank();
                self.code_block = Some(String::new());
                if let CodeBlockKind::Fenced(language) = kind
                    && !language.trim().is_empty()
                {
                    self.spans.push(Span::styled(
                        format!("  {} ", language.trim()),
                        Style::default().fg(self.palette.muted),
                    ));
                    self.push_line();
                }
            }
            Tag::List(start) => {
                self.blank();
                self.lists.push(match start {
                    Some(first) => ListKind::Ordered(first),
                    None => ListKind::Unordered,
                });
            }
            Tag::Item => {
                let prefix = match self.lists.last_mut() {
                    Some(ListKind::Unordered) => "• ".to_string(),
                    Some(ListKind::Ordered(next)) => {
                        let label = format!("{next}. ");
                        *next += 1;
                        label
                    }
                    None => String::new(),
                };
                self.spans.push(Span::styled(
                    prefix,
                    Style::default().fg(self.palette.muted),
                ));
            }
            Tag::Emphasis => self
                .styles
                .push(Style::default().add_modifier(Modifier::ITALIC)),
            Tag::Strong => self
                .styles
                .push(Style::default().add_modifier(Modifier::BOLD)),
            Tag::Strikethrough => self
                .styles
                .push(Style::default().add_modifier(Modifier::CROSSED_OUT)),
            Tag::Link { .. } => self.styles.push(
                Style::default()
                    .fg(self.palette.accent)
                    .add_modifier(Modifier::UNDERLINED),
            ),
            Tag::Image { .. } => self
                .styles
                .push(Style::default().add_modifier(Modifier::ITALIC)),
            Tag::Table(_) | Tag::TableHead => self.blank(),
            Tag::TableRow => self.spans.clear(),
            Tag::TableCell => self.spans.push(Span::raw("│ ")),
            Tag::FootnoteDefinition(_)
            | Tag::DefinitionList
            | Tag::DefinitionListTitle
            | Tag::DefinitionListDefinition
            | Tag::HtmlBlock
            | Tag::MetadataBlock(_) => {}
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => {
                self.push_line();
                self.blank();
            }
            TagEnd::Heading(_) => {
                self.push_line();
                self.styles.pop();
                self.blank();
            }
            TagEnd::BlockQuote(_) => {
                self.quote_depth = self.quote_depth.saturating_sub(1);
                self.styles.pop();
                self.blank();
            }
            TagEnd::CodeBlock => {
                if let Some(buffer) = self.code_block.take() {
                    for line in buffer.trim_end().lines() {
                        self.spans.push(Span::styled(
                            format!("  {line}"),
                            Style::default()
                                .fg(self.palette.foreground)
                                .bg(self.palette.selection),
                        ));
                        self.push_line();
                    }
                }
                self.blank();
            }
            TagEnd::List(_) => {
                self.lists.pop();
                self.blank();
            }
            TagEnd::Item => self.push_line(),
            TagEnd::Emphasis
            | TagEnd::Strong
            | TagEnd::Strikethrough
            | TagEnd::Link
            | TagEnd::Image => {
                self.styles.pop();
            }
            TagEnd::Table => self.blank(),
            TagEnd::TableHead => {
                self.push_line();
                self.spans.push(Span::styled(
                    "─".repeat(32),
                    Style::default().fg(self.palette.muted),
                ));
                self.push_line();
            }
            TagEnd::TableRow => self.push_line(),
            TagEnd::TableCell => {}
            _ => {}
        }
    }

    fn push_text(&mut self, text: &str) {
        let style = self.current_style();
        self.push_text_styled(text, style);
    }

    fn push_text_styled(&mut self, text: &str, style: Style) {
        if text.is_empty() {
            return;
        }
        if let Some(last) = self.spans.last_mut()
            && last.style == style
        {
            last.content = format!("{}{}", last.content, text).into();
            return;
        }
        self.spans.push(Span::styled(text.to_string(), style));
    }

    fn current_style(&self) -> Style {
        self.styles.iter().fold(
            Style::default().fg(self.palette.foreground),
            |style, patch| style.patch(*patch),
        )
    }

    fn push_line(&mut self) {
        if self.spans.is_empty() {
            return;
        }
        if self.quote_depth > 0 {
            self.spans.insert(
                0,
                Span::styled(
                    "│ ".repeat(self.quote_depth),
                    Style::default().fg(self.palette.muted),
                ),
            );
        }
        self.lines.push(Line::from(std::mem::take(&mut self.spans)));
    }

    fn blank(&mut self) {
        if self.spans.is_empty() && self.lines.last().is_some_and(|line| !line_is_empty(line)) {
            self.lines.push(Line::default());
        }
    }
}

fn line_is_empty(line: &Line<'_>) -> bool {
    line.spans.iter().all(|span| span.content.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Palette, ThemeMode};

    fn palette() -> Palette {
        Palette::for_mode(ThemeMode::Light)
    }

    fn plain(lines: &[Line<'_>]) -> String {
        lines
            .iter()
            .map(|line| {
                line.spans
                    .iter()
                    .map(|span| span.content.as_ref())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn all_spans<'a>(lines: &'a [Line<'a>]) -> Vec<&'a Span<'a>> {
        lines.iter().flat_map(|line| line.spans.iter()).collect()
    }

    #[test]
    fn renders_paragraph_text() {
        let lines = render_markdown("Ancient trees tower above you.", palette());
        assert!(plain(&lines).contains("Ancient trees tower above you."));
    }

    #[test]
    fn styles_headings_with_accent() {
        let palette = palette();
        let lines = render_markdown("## A Hall", palette);
        assert!(plain(&lines).contains("A Hall"));
        assert!(
            all_spans(&lines)
                .iter()
                .any(|span| span.style.fg == Some(palette.accent))
        );
    }

    #[test]
    fn renders_strong_and_emphasis() {
        let lines = render_markdown("A **bold** and *quiet* room.", palette());
        let spans = all_spans(&lines);
        assert!(spans.iter().any(|span| span.content.contains("bold")
            && span.style.add_modifier.contains(Modifier::BOLD)));
        assert!(spans.iter().any(|span| span.content.contains("quiet")
            && span.style.add_modifier.contains(Modifier::ITALIC)));
    }

    #[test]
    fn renders_inline_code() {
        let lines = render_markdown("Use `light` carefully.", palette());
        assert!(plain(&lines).contains("light"));
        assert!(
            all_spans(&lines)
                .iter()
                .any(|span| span.content.contains("light") && span.style.bg.is_some())
        );
    }

    #[test]
    fn renders_unordered_and_ordered_lists() {
        let lines = render_markdown("- one\n- two\n\n1. first\n2. second", palette());
        let text = plain(&lines);
        assert!(text.contains("• one"));
        assert!(text.contains("• two"));
        assert!(text.contains("1. first"));
        assert!(text.contains("2. second"));
    }

    #[test]
    fn renders_fenced_code_block() {
        let lines = render_markdown("```rust\nlet x = 1;\n```", palette());
        assert!(plain(&lines).contains("let x = 1;"));
    }

    #[test]
    fn renders_horizontal_rule() {
        let lines = render_markdown("above\n\n---\n\nbelow", palette());
        assert!(plain(&lines).contains('─'));
    }

    #[test]
    fn renders_blockquote_with_marker() {
        let lines = render_markdown("> Cold air.", palette());
        assert!(plain(&lines).contains("│ Cold air."));
    }

    #[test]
    fn ignores_html_tags_but_keeps_inner_text() {
        let lines = render_markdown("<span>hidden</span> visible", palette());
        let text = plain(&lines);
        assert!(!text.contains("<span>"));
        assert!(!text.contains("</span>"));
        assert!(text.contains("hidden"));
        assert!(text.contains("visible"));
    }
}
