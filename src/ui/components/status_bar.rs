//! 底部状态栏组件。
//!
//! 平时显示当前曲目和焦点信息；有消息时优先显示消息。

use crate::state::{AppState, Mode};
use crate::ui::theme::Theme;
use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};

/// 底部状态栏。
pub struct StatusBar;

impl StatusBar {
    /// 渲染状态栏。
    pub fn render(&self, frame: &mut Frame, area: Rect, state: &AppState) {
        // 命令模式下由 CommandBar 占据底部，状态栏不再渲染。
        if state.mode == Mode::Command {
            return;
        }

        let text = match &state.message {
            Some(msg) => Line::from(vec![Span::styled(msg, Theme::default().accent_style())]),
            None => {
                let track_info = state
                    .current_track()
                    .map(|t| t.display_title())
                    .unwrap_or_else(|| "Ready".to_string());
                Line::from(vec![
                    Span::raw(track_info),
                    Span::raw(" | "),
                    Span::styled(
                        format!("Focus: {:?}", state.focus),
                        Theme::default().accent_style(),
                    ),
                ])
            }
        };

        let paragraph = Paragraph::new(text).block(
            Block::default()
                .borders(Borders::NONE)
                .style(ratatui::style::Style::default().bg(Theme::default().background)),
        );
        frame.render_widget(paragraph, area);
    }
}
