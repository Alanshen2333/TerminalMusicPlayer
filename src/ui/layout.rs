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
            progress: right_inner(horizontal[1]),
        }
    }
}

fn right_inner(area: Rect) -> Rect {
    let height = area.height;
    let y = area.y + height.saturating_sub(4);
    Rect {
        x: area.x + 2,
        y,
        width: area.width.saturating_sub(4),
        height: 1,
    }
}

pub fn contains(rect: Rect, col: u16, row: u16) -> bool {
    rect.x <= col
        && col < rect.x + rect.width
        && rect.y <= row
        && row < rect.y + rect.height
}
