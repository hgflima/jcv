//! Markdown rendering for `text` nodes. Skeleton: emits one `Line` per
//! `Event::Text` as plain text. Inline styling, blocks, wrap and
//! truncation come in later tasks of PLAN-markdown.md.

use pulldown_cmark::{Event, Options, Parser};
use ratatui::text::Line;

use super::theme::Theme;

pub fn render(text: &str, _width: u16, _height: u16, _theme: &Theme) -> Vec<Line<'static>> {
    let parser = Parser::new_ext(text, Options::empty());
    let mut lines: Vec<Line<'static>> = Vec::new();
    for event in parser {
        if let Event::Text(s) = event {
            lines.push(Line::from(s.into_string()));
        }
    }
    lines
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
    fn returned_lines_outlive_input() {
        let lines: Vec<Line<'static>> = {
            let owned = String::from("ephemeral");
            render(&owned, 80, 10, &theme())
        };
        assert_eq!(lines.len(), 1);
        assert_eq!(line_text(&lines[0]), "ephemeral");
    }
}
