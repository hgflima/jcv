//! Markdown rendering for `text` nodes. Skeleton: emits one `Line` per
//! `Event::Text` as plain text. Inline styling, blocks, wrap and
//! truncation come in later tasks of PLAN-markdown.md.

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use super::theme::Theme;

pub fn render(text: &str, width: u16, height: u16, theme: &Theme) -> Vec<Line<'static>> {
    let usable_width = width.saturating_sub(2) as usize;
    let usable_height = height.saturating_sub(2) as usize;
    let base_lines = parse(text, theme);
    let wrapped: Vec<Line<'static>> = base_lines
        .into_iter()
        .flat_map(|l| wrap_line(l, usable_width))
        .map(|l| Line::from(merge_adjacent(l.spans)))
        .collect();
    truncate_vertical(wrapped, usable_height)
}

fn parse(text: &str, theme: &Theme) -> Vec<Line<'static>> {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    let parser = Parser::new_ext(text, opts);

    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut current: Vec<Span<'static>> = Vec::new();
    let mut style_stack: Vec<Style> = Vec::new();
    let mut url_stack: Vec<String> = Vec::new();

    for event in parser {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                let mut s = Style::default().add_modifier(Modifier::BOLD);
                if matches!(level, HeadingLevel::H1 | HeadingLevel::H2) {
                    s = s.add_modifier(Modifier::UNDERLINED);
                }
                if theme.colors_enabled {
                    s = s.fg(theme.heading);
                }
                style_stack.push(s);
            }
            Event::End(TagEnd::Heading(_)) => {
                style_stack.pop();
                if !current.is_empty() {
                    lines.push(Line::from(std::mem::take(&mut current)));
                }
            }
            Event::Start(Tag::Strong) => {
                style_stack.push(Style::default().add_modifier(Modifier::BOLD));
            }
            Event::Start(Tag::Emphasis) => {
                style_stack.push(Style::default().add_modifier(Modifier::ITALIC));
            }
            Event::Start(Tag::Strikethrough) => {
                style_stack.push(Style::default().add_modifier(Modifier::CROSSED_OUT));
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                url_stack.push(dest_url.into_string());
                let mut s = Style::default().add_modifier(Modifier::UNDERLINED);
                if theme.colors_enabled {
                    s = s.fg(theme.link);
                }
                style_stack.push(s);
            }
            Event::End(TagEnd::Link) => {
                style_stack.pop();
                if let Some(url) = url_stack.pop() {
                    current.push(Span::raw(format!(" ({url})")));
                }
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

fn wrap_line(line: Line<'static>, max_width: usize) -> Vec<Line<'static>> {
    if max_width == 0 {
        return Vec::new();
    }
    let tokens = tokenize(&line);
    let mut out: Vec<Line<'static>> = Vec::new();
    let mut row: Vec<Span<'static>> = Vec::new();
    let mut row_w: usize = 0;

    for (text, style, is_space) in tokens {
        let w = text.chars().count();
        if is_space {
            if row_w == 0 {
                continue; // skip leading whitespace on a new row
            }
            if row_w + w > max_width {
                out.push(Line::from(std::mem::take(&mut row)));
                row_w = 0;
                continue; // drop the space at the break point
            }
            row.push(Span::styled(text, style));
            row_w += w;
        } else if w > max_width {
            if !row.is_empty() {
                out.push(Line::from(std::mem::take(&mut row)));
                row_w = 0;
            }
            let take = max_width.saturating_sub(1);
            let mut truncated: String = text.chars().take(take).collect();
            truncated.push('…');
            out.push(Line::from(Span::styled(truncated, style)));
        } else {
            if row_w + w > max_width {
                out.push(Line::from(std::mem::take(&mut row)));
                row_w = 0;
            }
            row.push(Span::styled(text, style));
            row_w += w;
        }
    }
    if !row.is_empty() {
        out.push(Line::from(row));
    }
    if out.is_empty() {
        out.push(Line::from(Vec::<Span<'static>>::new()));
    }
    out
}

fn tokenize(line: &Line<'static>) -> Vec<(String, Style, bool)> {
    let mut tokens: Vec<(String, Style, bool)> = Vec::new();
    for span in &line.spans {
        let style = span.style;
        let mut buf = String::new();
        let mut buf_is_space: Option<bool> = None;
        for c in span.content.chars() {
            let is_space = c.is_whitespace();
            match buf_is_space {
                None => {
                    buf.push(c);
                    buf_is_space = Some(is_space);
                }
                Some(prev) if prev == is_space => buf.push(c),
                Some(prev) => {
                    tokens.push((std::mem::take(&mut buf), style, prev));
                    buf.push(c);
                    buf_is_space = Some(is_space);
                }
            }
        }
        if let Some(is_space) = buf_is_space {
            tokens.push((buf, style, is_space));
        }
    }
    tokens
}

fn merge_adjacent(spans: Vec<Span<'static>>) -> Vec<Span<'static>> {
    let mut out: Vec<Span<'static>> = Vec::with_capacity(spans.len());
    for span in spans {
        if let Some(last) = out.last_mut() {
            if last.style == span.style {
                let mut joined = last.content.to_string();
                joined.push_str(&span.content);
                *last = Span::styled(joined, last.style);
                continue;
            }
        }
        out.push(span);
    }
    out
}

fn truncate_vertical(mut lines: Vec<Line<'static>>, max_height: usize) -> Vec<Line<'static>> {
    if max_height == 0 {
        return Vec::new();
    }
    if lines.len() <= max_height {
        return lines;
    }
    lines.truncate(max_height);
    if let Some(last) = lines.last_mut() {
        replace_last_char_with_ellipsis(last);
    }
    lines
}

fn replace_last_char_with_ellipsis(line: &mut Line<'static>) {
    if let Some(span) = line.spans.last_mut() {
        let mut s = span.content.to_string();
        if !s.is_empty() {
            s.pop();
        }
        s.push('…');
        *span = Span::styled(s, span.style);
    } else {
        line.spans.push(Span::raw("…"));
    }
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
        let code = spans.iter().find(|s| s.content.contains("code")).unwrap();
        assert_eq!(code.style.fg, None);
        assert_eq!(code.style.bg, None);
        let strike = spans.iter().find(|s| s.content.as_ref() == "x").unwrap();
        assert!(strike.style.add_modifier.contains(Modifier::CROSSED_OUT));
    }

    #[test]
    fn link_emits_label_then_url_in_parens() {
        let lines = render("[label](https://x)", 80, 10, &theme());
        let texts: Vec<&str> = lines.iter().flat_map(|l| &l.spans)
            .map(|s| s.content.as_ref()).collect();
        assert_eq!(texts, vec!["label", " (https://x)"]);
    }

    #[test]
    fn link_label_has_link_color_and_underlined() {
        use ratatui::style::Modifier;
        let t = Theme::with_colors(true);
        let lines = render("[label](https://x)", 80, 10, &t);
        let label = lines.iter().flat_map(|l| &l.spans)
            .find(|s| s.content.as_ref() == "label").unwrap();
        assert_eq!(label.style.fg, Some(t.link));
        assert!(label.style.add_modifier.contains(Modifier::UNDERLINED));
    }

    #[test]
    fn link_no_color_drops_color_keeps_underlined() {
        use ratatui::style::Modifier;
        let t = Theme::with_colors(false);
        let lines = render("[label](https://x)", 80, 10, &t);
        let label = lines.iter().flat_map(|l| &l.spans)
            .find(|s| s.content.as_ref() == "label").unwrap();
        assert_eq!(label.style.fg, None);
        assert!(label.style.add_modifier.contains(Modifier::UNDERLINED));
    }

    #[test]
    fn link_url_with_special_chars_not_truncated() {
        let lines = render("[x](https://a.com/?q=1&p=2#frag)", 80, 10, &theme());
        let url_span = lines.iter().flat_map(|l| &l.spans)
            .find(|s| s.content.as_ref().starts_with(" (")).unwrap();
        assert_eq!(url_span.content.as_ref(), " (https://a.com/?q=1&p=2#frag)");
    }

    #[test]
    fn wrap_breaks_at_word_boundary() {
        // width=5 → usable=3. "a b c d e" must split into ≥2 lines.
        let lines = render("a b c d e", 5, 10, &theme());
        assert!(lines.len() >= 2, "expected ≥2 lines, got {}", lines.len());
        for line in &lines {
            let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
            assert!(text.chars().count() <= 3, "line {text:?} exceeds usable width 3");
        }
    }

    #[test]
    fn wrap_does_not_split_inside_word() {
        // width=10 → usable=8. "bold text" = 9 chars → wraps at boundary.
        let lines = render("**bold** text", 10, 10, &theme());
        assert_eq!(lines.len(), 2);
        let texts: Vec<String> = lines.iter()
            .map(|l| l.spans.iter().map(|s| s.content.as_ref()).collect::<String>())
            .collect();
        assert!(texts.iter().any(|t| t.contains("bold")), "bold preserved: {texts:?}");
        assert!(texts.iter().any(|t| t.contains("text")), "text preserved: {texts:?}");
    }

    #[test]
    fn wrap_preserves_span_style_across_lines() {
        use ratatui::style::Modifier;
        let lines = render("**aaaaa bbbbb**", 10, 10, &theme());
        assert!(lines.len() >= 2);
        for line in &lines {
            for span in &line.spans {
                if span.content.trim().is_empty() { continue; }
                assert!(span.style.add_modifier.contains(Modifier::BOLD),
                    "span {:?} lost BOLD", span.content);
            }
        }
    }

    #[test]
    fn wrap_truncates_vertically_with_ellipsis() {
        // height=4 → usable=2. 5 paragraphs → 5 base lines → truncate to 2 with …
        let lines = render("a\n\nb\n\nc\n\nd\n\ne", 80, 4, &theme());
        assert_eq!(lines.len(), 2);
        let last: String = lines.last().unwrap().spans.iter()
            .map(|s| s.content.as_ref()).collect();
        assert!(last.ends_with('…'), "expected ellipsis suffix, got {last:?}");
    }

    #[test]
    fn wrap_hard_break_for_word_longer_than_width() {
        // Word 10 chars at usable=3 → "ab…"
        let lines = render("abcdefghij", 5, 10, &theme());
        assert!(!lines.is_empty());
        let first: String = lines[0].spans.iter()
            .map(|s| s.content.as_ref()).collect();
        assert!(first.ends_with('…'), "expected ellipsis in {first:?}");
        assert!(first.chars().count() <= 3, "exceeds width: {first:?}");
    }

    #[test]
    fn heading_h1_has_bold_color_and_underlined() {
        use ratatui::style::Modifier;
        let t = Theme::with_colors(true);
        let lines = render("# H1", 80, 10, &t);
        let span = lines.iter().flat_map(|l| &l.spans)
            .find(|s| s.content.contains("H1")).unwrap();
        assert!(span.style.add_modifier.contains(Modifier::BOLD));
        assert_eq!(span.style.fg, Some(t.heading));
        assert!(span.style.add_modifier.contains(Modifier::UNDERLINED));
    }

    #[test]
    fn heading_h3_has_bold_color_no_underline() {
        use ratatui::style::Modifier;
        let t = Theme::with_colors(true);
        let lines = render("### H3", 80, 10, &t);
        let span = lines.iter().flat_map(|l| &l.spans)
            .find(|s| s.content.contains("H3")).unwrap();
        assert!(span.style.add_modifier.contains(Modifier::BOLD));
        assert_eq!(span.style.fg, Some(t.heading));
        assert!(!span.style.add_modifier.contains(Modifier::UNDERLINED));
    }

    #[test]
    fn heading_empty_does_not_panic() {
        let _ = render("#", 80, 10, &theme());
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
