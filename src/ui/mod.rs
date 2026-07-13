//! TUI 渲染入口。
//!
//! 根据当前焦点和模式，把界面拆分为左侧列表、右侧“正在播放”详情、
//! 以及底部命令栏或状态栏，然后分别交给对应组件渲染。

use crate::state::{AppState, Focus, Mode};
use crate::ui::components::{
    command_bar::CommandBar, list_pane::ListPane, now_playing::NowPlaying, status_bar::StatusBar,
};
use crate::ui::layout::ScreenLayout;
use ratatui::Frame;

pub mod components;
pub mod layout;
pub mod theme;

/// 渲染一帧主界面。
pub fn render(frame: &mut Frame, state: &AppState) {
    let layout = ScreenLayout::from_frame(frame);

    // 左侧始终显示 Library 或 Queue 二者之一。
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

    // 右侧显示“正在播放”详情与进度条。
    let now_playing = NowPlaying;
    now_playing.render(frame, layout.right, state);

    // 命令模式/搜索模式下渲染命令栏，否则渲染状态栏。
    if state.mode == Mode::Command || state.mode == Mode::Search {
        let command_bar = CommandBar;
        command_bar.render(frame, layout.command, state);
    } else {
        let status_bar = StatusBar;
        status_bar.render(frame, layout.status, state);
    }
}
