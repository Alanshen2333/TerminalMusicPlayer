//! 音乐曲库模型、元数据读取与播单 I/O。
//!
//! 本模块定义 [`Track`] 与 [`Playlist`]，扫描目录中的音频文件，通过 `lofty`
//! 读取元数据标签，并把播单序列化为 TOML 或 M3U 格式。

use anyhow::{Context, Result};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::read_from_path;
use lofty::tag::Accessor;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// 扫描目录时被视为音频文件的扩展名。
const AUDIO_EXTENSIONS: &[&str] = &["mp3", "flac", "wav", "ogg", "m4a", "aac", "opus", "wma"];

/// 一首带有可选元数据的音乐曲目。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub source: Source,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration: Option<Duration>,
}

impl Track {
    /// 返回人类可读的标题，优先使用“艺术家 - 标题”格式。
    pub fn display_title(&self) -> String {
        match (&self.title, &self.artist) {
            (Some(title), Some(artist)) => format!("{} - {}", artist, title),
            (Some(title), None) => title.clone(),
            (None, Some(artist)) => format!("{} - {}", artist, self.path_string()),
            (None, None) => self.path_string(),
        }
    }

    /// 返回基于文件名或 M3U 条目索引的兜底标题。
    pub fn path_string(&self) -> String {
        match &self.source {
            Source::LocalFile(p) => p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("unknown")
                .to_string(),
            Source::M3uEntry { playlist, index } => {
                format!("{} #{}", playlist.display(), index + 1)
            }
        }
    }

    /// 若曲目对应本地文件，返回其路径。
    pub fn file_path(&self) -> Option<&Path> {
        match &self.source {
            Source::LocalFile(p) => Some(p.as_path()),
            Source::M3uEntry { .. } => None,
        }
    }
}

/// 曲库中一首曲目的来源。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Source {
    /// 本地文件系统中的文件。
    LocalFile(PathBuf),
    /// M3U 播单文件中的条目。
    M3uEntry { playlist: PathBuf, index: usize },
}

/// 一个具名的曲目集合。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Playlist {
    pub name: String,
    pub tracks: Vec<Track>,
}

/// 递归扫描多个目录中的音频文件和 M3U 播单。
pub fn scan_directories(dirs: &[PathBuf]) -> Vec<Track> {
    let mut tracks = Vec::new();
    for dir in dirs {
        let _ = scan_directory(dir, &mut tracks);
    }
    tracks
}

/// [`scan_directories`] 的递归辅助函数。
fn scan_directory(dir: &Path, out: &mut Vec<Track>) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }

    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            scan_directory(&path, out)?;
        } else if is_audio_file(&path)
            && let Ok(track) = read_metadata(&path)
        {
            out.push(track);
        } else if path.extension().and_then(|e| e.to_str()) == Some("m3u")
            && let Ok(playlist) = parse_m3u(&path)
        {
            // 把 M3U 里的曲目直接展开到曲库中。
            out.extend(playlist.tracks);
        }
    }
    Ok(())
}

/// 判断路径是否具有支持的音频扩展名。
fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| AUDIO_EXTENSIONS.contains(&e.to_lowercase().as_str()))
        .unwrap_or(false)
}

/// 从音频文件中读取元数据标签，构建 [`Track`]。
pub fn read_metadata(path: &Path) -> Result<Track> {
    let tagged_file = read_from_path(path)
        .with_context(|| format!("failed to read tags from {}", path.display()))?;

    let tag = tagged_file.primary_tag();
    let properties = tagged_file.properties();

    let title = tag.and_then(|t| t.title().map(|s| s.to_string()));
    let artist = tag.and_then(|t| t.artist().map(|s| s.to_string()));
    let album = tag.and_then(|t| t.album().map(|s| s.to_string()));
    // 过滤掉时长为 0 的无效值。
    let duration = Some(properties.duration()).filter(|d| d.as_secs() > 0 || d.subsec_millis() > 0);

    Ok(Track {
        source: Source::LocalFile(path.to_path_buf()),
        title,
        artist,
        album,
        duration,
    })
}

/// 解析 M3U 播单文件为 [`Playlist`]。
///
/// 支持 `#EXTINF:` 时长/标题指令，并将相对路径解析为相对于播单所在目录。
pub fn parse_m3u(path: &Path) -> Result<Playlist> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let base_dir = path.parent().map(Path::to_path_buf);

    let mut tracks = Vec::new();
    // pending_* 保存最近的 #EXTINF 指令，供下一个文件路径行使用。
    let mut pending_title: Option<String> = None;
    let mut pending_duration: Option<Duration> = None;

    for (index, line) in std::io::BufRead::lines(reader).enumerate() {
        let line = line?;
        let line = line.trim();
        // 空行和普通注释跳过；#EXTINF 单独处理。
        if line.is_empty() || line.starts_with('#') && !line.starts_with("#EXTINF") {
            continue;
        }

        // 解析 #EXTINF:<秒数>,<标题>，并把值暂存给下一行文件路径。
        if let Some(extinf) = line.strip_prefix("#EXTINF:") {
            let parts: Vec<&str> = extinf.splitn(2, ',').collect();
            if let Some(first) = parts.first() {
                let secs: Result<f64, _> = first.parse();
                if let Ok(s) = secs
                    && s.is_finite()
                    && s >= 0.0
                {
                    pending_duration = Some(Duration::from_secs_f64(s));
                }
            }
            if let Some(second) = parts.get(1) {
                pending_title = Some(second.to_string());
            }
            continue;
        }

        // 相对路径相对于播单目录解析。
        let entry_path = if Path::new(line).is_absolute() {
            PathBuf::from(line)
        } else {
            base_dir
                .as_ref()
                .map(|d| d.join(line))
                .unwrap_or_else(|| PathBuf::from(line))
        };

        let title = pending_title.take();
        let duration = pending_duration.take();

        // 若 #EXTINF 没给标题，用文件名兜底。
        let fallback_title = entry_path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())
            .or(Some(line.to_string()));

        let track = Track {
            source: Source::LocalFile(entry_path),
            title: title.or(fallback_title),
            artist: None,
            album: None,
            duration,
        };

        tracks.push(track);
        let _ = index;
    }

    Ok(Playlist {
        name: path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("playlist")
            .to_string(),
        tracks,
    })
}

/// 返回用户创建的播单存放目录。
pub fn playlist_data_dir() -> Result<PathBuf> {
    let dir = dirs::data_dir()
        .context("could not determine data directory")?
        .join("terminal-music-player")
        .join("playlists");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// 将播单保存为 TOML 文件到用户的播单数据目录。
pub fn save_playlist(name: &str, tracks: &[Track]) -> Result<()> {
    let dir = playlist_data_dir()?;
    let path = dir.join(format!("{}.toml", sanitize_filename(name)));
    let playlist = Playlist {
        name: name.to_string(),
        tracks: tracks.to_vec(),
    };
    let contents = toml::to_string_pretty(&playlist)?;
    std::fs::write(&path, contents)
        .with_context(|| format!("failed to write playlist to {}", path.display()))?;
    Ok(())
}

/// 从 TOML 或 M3U 文件加载播单。
pub fn load_playlist(path: PathBuf) -> Result<Playlist> {
    if path.extension().and_then(|e| e.to_str()) == Some("m3u") {
        return parse_m3u(&path);
    }

    let contents = std::fs::read_to_string(&path)
        .with_context(|| format!("failed to read playlist {}", path.display()))?;
    let playlist: Playlist = toml::from_str(&contents)
        .with_context(|| format!("failed to parse playlist {}", path.display()))?;
    Ok(playlist)
}

/// 把不安全的文件名字符替换为下划线。
fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn parse_m3u_basic() {
        let dir = tempfile::tempdir().unwrap();
        let playlist_path = dir.path().join("test.m3u");
        let audio_path = dir.path().join("song.flac");
        std::fs::File::create(&audio_path).unwrap();

        let mut file = std::fs::File::create(&playlist_path).unwrap();
        writeln!(file, "#EXTM3U").unwrap();
        writeln!(file, "#EXTINF:123,Artist - Title").unwrap();
        writeln!(file, "{}", audio_path.display()).unwrap();
        writeln!(file, "relative.ogg").unwrap();

        std::fs::File::create(dir.path().join("relative.ogg")).unwrap();

        let playlist = parse_m3u(&playlist_path).unwrap();
        assert_eq!(playlist.tracks.len(), 2);
        assert_eq!(playlist.tracks[0].title, Some("Artist - Title".to_string()));
        assert_eq!(playlist.tracks[0].duration, Some(Duration::from_secs(123)));
        assert_eq!(playlist.tracks[1].title, Some("relative".to_string()));
    }

    #[test]
    fn parse_m3u_negative_duration() {
        let dir = tempfile::tempdir().unwrap();
        let playlist_path = dir.path().join("negative.m3u");
        let audio_path = dir.path().join("song.flac");
        std::fs::File::create(&audio_path).unwrap();

        let mut file = std::fs::File::create(&playlist_path).unwrap();
        writeln!(file, "#EXTM3U").unwrap();
        writeln!(file, "#EXTINF:-1,Artist - Title").unwrap();
        writeln!(file, "{}", audio_path.display()).unwrap();

        let playlist = parse_m3u(&playlist_path).unwrap();
        assert_eq!(playlist.tracks[0].duration, None);
    }

    #[test]
    fn parse_m3u_non_finite_duration() {
        let dir = tempfile::tempdir().unwrap();
        let playlist_path = dir.path().join("nonfinite.m3u");
        let audio_path = dir.path().join("song.flac");
        std::fs::File::create(&audio_path).unwrap();

        for value in ["NaN", "inf", "-inf"] {
            let mut file = std::fs::File::create(&playlist_path).unwrap();
            writeln!(file, "#EXTM3U").unwrap();
            writeln!(file, "#EXTINF:{},Artist - Title", value).unwrap();
            writeln!(file, "{}", audio_path.display()).unwrap();

            let playlist = parse_m3u(&playlist_path).unwrap();
            assert_eq!(
                playlist.tracks[0].duration, None,
                "duration for {} should be None",
                value
            );
        }
    }

    #[test]
    fn display_title_prefers_tags() {
        let track = Track {
            source: Source::LocalFile(PathBuf::from("/tmp/song.flac")),
            title: Some("Title".to_string()),
            artist: Some("Artist".to_string()),
            album: None,
            duration: None,
        };
        assert_eq!(track.display_title(), "Artist - Title");
    }
}
