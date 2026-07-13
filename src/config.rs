//! 用户配置与持久化设置。
//!
//! 配置以 TOML 格式保存在用户配置目录
//!（大多数 Unix 系统为 `~/.config/terminal-music-player/config.toml`）。
//! 应用在启动时加载，退出时保存。

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// 持久化的用户配置。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// 启动时扫描的音乐目录。
    pub music_dirs: Vec<PathBuf>,
    /// 主音量，范围 `[0.0, 1.0]`。
    pub volume: f32,
    /// 当前循环模式。
    pub repeat: RepeatMode,
    /// 是否启用随机播放。
    pub shuffle: bool,
    /// 启动时是否恢复上次队列。
    pub restore_session: bool,
    /// 使用的配色主题名称。
    pub theme: String,
}

/// 队列的循环行为。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode {
    /// 不循环。
    #[default]
    Off,
    /// 单曲循环。
    One,
    /// 列表循环。
    All,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            music_dirs: Vec::new(),
            volume: 0.8,
            repeat: RepeatMode::Off,
            shuffle: false,
            restore_session: true,
            theme: "default".to_string(),
        }
    }
}

impl Config {
    /// 从指定路径加载配置，若未提供则使用默认配置文件路径。
    ///
    /// 若文件不存在，会先写入一份默认配置再返回。
    pub fn load(path: Option<&Path>) -> Result<Self> {
        let path = match path {
            Some(p) => p.to_path_buf(),
            None => default_config_path()?,
        };

        if path.exists() {
            let contents = std::fs::read_to_string(&path)
                .with_context(|| format!("failed to read config from {}", path.display()))?;
            let mut config: Config = toml::from_str(&contents)
                .with_context(|| format!("failed to parse config from {}", path.display()))?;
            config.volume = config.volume.clamp(0.0, 1.0);
            Ok(config)
        } else {
            let config = Config::default();
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            config.save(Some(&path))?;
            Ok(config)
        }
    }

    /// 保存配置到指定路径，若未提供则使用默认配置文件路径。
    pub fn save(&self, path: Option<&Path>) -> Result<()> {
        let path = match path {
            Some(p) => p.to_path_buf(),
            None => default_config_path()?,
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let contents = toml::to_string_pretty(self)?;
        std::fs::write(&path, contents)
            .with_context(|| format!("failed to write config to {}", path.display()))?;
        Ok(())
    }
}

/// 返回默认配置文件路径。
fn default_config_path() -> Result<PathBuf> {
    let dirs = dirs::config_dir().context("could not determine config directory")?;
    Ok(dirs.join("terminal-music-player").join("config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");

        let config = Config {
            music_dirs: vec![PathBuf::from("/tmp/Music")],
            volume: 0.75,
            repeat: RepeatMode::All,
            shuffle: true,
            restore_session: false,
            theme: "dark".to_string(),
        };

        config.save(Some(&path)).unwrap();
        let loaded = Config::load(Some(&path)).unwrap();

        assert_eq!(loaded.volume, 0.75);
        assert_eq!(loaded.repeat, RepeatMode::All);
        assert!(loaded.shuffle);
        assert!(!loaded.restore_session);
        assert_eq!(loaded.theme, "dark");
        assert_eq!(loaded.music_dirs, vec![PathBuf::from("/tmp/Music")]);
    }

    #[test]
    fn config_clamps_volume() {
        let dir = tempfile::tempdir().unwrap();

        let high_path = dir.path().join("high.toml");
        std::fs::write(
            &high_path,
            "music_dirs = []\nvolume = 1.5\nrepeat = \"off\"\nshuffle = false\nrestore_session = false\ntheme = \"default\"\n",
        )
        .unwrap();
        let high = Config::load(Some(&high_path)).unwrap();
        assert_eq!(high.volume, 1.0);

        let low_path = dir.path().join("low.toml");
        std::fs::write(
            &low_path,
            "music_dirs = []\nvolume = -0.5\nrepeat = \"off\"\nshuffle = false\nrestore_session = false\ntheme = \"default\"\n",
        )
        .unwrap();
        let low = Config::load(Some(&low_path)).unwrap();
        assert_eq!(low.volume, 0.0);
    }
}
