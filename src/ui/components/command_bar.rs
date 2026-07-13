//! 命令栏 / 搜索栏组件。
//!
//! 在命令模式下显示 `:` 前缀和命令输入；在搜索模式下显示 `/` 前缀和搜索输入。

use crate::state::{AppState, Mode};
use crate::ui::theme::Theme;
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};

/// 底部命令/搜索输入栏。
pub struct CommandBar;

impl CommandBar {
    /// 渲染命令栏。
    pub fn render(&self, frame: &mut Frame, area: Rect, state: &AppState) {
        // 根据模式选择前缀和使用的缓冲区。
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

        // 将光标定位到输入内容末尾。
        if state.mode == Mode::Command || state.mode == Mode::Search {
            let x = area.x + 1 + cursor as u16;
            let y = area.y;
            frame.set_cursor_position((x, y));
        }
    }
}
