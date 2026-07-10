use crate::config::Config;
use crate::library::Track;
use crate::search::SearchIndex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Command,
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Library,
    Queue,
    NowPlaying,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Stopped,
    Playing,
    Paused,
}

pub struct AppState {
    pub mode: Mode,
    pub focus: Focus,
    pub library: Vec<Track>,
    pub queue: crate::queue::Queue,
    pub playback: PlaybackState,
    pub position: Duration,
    pub volume: f32,
    pub message: Option<String>,
    pub library_selected: usize,
    pub queue_selected: usize,
    pub command_buffer: String,
    pub command_cursor: usize,
    pub config: Config,
    pub quit: bool,
    pub search_buffer: String,
    pub search_cursor: usize,
    pub search_results: Vec<usize>,
    pub search_selected: usize,
    pub library_index: SearchIndex,
    pub queue_index: SearchIndex,
    pub search_pending: Option<Instant>,
}

impl AppState {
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

    pub fn current_track(&self) -> Option<&Track> {
        self.queue.current_track()
    }

    pub fn set_message(&mut self, msg: impl Into<String>) {
        self.message = Some(msg.into());
    }

    pub fn clear_message(&mut self) {
        self.message = None;
    }

    pub fn current_index(&self) -> &SearchIndex {
        match self.focus {
            Focus::Queue => &self.queue_index,
            _ => &self.library_index,
        }
    }

    pub fn rebuild_library_index(&mut self) {
        self.library_index = SearchIndex::build(&self.library);
    }

    pub fn rebuild_queue_index(&mut self) {
        self.queue_index = SearchIndex::build(&self.queue.tracks);
    }

    pub fn rebuild_indices(&mut self) {
        self.rebuild_library_index();
        self.rebuild_queue_index();
    }

    pub fn refilter(&mut self) {
        self.search_results = self.current_index().search(&self.search_buffer);
        self.search_selected = self
            .search_selected
            .min(self.search_results.len().saturating_sub(1));
    }

    pub fn enter_search(&mut self) {
        self.mode = Mode::Search;
        if self.focus == Focus::NowPlaying {
            self.focus = Focus::Library;
        }
        self.search_buffer.clear();
        self.search_cursor = 0;
        self.search_pending = None;
        self.refilter();
    }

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
