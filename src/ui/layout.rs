//! 界面布局计算。
//!
//! [`ScreenLayout`] 把终端区域划分为左侧列表、右侧详情、底部状态/命令栏，
//! 并暴露进度条区域用于鼠标点击定位。

use crate::ui::components::now_playing::NowPlaying;
use ratatui::layout::{Constraint, Direction, Layout, Rect};

/// 一帧画面的区域划分。
#[allow(dead_code)]
pub struct ScreenLayout {
    /// 左侧列表区域（曲库或队列）。
    pub left: Rect,
    /// 右侧“正在播放”区域。
    pub right: Rect,
    /// 底部状态栏区域。
    pub status: Rect,
    /// 底部命令栏区域（与状态栏重合，但在命令模式下使用）。
    pub command: Rect,
    /// 进度条区域，用于鼠标拖拽跳转。
    pub progress: Rect,
}

impl ScreenLayout {
    /// 根据整个终端区域计算布局。
    pub fn from_frame(frame: &ratatui::Frame) -> Self {
        // 先切成上下两块：主内容区 + 底部一行。
        let main_chunks = Layout::default()
            .direction(Direction::Vertical)
            .margin(0)
            .constraints([Constraint::Min(3), Constraint::Length(1)])
            .split(frame.area());

        let top = main_chunks[0];
        let bottom = main_chunks[1];

        // 主内容区再按 40:60 切成左右两列。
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

/// 判断某个坐标是否落在指定矩形内。
pub fn contains(rect: Rect, col: u16, row: u16) -> bool {
    rect.x <= col && col < rect.x + rect.width && rect.y <= row && row < rect.y + rect.height
}
