use crate::state::{AppState, Mode};
use crate::ui::theme::Theme;
use ratatui::{
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

pub struct CommandBar;

impl CommandBar {
    pub fn render(&self, frame: &mut Frame, area: Rect, state: &AppState) {
        let content = format!(":{}", state.command_buffer);
        let paragraph = Paragraph::new(Line::from(vec![
            Span::raw(":"),
            Span::styled(&state.command_buffer, Theme::default().accent_style()),
        ]))
        .block(
            Block::default()
                .borders(Borders::NONE)
                .style(Style::default().bg(Theme::default().background)),
        );

        frame.render_widget(paragraph, area);

        if state.mode == Mode::Command {
            let x = area.x + 1 + state.command_buffer.len() as u16;
            let y = area.y;
            frame.set_cursor_position((x, y));
        }

        let _ = content;
    }
}
