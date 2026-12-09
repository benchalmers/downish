use std::ops::Range;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InlineSpan {
    Text(String),
    Bold(String),
    Italic(String),
    BoldItalic(String),
    Code(String),
    Strikethrough(String),
    Link { label: String, url: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentStyle {
    Plain,
    Delimiter,
    Bold,
    Italic,
    BoldItalic,
    Code,
    Strikethrough,
    LinkLabel,
    LinkUrl,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyledSegment {
    pub range: Range<usize>,
    pub style: SegmentStyle,
    pub span_range: Range<usize>,
}

struct InlineMatch {
    span_end: usize,
    segments: Vec<StyledSegment>,
    span: InlineSpan,
}

fn match_delimited(
    input: &str,
    pos: usize,
    delim: &str,
    style: SegmentStyle,
    build_span: fn(String) -> InlineSpan,
) -> Option<InlineMatch> {
    let rest = &input[pos..];
    if !rest.starts_with(delim) {
        return None;
    }
    let content_start = pos + delim.len();
    let rel_close = input[content_start..].find(delim)?;
    if rel_close == 0 {
        return None;
    }
    let content_end = content_start + rel_close;
    let span_end = content_end + delim.len();
    let span_range = pos..span_end;
    let content = input[content_start..content_end].to_string();

    Some(InlineMatch {
        span_end,
        segments: vec![
            StyledSegment {
                range: pos..content_start,
                style: SegmentStyle::Delimiter,
                span_range: span_range.clone(),
            },
            StyledSegment {
                range: content_start..content_end,
                style,
                span_range: span_range.clone(),
            },
            StyledSegment {
                range: content_end..span_end,
                style: SegmentStyle::Delimiter,
                span_range,
            },
        ],
        span: build_span(content),
    })
}

fn match_link(input: &str, pos: usize) -> Option<InlineMatch> {
    let rest = &input[pos..];
    if !rest.starts_with('[') {
        return None;
    }
    let label_start = pos + 1;
    let rel_label_end = input[label_start..].find("](")?;
    if rel_label_end == 0 {
        return None;
    }
    let label_end = label_start + rel_label_end;
    let url_start = label_end + 2;
    let rel_url_end = input[url_start..].find(')')?;
    let url_end = url_start + rel_url_end;
    let span_end = url_end + 1;
    let span_range = pos..span_end;

    Some(InlineMatch {
        span_end,
        segments: vec![
            StyledSegment {
                range: pos..label_start,
                style: SegmentStyle::Delimiter,
                span_range: span_range.clone(),
            },
            StyledSegment {
                range: label_start..label_end,
                style: SegmentStyle::LinkLabel,
                span_range: span_range.clone(),
            },
            StyledSegment {
                range: label_end..url_start,
                style: SegmentStyle::Delimiter,
                span_range: span_range.clone(),
            },
            StyledSegment {
                range: url_start..url_end,
                style: SegmentStyle::LinkUrl,
                span_range: span_range.clone(),
            },
            StyledSegment {
                range: url_end..span_end,
                style: SegmentStyle::Delimiter,
                span_range,
            },
        ],
        span: InlineSpan::Link {
            label: input[label_start..label_end].to_string(),
            url: input[url_start..url_end].to_string(),
        },
    })
}

fn try_match_at(input: &str, pos: usize) -> Option<InlineMatch> {
    match_delimited(input, pos, "`", SegmentStyle::Code, InlineSpan::Code)
        .or_else(|| match_delimited(input, pos, "***", SegmentStyle::BoldItalic, InlineSpan::BoldItalic))
        .or_else(|| match_delimited(input, pos, "**", SegmentStyle::Bold, InlineSpan::Bold))
        .or_else(|| match_delimited(input, pos, "~~", SegmentStyle::Strikethrough, InlineSpan::Strikethrough))
        .or_else(|| match_delimited(input, pos, "*", SegmentStyle::Italic, InlineSpan::Italic))
        .or_else(|| match_link(input, pos))
}

fn scan_inline(input: &str) -> (Vec<InlineSpan>, Vec<StyledSegment>) {
    let mut spans = Vec::new();
    let mut segments = Vec::new();
    let mut plain_start = 0;
    let mut pos = 0;

    while pos < input.len() {
        if let Some(found) = try_match_at(input, pos) {
            if plain_start < pos {
                spans.push(InlineSpan::Text(input[plain_start..pos].to_string()));
                segments.push(StyledSegment {
                    range: plain_start..pos,
                    style: SegmentStyle::Plain,
                    span_range: plain_start..pos,
                });
            }
            spans.push(found.span);
            segments.extend(found.segments);
            pos = found.span_end;
            plain_start = pos;
            continue;
        }
        let ch_len = input[pos..].chars().next().map_or(1, char::len_utf8);
        pos += ch_len;
    }

    if plain_start < input.len() {
        spans.push(InlineSpan::Text(input[plain_start..].to_string()));
        segments.push(StyledSegment {
            range: plain_start..input.len(),
            style: SegmentStyle::Plain,
            span_range: plain_start..input.len(),
        });
    }

    (spans, segments)
}

pub fn parse_inline(input: &str) -> Vec<InlineSpan> {
    scan_inline(input).0
}

pub fn tokenize_inline_segments(input: &str) -> Vec<StyledSegment> {
    scan_inline(input).1
}

pub fn display_char_idx_to_raw_char_idx(raw: &str, display_char_idx: usize) -> usize {
    let mut visible_count = 0usize;
    let mut raw_count = 0usize;

    for seg in tokenize_inline_segments(raw) {
        let seg_chars = raw[seg.range.clone()].chars().count();
        let is_visible = !matches!(seg.style, SegmentStyle::Delimiter | SegmentStyle::LinkUrl);

        if !is_visible {
            raw_count += seg_chars;
            continue;
        }

        if display_char_idx < visible_count + seg_chars {
            let offset = display_char_idx.saturating_sub(visible_count);
            return raw_count + offset;
        }

        visible_count += seg_chars;
        raw_count += seg_chars;
    }

    raw_count
}

fn clamp_char_boundary(text: &str, idx: usize) -> usize {
    let mut clamped = idx.min(text.len());
    while clamped > 0 && !text.is_char_boundary(clamped) {
        clamped -= 1;
    }
    clamped
}

pub fn toggle_inline_wrap(
    text: &str,
    start: usize,
    end: usize,
    marker: &str,
) -> (String, usize, usize) {
    let (raw_start, raw_end) = if start <= end { (start, end) } else { (end, start) };
    let s = clamp_char_boundary(text, raw_start);
    let e = clamp_char_boundary(text, raw_end);
    let m = marker.len();

    let wrapped_outside = s >= m
        && e + m <= text.len()
        && text.is_char_boundary(s - m)
        && text.is_char_boundary(e + m)
        && &text[s - m..s] == marker
        && &text[e..e + m] == marker;

    if wrapped_outside {
        let mut out = String::with_capacity(text.len() - 2 * m);
        out.push_str(&text[..s - m]);
        out.push_str(&text[s..e]);
        out.push_str(&text[e + m..]);
        return (out, s - m, e - m);
    }

    let mut out = String::with_capacity(text.len() + 2 * m);
    out.push_str(&text[..s]);
    out.push_str(marker);
    out.push_str(&text[s..e]);
    out.push_str(marker);
    out.push_str(&text[e..]);
    (out, s + m, e + m)
}

pub fn insert_markdown_link(
    text: &str,
    start: usize,
    end: usize,
    url: &str,
) -> (String, usize, usize) {
    let (raw_start, raw_end) = if start <= end { (start, end) } else { (end, start) };
    let s = clamp_char_boundary(text, raw_start);
    let e = clamp_char_boundary(text, raw_end);
    let selected = &text[s..e];
    let label = if selected.is_empty() { "link" } else { selected };
    let inserted = format!("[{label}]({url})");

    let mut out = String::with_capacity(text.len() + inserted.len());
    out.push_str(&text[..s]);
    out.push_str(&inserted);
    out.push_str(&text[e..]);

    let new_start = s + 1;
    let new_end = new_start + label.len();
    (out, new_start, new_end)
}

pub fn smart_paste_url(
    text: &str,
    start: usize,
    end: usize,
    pasted: &str,
) -> Option<(String, usize, usize)> {
    let trimmed = pasted.trim();
    if trimmed.is_empty() || trimmed.contains(char::is_whitespace) {
        return None;
    }
    let is_http_url = trimmed.starts_with("https://") || trimmed.starts_with("http://");
    if !is_http_url {
        return None;
    }
    let (raw_start, raw_end) = if start <= end { (start, end) } else { (end, start) };
    let s = clamp_char_boundary(text, raw_start);
    let e = clamp_char_boundary(text, raw_end);
    if s == e {
        return None;
    }
    Some(insert_markdown_link(text, s, e, trimmed))
}
