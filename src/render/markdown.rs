//! Markdown rendering for `text` nodes. Skeleton: emits one `Line` per
//! `Event::Text` as plain text. Inline styling, blocks, wrap and
//! truncation come in later tasks of PLAN-markdown.md.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use super::theme::Theme;

pub fn render(text: &str, _width: u16, _height: u16, theme: &Theme) -> Vec<Line<'static>> {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    let parser = Parser::new_ext(text, opts);

    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut current: Vec<Span<'static>> = Vec::new();
    let mut style_stack: Vec<Style> = Vec::new();

    for event in parser {
        match event {
            Event::Start(Tag::Strong) => {
                style_stack.push(Style::default().add_modifier(Modifier::BOLD));
            }
            Event::Start(Tag::Emphasis) => {
                style_stack.push(Style::default().add_modifier(Modifier::ITALIC));
            }
            Event::Start(Tag::Strikethrough) => {
                style_stack.push(Style::default().add_modifier(Modifier::CROSSED_OUT));
            }
            Event::End(TagEnd::Strong | TagEnd::Emphasis | TagEnd::Strikethrough) => {
                style_stack.pop();
            }
            Event::Text(s) => {
                current.push(Span::styled(s.into_string(), merged_style(&style_stack)));
            }
            Event::Code(s) => {
                let mut style = merged_style(&style_stack);
                if theme.colors_enabled {
                    style = style.fg(theme.code_fg).bg(theme.code_bg);
                }
                current.push(Span::styled(s.into_string(), style));
            }
            Event::End(TagEnd::Paragraph) => {
                if !current.is_empty() {
                    lines.push(Line::from(std::mem::take(&mut current)));
                }
            }
            _ => {}
        }
    }
    if !current.is_empty() {
        lines.push(Line::from(current));
    }
    lines
}

fn merged_style(stack: &[Style]) -> Style {
    stack.iter().fold(Style::default(), |acc, s| acc.patch(*s))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme() -> Theme {
        Theme::with_colors(false)
    }

    fn line_text(line: &Line<'_>) -> String {
        line.spans.iter().map(|s| s.content.as_ref()).collect()
    }

    #[test]
    fn renders_plain_text_as_one_line() {
        let lines = render("hello", 80, 10, &theme());
        assert_eq!(lines.len(), 1);
        assert_eq!(line_text(&lines[0]), "hello");
    }

    #[test]
    fn renders_two_paragraphs_as_two_lines() {
        let lines = render("a\n\nb", 80, 10, &theme());
        assert_eq!(lines.len(), 2);
        assert_eq!(line_text(&lines[0]), "a");
        assert_eq!(line_text(&lines[1]), "b");
    }

    #[test]
    fn inline_bold_produces_bold_modifier() {
        use ratatui::style::Modifier;
        let lines = render("**bold**", 80, 10, &theme());
        assert_eq!(lines.len(), 1);
        let span = lines[0].spans.iter().find(|s| s.content.as_ref() == "bold").unwrap();
        assert!(span.style.add_modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn inline_italic_produces_italic_modifier() {
        use ratatui::style::Modifier;
        let lines = render("*italic*", 80, 10, &theme());
        let span = lines[0].spans.iter().find(|s| s.content.as_ref() == "italic").unwrap();
        assert!(span.style.add_modifier.contains(Modifier::ITALIC));
    }

    #[test]
    fn inline_code_uses_theme_colors() {
        let t = Theme::with_colors(true);
        let lines = render("`code`", 80, 10, &t);
        let span = lines[0].spans.iter().find(|s| s.content.as_ref() == "code").unwrap();
        assert_eq!(span.style.fg, Some(t.code_fg));
        assert_eq!(span.style.bg, Some(t.code_bg));
    }

    #[test]
    fn inline_strikethrough_produces_crossed_out_modifier() {
        use ratatui::style::Modifier;
        let lines = render("~~x~~", 80, 10, &theme());
        let span = lines[0].spans.iter().find(|s| s.content.as_ref() == "x").unwrap();
        assert!(span.style.add_modifier.contains(Modifier::CROSSED_OUT));
    }

    #[test]
    fn inline_nested_bold_italic_keeps_both_modifiers() {
        use ratatui::style::Modifier;
        let lines = render("**bold *italic***", 80, 10, &theme());
        let italic = lines.iter().flat_map(|l| &l.spans)
            .find(|s| s.content.as_ref() == "italic").unwrap();
        assert!(italic.style.add_modifier.contains(Modifier::BOLD));
        assert!(italic.style.add_modifier.contains(Modifier::ITALIC));
    }

    #[test]
    fn inline_no_color_preserves_modifiers_drops_code_colors() {
        use ratatui::style::Modifier;
        let t = Theme::with_colors(false);
        let lines = render("**bold** `code` ~~x~~", 80, 10, &t);
        let spans: Vec<_> = lines.iter().flat_map(|l| &l.spans).collect();
        let bold = spans.iter().find(|s| s.content.as_ref() == "bold").unwrap();
        assert!(bold.style.add_modifier.contains(Modifier::BOLD));
        let code = spans.iter().find(|s| s.content.as_ref() == "code").unwrap();
        assert_eq!(code.style.fg, None);
        assert_eq!(code.style.bg, None);
        let strike = spans.iter().find(|s| s.content.as_ref() == "x").unwrap();
        assert!(strike.style.add_modifier.contains(Modifier::CROSSED_OUT));
    }

    #[test]
    fn returned_lines_outlive_input() {
        let lines: Vec<Line<'static>> = {
            let owned = String::from("ephemeral");
            render(&owned, 80, 10, &theme())
        };
        assert_eq!(lines.len(), 1);
        assert_eq!(line_text(&lines[0]), "ephemeral");
    }
}
