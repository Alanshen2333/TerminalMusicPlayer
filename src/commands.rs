//! Command parsing and execution for the terminal music player.
//!
//! 本模块负责：
//! - 把用户输入的文本命令（例如 `:play 3`、`:vol +0.1`）解析成类型化的 [`Command`]。
//! - 针对共享的 [`AppState`] 与音频后端 [`AudioBackend`] 执行命令。
//! - 返回人类可读的状态反馈字符串，供 UI 展示。

use crate::config::RepeatMode;
use crate::library::read_metadata;
use crate::player::{AudioBackend, PlayerCommand};
use crate::state::AppState;
use std::path::PathBuf;
use std::time::Duration;

/// 音量变更方式。
#[derive(Debug, Clone, PartialEq)]
pub enum VolumeChange {
    /// 设置绝对音量，范围 `[0.0, 1.0]`。
    Absolute(f32),
    /// 相对增减，例如 `+0.1` 或 `-0.1`。
    Relative(f32),
}

/// 用户可通过命令行触发的所有动作。
///
/// 每个变体对应一个支持的 `:command`，先由 [`parse`] 生成，再交给 [`execute`] 执行。
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// 播放当前曲目、队列下标或指定文件。
    Play(Option<String>),
    /// 暂停播放。
    Pause,
    /// 停止播放并将进度归零。
    Stop,
    /// 下一首。
    Next,
    /// 上一首。
    Prev,
    /// 添加文件、目录或 M3U 播单到队列。
    Add { path: String },
    /// 进入搜索模式并填入查询字符串。
    Search { query: String },
    /// 改变音量。
    Volume(VolumeChange),
    /// 相对当前位置跳转若干秒。
    Seek { offset: i64 },
    /// 清空队列。
    ClearQueue,
    /// 切换随机播放。
    Shuffle,
    /// 设置或循环切换重复模式。
    Repeat { mode: Option<String> },
    /// 将当前队列保存为 M3U 播单。
    SavePlaylist { name: String },
    /// 加载 M3U 播单到队列。
    LoadPlaylist { path: String },
    /// 显示内置帮助。
    Help,
    /// 请求退出应用。
    Quit,
}

/// 解析命令字符串时可能产生的错误。
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ParseError {
    #[error("unknown command: {0}")]
    Unknown(String),
    #[error("invalid argument: {0}")]
    InvalidArg(String),
    #[error("{0}")]
    Other(String),
}

/// 将原始命令字符串解析为类型化的 [`Command`]。
///
/// 输入会被拆分为命令名和剩余参数。命令名不区分大小写，且多数命令支持简写
///（例如 `p` 代表 `play`，`q` 代表 `quit`）。
///
/// 空输入、未知命令或非法参数会返回错误。
pub fn parse(input: &str) -> Result<Command, ParseError> {
    let input = input.trim();
    if input.is_empty() {
        return Err(ParseError::Other("empty command".to_string()));
    }

    // 把输入切成“命令名”和“剩余参数”。
    let mut parts = input.split_whitespace();
    let cmd = parts.next().unwrap().to_lowercase();
    let rest: Vec<&str> = parts.collect();
    let args = rest.join(" ");

    match cmd.as_str() {
        // 播放控制
        "play" | "p" => Ok(Command::Play(if args.is_empty() {
            None
        } else {
            Some(args)
        })),
        "pause" => Ok(Command::Pause),
        "stop" => Ok(Command::Stop),
        "next" | "n" => Ok(Command::Next),
        "prev" | "previous" => Ok(Command::Prev),

        // 队列管理
        "add" | "a" => {
            if args.is_empty() {
                Err(ParseError::InvalidArg("add requires a path".to_string()))
            } else {
                Ok(Command::Add { path: args })
            }
        }
        "clear" | "clearqueue" => Ok(Command::ClearQueue),
        "shuffle" => Ok(Command::Shuffle),

        // 搜索
        "search" | "/" => Ok(Command::Search { query: args }),

        // 音量与跳转
        "volume" | "vol" | "v" => {
            let level = if args.is_empty() {
                return Err(ParseError::InvalidArg(
                    "volume requires a level".to_string(),
                ));
            } else {
                parse_volume(&args)?
            };
            Ok(Command::Volume(level))
        }
        "seek" => {
            if args.is_empty() {
                Err(ParseError::InvalidArg(
                    "seek requires an offset".to_string(),
                ))
            } else {
                let offset = parse_seek(&args)?;
                Ok(Command::Seek { offset })
            }
        }

        // 重复模式与播单
        "repeat" => Ok(Command::Repeat {
            mode: if args.is_empty() { None } else { Some(args) },
        }),
        "save" | "saveplaylist" => Ok(Command::SavePlaylist {
            name: if args.is_empty() {
                "playlist".to_string()
            } else {
                args
            },
        }),
        "load" | "loadplaylist" => {
            if args.is_empty() {
                Err(ParseError::InvalidArg("load requires a path".to_string()))
            } else {
                Ok(Command::LoadPlaylist { path: args })
            }
        }

        // 其他
        "help" | "h" => Ok(Command::Help),
        "quit" | "q" | "exit" => Ok(Command::Quit),
        other => Err(ParseError::Unknown(other.to_string())),
    }
}

/// 解析音量参数为绝对值或相对增量。
///
/// 以 `+` 或 `-` 开头表示相对变化；否则当作绝对音量并限制到 `[0.0, 1.0]`。
fn parse_volume(input: &str) -> Result<VolumeChange, ParseError> {
    if let Some(stripped) = input.strip_prefix('+') {
        let delta: f32 = stripped
            .parse()
            .map_err(|_| ParseError::InvalidArg(format!("invalid volume delta: {input}")))?;
        Ok(VolumeChange::Relative(delta))
    } else if let Some(stripped) = input.strip_prefix('-') {
        let delta: f32 = stripped
            .parse()
            .map_err(|_| ParseError::InvalidArg(format!("invalid volume delta: {input}")))?;
        Ok(VolumeChange::Relative(-delta))
    } else {
        let level: f32 = input
            .parse()
            .map_err(|_| ParseError::InvalidArg(format!("invalid volume level: {input}")))?;
        Ok(VolumeChange::Absolute(level.clamp(0.0, 1.0)))
    }
}

/// 解析跳转偏移量（秒）。
fn parse_seek(input: &str) -> Result<i64, ParseError> {
    input
        .parse::<i64>()
        .map_err(|_| ParseError::InvalidArg(format!("invalid seek offset: {input}")))
}

/// 执行已解析的命令并返回用于 UI 展示的反馈消息。
///
/// 大多数命令会修改共享的 [`AppState`] 和/或向音频后端发送指令。返回的字符串会
/// 作为状态反馈展示给用户。
pub fn execute(
    cmd: Command,
    state: &mut AppState,
    backend: &dyn AudioBackend,
) -> Result<String, String> {
    match cmd {
        // 播放控制
        Command::Play(target) => handle_play(target, state, backend),
        Command::Pause => {
            backend.send(PlayerCommand::Pause);
            state.playback = crate::state::PlaybackState::Paused;
            Ok("Paused".to_string())
        }
        Command::Stop => {
            backend.send(PlayerCommand::Stop);
            state.playback = crate::state::PlaybackState::Stopped;
            state.position = Duration::ZERO;
            Ok("Stopped".to_string())
        }
        Command::Next => {
            if let Some(track) = state.queue.next() {
                let track = track.clone();
                backend.send(PlayerCommand::Load(track.clone()));
                backend.send(PlayerCommand::Play);
                state.position = Duration::ZERO;
                Ok(format!("Loading: {}", track.display_title()))
            } else {
                Err("Queue is empty".to_string())
            }
        }
        Command::Prev => {
            if let Some(track) = state.queue.prev() {
                let track = track.clone();
                backend.send(PlayerCommand::Load(track.clone()));
                backend.send(PlayerCommand::Play);
                state.position = Duration::ZERO;
                Ok(format!("Loading: {}", track.display_title()))
            } else {
                Err("Queue is empty".to_string())
            }
        }

        // 队列管理
        Command::Add { path } => handle_add(&path, state),
        Command::ClearQueue => {
            state.queue.clear();
            state.rebuild_queue_index();
            state.refilter();
            backend.send(PlayerCommand::Stop);
            state.playback = crate::state::PlaybackState::Stopped;
            Ok("Queue cleared".to_string())
        }
        Command::Shuffle => {
            state.queue.shuffle = !state.queue.shuffle;
            state.config.shuffle = state.queue.shuffle;
            Ok(format!(
                "Shuffle: {}",
                if state.queue.shuffle { "on" } else { "off" }
            ))
        }

        // 搜索
        Command::Search { query } => {
            state.mode = crate::state::Mode::Search;
            state.search_buffer = query;
            state.search_cursor = state.search_buffer.len();
            state.refilter();
            Ok(format!("Search: {}", state.search_buffer))
        }

        // 音量与跳转
        Command::Volume(change) => {
            let new = match change {
                VolumeChange::Absolute(v) => v.clamp(0.0, 1.0),
                VolumeChange::Relative(delta) => (state.volume + delta).clamp(0.0, 1.0),
            };
            state.volume = new;
            state.config.volume = new;
            backend.set_volume(new);
            Ok(format!("Volume: {:.0}%", new * 100.0))
        }
        Command::Seek { offset } => {
            // 目标位置 = 当前秒数 + 偏移，不能超过曲目总时长。
            let target = state.position.as_secs() as i64 + offset;
            let max = state
                .current_track()
                .and_then(|t| t.duration)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(i64::MAX);
            let target = target.clamp(0, max) as u64;
            state.position = Duration::from_secs(target);
            backend.send(PlayerCommand::Seek(state.position));
            Ok(format!("Seeked to {}s", target))
        }

        // 重复模式与播单
        Command::Repeat { mode } => {
            if let Some(m) = mode {
                // 显式指定模式：把文本参数映射为 RepeatMode。
                let mode = match m.to_lowercase().as_str() {
                    "off" | "0" => RepeatMode::Off,
                    "one" | "1" | "single" => RepeatMode::One,
                    "all" | "playlist" => RepeatMode::All,
                    other => return Err(format!("unknown repeat mode: {other}")),
                };
                state.queue.repeat = mode;
                state.config.repeat = mode;
            } else {
                // 无参数时循环切换：Off -> All -> One -> Off。
                state.queue.repeat = match state.queue.repeat {
                    RepeatMode::Off => RepeatMode::All,
                    RepeatMode::All => RepeatMode::One,
                    RepeatMode::One => RepeatMode::Off,
                };
                state.config.repeat = state.queue.repeat;
            }
            Ok(format!("Repeat: {:?}", state.queue.repeat))
        }
        Command::SavePlaylist { name } => {
            crate::library::save_playlist(&name, &state.queue.tracks).map_err(|e| e.to_string())?;
            Ok(format!("Saved playlist: {}", name))
        }
        Command::LoadPlaylist { path } => {
            let playlist =
                crate::library::load_playlist(PathBuf::from(&path)).map_err(|e| e.to_string())?;
            state.queue.add_tracks(playlist.tracks);
            state.rebuild_queue_index();
            state.refilter();
            Ok(format!("Loaded playlist: {}", playlist.name))
        }

        // 其他
        Command::Help => Ok(help_text()),
        Command::Quit => {
            state.quit = true;
            Ok("Quitting...".to_string())
        }
    }
}

/// 处理 `:play` 命令。
///
/// 行为取决于参数：
/// - `None`：继续播放或重新播放当前选中曲目。
/// - `Some(index)`：播放队列中从 1 开始计数的下标对应曲目。
/// - `Some(path)`：加载并播放指定路径的文件。
fn handle_play(
    target: Option<String>,
    state: &mut AppState,
    backend: &dyn AudioBackend,
) -> Result<String, String> {
    let track = match target {
        None => {
            // 无参数：恢复当前选中的曲目。
            if let Some(track) = state.queue.current_track() {
                let track = track.clone();
                backend.send(PlayerCommand::Load(track.clone()));
                backend.send(PlayerCommand::Play);
                return Ok(format!("Loading: {}", track.display_title()));
            }
            return Err("No track selected".to_string());
        }
        Some(t) => {
            // 数字参数视为从 1 开始的队列下标。
            if let Ok(index) = t.parse::<usize>() {
                if index == 0 {
                    return Err("Index starts at 1".to_string());
                }
                let idx = index - 1;
                if let Some(track) = state.queue.play_index(idx) {
                    track.clone()
                } else {
                    return Err(format!("Invalid queue index: {}", index));
                }
            } else {
                // 非数字参数视为文件路径。
                let path = PathBuf::from(&t);
                if path.exists() {
                    if let Ok(track) = read_metadata(&path) {
                        track
                    } else {
                        return Err(format!("Failed to read metadata for {}", path.display()));
                    }
                } else {
                    return Err(format!("File not found: {}", path.display()));
                }
            }
        }
    };

    // 加载解析出的曲目并从头开始播放。
    backend.send(PlayerCommand::Load(track.clone()));
    backend.send(PlayerCommand::Play);
    state.position = Duration::ZERO;
    Ok(format!("Loading: {}", track.display_title()))
}

/// 处理 `:add` 命令。
///
/// 支持添加：
/// - 单个音频文件。
/// - 目录（递归扫描支持的音频文件）。
/// - M3U 播单。
fn handle_add(path: &str, state: &mut AppState) -> Result<String, String> {
    let path = PathBuf::from(path);
    if !path.exists() {
        return Err(format!("Path not found: {}", path.display()));
    }

    if path.is_dir() {
        let tracks = crate::library::scan_directories(std::slice::from_ref(&path));
        let count = tracks.len();
        state.queue.add_tracks(tracks);
        state.rebuild_queue_index();
        state.refilter();
        Ok(format!("Added {} tracks from {}", count, path.display()))
    } else if path.extension().and_then(|e| e.to_str()) == Some("m3u") {
        let playlist = crate::library::load_playlist(path.clone()).map_err(|e| e.to_string())?;
        let count = playlist.tracks.len();
        state.queue.add_tracks(playlist.tracks);
        state.rebuild_queue_index();
        state.refilter();
        Ok(format!("Added {} tracks from {}", count, path.display()))
    } else {
        let track = read_metadata(&path).map_err(|e| format!("failed to read metadata: {e}"))?;
        state.queue.add(track.clone());
        state.rebuild_queue_index();
        state.refilter();
        Ok(format!("Added: {}", track.display_title()))
    }
}

/// 返回 `:help` 命令显示的帮助文本。
fn help_text() -> String {
    [
        "Commands:",
        "  :play [index|path]  Play selected, queue index, or file",
        "  :pause              Pause playback",
        "  :stop               Stop playback",
        "  :next/:prev         Next/previous track",
        "  :add <path>         Add file, directory, or M3U to queue",
        "  :search <query>     Search library",
        "  :vol <0-1>          Set volume",
        "  :seek <+/-secs>    Seek relative or absolute",
        "  :shuffle            Toggle shuffle",
        "  :repeat [off|one|all] Toggle repeat mode",
        "  :save <name>        Save current queue as playlist",
        "  :load <path>        Load playlist into queue",
        "  :help               Show this help",
        "  :quit               Exit",
    ]
    .join("\n")
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_quit() {
        assert_eq!(parse("quit"), Ok(Command::Quit));
        assert_eq!(parse("q"), Ok(Command::Quit));
        assert_eq!(parse("exit"), Ok(Command::Quit));
    }

    #[test]
    fn parse_play() {
        assert_eq!(parse("play"), Ok(Command::Play(None)));
        assert_eq!(parse("play 3"), Ok(Command::Play(Some("3".to_string()))));
        assert_eq!(
            parse("play /path/to/song.flac"),
            Ok(Command::Play(Some("/path/to/song.flac".to_string())))
        );
    }

    #[test]
    fn parse_volume() {
        assert_eq!(
            parse("vol 0.5"),
            Ok(Command::Volume(VolumeChange::Absolute(0.5)))
        );
        assert_eq!(
            parse("volume 1"),
            Ok(Command::Volume(VolumeChange::Absolute(1.0)))
        );
        assert_eq!(
            parse("vol +0.1"),
            Ok(Command::Volume(VolumeChange::Relative(0.1)))
        );
        assert_eq!(
            parse("vol -0.1"),
            Ok(Command::Volume(VolumeChange::Relative(-0.1)))
        );
    }

    #[test]
    fn execute_volume_relative() {
        let backend = crate::player::null::NullBackend::new();
        let config = crate::config::Config::default();
        let mut state = crate::state::AppState::new(config);
        state.volume = 0.5;

        let result = execute(
            Command::Volume(VolumeChange::Relative(0.3)),
            &mut state,
            &backend,
        );
        assert!(result.is_ok());
        assert_eq!(state.volume, 0.8);
        assert_eq!(state.config.volume, 0.8);

        let result = execute(
            Command::Volume(VolumeChange::Relative(-0.2)),
            &mut state,
            &backend,
        );
        assert!(result.is_ok());
        assert_eq!(state.volume, 0.6);
        assert_eq!(state.config.volume, 0.6);
    }

    #[test]
    fn execute_volume_clamps() {
        let backend = crate::player::null::NullBackend::new();
        let config = crate::config::Config::default();
        let mut state = crate::state::AppState::new(config);
        state.volume = 0.9;

        execute(
            Command::Volume(VolumeChange::Relative(0.2)),
            &mut state,
            &backend,
        )
        .unwrap();
        assert_eq!(state.volume, 1.0);

        state.volume = 0.1;
        execute(
            Command::Volume(VolumeChange::Relative(-0.2)),
            &mut state,
            &backend,
        )
        .unwrap();
        assert_eq!(state.volume, 0.0);
    }

    #[test]
    fn parse_seek() {
        assert_eq!(parse("seek 30"), Ok(Command::Seek { offset: 30 }));
        assert_eq!(parse("seek -10"), Ok(Command::Seek { offset: -10 }));
    }

    #[test]
    fn execute_play_does_not_set_playback_state() {
        let backend = crate::player::null::NullBackend::new();
        let config = crate::config::Config::default();
        let mut state = crate::state::AppState::new(config);
        state.queue.add(crate::library::Track {
            source: crate::library::Source::LocalFile(std::path::PathBuf::from("/tmp/song.flac")),
            title: Some("Song".to_string()),
            artist: None,
            album: None,
            duration: None,
        });
        state.queue.play_index(0);

        execute(Command::Play(None), &mut state, &backend).unwrap();
        assert_eq!(state.playback, crate::state::PlaybackState::Stopped);
    }

    #[test]
    fn execute_next_prev_do_not_set_playback_state() {
        let backend = crate::player::null::NullBackend::new();
        let config = crate::config::Config::default();
        let mut state = crate::state::AppState::new(config);
        state.queue.add(crate::library::Track {
            source: crate::library::Source::LocalFile(std::path::PathBuf::from("/tmp/a.flac")),
            title: Some("A".to_string()),
            artist: None,
            album: None,
            duration: None,
        });
        state.queue.add(crate::library::Track {
            source: crate::library::Source::LocalFile(std::path::PathBuf::from("/tmp/b.flac")),
            title: Some("B".to_string()),
            artist: None,
            album: None,
            duration: None,
        });

        execute(Command::Next, &mut state, &backend).unwrap();
        assert_eq!(state.playback, crate::state::PlaybackState::Stopped);

        execute(Command::Prev, &mut state, &backend).unwrap();
        assert_eq!(state.playback, crate::state::PlaybackState::Stopped);
    }

    #[test]
    fn execute_seek_clamps_to_duration() {
        let backend = crate::player::null::NullBackend::new();
        let config = crate::config::Config::default();
        let mut state = crate::state::AppState::new(config);
        state.queue.add(crate::library::Track {
            source: crate::library::Source::LocalFile(std::path::PathBuf::from("/tmp/song.flac")),
            title: Some("Song".to_string()),
            artist: None,
            album: None,
            duration: Some(std::time::Duration::from_secs(180)),
        });
        state.queue.play_index(0);
        state.position = std::time::Duration::from_secs(10);

        execute(Command::Seek { offset: 10000 }, &mut state, &backend).unwrap();
        assert_eq!(state.position.as_secs(), 180);

        execute(Command::Seek { offset: -200 }, &mut state, &backend).unwrap();
        assert_eq!(state.position.as_secs(), 0);
    }

    #[test]
    fn parse_unknown_command() {
        assert!(matches!(parse("foobar"), Err(ParseError::Unknown(_))));
    }
}
