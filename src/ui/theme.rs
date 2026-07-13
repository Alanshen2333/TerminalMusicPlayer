//! 主题配色。
//!
//! [`Theme`] 保存 TUI 使用的颜色常量，并提供几种常用样式组合。

use ratatui::style::{Color, Modifier, Style};

/// 界面主题。
#[allow(dead_code)]
pub struct Theme {
    /// 背景色。
    pub background: Color,
    /// 前景色。
    pub foreground: Color,
    /// 强调色。
    pub accent: Color,
    /// 普通边框色。
    pub border: Color,
    /// 聚焦边框色。
    pub border_focused: Color,
    /// 高亮背景色。
    pub highlight: Color,
    /// 错误信息色。
    pub error: Color,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            background: Color::Black,
            foreground: Color::White,
            accent: Color::Cyan,
            border: Color::DarkGray,
            border_focused: Color::Cyan,
            highlight: Color::Blue,
            error: Color::Red,
        }
    }
}

impl Theme {
    /// 根据是否聚焦返回对应的边框样式。
    pub fn border_style(&self, focused: bool) -> Style {
        Style::default().fg(if focused {
            self.border_focused
        } else {
            self.border
        })
    }

    /// 列表高亮项样式。
    pub fn highlight_style(&self) -> Style {
        Style::default()
            .bg(self.highlight)
            .fg(self.foreground)
            .add_modifier(Modifier::BOLD)
    }

    /// 强调文本样式。
    pub fn accent_style(&self) -> Style {
        Style::default().fg(self.accent)
    }

    /// 错误文本样式。
    #[allow(dead_code)]
    pub fn error_style(&self) -> Style {
        Style::default().fg(self.error)
    }
}
