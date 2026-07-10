use crate::library::Track;
use pinyin::ToPinyin;

pub struct SearchDoc {
    pub track_index: usize,
    pub original: String,
    pub pinyin_spaced: String,
    pub pinyin_compact: String,
    pub initials: String,
}

impl SearchDoc {
    fn matches(&self, token: &str) -> bool {
        self.original.contains(token)
            || self.pinyin_spaced.contains(token)
            || self.pinyin_compact.contains(token)
            || self.initials.contains(token)
    }
}

pub struct SearchIndex {
    docs: Vec<SearchDoc>,
}

impl SearchIndex {
    pub fn empty() -> Self {
        Self { docs: Vec::new() }
    }

    pub fn build(tracks: &[Track]) -> Self {
        Self {
            docs: tracks
                .iter()
                .enumerate()
                .map(|(i, track)| build_doc(track, i))
                .collect(),
        }
    }

    pub fn search(&self, query: &str) -> Vec<usize> {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return (0..self.docs.len()).collect();
        }
        let tokens: Vec<&str> = query.split_whitespace().collect();
        self.docs
            .iter()
            .filter(|doc| tokens.iter().all(|token| doc.matches(token)))
            .map(|doc| doc.track_index)
            .collect()
    }

    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.docs.len()
    }
}

fn build_doc(track: &Track, index: usize) -> SearchDoc {
    let mut original = String::new();
    let mut pinyin_spaced = String::new();
    let mut pinyin_compact = String::new();
    let mut initials = String::new();

    if let Some(title) = &track.title {
        index_text(
            title,
            &mut original,
            &mut pinyin_spaced,
            &mut pinyin_compact,
            &mut initials,
        );
    }
    if let Some(artist) = &track.artist {
        index_text(
            artist,
            &mut original,
            &mut pinyin_spaced,
            &mut pinyin_compact,
            &mut initials,
        );
    }
    if let Some(album) = &track.album {
        index_text(
            album,
            &mut original,
            &mut pinyin_spaced,
            &mut pinyin_compact,
            &mut initials,
        );
    }
    if let Some(path) = track.file_path() {
        index_text(
            &path.display().to_string(),
            &mut original,
            &mut pinyin_spaced,
            &mut pinyin_compact,
            &mut initials,
        );
    }
    index_text(
        &track.display_title(),
        &mut original,
        &mut pinyin_spaced,
        &mut pinyin_compact,
        &mut initials,
    );

    SearchDoc {
        track_index: index,
        original,
        pinyin_spaced,
        pinyin_compact,
        initials,
    }
}

fn index_text(
    text: &str,
    original: &mut String,
    pinyin_spaced: &mut String,
    pinyin_compact: &mut String,
    initials: &mut String,
) {
    for c in text.chars() {
        let lowered = c.to_lowercase().collect::<String>();
        original.push_str(&lowered);

        if let Some(py) = c.to_pinyin() {
            let plain = py.plain();
            pinyin_spaced.push_str(plain);
            pinyin_spaced.push(' ');
            pinyin_compact.push_str(plain);
            initials.push_str(py.first_letter());
        } else {
            pinyin_spaced.push_str(&lowered);
            pinyin_compact.push_str(&lowered);
            initials.push_str(&lowered);
        }
    }

    original.push(' ');
    pinyin_spaced.push(' ');
    pinyin_compact.push(' ');
    initials.push(' ');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{Source, Track};
    use std::path::PathBuf;

    fn track(title: &str, artist: Option<&str>, album: Option<&str>) -> Track {
        Track {
            source: Source::LocalFile(PathBuf::from("/tmp/song.flc")),
            title: Some(title.to_string()),
            artist: artist.map(|s| s.to_string()),
            album: album.map(|s| s.to_string()),
            duration: None,
        }
    }

    #[test]
    fn search_matches_original_chinese() {
        let index = SearchIndex::build(&[track("周杰伦", None, None)]);
        assert_eq!(index.search("周杰伦"), vec![0]);
    }

    #[test]
    fn search_matches_pinyin_compact() {
        let index = SearchIndex::build(&[track("周杰伦", None, None)]);
        assert_eq!(index.search("zhoujielun"), vec![0]);
    }

    #[test]
    fn search_matches_initials() {
        let index = SearchIndex::build(&[track("周杰伦", None, None)]);
        assert_eq!(index.search("zjl"), vec![0]);
    }

    #[test]
    fn search_matches_pinyin_spaced() {
        let index = SearchIndex::build(&[track("周杰伦", None, None)]);
        assert_eq!(index.search("zhou jie lun"), vec![0]);
    }

    #[test]
    fn search_matches_mixed_chinese_english() {
        let index = SearchIndex::build(&[track("周杰伦live", None, None)]);
        assert_eq!(index.search("zjl"), vec![0]);
        assert_eq!(index.search("live"), vec![0]);
        assert_eq!(index.search("zhoujielunlive"), vec![0]);
    }

    #[test]
    fn search_matches_multiple_tokens() {
        let index = SearchIndex::build(&[track("晴天", Some("周杰伦"), None)]);
        assert_eq!(index.search("qing zjl"), vec![0]);
    }

    #[test]
    fn search_matches_artist_field() {
        let index = SearchIndex::build(&[track("晴天", Some("周杰伦"), None)]);
        assert_eq!(index.search("zhoujielun"), vec![0]);
    }

    #[test]
    fn search_empty_query_returns_all() {
        let index = SearchIndex::build(&[track("a", None, None), track("b", None, None)]);
        assert_eq!(index.search(""), vec![0, 1]);
    }

    #[test]
    fn search_no_match_returns_empty() {
        let index = SearchIndex::build(&[track("周杰伦", None, None)]);
        assert!(index.search("nobody").is_empty());
    }

    #[test]
    fn search_preserves_order() {
        let tracks = vec![
            track("b", None, None),
            track("a", None, None),
            track("ab", None, None),
        ];
        let index = SearchIndex::build(&tracks);
        assert_eq!(index.search("a"), vec![1, 2]);
    }
}
