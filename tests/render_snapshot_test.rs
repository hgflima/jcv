use std::path::Path;

use jcv::canvas::parse;
use jcv::layout::Viewport;
use jcv::render::render_canvas;
use jcv::render::theme::Theme;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

fn fixture(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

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

fn render_fixture(name: &str, w: u16, h: u16, colors: bool) -> (Buffer, String) {
    let canvas = parse::load(&fixture(name)).expect("fixture parses");
    let vp = Viewport::new(w, h);
    let theme = Theme::with_colors(colors);
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    render_canvas(&canvas, &vp, &theme, &mut buf);
    let text = buffer_to_string(&buf);
    (buf, text)
}

#[test]
fn markdown_basics() {
    let (_, text) = render_fixture("markdown-basics.canvas", 80, 30, true);
    insta::assert_snapshot!(text);
}
