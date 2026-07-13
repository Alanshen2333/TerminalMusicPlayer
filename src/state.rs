//! 应用全局状态。
//!
//! [`AppState`] 集中保存 TUI 的所有可变状态：当前模式、焦点、曲库、播放队列、
//! 播放进度、搜索缓冲区等。它还负责维护曲库和队列的搜索索引。

use crate::config::Config;
use crate::library::Track;
use crate::search::SearchIndex;
use std::time::{Duration, Instant};

/// 用户当前处于哪种交互模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// 正常导航模式。
    Normal,
    /// 正在输入 `:` 命令。
    Command,
    /// 正在输入 `/` 搜索。
    Search,
}

/// 当前界面焦点所在的区域。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// 左侧曲库列表。
    Library,
    /// 右侧播放队列列表。
    Queue,
    /// 右侧“正在播放”详情区。
    NowPlaying,
}

/// 播放状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Stopped,
    Playing,
    Paused,
}

/// 应用状态容器。
pub struct AppState {
    /// 当前交互模式。
    pub mode: Mode,
    /// 当前界面焦点。
    pub focus: Focus,
    /// 曲库曲目列表。
    pub library: Vec<Track>,
    /// 播放队列。
    pub queue: crate::queue::Queue,
    /// 当前播放状态。
    pub playback: PlaybackState,
    /// 当前曲目已播放到的位置。
    pub position: Duration,
    /// 当前音量，范围 `[0.0, 1.0]`。
    pub volume: f32,
    /// 底部需要向用户展示的消息。
    pub message: Option<String>,
    /// 曲库列表中当前选中的下标。
    pub library_selected: usize,
    /// 队列列表中当前选中的下标。
    pub queue_selected: usize,
    /// 命令模式输入缓冲区。
    pub command_buffer: String,
    /// 命令缓冲区光标位置（按字符计）。
    pub command_cursor: usize,
    /// 用户配置，退出时会持久化。
    pub config: Config,
    /// 是否请求退出主循环。
    pub quit: bool,
    /// 搜索模式输入缓冲区。
    pub search_buffer: String,
    /// 搜索缓冲区光标位置。
    pub search_cursor: usize,
    /// 当前搜索命中的结果下标。
    pub search_results: Vec<usize>,
    /// 搜索结果中当前选中的下标。
    pub search_selected: usize,
    /// 曲库搜索索引。
    pub library_index: SearchIndex,
    /// 队列搜索索引。
    pub queue_index: SearchIndex,
    /// 待执行的搜索过滤任务（用于防抖）。
    pub search_pending: Option<Instant>,
}

impl AppState {
    /// 用给定配置创建初始状态。
    pub fn new(config: Config) -> Self {
        Self {
            mode: Mode::Normal,
            focus: Focus::Library,
            library: Vec::new(),
            queue: crate::queue::Queue::new(),
            playback: PlaybackState::Stopped,
            position: Duration::ZERO,
            volume: config.volume,
            message: None,
            library_selected: 0,
            queue_selected: 0,
            command_buffer: String::new(),
            command_cursor: 0,
            config,
            quit: false,
            search_buffer: String::new(),
            search_cursor: 0,
            search_results: Vec::new(),
            search_selected: 0,
            library_index: SearchIndex::empty(),
            queue_index: SearchIndex::empty(),
            search_pending: None,
        }
    }

    /// 返回当前播放的曲目。
    pub fn current_track(&self) -> Option<&Track> {
        self.queue.current_track()
    }

    /// 设置底部状态消息。
    pub fn set_message(&mut self, msg: impl Into<String>) {
        self.message = Some(msg.into());
    }

    /// 清除底部状态消息。
    pub fn clear_message(&mut self) {
        self.message = None;
    }

    /// 根据当前焦点返回对应的搜索索引。
    pub fn current_index(&self) -> &SearchIndex {
        match self.focus {
            Focus::Queue => &self.queue_index,
            _ => &self.library_index,
        }
    }

    /// 重建曲库搜索索引。
    pub fn rebuild_library_index(&mut self) {
        self.library_index = SearchIndex::build(&self.library);
    }

    /// 重建队列搜索索引。
    pub fn rebuild_queue_index(&mut self) {
        self.queue_index = SearchIndex::build(&self.queue.tracks);
    }

    /// 同时重建曲库和队列索引。
    pub fn rebuild_indices(&mut self) {
        self.rebuild_library_index();
        self.rebuild_queue_index();
    }

    /// 根据当前搜索缓冲区和焦点索引重新过滤搜索结果。
    pub fn refilter(&mut self) {
        self.search_results = self.current_index().search(&self.search_buffer);
        // 保证选中下标不越界。
        self.search_selected = self
            .search_selected
            .min(self.search_results.len().saturating_sub(1));
    }

    /// 进入搜索模式，默认在曲库中搜索。
    pub fn enter_search(&mut self) {
        self.mode = Mode::Search;
        // 如果在“正在播放”区进入搜索，先把焦点切到曲库。
        if self.focus == Focus::NowPlaying {
            self.focus = Focus::Library;
        }
        self.search_buffer.clear();
        self.search_cursor = 0;
        self.search_pending = None;
        self.refilter();
    }

    /// 退出搜索模式并重置相关状态。
    pub fn exit_search(&mut self) {
        self.mode = Mode::Normal;
        self.search_buffer.clear();
        self.search_cursor = 0;
        self.search_results.clear();
        self.search_selected = 0;
        self.search_pending = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{Source, Track};
    use std::path::PathBuf;

    fn track(title: &str) -> Track {
        Track {
            source: Source::LocalFile(PathBuf::from("/tmp/song.flc")),
            title: Some(title.to_string()),
            artist: None,
            album: None,
            duration: None,
        }
    }

    #[test]
    fn enter_search_sets_mode_and_refilters() {
        let config = Config::default();
        let mut state = AppState::new(config);
        state.library.push(track("晴天"));
        state.library.push(track("阴天"));
        state.rebuild_library_index();

        state.enter_search();
        assert_eq!(state.mode, Mode::Search);
        assert_eq!(state.search_results, vec![0, 1]);
    }

    #[test]
    fn refilter_filters_by_query() {
        let config = Config::default();
        let mut state = AppState::new(config);
        state.library.push(track("晴天"));
        state.library.push(track("阴天"));
        state.rebuild_library_index();
        state.enter_search();

        state.search_buffer = "qing".to_string();
        state.refilter();
        assert_eq!(state.search_results, vec![0]);
    }

    #[test]
    fn exit_search_resets_state() {
        let config = Config::default();
        let mut state = AppState::new(config);
        state.library.push(track("晴天"));
        state.rebuild_library_index();
        state.enter_search();
        state.search_buffer = "qing".to_string();
        state.refilter();

        state.exit_search();
        assert_eq!(state.mode, Mode::Normal);
        assert!(state.search_buffer.is_empty());
        assert!(state.search_results.is_empty());
        assert_eq!(state.search_selected, 0);
    }

    #[test]
    fn enter_search_from_now_playing_switches_to_library() {
        let config = Config::default();
        let mut state = AppState::new(config);
        state.focus = Focus::NowPlaying;
        state.enter_search();
        assert_eq!(state.focus, Focus::Library);
        assert_eq!(state.mode, Mode::Search);
    }
}
