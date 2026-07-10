use crate::state::{AppState, Mode};
use crate::ui::theme::Theme;
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};

pub struct CommandBar;

impl CommandBar {
    pub fn render(&self, frame: &mut Frame, area: Rect, state: &AppState) {
        let (prefix, buffer, cursor) = match state.mode {
            Mode::Search => ('/', &state.search_buffer, state.search_cursor),
            _ => (':', &state.command_buffer, state.command_cursor),
        };

        let paragraph = Paragraph::new(Line::from(vec![
            Span::raw(prefix.to_string()),
            Span::styled(buffer.clone(), Theme::default().accent_style()),
        ]))
        .block(
            Block::default()
                .borders(Borders::NONE)
                .style(Style::default().bg(Theme::default().background)),
        );

        frame.render_widget(paragraph, area);

        if state.mode == Mode::Command || state.mode == Mode::Search {
            let x = area.x + 1 + cursor as u16;
            let y = area.y;
            frame.set_cursor_position((x, y));
        }
    }
}
