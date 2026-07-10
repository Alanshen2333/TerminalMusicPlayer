use crate::state::{AppState, Focus, Mode};
use crate::ui::components::{
    command_bar::CommandBar, list_pane::ListPane, now_playing::NowPlaying,
    status_bar::StatusBar,
};
use crate::ui::layout::ScreenLayout;
use ratatui::Frame;

pub mod components;
pub mod layout;
pub mod theme;

pub fn render(frame: &mut Frame, state: &AppState) {
    let layout = ScreenLayout::from_frame(frame);

    let left_pane = ListPane {
        title: "Library".to_string(),
        focus: Focus::Library,
    };
    left_pane.render(frame, layout.left, state);

    let now_playing = NowPlaying;
    now_playing.render(frame, layout.right, state);

    if state.mode == Mode::Command {
        let command_bar = CommandBar;
        command_bar.render(frame, layout.command, state);
    } else {
        let status_bar = StatusBar;
        status_bar.render(frame, layout.status, state);
    }
}
