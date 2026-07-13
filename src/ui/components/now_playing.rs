//! 右侧“正在播放”组件。
//!
//! 显示当前曲目的标题、艺术家、专辑、文件路径、播放进度条以及播放状态。

use crate::state::{AppState, Focus, PlaybackState};
use crate::ui::theme::Theme;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, Paragraph, Wrap},
};

/// 右侧“正在播放”详情面板。
pub struct NowPlaying;

/// 计算右侧区域内部的三块布局：曲目信息、进度条、状态行。
fn layout_inner(area: Rect) -> std::rc::Rc<[Rect]> {
    let block = Block::default().borders(Borders::ALL);
    let inner = block.inner(area);
    Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(6),
            Constraint::Length(3),
            Constraint::Length(1),
        ])
        .split(inner)
}

impl NowPlaying {
    /// 返回进度条所在的矩形区域，供鼠标点击定位使用。
    pub fn progress_rect(area: Rect) -> Rect {
        layout_inner(area)[1]
    }

    /// 渲染“正在播放”面板。
    pub fn render(&self, frame: &mut Frame, area: Rect, state: &AppState) {
        let focused = state.focus == Focus::NowPlaying;
        let block = Block::default()
            .title("Now Playing")
            .borders(Borders::ALL)
            .border_style(Theme::default().border_style(focused));

        frame.render_widget(block, area);

        let track = state.current_track();

        // 构建曲目信息文本行。
        let text = match track {
            Some(t) => {
                let mut lines = vec![
                    Line::from(Span::styled(
                        t.title
                            .clone()
                            .unwrap_or_else(|| "Unknown Title".to_string()),
                        Style::default().add_modifier(Modifier::BOLD),
                    )),
                    Line::from(t.artist.clone().unwrap_or_default()),
                    Line::from(t.album.clone().unwrap_or_default()),
                    Line::from(""),
                ];
                if let Some(path) = t.file_path() {
                    lines.push(Line::from(Span::styled(
                        format!("{}", path.display()),
                        Style::default().fg(Theme::default().border),
                    )));
                }
                lines
            }
            None => {
                vec![Line::from(Span::styled(
                    "No track playing",
                    Style::default().fg(Theme::default().border),
                ))]
            }
        };

        let chunks = layout_inner(area);

        let info = Paragraph::new(text).wrap(Wrap { trim: true });
        frame.render_widget(info, chunks[0]);

        // 计算进度条比例和标签。
        let (ratio, label) = if let Some(track) = track {
            let total = track.duration.unwrap_or_default();
            let ratio = if total.as_secs() > 0 {
                state.position.as_secs_f64() / total.as_secs_f64()
            } else {
                0.0
            };
            let label = format!(
                "{:02}:{:02} / {:02}:{:02}",
                state.position.as_secs() / 60,
                state.position.as_secs() % 60,
                total.as_secs() / 60,
                total.as_secs() % 60
            );
            (ratio, label)
        } else {
            (0.0, "--:-- / --:--".to_string())
        };

        let gauge = Gauge::default()
            .gauge_style(Theme::default().accent_style())
            .ratio(ratio.clamp(0.0, 1.0))
            .label(label)
            .block(Block::default().borders(Borders::NONE));
        frame.render_widget(gauge, chunks[1]);

        // 状态行：播放状态、音量、循环、随机。
        let status_text = format!(
            "{} | Volume: {:.0}% | Repeat: {:?} | Shuffle: {}",
            playback_icon(state.playback),
            state.volume * 100.0,
            state.queue.repeat,
            if state.queue.shuffle { "on" } else { "off" }
        );
        let status = Paragraph::new(Line::from(Span::styled(
            status_text,
            Theme::default().accent_style(),
        )))
        .alignment(Alignment::Center);
        frame.render_widget(status, chunks[2]);
    }
}

/// 将播放状态转换为文本标签。
fn playback_icon(state: PlaybackState) -> &'static str {
    match state {
        PlaybackState::Playing => "Playing",
        PlaybackState::Paused => "Paused",
        PlaybackState::Stopped => "Stopped",
    }
}
