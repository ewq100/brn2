use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

// Search uses the same lowercase substring rule as Notes::search. Lowercasing
// can change UTF-8 lengths, so map hits back to whole displayed graphemes.
pub(super) fn ranges(line: &str, query: &str) -> Vec<Range<usize>> {
    if query.is_empty() {
        return vec![];
    }
    let lower = line.to_lowercase();
    let mut hits = lower.match_indices(query).peekable();
    if hits.peek().is_none() {
        return vec![];
    }
    if line.is_ascii() {
        return hits.map(|(i, s)| i..i + s.len()).collect();
    }
    let mut result = vec![];
    let mut offset = 0;
    let mut start = 0;
    for (i, g) in line.grapheme_indices(true) {
        let next = offset + g.to_lowercase().len();
        while let Some(&(at, _)) = hits.peek() {
            if at >= next {
                break;
            }
            if at >= offset {
                start = i;
            }
            if at + query.len() > next {
                break;
            }
            if result.last().is_none_or(|r: &Range<usize>| r.end <= start) {
                result.push(start..i + g.len());
            }
            hits.next();
        }
        offset = next;
    }
    result
}
