use crate::config::RepeatMode;
use crate::library::Track;

pub struct Queue {
    pub tracks: Vec<Track>,
    pub current_index: Option<usize>,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub history: Vec<usize>,
}

impl Queue {
    pub fn new() -> Self {
        Self {
            tracks: Vec::new(),
            current_index: None,
            shuffle: false,
            repeat: RepeatMode::Off,
            history: Vec::new(),
        }
    }

    pub fn add(&mut self, track: Track) {
        self.tracks.push(track);
    }

    pub fn add_tracks(&mut self, tracks: impl IntoIterator<Item = Track>) {
        self.tracks.extend(tracks);
    }

    pub fn clear(&mut self) {
        self.tracks.clear();
        self.current_index = None;
        self.history.clear();
    }

    pub fn current_track(&self) -> Option<&Track> {
        self.current_index.and_then(|i| self.tracks.get(i))
    }

    pub fn next(&mut self) -> Option<&Track> {
        if self.tracks.is_empty() {
            return None;
        }

        if let Some(current) = self.current_index {
            if self.repeat == RepeatMode::One {
                return self.current_track();
            }

            self.history.push(current);

            let next_index = if self.shuffle {
                self.random_index_excluding(current)
            } else {
                current + 1
            };

            if next_index < self.tracks.len() {
                self.current_index = Some(next_index);
            } else if self.repeat == RepeatMode::All {
                self.current_index = Some(0);
            } else {
                self.current_index = None;
            }
        } else {
            self.current_index = Some(0);
        }

        self.current_track()
    }

    pub fn prev(&mut self) -> Option<&Track> {
        if self.tracks.is_empty() {
            return None;
        }

        if let Some(last) = self.history.pop() {
            self.current_index = Some(last);
        } else if let Some(current) = self.current_index {
            if current > 0 {
                self.current_index = Some(current - 1);
            } else if self.repeat == RepeatMode::All {
                self.current_index = Some(self.tracks.len() - 1);
            }
        } else {
            self.current_index = Some(0);
        }

        self.current_track()
    }

    pub fn play_index(&mut self, index: usize) -> Option<&Track> {
        if index < self.tracks.len() {
            self.current_index = Some(index);
            self.current_track()
        } else {
            None
        }
    }

    fn random_index_excluding(&self, exclude: usize) -> usize {
        use rand::Rng;

        if self.tracks.len() <= 1 {
            0
        } else {
            let mut rng = rand::thread_rng();
            let idx = rng.gen_range(0..self.tracks.len() - 1);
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
