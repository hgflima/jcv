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
fn plain_text_regression() {
    let (_, text) = render_fixture("single-text.canvas", 30, 10, true);
    insta::assert_snapshot!("plain_text", text);
}

#[test]
fn markdown_basics() {
    let (_, text) = render_fixture("markdown-basics.canvas", 80, 30, true);
    insta::assert_snapshot!(text);
}

#[test]
fn markdown_basics_no_color() {
    let (buf, text) = render_fixture("markdown-basics.canvas", 80, 30, false);
    insta::assert_snapshot!("markdown_basics_no_color", text);

    // Locate the H1 line ("Heading 1") and verify the H character has
    // BOLD + UNDERLINED modifiers despite NO_COLOR. The fixture renders
    // the heading on row 1 (inside the top border).
    let mut found_heading = false;
    for x in 0..buf.area.width {
        let cell = &buf[(x, 1)];
        if cell.symbol() == "H" {
            let style = cell.style();
            assert!(
                style.add_modifier.contains(ratatui::style::Modifier::BOLD),
                "H1 cell missing BOLD: {style:?}"
            );
            assert!(
                style
                    .add_modifier
                    .contains(ratatui::style::Modifier::UNDERLINED),
                "H1 cell missing UNDERLINED: {style:?}"
            );
            // NO_COLOR drops the heading fg. The cell's fg falls back to the
            // buffer default (Color::Reset) — i.e. no specific colour applied.
            assert!(
                matches!(style.fg, None | Some(ratatui::style::Color::Reset)),
                "NO_COLOR should leave default fg, got {style:?}"
            );
            found_heading = true;
            break;
        }
    }
    assert!(found_heading, "could not locate H1 cell in buffer");
}
