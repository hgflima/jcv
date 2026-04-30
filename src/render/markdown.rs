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
        .flat_map(|bl| render_base_line(bl, usable_width, theme))
        .collect();
    truncate_vertical(wrapped, usable_height)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineKind {
    Plain,
    Code,
    Rule,
}

#[derive(Debug)]
struct BaseLine {
    spans: Vec<Span<'static>>,
    bq_depth: usize,
    kind: LineKind,
}

fn render_base_line(bl: BaseLine, usable_width: usize, theme: &Theme) -> Vec<Line<'static>> {
    let prefix = blockquote_prefix_spans(bl.bq_depth, theme);
    let prefix_w = bl.bq_depth * 2;
    let content_w = usable_width.saturating_sub(prefix_w);

    match bl.kind {
        LineKind::Rule => {
            let style = if theme.colors_enabled {
                Style::default().fg(theme.border)
            } else {
                Style::default()
            };
            let mut spans = prefix;
            spans.push(Span::styled("─".repeat(content_w), style));
            vec![Line::from(merge_adjacent(spans))]
        }
        LineKind::Code => {
            let bg_style = if theme.colors_enabled {
                Style::default().fg(theme.code_fg).bg(theme.code_bg)
            } else {
                Style::default()
            };
            let inner = wrap_line(Line::from(bl.spans), content_w);
            let mut out: Vec<Line<'static>> = Vec::with_capacity(inner.len().max(1));
            if inner.is_empty() {
                let mut spans = prefix.clone();
                spans.push(Span::styled(" ".repeat(content_w), bg_style));
                out.push(Line::from(merge_adjacent(spans)));
            } else {
                for line in inner {
                    let row_w: usize = line.spans.iter().map(|s| s.content.chars().count()).sum();
                    let mut spans = prefix.clone();
                    spans.extend(line.spans);
                    let pad = content_w.saturating_sub(row_w);
                    if pad > 0 {
                        spans.push(Span::styled(" ".repeat(pad), bg_style));
                    }
                    out.push(Line::from(merge_adjacent(spans)));
                }
            }
            out
        }
        LineKind::Plain => {
            let inner = wrap_line(Line::from(bl.spans), content_w);
            let mut out: Vec<Line<'static>> = Vec::with_capacity(inner.len());
            for line in inner {
                let mut spans = prefix.clone();
                spans.extend(line.spans);
                out.push(Line::from(merge_adjacent(spans)));
            }
            out
        }
    }
}

fn blockquote_prefix_spans(depth: usize, theme: &Theme) -> Vec<Span<'static>> {
    if depth == 0 {
        return Vec::new();
    }
    let style = if theme.colors_enabled {
        Style::default().fg(theme.blockquote)
    } else {
        Style::default()
    };
    (0..depth).map(|_| Span::styled("│ ", style)).collect()
}

fn parse(text: &str, theme: &Theme) -> Vec<BaseLine> {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_TASKLISTS);
    let parser = Parser::new_ext(text, opts);

    let mut lines: Vec<BaseLine> = Vec::new();
    let mut current: Vec<Span<'static>> = Vec::new();
    let mut style_stack: Vec<Style> = Vec::new();
    let mut url_stack: Vec<String> = Vec::new();
    let mut list_stack: Vec<Option<u64>> = Vec::new();
    let mut bq_depth: usize = 0;
    let mut in_code_block = false;

    let push_line = |lines: &mut Vec<BaseLine>,
                     current: &mut Vec<Span<'static>>,
                     bq_depth: usize,
                     kind: LineKind| {
        if !current.is_empty() {
            lines.push(BaseLine {
                spans: std::mem::take(current),
                bq_depth,
                kind,
            });
        }
    };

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
                push_line(&mut lines, &mut current, bq_depth, LineKind::Plain);
            }
            Event::Start(Tag::BlockQuote(_)) => {
                push_line(&mut lines, &mut current, bq_depth, LineKind::Plain);
                bq_depth += 1;
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                push_line(&mut lines, &mut current, bq_depth, LineKind::Plain);
                bq_depth = bq_depth.saturating_sub(1);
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
                if in_code_block {
                    let style = if theme.colors_enabled {
                        Style::default().fg(theme.code_fg).bg(theme.code_bg)
                    } else {
                        Style::default()
                    };
                    let raw = s.into_string();
                    let mut iter = raw.split('\n').peekable();
                    while let Some(chunk) = iter.next() {
                        if !chunk.is_empty() {
                            current.push(Span::styled(chunk.to_string(), style));
                        }
                        if iter.peek().is_some() {
                            // newline boundary: flush this code line
                            if current.is_empty() {
                                // empty code line: still emit a placeholder
                                current.push(Span::styled(String::new(), style));
                            }
                            push_line(&mut lines, &mut current, bq_depth, LineKind::Code);
                        }
                    }
                } else {
                    current.push(Span::styled(s.into_string(), merged_style(&style_stack)));
                }
            }
            Event::Start(Tag::CodeBlock(_)) => {
                push_line(&mut lines, &mut current, bq_depth, LineKind::Plain);
                in_code_block = true;
            }
            Event::End(TagEnd::CodeBlock) => {
                push_line(&mut lines, &mut current, bq_depth, LineKind::Code);
                in_code_block = false;
            }
            Event::Rule => {
                push_line(&mut lines, &mut current, bq_depth, LineKind::Plain);
                lines.push(BaseLine {
                    spans: Vec::new(),
                    bq_depth,
                    kind: LineKind::Rule,
                });
            }
            Event::Code(s) => {
                let mut style = merged_style(&style_stack);
                if theme.colors_enabled {
                    style = style.fg(theme.code_fg).bg(theme.code_bg);
                }
                current.push(Span::styled(s.into_string(), style));
            }
            Event::End(TagEnd::Paragraph) => {
                push_line(&mut lines, &mut current, bq_depth, LineKind::Plain);
            }
            Event::Start(Tag::List(start)) => {
                push_line(&mut lines, &mut current, bq_depth, LineKind::Plain);
                list_stack.push(start);
            }
            Event::End(TagEnd::List(_)) => {
                list_stack.pop();
            }
            Event::Start(Tag::Item) => {
                let depth = list_stack.len();
                let indent = "  ".repeat(depth.saturating_sub(1));
                let prefix = if let Some(top) = list_stack.last_mut() {
                    if let Some(n) = top.as_mut() {
                        let p = format!("{indent}{n}. ");
                        *n += 1;
                        p
                    } else {
                        format!("{indent}- ")
                    }
                } else {
                    String::new()
                };
                current.push(Span::raw(prefix));
            }
            Event::End(TagEnd::Item) => {
                push_line(&mut lines, &mut current, bq_depth, LineKind::Plain);
            }
            Event::TaskListMarker(checked) => {
                let glyph = if theme.colors_enabled {
                    if checked {
                        "☑ "
                    } else {
                        "☐ "
                    }
                } else if checked {
                    "[x] "
                } else {
                    "[ ] "
                };
                if let Some(last) = current.last_mut() {
                    let old = last.content.to_string();
                    let new_content = if let Some(stripped) = old.strip_suffix("- ") {
                        format!("{stripped}{glyph}")
                    } else {
                        format!("{old}{glyph}")
                    };
                    *last = Span::raw(new_content);
                } else {
                    current.push(Span::raw(glyph.to_string()));
                }
            }
            _ => {}
        }
    }
    push_line(&mut lines, &mut current, bq_depth, LineKind::Plain);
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
    let mut first_row = true;

    for (text, style, is_space) in tokens {
        let w = text.chars().count();
        if is_space {
            // Preserve leading whitespace on the first (un-wrapped) row so
            // list indent is kept. After any wrap-induced break, drop it.
            if row_w == 0 && !first_row {
                continue;
            }
            if row_w + w > max_width {
                out.push(Line::from(std::mem::take(&mut row)));
                row_w = 0;
                first_row = false;
                continue;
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
            first_row = false;
        } else {
            if row_w + w > max_width {
                out.push(Line::from(std::mem::take(&mut row)));
                row_w = 0;
                first_row = false;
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
        let span = lines[0]
            .spans
            .iter()
            .find(|s| s.content.as_ref() == "bold")
            .unwrap();
        assert!(span.style.add_modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn inline_italic_produces_italic_modifier() {
        use ratatui::style::Modifier;
        let lines = render("*italic*", 80, 10, &theme());
        let span = lines[0]
            .spans
            .iter()
            .find(|s| s.content.as_ref() == "italic")
            .unwrap();
        assert!(span.style.add_modifier.contains(Modifier::ITALIC));
    }

    #[test]
    fn inline_code_uses_theme_colors() {
        let t = Theme::with_colors(true);
        let lines = render("`code`", 80, 10, &t);
        let span = lines[0]
            .spans
            .iter()
            .find(|s| s.content.as_ref() == "code")
            .unwrap();
        assert_eq!(span.style.fg, Some(t.code_fg));
        assert_eq!(span.style.bg, Some(t.code_bg));
    }

    #[test]
    fn inline_strikethrough_produces_crossed_out_modifier() {
        use ratatui::style::Modifier;
        let lines = render("~~x~~", 80, 10, &theme());
        let span = lines[0]
            .spans
            .iter()
            .find(|s| s.content.as_ref() == "x")
            .unwrap();
        assert!(span.style.add_modifier.contains(Modifier::CROSSED_OUT));
    }

    #[test]
    fn inline_nested_bold_italic_keeps_both_modifiers() {
        use ratatui::style::Modifier;
        let lines = render("**bold *italic***", 80, 10, &theme());
        let italic = lines
            .iter()
            .flat_map(|l| &l.spans)
            .find(|s| s.content.as_ref() == "italic")
            .unwrap();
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
        let texts: Vec<&str> = lines
            .iter()
            .flat_map(|l| &l.spans)
            .map(|s| s.content.as_ref())
            .collect();
        assert_eq!(texts, vec!["label", " (https://x)"]);
    }

    #[test]
    fn link_label_has_link_color_and_underlined() {
        use ratatui::style::Modifier;
        let t = Theme::with_colors(true);
        let lines = render("[label](https://x)", 80, 10, &t);
        let label = lines
            .iter()
            .flat_map(|l| &l.spans)
            .find(|s| s.content.as_ref() == "label")
            .unwrap();
        assert_eq!(label.style.fg, Some(t.link));
        assert!(label.style.add_modifier.contains(Modifier::UNDERLINED));
    }

    #[test]
    fn link_no_color_drops_color_keeps_underlined() {
        use ratatui::style::Modifier;
        let t = Theme::with_colors(false);
        let lines = render("[label](https://x)", 80, 10, &t);
        let label = lines
            .iter()
            .flat_map(|l| &l.spans)
            .find(|s| s.content.as_ref() == "label")
            .unwrap();
        assert_eq!(label.style.fg, None);
        assert!(label.style.add_modifier.contains(Modifier::UNDERLINED));
    }

    #[test]
    fn link_url_with_special_chars_not_truncated() {
        let lines = render("[x](https://a.com/?q=1&p=2#frag)", 80, 10, &theme());
        let url_span = lines
            .iter()
            .flat_map(|l| &l.spans)
            .find(|s| s.content.as_ref().starts_with(" ("))
            .unwrap();
        assert_eq!(url_span.content.as_ref(), " (https://a.com/?q=1&p=2#frag)");
    }

    #[test]
    fn wrap_breaks_at_word_boundary() {
        // width=5 → usable=3. "a b c d e" must split into ≥2 lines.
        let lines = render("a b c d e", 5, 10, &theme());
        assert!(lines.len() >= 2, "expected ≥2 lines, got {}", lines.len());
        for line in &lines {
            let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
            assert!(
                text.chars().count() <= 3,
                "line {text:?} exceeds usable width 3"
            );
        }
    }

    #[test]
    fn wrap_does_not_split_inside_word() {
        // width=10 → usable=8. "bold text" = 9 chars → wraps at boundary.
        let lines = render("**bold** text", 10, 10, &theme());
        assert_eq!(lines.len(), 2);
        let texts: Vec<String> = lines
            .iter()
            .map(|l| {
                l.spans
                    .iter()
                    .map(|s| s.content.as_ref())
                    .collect::<String>()
            })
            .collect();
        assert!(
            texts.iter().any(|t| t.contains("bold")),
            "bold preserved: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t.contains("text")),
            "text preserved: {texts:?}"
        );
    }

    #[test]
    fn wrap_preserves_span_style_across_lines() {
        use ratatui::style::Modifier;
        let lines = render("**aaaaa bbbbb**", 10, 10, &theme());
        assert!(lines.len() >= 2);
        for line in &lines {
            for span in &line.spans {
                if span.content.trim().is_empty() {
                    continue;
                }
                assert!(
                    span.style.add_modifier.contains(Modifier::BOLD),
                    "span {:?} lost BOLD",
                    span.content
                );
            }
        }
    }

    #[test]
    fn wrap_truncates_vertically_with_ellipsis() {
        // height=4 → usable=2. 5 paragraphs → 5 base lines → truncate to 2 with …
        let lines = render("a\n\nb\n\nc\n\nd\n\ne", 80, 4, &theme());
        assert_eq!(lines.len(), 2);
        let last: String = lines
            .last()
            .unwrap()
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect();
        assert!(
            last.ends_with('…'),
            "expected ellipsis suffix, got {last:?}"
        );
    }

    #[test]
    fn wrap_hard_break_for_word_longer_than_width() {
        // Word 10 chars at usable=3 → "ab…"
        let lines = render("abcdefghij", 5, 10, &theme());
        assert!(!lines.is_empty());
        let first: String = lines[0].spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(first.ends_with('…'), "expected ellipsis in {first:?}");
        assert!(first.chars().count() <= 3, "exceeds width: {first:?}");
    }

    #[test]
    fn heading_h1_has_bold_color_and_underlined() {
        use ratatui::style::Modifier;
        let t = Theme::with_colors(true);
        let lines = render("# H1", 80, 10, &t);
        let span = lines
            .iter()
            .flat_map(|l| &l.spans)
            .find(|s| s.content.contains("H1"))
            .unwrap();
        assert!(span.style.add_modifier.contains(Modifier::BOLD));
        assert_eq!(span.style.fg, Some(t.heading));
        assert!(span.style.add_modifier.contains(Modifier::UNDERLINED));
    }

    #[test]
    fn heading_h3_has_bold_color_no_underline() {
        use ratatui::style::Modifier;
        let t = Theme::with_colors(true);
        let lines = render("### H3", 80, 10, &t);
        let span = lines
            .iter()
            .flat_map(|l| &l.spans)
            .find(|s| s.content.contains("H3"))
            .unwrap();
        assert!(span.style.add_modifier.contains(Modifier::BOLD));
        assert_eq!(span.style.fg, Some(t.heading));
        assert!(!span.style.add_modifier.contains(Modifier::UNDERLINED));
    }

    #[test]
    fn heading_empty_does_not_panic() {
        let _ = render("#", 80, 10, &theme());
    }

    #[test]
    fn list_bulleted_emits_dash_prefix() {
        let lines = render("- a\n- b", 80, 10, &theme());
        let texts: Vec<String> = lines.iter().map(line_text).collect();
        assert_eq!(texts, vec!["- a", "- b"]);
    }

    #[test]
    fn list_ordered_emits_numeric_prefix() {
        let lines = render("1. a\n2. b", 80, 10, &theme());
        let texts: Vec<String> = lines.iter().map(line_text).collect();
        assert_eq!(texts, vec!["1. a", "2. b"]);
    }

    #[test]
    fn list_ordered_starting_at_n_uses_that_number() {
        let lines = render("3. a\n4. b", 80, 10, &theme());
        let texts: Vec<String> = lines.iter().map(line_text).collect();
        assert_eq!(texts, vec!["3. a", "4. b"]);
    }

    #[test]
    fn list_tasklist_uses_unicode_glyphs_with_colors() {
        let t = Theme::with_colors(true);
        let lines = render("- [x] done\n- [ ] todo", 80, 10, &t);
        let texts: Vec<String> = lines.iter().map(line_text).collect();
        assert_eq!(texts, vec!["☑ done", "☐ todo"]);
    }

    #[test]
    fn list_tasklist_uses_ascii_in_no_color() {
        let t = Theme::with_colors(false);
        let lines = render("- [x] done\n- [ ] todo", 80, 10, &t);
        let texts: Vec<String> = lines.iter().map(line_text).collect();
        assert_eq!(texts, vec!["[x] done", "[ ] todo"]);
    }

    #[test]
    fn list_nested_preserves_indent() {
        let lines = render("- a\n  - b", 80, 10, &theme());
        let texts: Vec<String> = lines.iter().map(line_text).collect();
        assert_eq!(texts, vec!["- a", "  - b"]);
    }

    #[test]
    fn blockquote_prepends_pipe_prefix() {
        let lines = render("> hello", 80, 10, &theme());
        let texts: Vec<String> = lines.iter().map(line_text).collect();
        assert_eq!(texts, vec!["│ hello"]);
    }

    #[test]
    fn blockquote_prefix_uses_blockquote_color() {
        let t = Theme::with_colors(true);
        let lines = render("> hi", 80, 10, &t);
        let prefix = lines[0]
            .spans
            .iter()
            .find(|s| s.content.contains('│'))
            .unwrap();
        assert_eq!(prefix.style.fg, Some(t.blockquote));
    }

    #[test]
    fn blockquote_nested_prepends_per_level() {
        let lines = render("> > nested", 80, 10, &theme());
        let texts: Vec<String> = lines.iter().map(line_text).collect();
        assert_eq!(texts, vec!["│ │ nested"]);
    }

    #[test]
    fn blockquote_prefix_repeats_after_wrap() {
        // width=10 → usable=8; content "│ " (2) + content area=6.
        // "aaaa bbbb" (9 chars) wraps; each wrapped line must keep "│ ".
        let lines = render("> aaaa bbbb", 10, 10, &theme());
        assert!(lines.len() >= 2, "expected wrap, got {} lines", lines.len());
        for line in &lines {
            let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
            assert!(text.starts_with("│ "), "missing prefix in {text:?}");
        }
    }

    #[test]
    fn code_block_applies_code_bg_and_fg() {
        let t = Theme::with_colors(true);
        let lines = render("```\nfn main(){}\n```", 80, 10, &t);
        let span = lines
            .iter()
            .flat_map(|l| &l.spans)
            .find(|s| s.content.contains("fn main"))
            .unwrap();
        assert_eq!(span.style.bg, Some(t.code_bg));
        assert_eq!(span.style.fg, Some(t.code_fg));
    }

    #[test]
    fn code_block_multi_line_keeps_bg_on_every_line() {
        let t = Theme::with_colors(true);
        let lines = render("```\nline1\nline2\n```", 80, 10, &t);
        let l1 = lines
            .iter()
            .find(|l| line_text(l).contains("line1"))
            .unwrap();
        let l2 = lines
            .iter()
            .find(|l| line_text(l).contains("line2"))
            .unwrap();
        for line in [l1, l2] {
            assert!(
                line.spans.iter().any(|s| s.style.bg == Some(t.code_bg)),
                "missing code bg on {:?}",
                line_text(line)
            );
        }
    }

    #[test]
    fn code_block_preserves_internal_indentation() {
        let lines = render("```\n    indented\n```", 80, 10, &theme());
        assert!(
            lines.iter().any(|l| line_text(l).contains("    indented")),
            "lost indent: {:?}",
            lines.iter().map(line_text).collect::<Vec<_>>()
        );
    }

    #[test]
    fn rule_emits_horizontal_line_filling_usable_width() {
        // width=10 → usable=8.
        let lines = render("---", 10, 10, &theme());
        let rule = lines.iter().find(|l| line_text(l).contains('─')).unwrap();
        let text = line_text(rule);
        assert_eq!(text.chars().filter(|c| *c == '─').count(), 8);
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
