//! Modal overlays drawn on top of the canvas (help, errors).

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Widget, Wrap};

use super::theme::Theme;

const HELP_TEXT: &str = "\
KEYBINDINGS

  h / ←        pan left
  l / →        pan right
  j / ↓        pan down
  k / ↑        pan up
  +            zoom in
  -            zoom out
  ?            toggle this help
  q / Esc      quit (or close this help)
  Ctrl-C       quit
";

pub fn draw_help_overlay(area: Rect, theme: &Theme, buf: &mut Buffer) {
    let w = 42.min(area.width.saturating_sub(2));
    let h = 13.min(area.height.saturating_sub(2));
    if w == 0 || h == 0 {
        return;
    }
    let x = area.x + (area.width - w) / 2;
    let y = area.y + (area.height - h) / 2;
    let modal = Rect::new(x, y, w, h);

    Clear.render(modal, buf);
    let block = Block::default()
        .title(" help ")
        .borders(Borders::ALL)
        .border_style(theme.style(theme.border));
    Paragraph::new(HELP_TEXT)
        .style(theme.style(theme.text))
        .wrap(Wrap { trim: false })
        .block(block)
        .render(modal, buf);
}
