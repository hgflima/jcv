//! Keyboard and mouse input dispatch. Pure functions from event → `Action`
//! so the keymap is unit-testable without spinning up a TUI.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};

/// Pan step in cells per keypress. Small enough to stay smooth, large
/// enough that hjkl feels responsive on big canvases.
pub const PAN_STEP: i32 = 5;
/// Pan step for mouse-wheel events. Trackpads / Magic Mouse fire 10+
/// events per physical "tick", so reusing `PAN_STEP` overshoots and
/// flings the canvas off-screen. 1 cell/event keeps a tick at ~10 cells.
pub const MOUSE_PAN_STEP: i32 = 1;
/// Geometric zoom factor. 1.25× per `+` keeps zooming snappy without
/// jumping over content.
pub const ZOOM_FACTOR: f32 = 1.25;
/// Geometric zoom factor for `Alt + scroll`. Smaller than `ZOOM_FACTOR`
/// because wheel events arrive in dense rajadas — 1.05× compounds to
/// roughly the same `+` behaviour over a single physical tick.
pub const MOUSE_ZOOM_FACTOR: f32 = 1.05;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    None,
    Quit,
    Pan { dx: i32, dy: i32 },
    Zoom { factor: f32 },
    ToggleHelp,
    CloseHelp,
}

/// Map a key press to an [`Action`]. `help_open` lets `Esc` and `q`
/// close the overlay instead of quitting when it's visible.
pub fn dispatch(key: KeyEvent, help_open: bool) -> Action {
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        return Action::Quit;
    }
    match key.code {
        KeyCode::Char('q') => {
            if help_open {
                Action::CloseHelp
            } else {
                Action::Quit
            }
        }
        KeyCode::Esc => {
            if help_open {
                Action::CloseHelp
            } else {
                Action::Quit
            }
        }
        KeyCode::Char('?') => Action::ToggleHelp,
        KeyCode::Char('h') | KeyCode::Left => Action::Pan {
            dx: -PAN_STEP,
            dy: 0,
        },
        KeyCode::Char('l') | KeyCode::Right => Action::Pan {
            dx: PAN_STEP,
            dy: 0,
        },
        KeyCode::Char('k') | KeyCode::Up => Action::Pan {
            dx: 0,
            dy: -PAN_STEP,
        },
        KeyCode::Char('j') | KeyCode::Down => Action::Pan {
            dx: 0,
            dy: PAN_STEP,
        },
        KeyCode::Char('+') | KeyCode::Char('=') => Action::Zoom {
            factor: ZOOM_FACTOR,
        },
        KeyCode::Char('-') | KeyCode::Char('_') => Action::Zoom {
            factor: 1.0 / ZOOM_FACTOR,
        },
        _ => Action::None,
    }
}

/// Map a mouse event to an [`Action`]. Same purity contract as [`dispatch`]:
/// no I/O, no state — just a switch fully unit-testable.
///
/// `Alt + scroll` zooms; `Ctrl + scroll` pans horizontally; plain scroll pans
/// vertically. Native horizontal scroll (trackpad) pans horizontally without
/// modifiers. `Ctrl` is used instead of `Shift` because iTerm2 and Alacritty
/// hard-code `Shift+wheel` for scrollback / selection extension and don't
/// deliver it to the app. See `docs/SPEC-mouse-scroll-amendment.md`.
pub fn dispatch_mouse(event: MouseEvent, help_open: bool) -> Action {
    if help_open {
        return Action::None;
    }
    let alt = event.modifiers.contains(KeyModifiers::ALT);
    let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
    match event.kind {
        MouseEventKind::ScrollUp if alt => Action::Zoom {
            factor: MOUSE_ZOOM_FACTOR,
        },
        MouseEventKind::ScrollDown if alt => Action::Zoom {
            factor: 1.0 / MOUSE_ZOOM_FACTOR,
        },
        MouseEventKind::ScrollUp if ctrl => Action::Pan {
            dx: -MOUSE_PAN_STEP,
            dy: 0,
        },
        MouseEventKind::ScrollDown if ctrl => Action::Pan {
            dx: MOUSE_PAN_STEP,
            dy: 0,
        },
        MouseEventKind::ScrollUp => Action::Pan {
            dx: 0,
            dy: -MOUSE_PAN_STEP,
        },
        MouseEventKind::ScrollDown => Action::Pan {
            dx: 0,
            dy: MOUSE_PAN_STEP,
        },
        MouseEventKind::ScrollLeft => Action::Pan {
            dx: -MOUSE_PAN_STEP,
            dy: 0,
        },
        MouseEventKind::ScrollRight => Action::Pan {
            dx: MOUSE_PAN_STEP,
            dy: 0,
        },
        _ => Action::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{
        KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers, MouseEvent, MouseEventKind,
    };

    fn k(code: KeyCode) -> KeyEvent {
        KeyEvent {
            code,
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
            state: KeyEventState::NONE,
        }
    }

    fn m(kind: MouseEventKind, modifiers: KeyModifiers) -> MouseEvent {
        MouseEvent {
            kind,
            column: 0,
            row: 0,
            modifiers,
        }
    }

    #[test]
    fn hjkl_pans() {
        assert_eq!(
            dispatch(k(KeyCode::Char('h')), false),
            Action::Pan {
                dx: -PAN_STEP,
                dy: 0
            }
        );
        assert_eq!(
            dispatch(k(KeyCode::Char('l')), false),
            Action::Pan {
                dx: PAN_STEP,
                dy: 0
            }
        );
        assert_eq!(
            dispatch(k(KeyCode::Char('j')), false),
            Action::Pan {
                dx: 0,
                dy: PAN_STEP
            }
        );
        assert_eq!(
            dispatch(k(KeyCode::Char('k')), false),
            Action::Pan {
                dx: 0,
                dy: -PAN_STEP
            }
        );
    }

    #[test]
    fn arrows_pan() {
        assert_eq!(
            dispatch(k(KeyCode::Right), false),
            Action::Pan {
                dx: PAN_STEP,
                dy: 0,
            }
        );
        assert_eq!(
            dispatch(k(KeyCode::Up), false),
            Action::Pan {
                dx: 0,
                dy: -PAN_STEP,
            }
        );
    }

    #[test]
    fn plus_minus_zoom() {
        match dispatch(k(KeyCode::Char('+')), false) {
            Action::Zoom { factor } => assert!((factor - ZOOM_FACTOR).abs() < f32::EPSILON),
            other => panic!("got {other:?}"),
        }
        match dispatch(k(KeyCode::Char('-')), false) {
            Action::Zoom { factor } => assert!((factor - 1.0 / ZOOM_FACTOR).abs() < f32::EPSILON),
            other => panic!("got {other:?}"),
        }
    }

    #[test]
    fn q_quits_when_help_closed_closes_when_open() {
        assert_eq!(dispatch(k(KeyCode::Char('q')), false), Action::Quit);
        assert_eq!(dispatch(k(KeyCode::Char('q')), true), Action::CloseHelp);
    }

    #[test]
    fn ctrl_c_always_quits() {
        let key = KeyEvent {
            code: KeyCode::Char('c'),
            modifiers: KeyModifiers::CONTROL,
            kind: KeyEventKind::Press,
            state: KeyEventState::NONE,
        };
        assert_eq!(dispatch(key, false), Action::Quit);
        assert_eq!(dispatch(key, true), Action::Quit);
    }

    #[test]
    fn question_toggles_help() {
        assert_eq!(dispatch(k(KeyCode::Char('?')), false), Action::ToggleHelp);
        assert_eq!(dispatch(k(KeyCode::Char('?')), true), Action::ToggleHelp);
    }

    #[test]
    fn scroll_up_pans_up() {
        assert_eq!(
            dispatch_mouse(m(MouseEventKind::ScrollUp, KeyModifiers::NONE), false),
            Action::Pan {
                dx: 0,
                dy: -MOUSE_PAN_STEP
            }
        );
    }

    #[test]
    fn scroll_down_pans_down() {
        assert_eq!(
            dispatch_mouse(m(MouseEventKind::ScrollDown, KeyModifiers::NONE), false),
            Action::Pan {
                dx: 0,
                dy: MOUSE_PAN_STEP
            }
        );
    }

    #[test]
    fn scroll_left_pans_left() {
        assert_eq!(
            dispatch_mouse(m(MouseEventKind::ScrollLeft, KeyModifiers::NONE), false),
            Action::Pan {
                dx: -MOUSE_PAN_STEP,
                dy: 0
            }
        );
    }

    #[test]
    fn scroll_right_pans_right() {
        assert_eq!(
            dispatch_mouse(m(MouseEventKind::ScrollRight, KeyModifiers::NONE), false),
            Action::Pan {
                dx: MOUSE_PAN_STEP,
                dy: 0
            }
        );
    }

    #[test]
    fn ctrl_scroll_up_pans_left() {
        assert_eq!(
            dispatch_mouse(m(MouseEventKind::ScrollUp, KeyModifiers::CONTROL), false),
            Action::Pan {
                dx: -MOUSE_PAN_STEP,
                dy: 0
            }
        );
    }

    #[test]
    fn ctrl_scroll_down_pans_right() {
        assert_eq!(
            dispatch_mouse(m(MouseEventKind::ScrollDown, KeyModifiers::CONTROL), false),
            Action::Pan {
                dx: MOUSE_PAN_STEP,
                dy: 0
            }
        );
    }

    #[test]
    fn shift_scroll_is_ignored_falls_through_to_vertical_pan() {
        // Shift is not mapped (terminals like iTerm2 swallow it). It must not
        // accidentally trigger horizontal pan; plain vertical pan still applies.
        assert_eq!(
            dispatch_mouse(m(MouseEventKind::ScrollUp, KeyModifiers::SHIFT), false),
            Action::Pan {
                dx: 0,
                dy: -MOUSE_PAN_STEP
            }
        );
    }

    #[test]
    fn alt_scroll_up_zooms_in() {
        match dispatch_mouse(m(MouseEventKind::ScrollUp, KeyModifiers::ALT), false) {
            Action::Zoom { factor } => assert!((factor - MOUSE_ZOOM_FACTOR).abs() < f32::EPSILON),
            other => panic!("got {other:?}"),
        }
    }

    #[test]
    fn alt_scroll_down_zooms_out() {
        match dispatch_mouse(m(MouseEventKind::ScrollDown, KeyModifiers::ALT), false) {
            Action::Zoom { factor } => {
                assert!((factor - 1.0 / MOUSE_ZOOM_FACTOR).abs() < f32::EPSILON)
            }
            other => panic!("got {other:?}"),
        }
    }

    #[test]
    fn alt_takes_precedence_over_ctrl() {
        // Both modifiers: zoom wins (Alt is the explicit zoom modifier).
        match dispatch_mouse(
            m(
                MouseEventKind::ScrollUp,
                KeyModifiers::ALT | KeyModifiers::CONTROL,
            ),
            false,
        ) {
            Action::Zoom { factor } => assert!((factor - MOUSE_ZOOM_FACTOR).abs() < f32::EPSILON),
            other => panic!("got {other:?}"),
        }
    }

    #[test]
    fn help_open_swallows_mouse() {
        for kind in [
            MouseEventKind::ScrollUp,
            MouseEventKind::ScrollDown,
            MouseEventKind::ScrollLeft,
            MouseEventKind::ScrollRight,
        ] {
            assert_eq!(
                dispatch_mouse(m(kind, KeyModifiers::NONE), true),
                Action::None
            );
            assert_eq!(
                dispatch_mouse(m(kind, KeyModifiers::ALT), true),
                Action::None
            );
            assert_eq!(
                dispatch_mouse(m(kind, KeyModifiers::CONTROL), true),
                Action::None
            );
        }
    }

    #[test]
    fn other_mouse_events_are_noops() {
        assert_eq!(
            dispatch_mouse(m(MouseEventKind::Moved, KeyModifiers::NONE), false),
            Action::None
        );
        assert_eq!(
            dispatch_mouse(
                m(
                    MouseEventKind::Down(crossterm::event::MouseButton::Left),
                    KeyModifiers::NONE
                ),
                false
            ),
            Action::None
        );
    }
}
