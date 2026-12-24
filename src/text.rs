use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

// Search uses the same lowercase substring rule as Notes::search. Lowercasing
// can change UTF-8 lengths, so map hits back to whole displayed graphemes.
pub fn ranges(line: &str, query: &str) -> Vec<Range<usize>> {
    find(line, query, usize::MAX)
}

pub fn first(line: &str, query: &str) -> Option<Range<usize>> {
    find(line, query, 1).pop()
}

fn find(line: &str, query: &str, limit: usize) -> Vec<Range<usize>> {
    if query.is_empty() {
        return vec![];
    }
    let lower = line.to_lowercase();
    let mut hits = lower.match_indices(query).peekable();
    if hits.peek().is_none() {
        return vec![];
    }
    if line.is_ascii() {
        return hits.take(limit).map(|(i, s)| i..i + s.len()).collect();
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
                if result.len() == limit {
                    return result;
                }
            }
            hits.next();
        }
        offset = next;
    }
    result
}

// Keep the match visible, including when a lowercase expansion changes
// byte offsets. Bound excerpts without cutting a UTF-8 character.
pub fn excerpt(text: &str, needle: &str, before: usize, after: usize) -> Option<String> {
    let hit = first(text, needle)?;
    let start = text[..hit.start]
        .char_indices()
        .rev()
        .nth(before.saturating_sub(1))
        .map_or(0, |(i, _)| i);
    let tail = &text[hit.start..];
    let end = tail
        .char_indices()
        .nth(after)
        .map_or(text.len(), |(i, _)| hit.start + i);
    let mut result = String::new();
    if start != 0 {
        result.push('…');
    }
    result.push_str(&text[start..end]);
    if end < text.len() {
        result.push('…');
    }
    Some(result)
}

// Local quotations and context sent to clients use the same excerpts.
pub fn passage(text: &str, needle: Option<&str>) -> String {
    if let Some(hit) = needle.and_then(|s| excerpt(text, s, 160, 440)) {
        return hit;
    }
    let mut chars = text.char_indices();
    match (chars.nth(300), chars.nth_back(299)) {
        (Some((head, _)), Some((tail, _))) => {
            format!("{} […] {}", &text[..head], &text[tail..])
        }
        _ => text.to_owned(),
    }
}
