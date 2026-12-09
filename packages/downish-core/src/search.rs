use crate::markdown::Document;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMatch {
    pub block_index: usize,
    pub start: usize,
    pub end: usize,
}

pub fn find_matches(doc: &Document, query: &str) -> Vec<SearchMatch> {
    if query.is_empty() {
        return Vec::new();
    }
    let needle = query.to_lowercase();

    doc.blocks
        .iter()
        .enumerate()
        .flat_map(|(block_index, block)| {
            let haystack = block.plain_text().to_lowercase();
            haystack
                .match_indices(&needle)
                .map(|(start, matched)| SearchMatch {
                    block_index,
                    start,
                    end: start + matched.len(),
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

pub fn next_match_index(current: Option<usize>, total: usize) -> Option<usize> {
    if total == 0 {
        return None;
    }
    Some(match current {
        Some(idx) => (idx + 1) % total,
        None => 0,
    })
}

pub fn prev_match_index(current: Option<usize>, total: usize) -> Option<usize> {
    if total == 0 {
        return None;
    }
    Some(match current {
        Some(0) | None => total - 1,
        Some(idx) => idx - 1,
    })
}
