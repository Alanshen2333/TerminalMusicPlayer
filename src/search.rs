//! 拼音搜索索引。
//!
//! 为曲库建立多种文本形式的索引（原文、带空格拼音、连续拼音、首字母），
//! 支持中文、拼音、首字母以及它们的混合搜索。

use crate::library::Track;
use pinyin::ToPinyin;

/// 一首歌曲的搜索文档，保存多种可用于匹配的形式。
pub struct SearchDoc {
    /// 该文档在原始曲目数组中的下标。
    pub track_index: usize,
    /// 原始小写文本（含中文）。
    pub original: String,
    /// 拼音用空格分隔的形式，例如 "zhou jie lun"。
    pub pinyin_spaced: String,
    /// 拼音连续拼接的形式，例如 "zhoujielun"。
    pub pinyin_compact: String,
    /// 每个字的首字母，例如 "zjl"。
    pub initials: String,
}

impl SearchDoc {
    /// 判断当前文档是否匹配一个搜索 token。
    fn matches(&self, token: &str) -> bool {
        self.original.contains(token)
            || self.pinyin_spaced.contains(token)
            || self.pinyin_compact.contains(token)
            || self.initials.contains(token)
    }
}

/// 曲目搜索索引。
pub struct SearchIndex {
    docs: Vec<SearchDoc>,
}

impl SearchIndex {
    /// 构建一个空索引。
    pub fn empty() -> Self {
        Self { docs: Vec::new() }
    }

    /// 从曲目列表构建索引。
    pub fn build(tracks: &[Track]) -> Self {
        Self {
            docs: tracks
                .iter()
                .enumerate()
                .map(|(i, track)| build_doc(track, i))
                .collect(),
        }
    }

    /// 执行搜索，返回匹配曲目在原数组中的下标列表。
    ///
    /// 空查询返回所有曲目。多个 token 之间是“与”关系，必须全部满足才匹配。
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

/// 为一首歌曲构建 SearchDoc，合并标题、艺术家、专辑和文件路径的文本。
fn build_doc(track: &Track, index: usize) -> SearchDoc {
    let mut original = String::new();
    let mut pinyin_spaced = String::new();
    let mut pinyin_compact = String::new();
    let mut initials = String::new();

    // 把这些字段都纳入索引，方便从任意信息中搜索到歌曲。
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
    // 再索引一次 display_title，确保“艺术家 - 标题”组合形式也能被搜到。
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

/// 将一段文本追加到四种索引形式中。
///
/// 中文字符会转成拼音；非中文字符保持小写原样。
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
            // 带空格拼音，例如 "zhou jie lun"
            pinyin_spaced.push_str(plain);
            pinyin_spaced.push(' ');
            // 连续拼音，例如 "zhoujielun"
            pinyin_compact.push_str(plain);
            // 首字母，例如 "zjl"
            initials.push_str(py.first_letter());
        } else {
            // 非中文字符同时进入拼音字段，支持中英文混搜。
            pinyin_spaced.push_str(&lowered);
            pinyin_compact.push_str(&lowered);
            initials.push_str(&lowered);
        }
    }

    // 每个字段末尾加空格，防止相邻字段粘连产生意外匹配。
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
