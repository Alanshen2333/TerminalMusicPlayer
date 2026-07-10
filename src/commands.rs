use crate::config::RepeatMode;
use crate::library::read_metadata;
use crate::player::{AudioBackend, PlayerCommand};
use crate::state::AppState;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub enum VolumeChange {
    Absolute(f32),
    Relative(f32),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Play(Option<String>),
    Pause,
    Stop,
    Next,
    Prev,
    Add { path: String },
    Search { query: String },
    Volume(VolumeChange),
    Seek { offset: i64 },
    ClearQueue,
    Shuffle,
    Repeat { mode: Option<String> },
    SavePlaylist { name: String },
    LoadPlaylist { path: String },
    Help,
    Quit,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ParseError {
    #[error("unknown command: {0}")]
    Unknown(String),
    #[error("invalid argument: {0}")]
    InvalidArg(String),
    #[error("{0}")]
    Other(String),
}

pub fn parse(input: &str) -> Result<Command, ParseError> {
    let input = input.trim();
    if input.is_empty() {
        return Err(ParseError::Other("empty command".to_string()));
    }

    let mut parts = input.split_whitespace();
    let cmd = parts.next().unwrap().to_lowercase();
    let rest: Vec<&str> = parts.collect();
    let args = rest.join(" ");

    match cmd.as_str() {
        "play" | "p" => Ok(Command::Play(if args.is_empty() {
            None
        } else {
            Some(args)
        })),
        "pause" => Ok(Command::Pause),
        "stop" => Ok(Command::Stop),
        "next" | "n" => Ok(Command::Next),
        "prev" | "previous" => Ok(Command::Prev),
        "add" | "a" => {
            if args.is_empty() {
                Err(ParseError::InvalidArg("add requires a path".to_string()))
            } else {
                Ok(Command::Add { path: args })
            }
        }
        "search" | "/" => Ok(Command::Search { query: args }),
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
        "clear" | "clearqueue" => Ok(Command::ClearQueue),
        "shuffle" => Ok(Command::Shuffle),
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
        "help" | "h" => Ok(Command::Help),
        "quit" | "q" | "exit" => Ok(Command::Quit),
        other => Err(ParseError::Unknown(other.to_string())),
    }
}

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

fn parse_seek(input: &str) -> Result<i64, ParseError> {
    input
        .parse::<i64>()
        .map_err(|_| ParseError::InvalidArg(format!("invalid seek offset: {input}")))
}

pub fn execute(
    cmd: Command,
    state: &mut AppState,
    backend: &dyn AudioBackend,
) -> Result<String, String> {
    match cmd {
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
        Command::Add { path } => handle_add(&path, state),
        Command::Search { query } => {
            state.mode = crate::state::Mode::Search;
            state.search_buffer = query;
            state.search_cursor = state.search_buffer.len();
            state.refilter();
            Ok(format!("Search: {}", state.search_buffer))
        }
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
        Command::Repeat { mode } => {
            if let Some(m) = mode {
                let mode = match m.to_lowercase().as_str() {
                    "off" | "0" => RepeatMode::Off,
                    "one" | "1" | "single" => RepeatMode::One,
                    "all" | "playlist" => RepeatMode::All,
                    other => return Err(format!("unknown repeat mode: {other}")),
                };
                state.queue.repeat = mode;
                state.config.repeat = mode;
            } else {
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
        Command::Help => Ok(help_text()),
        Command::Quit => {
            state.quit = true;
            Ok("Quitting...".to_string())
        }
    }
}

fn handle_play(
    target: Option<String>,
    state: &mut AppState,
    backend: &dyn AudioBackend,
) -> Result<String, String> {
    let track = match target {
        None => {
            if let Some(track) = state.queue.current_track() {
                let track = track.clone();
                backend.send(PlayerCommand::Load(track.clone()));
                backend.send(PlayerCommand::Play);
                return Ok(format!("Loading: {}", track.display_title()));
            }
            return Err("No track selected".to_string());
        }
        Some(t) => {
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

    backend.send(PlayerCommand::Load(track.clone()));
    backend.send(PlayerCommand::Play);
    state.position = Duration::ZERO;
    Ok(format!("Loading: {}", track.display_title()))
}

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
