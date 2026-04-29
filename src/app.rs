//! TUI event loop. Owns terminal init/restore and dispatches input → state.

use std::io::{self, Stdout};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::canvas::{parse, Canvas};
use crate::layout::Viewport;
use crate::render::{render_canvas, theme::Theme};

type Tui = Terminal<CrosstermBackend<Stdout>>;

/// RAII guard that always tears down raw mode + alt screen on drop, even on panic.
pub struct TerminalGuard {
    terminal: Option<Tui>,
}

impl TerminalGuard {
    pub fn new() -> Result<Self> {
        enable_raw_mode().context("enable raw mode")?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen).context("enter alt screen")?;
        let terminal = Terminal::new(CrosstermBackend::new(stdout)).context("init terminal")?;
        Ok(Self {
            terminal: Some(terminal),
        })
    }

    pub fn terminal(&mut self) -> &mut Tui {
        self.terminal
            .as_mut()
            .expect("terminal accessed after drop")
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
    }
}

pub struct App {
    pub path: PathBuf,
    pub canvas: Canvas,
    pub viewport: Viewport,
    pub theme: Theme,
    pub should_quit: bool,
}

impl App {
    pub fn new(path: PathBuf, canvas: Canvas) -> Self {
        Self {
            path,
            canvas,
            viewport: Viewport::new(80, 24),
            theme: Theme::from_env(),
            should_quit: false,
        }
    }

    pub fn handle_key(&mut self, code: KeyCode, mods: KeyModifiers) {
        match (code, mods) {
            (KeyCode::Char('q'), _) | (KeyCode::Esc, _) => self.should_quit = true,
            (KeyCode::Char('c'), KeyModifiers::CONTROL) => self.should_quit = true,
            _ => {}
        }
    }
}

pub fn run(path: &Path) -> Result<()> {
    let canvas = parse::load(path).with_context(|| format!("loading {}", path.display()))?;
    let mut app = App::new(path.to_path_buf(), canvas);

    let mut guard = TerminalGuard::new()?;
    let result = event_loop(&mut app, guard.terminal());
    drop(guard);
    result
}

fn event_loop(app: &mut App, terminal: &mut Tui) -> Result<()> {
    while !app.should_quit {
        terminal.draw(|frame| {
            let area = frame.area();
            app.viewport.cols = area.width;
            app.viewport.rows = area.height;
            let buf = frame.buffer_mut();
            render_canvas(&app.canvas, &app.viewport, &app.theme, buf);
        })?;

        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Press {
                app.handle_key(key.code, key.modifiers);
            }
        }
    }
    Ok(())
}
