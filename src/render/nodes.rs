//! Per-node-type widgets.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::{Block, Borders, Paragraph, Widget, Wrap};

use crate::canvas::Node;

use super::theme::Theme;

pub fn draw_node(node: &Node, area: Rect, theme: &Theme, buf: &mut Buffer) {
    match node {
        Node::Text(t) => draw_text(t, area, theme, buf),
        Node::File(f) => draw_file(f, area, theme, buf),
        Node::Link(l) => draw_link(l, area, theme, buf),
        Node::Group(g) => draw_group(g, area, theme, buf),
    }
}

fn draw_text(n: &crate::canvas::TextNode, area: Rect, theme: &Theme, buf: &mut Buffer) {
    let border_color = theme.map_color(n.color.as_deref(), theme.border);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.style(border_color));
    Paragraph::new(n.text.as_str())
        .style(theme.style(theme.text))
        .wrap(Wrap { trim: false })
        .block(block)
        .render(area, buf);
}

fn draw_file(n: &crate::canvas::FileNode, area: Rect, theme: &Theme, buf: &mut Buffer) {
    let border_color = theme.map_color(n.color.as_deref(), theme.border);
    let block = Block::default()
        .title("[F]")
        .borders(Borders::ALL)
        .border_style(theme.style(border_color));
    Paragraph::new(n.file.as_str())
        .style(theme.style(theme.text))
        .wrap(Wrap { trim: true })
        .block(block)
        .render(area, buf);
}

fn draw_link(n: &crate::canvas::LinkNode, area: Rect, theme: &Theme, buf: &mut Buffer) {
    let border_color = theme.map_color(n.color.as_deref(), theme.border);
    let block = Block::default()
        .title("[L]")
        .borders(Borders::ALL)
        .border_style(theme.style(border_color));
    Paragraph::new(n.url.as_str())
        .style(theme.style(theme.text))
        .wrap(Wrap { trim: true })
        .block(block)
        .render(area, buf);
}

fn draw_group(n: &crate::canvas::GroupNode, area: Rect, theme: &Theme, buf: &mut Buffer) {
    let border_color = theme.map_color(n.color.as_deref(), theme.group);
    let mut block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.style(border_color));
    if let Some(label) = &n.label {
        block = block.title(label.as_str());
    }
    block.render(area, buf);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::{Canvas, TextNode};
    use crate::layout::Viewport;
    use crate::render::render_canvas;
    use ratatui::layout::Rect;

    fn buffer_to_string(buf: &Buffer) -> String {
        let mut out = String::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                out.push_str(buf[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn renders_single_text_node() {
        let canvas = Canvas {
            nodes: vec![Node::Text(TextNode {
                id: "n1".into(),
                x: 0,
                y: 0,
                width: 80,
                height: 48,
                text: "hi".into(),
                color: None,
            })],
            edges: vec![],
        };
        let vp = Viewport::new(20, 10);
        let theme = Theme::with_colors(false);
        let area = Rect::new(0, 0, 20, 10);
        let mut buf = Buffer::empty(area);
        render_canvas(&canvas, &vp, &theme, &mut buf);

        let s = buffer_to_string(&buf);
        // Expect a 10×3 box at (0,0) — corners + "hi" inside.
        assert!(s.contains('┌'), "rendering should include box-drawing: {s}");
        assert!(s.contains("hi"), "text should appear in buffer: {s}");
    }
}
