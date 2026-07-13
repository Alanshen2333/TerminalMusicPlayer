//! 应用事件循环与状态更新。
//!
//! [`App`] 结构体持有共享的 [`AppState`]、音频后端 [`AudioBackend`] 与事件读取器
//! [`EventReader`]。它的主要职责是驱动 TUI 主循环：渲染每一帧、读取输入事件并
//! 分派给对应的处理函数。

use crate::commands;
use crate::config::Config;
use crate::events::{AppEvent, EventReader};
use crate::library::{Track, scan_directories};
use crate::player::{AudioBackend, PlayerCommand, PlayerEvent};
use crate::state::{AppState, Focus, Mode, PlaybackState};
use crate::ui;
use crate::ui::layout::{ScreenLayout, contains};
use anyhow::Result;
use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::Rect;
use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// 定时 tick 间隔，用于轮询音频后端的位置/结束事件。
const TICK_RATE: Duration = Duration::from_millis(250);

/// 主应用控制器。
pub struct App {
    state: AppState,
    backend: Box<dyn AudioBackend>,
    event_reader: EventReader,
    /// 上一帧缓存的界面布局，用于鼠标点击命中测试。
    layout: Option<ScreenLayout>,
    /// 配置文件路径，退出保存设置时使用。
    config_path: Option<PathBuf>,
    /// 用户是否正在拖拽进度条。
    dragging_progress: bool,
}

impl App {
    /// 构建新的应用实例。
    ///
    /// - 从配置目录和命令行传入的路径加载音乐。
    /// - 若启用 `restore_session`，则恢复上一次的会话队列。
    /// - 按显示标题字母顺序排序曲库。
    pub fn new(
        config: Config,
        config_path: Option<PathBuf>,
        paths: Vec<PathBuf>,
        backend: Box<dyn AudioBackend>,
    ) -> Result<Self> {
        let mut state = AppState::new(config.clone());

        // 先加载用户配置的曲库目录。
        let mut library = scan_directories(&config.music_dirs);

        // 再处理命令行传入的文件/目录/播单。
        for path in &paths {
            if path.is_dir() {
                library.extend(scan_directories(std::slice::from_ref(path)));
            } else if let Ok(playlist) = crate::library::load_playlist(path.clone()) {
                state.queue.add_tracks(playlist.tracks);
            } else if let Ok(track) = crate::library::read_metadata(path) {
                library.push(track);
            }
        }

        library.sort_by_key(|a| a.display_title().to_lowercase());
        state.library = library;

        // 若启用会话恢复且存在会话文件，则恢复上次队列。
        if config.restore_session
            && let Some(data_dir) = dirs::data_dir()
        {
            let session_path = data_dir.join("terminal-music-player").join("session.toml");
            if let Ok(playlist) = crate::library::load_playlist(session_path) {
                state.queue.add_tracks(playlist.tracks);
            }
        }

        state.rebuild_indices();

        backend.set_volume(state.volume);

        let event_reader = EventReader::new(TICK_RATE);

        Ok(Self {
            state,
            backend,
            event_reader,
            layout: None,
            config_path,
            dragging_progress: false,
        })
    }

    /// 运行 TUI 主循环，直到用户退出。
    pub fn run(&mut self, terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> Result<()> {
        while !self.state.quit {
            terminal.draw(|frame| {
                ui::render(frame, &self.state);
                self.layout = Some(ScreenLayout::from_frame(frame));
            })?;

            // 有挂起的搜索防抖时使用更短的超时，否则用默认 tick。
            let timeout = self.search_timeout().unwrap_or(TICK_RATE);
            match self.event_reader.next_with_timeout(timeout)? {
                Some(event) => {
                    self.update(event);
                    self.apply_pending_search();
                }
                None => {
                    self.apply_pending_search();
                }
            }
        }

        self.backend.send(PlayerCommand::Shutdown);
        self.save_session()?;
        Ok(())
    }

    /// 将事件分派给对应的处理函数。
    fn update(&mut self, event: AppEvent) {
        match event {
            AppEvent::Tick => {
                // 只在播放时轮询播放位置，避免无效开销。
                if self.state.playback == PlaybackState::Playing {
                    self.backend.send(PlayerCommand::GetPosition);
                }
                // 处理音频后端发来的所有事件。
                while let Ok(event) = self.backend.events().try_recv() {
                    self.handle_player_event(event);
                }
            }
            AppEvent::Input(event) => self.handle_input(event),
        }
    }

    /// 响应音频后端工作线程发出的事件。
    fn handle_player_event(&mut self, event: PlayerEvent) {
        match event {
            PlayerEvent::Started(track) => {
                self.state.playback = PlaybackState::Playing;
                self.state.position = Duration::ZERO;
                self.state
                    .set_message(format!("Playing: {}", track.display_title()));
            }
            PlayerEvent::Paused => {
                self.state.playback = PlaybackState::Paused;
            }
            PlayerEvent::Resumed => {
                self.state.playback = PlaybackState::Playing;
            }
            PlayerEvent::Stopped => {
                self.state.playback = PlaybackState::Stopped;
                self.state.position = Duration::ZERO;
            }
            PlayerEvent::Finished => {
                // 一首歌放完自动切下一首。
                self.next_track();
            }
            PlayerEvent::Position(pos) => {
                if self.state.playback == PlaybackState::Playing {
                    self.state.position = pos;
                }
            }
            PlayerEvent::Error(msg) => {
                self.state.set_message(format!("Error: {}", msg));
            }
        }
    }

    /// 将 crossterm 输入事件分派给键盘或鼠标处理。
    fn handle_input(&mut self, event: Event) {
        match event {
            Event::Key(key) => {
                if key.kind == KeyEventKind::Press {
                    self.handle_key(key.code, key.modifiers);
                }
            }
            Event::Mouse(mouse) => {
                self.handle_mouse(mouse.kind, mouse.column, mouse.row);
            }
            Event::Resize(_, _) => {}
            _ => {}
        }
    }

    /// 处理普通模式下的按键。
    fn handle_key(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        if self.state.mode == Mode::Command {
            self.handle_command_key(code, modifiers);
            return;
        }

        if self.state.mode == Mode::Search {
            self.handle_search_key(code, modifiers);
            return;
        }

        match code {
            KeyCode::Char('q') => self.state.quit = true,
            KeyCode::Char(':') => {
                // 进入命令模式并清空缓冲区。
                self.state.mode = Mode::Command;
                self.state.command_buffer.clear();
                self.state.command_cursor = 0;
            }
            KeyCode::Char('/') => {
                self.state.enter_search();
            }
            KeyCode::Char(' ') => self.toggle_playback(),
            KeyCode::Enter => self.play_selected(),
            KeyCode::Char('n') => self.next_track(),
            KeyCode::Char('p') => self.prev_track(),
            KeyCode::Char('+') | KeyCode::Char('=') => self.adjust_volume(0.05),
            KeyCode::Char('-') => self.adjust_volume(-0.05),
            KeyCode::Char('j') | KeyCode::Down => self.move_selection(1),
            KeyCode::Char('k') | KeyCode::Up => self.move_selection(-1),
            KeyCode::Char('h') | KeyCode::Left => self.focus_prev(),
            KeyCode::Char('l') | KeyCode::Right => self.focus_next(),
            KeyCode::Char('a') => self.add_selected_to_queue(),
            KeyCode::Char('s') => {
                // 切换随机播放并同步到配置。
                self.state.queue.shuffle = !self.state.queue.shuffle;
                self.state.config.shuffle = self.state.queue.shuffle;
            }
            KeyCode::Char('r') => {
                // 循环切换重复模式并同步到配置。
                self.state.queue.repeat = match self.state.queue.repeat {
                    crate::config::RepeatMode::Off => crate::config::RepeatMode::All,
                    crate::config::RepeatMode::All => crate::config::RepeatMode::One,
                    crate::config::RepeatMode::One => crate::config::RepeatMode::Off,
                };
                self.state.config.repeat = self.state.queue.repeat;
            }
            KeyCode::Esc => self.state.clear_message(),
            _ => {}
        }

        let _ = modifiers;
    }

    /// 处理命令模式下的按键。
    fn handle_command_key(&mut self, code: KeyCode, _modifiers: KeyModifiers) {
        match code {
            KeyCode::Enter => {
                let input = self.state.command_buffer.clone();
                self.state.mode = Mode::Normal;
                self.state.command_buffer.clear();
                self.execute_command(&input);
            }
            KeyCode::Esc => {
                self.state.mode = Mode::Normal;
                self.state.command_buffer.clear();
            }
            KeyCode::Char(c) => {
                self.state.command_buffer.push(c);
                self.state.command_cursor = self.state.command_buffer.len();
            }
            KeyCode::Backspace => {
                self.state.command_buffer.pop();
                self.state.command_cursor = self.state.command_buffer.len();
            }
            _ => {}
        }
    }

    /// 处理搜索模式下的按键。
    fn handle_search_key(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        match code {
            KeyCode::Enter => {
                self.play_selected();
                self.state.exit_search();
            }
            KeyCode::Esc => {
                self.state.exit_search();
            }
            KeyCode::Char('j') | KeyCode::Down => self.move_search_selection(1),
            KeyCode::Char('k') | KeyCode::Up => self.move_search_selection(-1),
            KeyCode::Char('h') | KeyCode::Left => {
                // 切换焦点后需要重新过滤，因为不同焦点对应不同索引。
                self.focus_prev();
                self.state.refilter();
            }
            KeyCode::Char('l') | KeyCode::Right => {
                self.focus_next();
                self.state.refilter();
            }
            KeyCode::Char('u') if modifiers == KeyModifiers::CONTROL => {
                // Ctrl+U 清空搜索缓冲区。
                self.state.search_buffer.clear();
                self.state.search_cursor = 0;
                self.mark_search_pending();
            }
            KeyCode::Char(c) => {
                self.state.search_buffer.push(c);
                self.state.search_cursor = self.state.search_buffer.len();
                self.mark_search_pending();
            }
            KeyCode::Backspace => {
                self.state.search_buffer.pop();
                self.state.search_cursor = self.state.search_buffer.len();
                self.mark_search_pending();
            }
            _ => {}
        }
    }

    /// 解析并执行输入的命令，将结果或错误显示为消息。
    fn execute_command(&mut self, input: &str) {
        match commands::parse(input) {
            Ok(cmd) => match commands::execute(cmd, &mut self.state, self.backend.as_ref()) {
                Ok(msg) => self.state.set_message(msg),
                Err(err) => self.state.set_message(format!("Error: {}", err)),
            },
            Err(e) => self.state.set_message(format!("Parse error: {}", e)),
        }
    }

    /// 处理鼠标点击、拖拽与滚动。
    fn handle_mouse(&mut self, kind: MouseEventKind, col: u16, row: u16) {
        let layout = match &self.layout {
            Some(l) => l,
            None => return,
        };

        match kind {
            MouseEventKind::Down(_) => {
                if contains(layout.progress, col, row) {
                    // 点击进度条：开始拖拽并立即跳转。
                    self.dragging_progress = true;
                    self.seek_to_click(col, layout.progress);
                } else if contains(layout.left, col, row) {
                    // 点击左侧列表：根据当前模式选中对应项。
                    let index = (row.saturating_sub(layout.left.y + 1)) as usize;
                    if self.state.mode == Mode::Search {
                        if index < self.state.search_results.len() {
                            self.state.search_selected = index;
                        }
                    } else if self.state.focus == Focus::Queue {
                        if index < self.state.queue.tracks.len() {
                            self.state.queue_selected = index;
                        }
                    } else {
                        self.state.focus = Focus::Library;
                        if index < self.state.library.len() {
                            self.state.library_selected = index;
                        }
                    }
                } else if contains(layout.right, col, row) {
                    self.state.focus = Focus::NowPlaying;
                }
            }
            MouseEventKind::Drag(_) => {
                // 拖拽进度条时实时跳转。
                if self.dragging_progress {
                    self.seek_to_click(col, layout.progress);
                }
            }
            MouseEventKind::Up(_) => {
                self.dragging_progress = false;
            }
            MouseEventKind::ScrollUp => self.move_selection(-3),
            MouseEventKind::ScrollDown => self.move_selection(3),
            _ => {}
        }
    }

    /// 在当前焦点列表中移动选中项。
    fn move_selection(&mut self, delta: i32) {
        if self.state.mode == Mode::Search {
            self.move_search_selection(delta);
            return;
        }

        match self.state.focus {
            Focus::Library => {
                let len = self.state.library.len();
                if len == 0 {
                    return;
                }
                let new = self.state.library_selected as i32 + delta;
                self.state.library_selected = new.clamp(0, len as i32 - 1) as usize;
            }
            Focus::Queue => {
                let len = self.state.queue.tracks.len();
                if len == 0 {
                    return;
                }
                let new = self.state.queue_selected as i32 + delta;
                self.state.queue_selected = new.clamp(0, len as i32 - 1) as usize;
            }
            _ => {}
        }
    }

    /// 焦点前进：Library -> NowPlaying -> Queue。
    fn focus_next(&mut self) {
        self.state.focus = match self.state.focus {
            Focus::Library => Focus::NowPlaying,
            Focus::NowPlaying => Focus::Queue,
            Focus::Queue => Focus::Library,
        };
    }

    /// 焦点后退：Library -> Queue -> NowPlaying。
    fn focus_prev(&mut self) {
        self.state.focus = match self.state.focus {
            Focus::Library => Focus::Queue,
            Focus::Queue => Focus::NowPlaying,
            Focus::NowPlaying => Focus::Library,
        };
    }

    /// 播放当前焦点/模式下选中的曲目。
    ///
    /// - 曲库/队列的普通选择直接取选中项。
    /// - 搜索模式下通过 `search_results` 映射到真实下标。
    /// - “正在播放”区重新播放当前曲目。
    ///
    /// 从曲库播放时，会先把曲目加入队列（若不存在）并设为当前曲目。
    fn play_selected(&mut self) {
        let track = match self.state.focus {
            Focus::Library => {
                let index = if self.state.mode == Mode::Search {
                    self.state
                        .search_results
                        .get(self.state.search_selected)
                        .copied()
                } else {
                    Some(self.state.library_selected)
                };
                index.and_then(|i| self.state.library.get(i)).cloned()
            }
            Focus::Queue => {
                let index = if self.state.mode == Mode::Search {
                    self.state
                        .search_results
                        .get(self.state.search_selected)
                        .copied()
                } else {
                    Some(self.state.queue_selected)
                };
                index.and_then(|i| self.state.queue.play_index(i)).cloned()
            }
            Focus::NowPlaying => self.state.queue.current_track().cloned(),
        };

        if let Some(track) = track {
            if self.state.focus == Focus::Library {
                // 若曲库曲目尚未加入队列，则先加入。
                let added = !self
                    .state
                    .queue
                    .tracks
                    .iter()
                    .any(|t| same_track(t, &track));
                if added {
                    self.state.queue.add(track.clone());
                    self.state.rebuild_queue_index();
                }
                // 把队列当前曲目指向该曲。
                if let Some(idx) = self
                    .state
                    .queue
                    .tracks
                    .iter()
                    .position(|t| same_track(t, &track))
                {
                    self.state.queue.current_index = Some(idx);
                }
            }
            self.backend.send(PlayerCommand::Load(track.clone()));
            self.backend.send(PlayerCommand::Play);
            self.state.position = Duration::ZERO;
            self.state
                .set_message(format!("Loading: {}", track.display_title()));
        }
    }

    /// 将当前选中的曲库曲目加入队列（若尚未存在）。
    fn add_selected_to_queue(&mut self) {
        let index = if self.state.mode == Mode::Search {
            self.state
                .search_results
                .get(self.state.search_selected)
                .copied()
        } else {
            Some(self.state.library_selected)
        };
        if let Some(track) = index.and_then(|i| self.state.library.get(i)).cloned()
            && !self
                .state
                .queue
                .tracks
                .iter()
                .any(|t| same_track(t, &track))
        {
            self.state.queue.add(track.clone());
            self.state.rebuild_queue_index();
            self.state
                .set_message(format!("Added: {}", track.display_title()));
        }
    }

    /// 根据当前播放状态切换播放/暂停/继续。
    fn toggle_playback(&mut self) {
        match self.state.playback {
            PlaybackState::Playing => {
                self.backend.send(PlayerCommand::Pause);
            }
            PlaybackState::Paused => {
                self.backend.send(PlayerCommand::Resume);
            }
            PlaybackState::Stopped => {
                self.play_selected();
            }
        }
    }

    /// 切换到队列中的下一首。
    fn next_track(&mut self) {
        if let Some(track) = self.state.queue.next() {
            let track = track.clone();
            self.backend.send(PlayerCommand::Load(track.clone()));
            self.backend.send(PlayerCommand::Play);
            self.state.position = Duration::ZERO;
            self.state
                .set_message(format!("Loading: {}", track.display_title()));
        } else {
            self.state.playback = PlaybackState::Stopped;
            self.state.set_message("End of queue".to_string());
        }
    }

    /// 切换到队列中的上一首。
    fn prev_track(&mut self) {
        if let Some(track) = self.state.queue.prev() {
            let track = track.clone();
            self.backend.send(PlayerCommand::Load(track.clone()));
            self.backend.send(PlayerCommand::Play);
            self.state.position = Duration::ZERO;
            self.state
                .set_message(format!("Loading: {}", track.display_title()));
        }
    }

    /// 按相对增量调整音量，并持久化到配置。
    fn adjust_volume(&mut self, delta: f32) {
        let new = (self.state.volume + delta).clamp(0.0, 1.0);
        self.state.volume = new;
        self.backend.set_volume(new);
        self.state.config.volume = new;
    }

    /// 在搜索结果中移动选中项。
    fn move_search_selection(&mut self, delta: i32) {
        let len = self.state.search_results.len();
        if len == 0 {
            return;
        }
        let new = self.state.search_selected as i32 + delta;
        self.state.search_selected = new.clamp(0, len as i32 - 1) as usize;
    }

    /// 返回待处理搜索防抖的剩余时间。
    fn search_timeout(&self) -> Option<Duration> {
        self.state.search_pending.map(|pending| {
            let now = Instant::now();
            if pending <= now {
                Duration::ZERO
            } else {
                pending - now
            }
        })
    }

    /// 标记搜索为待处理；曲库较大时使用短防抖避免卡顿。
    fn mark_search_pending(&mut self) {
        const DEBOUNCE: Duration = Duration::from_millis(75);
        let threshold = 5_000;
        let needs_debounce =
            self.state.library.len() > threshold || self.state.queue.tracks.len() > threshold;
        let delay = if needs_debounce {
            DEBOUNCE
        } else {
            Duration::ZERO
        };
        self.state.search_pending = Some(Instant::now() + delay);
    }

    /// 若防抖时间已到，则应用挂起的搜索过滤。
    fn apply_pending_search(&mut self) {
        if let Some(pending) = self.state.search_pending
            && pending <= Instant::now()
        {
            self.state.refilter();
            self.state.search_pending = None;
        }
    }

    /// 根据进度条上的点击位置跳转。
    fn seek_to_click(&mut self, col: u16, rect: Rect) {
        // 最右侧可见列对应 100%，所以分母用 width - 1。
        let denom = rect.width.saturating_sub(1).max(1) as f32;
        let ratio = (col.saturating_sub(rect.x) as f32 / denom).clamp(0.0, 1.0);
        if let Some(track) = self.state.current_track() {
            if let Some(duration) = track.duration {
                let target = Duration::from_secs_f64(duration.as_secs_f64() * f64::from(ratio));
                self.state.position = target;
                self.backend.send(PlayerCommand::Seek(target));
            } else {
                self.state
                    .set_message("Cannot seek: unknown duration".to_string());
            }
        }
    }

    /// 将当前队列保存为会话播单，并保存配置。
    fn save_session(&self) -> Result<()> {
        if !self.state.config.restore_session {
            return Ok(());
        }
        let data_dir = dirs::data_dir()
            .map(|d| d.join("terminal-music-player"))
            .ok_or_else(|| anyhow::anyhow!("could not determine data directory"))?;
        std::fs::create_dir_all(&data_dir)?;

        let session = crate::library::Playlist {
            name: "session".to_string(),
            tracks: self.state.queue.tracks.clone(),
        };
        let contents = toml::to_string_pretty(&session)?;
        std::fs::write(data_dir.join("session.toml"), contents)?;

        self.state.config.save(self.config_path.as_deref())?;
        Ok(())
    }
}

/// 通过本地文件路径判断两首曲目是否相同。
fn same_track(a: &Track, b: &Track) -> bool {
    match (&a.source, &b.source) {
        (crate::library::Source::LocalFile(p1), crate::library::Source::LocalFile(p2)) => p1 == p2,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{Source, Track};
    use std::path::PathBuf;

    fn app_with_track(duration: Option<Duration>) -> App {
        let config = Config::default();
        let mut state = AppState::new(config);
        state.queue.add(Track {
            source: Source::LocalFile(PathBuf::from("/tmp/song.flac")),
            title: Some("Song".to_string()),
            artist: None,
            album: None,
            duration,
        });
        state.queue.play_index(0);
        App {
            state,
            backend: Box::new(crate::player::null::NullBackend::new()),
            event_reader: EventReader::new(Duration::from_millis(250)),
            layout: None,
            config_path: None,
            dragging_progress: false,
        }
    }

    #[test]
    fn seek_to_click_left_edge() {
        let mut app = app_with_track(Some(Duration::from_secs(100)));
        app.seek_to_click(0, Rect::new(0, 0, 100, 1));
        assert_eq!(app.state.position, Duration::ZERO);
    }

    #[test]
    fn seek_to_click_right_edge() {
        let mut app = app_with_track(Some(Duration::from_secs(100)));
        app.seek_to_click(99, Rect::new(0, 0, 100, 1));
        assert_eq!(app.state.position, Duration::from_secs(100));
    }

    #[test]
    fn seek_to_click_middle() {
        let mut app = app_with_track(Some(Duration::from_secs(100)));
        app.seek_to_click(50, Rect::new(0, 0, 101, 1));
        assert_eq!(app.state.position, Duration::from_secs(50));
    }

    #[test]
    fn seek_to_click_out_of_bounds_clamps() {
        let mut app = app_with_track(Some(Duration::from_secs(100)));
        app.state.position = Duration::from_secs(10);
        app.seek_to_click(200, Rect::new(0, 0, 100, 1));
        assert_eq!(app.state.position, Duration::from_secs(100));

        app.seek_to_click(0, Rect::new(10, 0, 100, 1));
        assert_eq!(app.state.position, Duration::ZERO);
    }

    #[test]
    fn seek_to_click_unknown_duration_does_nothing() {
        let mut app = app_with_track(None);
        app.state.position = Duration::from_secs(10);
        app.seek_to_click(50, Rect::new(0, 0, 100, 1));
        assert_eq!(app.state.position, Duration::from_secs(10));
        assert_eq!(
            app.state.message,
            Some("Cannot seek: unknown duration".to_string())
        );
    }
}
