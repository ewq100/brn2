use std::ops::Range;
use unicode_normalization::{IsNormalized, UnicodeNormalization, is_nfc_quick};
use unicode_segmentation::UnicodeSegmentation;

// Only search text is composed. A key, link, quote or saved body always
// keeps its original bytes, including decomposed names from macOS.
pub fn fold(text: &str) -> String {
    let lower = text.to_lowercase();
    if lower.is_ascii() || is_nfc_quick(lower.chars()) == IsNormalized::Yes {
        lower
    } else {
        lower.nfc().collect()
    }
}

// Keep literal ASCII fragments, even inside a decomposed grapheme.
pub fn comparison(unicode: bool) -> fn(&str) -> String {
    if unicode { fold } else { str::to_lowercase }
}

// Put the longest clue first so the result preview, resumed question
// and recalled quote all start near the same words.
pub fn clues(terms: &[String]) -> Vec<String> {
    let mut terms: Vec<_> = terms.iter().map(|q| fold(q.trim())).collect();
    terms.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
    terms
}

// Use the same comparison for the whole query as in the library. Merge
// intersecting clues so one highlighted passage takes one jump.
pub fn ranges(line: &str, terms: &[impl AsRef<str>]) -> Vec<Range<usize>> {
    find(line, terms, usize::MAX)
}

pub fn first(line: &str, query: &str) -> Option<Range<usize>> {
    find(line, &[query], 1).pop()
}

fn merge_overlaps(next: &mut Range<usize>, prev: &mut Range<usize>) -> bool {
    if next.start >= prev.end {
        return false;
    }
    prev.end = prev.end.max(next.end);
    true
}

fn find(line: &str, terms: &[impl AsRef<str>], limit: usize) -> Vec<Range<usize>> {
    if terms.is_empty() {
        return vec![];
    }
    let compare = comparison(terms.iter().any(|q| !q.as_ref().is_ascii()));
    let lower = compare(line);
    let mut hits = vec![];
    for term in terms {
        let term = term.as_ref();
        if !term.is_empty() {
            hits.extend(
                lower
                    .match_indices(term)
                    .take(limit)
                    .map(|(i, s)| i..i + s.len()),
            );
        }
    }
    if hits.is_empty() {
        return hits;
    }
    if terms.len() > 1 {
        hits.sort_unstable_by_key(|r| r.start);
        hits.dedup_by(merge_overlaps);
    }
    if line.is_ascii() {
        return hits;
    }
    // Both lowercasing and composition change UTF-8 lengths. Walk
    // graphemes once, stopping as soon as the last hit has been mapped.
    let mut index = 0;
    let mut offset = 0;
    let mut start = 0;
    for (i, g) in line.grapheme_indices(true) {
        let next = offset
            + if g.is_ascii() {
                g.len()
            } else {
                compare(g).len()
            };
        while let Some(hit) = hits.get_mut(index) {
            if hit.start >= next {
                break;
            }
            if hit.start >= offset {
                start = i;
            }
            if hit.end > next {
                break;
            }
            *hit = start..i + g.len();
            index += 1;
        }
        if index == hits.len() {
            break;
        }
        offset = next;
    }
    hits.dedup_by(merge_overlaps);
    hits
}

// Keep the match visible, including when a lowercase expansion changes
// byte offsets. Bound excerpts without cutting a UTF-8 character.
pub fn excerpt(text: &str, needle: &str, before: usize, after: usize) -> Option<String> {
    let hit = first(text, needle)?;
    Some(excerpt_at(text, hit.start, before, after))
}

pub fn excerpt_at(text: &str, at: usize, before: usize, after: usize) -> String {
    if text.chars().nth(before.saturating_add(after)).is_none() {
        return text.to_owned();
    }
    let start = text[..at]
        .char_indices()
        .rev()
        .nth(before.saturating_sub(1))
        .map_or(0, |(i, _)| i);
    let tail = &text[at..];
    let end = tail
        .char_indices()
        .nth(after)
        .map_or(text.len(), |(i, _)| at + i);
    let mut result = String::new();
    if start != 0 {
        result.push('…');
    }
    result.push_str(&text[start..end]);
    if end < text.len() {
        result.push('…');
    }
    result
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
