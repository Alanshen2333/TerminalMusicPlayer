use crate::ui::components::now_playing::NowPlaying;
use ratatui::layout::{Constraint, Direction, Layout, Rect};

#[allow(dead_code)]
pub struct ScreenLayout {
    pub left: Rect,
    pub right: Rect,
    pub status: Rect,
    pub command: Rect,
    pub progress: Rect,
}

impl ScreenLayout {
    pub fn from_frame(frame: &ratatui::Frame) -> Self {
        let main_chunks = Layout::default()
            .direction(Direction::Vertical)
            .margin(0)
            .constraints([Constraint::Min(3), Constraint::Length(1)])
            .split(frame.area());

        let top = main_chunks[0];
        let bottom = main_chunks[1];

        let horizontal = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
            .split(top);

        Self {
            left: horizontal[0],
            right: horizontal[1],
            status: bottom,
            command: bottom,
            progress: NowPlaying::progress_rect(horizontal[1]),
        }
    }
}

pub fn contains(rect: Rect, col: u16, row: u16) -> bool {
    rect.x <= col && col < rect.x + rect.width && rect.y <= row && row < rect.y + rect.height
}
