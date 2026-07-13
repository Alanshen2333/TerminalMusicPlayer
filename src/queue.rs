//! 播放队列管理。
//!
//! [`Queue`] 保存曲目列表、当前播放下标、随机播放状态、循环模式，
//! 以及用于 [`prev`](Queue::prev) 的历史播放下标。

use crate::config::RepeatMode;
use crate::library::Track;

/// 播放队列。
pub struct Queue {
    /// 队列中的所有曲目。
    pub tracks: Vec<Track>,
    /// 当前正在播放的曲目下标，None 表示未选中。
    pub current_index: Option<usize>,
    /// 是否启用随机播放。
    pub shuffle: bool,
    /// 当前循环模式。
    pub repeat: RepeatMode,
    /// 已播放过的下标历史，用于实现“上一首”。
    pub history: Vec<usize>,
}

impl Queue {
    /// 创建空队列。
    pub fn new() -> Self {
        Self {
            tracks: Vec::new(),
            current_index: None,
            shuffle: false,
            repeat: RepeatMode::Off,
            history: Vec::new(),
        }
    }

    /// 添加一首曲目到队列末尾。
    pub fn add(&mut self, track: Track) {
        self.tracks.push(track);
    }

    /// 批量添加曲目到队列末尾。
    pub fn add_tracks(&mut self, tracks: impl IntoIterator<Item = Track>) {
        self.tracks.extend(tracks);
    }

    /// 清空队列并重置播放状态。
    pub fn clear(&mut self) {
        self.tracks.clear();
        self.current_index = None;
        self.history.clear();
    }

    /// 返回当前选中的曲目，不改变状态。
    pub fn current_track(&self) -> Option<&Track> {
        self.current_index.and_then(|i| self.tracks.get(i))
    }

    /// 前进到下一首，考虑随机和循环模式。
    pub fn next(&mut self) -> Option<&Track> {
        if self.tracks.is_empty() {
            return None;
        }

        if let Some(current) = self.current_index {
            // 单曲循环直接留在当前曲目。
            if self.repeat == RepeatMode::One {
                return self.current_track();
            }

            // 把当前下标加入历史，供 prev 回溯。
            self.history.push(current);

            let next_index = if self.shuffle {
                self.random_index_excluding(current)
            } else {
                current + 1
            };

            if next_index < self.tracks.len() {
                self.current_index = Some(next_index);
            } else if self.repeat == RepeatMode::All {
                // 列表循环回到开头。
                self.current_index = Some(0);
            } else {
                // 播完最后一首停止。
                self.current_index = None;
            }
        } else {
            // 没有当前曲目时从头开始播放。
            self.current_index = Some(0);
        }

        self.current_track()
    }

    /// 回退到上一首，优先使用历史，否则递减下标。
    pub fn prev(&mut self) -> Option<&Track> {
        if self.tracks.is_empty() {
            return None;
        }

        if let Some(last) = self.history.pop() {
            // 从历史中恢复上一首。
            self.current_index = Some(last);
        } else if let Some(current) = self.current_index {
            if current > 0 {
                self.current_index = Some(current - 1);
            } else if self.repeat == RepeatMode::All {
                // 列表循环时回退到队列末尾。
                self.current_index = Some(self.tracks.len() - 1);
            }
        } else {
            self.current_index = Some(0);
        }

        self.current_track()
    }

    /// 跳转到队列中指定的下标。
    pub fn play_index(&mut self, index: usize) -> Option<&Track> {
        if index < self.tracks.len() {
            self.current_index = Some(index);
            self.current_track()
        } else {
            None
        }
    }

    /// 随机选择一个与 exclude 不同的下标。
    fn random_index_excluding(&self, exclude: usize) -> usize {
        use rand::Rng;

        if self.tracks.len() <= 1 {
            0
        } else {
            let mut rng = rand::thread_rng();
            let idx = rng.gen_range(0..self.tracks.len() - 1);
            // 若随机值大于等于 exclude，则向后偏移一位以跳过它。
            if idx >= exclude { idx + 1 } else { idx }
        }
    }
}

impl Default for Queue {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RepeatMode;
    use crate::library::{Source, Track};
    use std::path::PathBuf;

    fn dummy_track(name: &str) -> Track {
        Track {
            source: Source::LocalFile(PathBuf::from(name)),
            title: Some(name.to_string()),
            artist: None,
            album: None,
            duration: None,
        }
    }

    #[test]
    fn queue_next_and_prev() {
        let mut q = Queue::new();
        q.add(dummy_track("a"));
        q.add(dummy_track("b"));
        q.add(dummy_track("c"));

        assert!(q.next().is_some());
        assert_eq!(q.current_index, Some(0));
        assert!(q.next().is_some());
        assert_eq!(q.current_index, Some(1));
        assert!(q.prev().is_some());
        assert_eq!(q.current_index, Some(0));
    }

    #[test]
    fn queue_repeat_all_wraps() {
        let mut q = Queue::new();
        q.add(dummy_track("a"));
        q.add(dummy_track("b"));
        q.repeat = RepeatMode::All;

        q.play_index(1);
        q.next();
        assert_eq!(q.current_index, Some(0));
    }

    #[test]
    fn queue_repeat_one_stays() {
        let mut q = Queue::new();
        q.add(dummy_track("a"));
        q.add(dummy_track("b"));
        q.repeat = RepeatMode::One;

        q.play_index(0);
        q.next();
        assert_eq!(q.current_index, Some(0));
    }

    #[test]
    fn shuffle_is_not_deterministic() {
        let mut indices = std::collections::HashSet::new();
        for _ in 0..20 {
            let mut q = Queue::new();
            for i in 0..5 {
                q.add(dummy_track(&format!("track-{}", i)));
            }
            q.shuffle = true;
            q.play_index(0);
            q.next();
            indices.insert(q.current_index.unwrap());
        }
        assert!(
            indices.len() > 1,
            "shuffle should produce more than one next index over multiple runs, got {:?}",
            indices
        );
    }
}
