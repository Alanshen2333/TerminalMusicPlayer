use crate::state::{AppState, Focus, Mode};
use crate::ui::components::{
    command_bar::CommandBar, list_pane::ListPane, now_playing::NowPlaying, status_bar::StatusBar,
};
use crate::ui::layout::ScreenLayout;
use ratatui::Frame;

pub mod components;
pub mod layout;
pub mod theme;

pub fn render(frame: &mut Frame, state: &AppState) {
    let layout = ScreenLayout::from_frame(frame);

    let (left_focus, left_title) = if state.focus == Focus::Queue {
        (Focus::Queue, "Queue")
    } else {
        (Focus::Library, "Library")
    };
    let left_pane = ListPane {
        title: left_title.to_string(),
        focus: left_focus,
    };
    left_pane.render(frame, layout.left, state);

    let now_playing = NowPlaying;
    now_playing.render(frame, layout.right, state);

    if state.mode == Mode::Command || state.mode == Mode::Search {
        let command_bar = CommandBar;
        command_bar.render(frame, layout.command, state);
    } else {
        let status_bar = StatusBar;
        status_bar.render(frame, layout.status, state);
    }
}
