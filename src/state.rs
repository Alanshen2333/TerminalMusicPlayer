use crate::config::Config;
use crate::library::Track;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Command,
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
}
