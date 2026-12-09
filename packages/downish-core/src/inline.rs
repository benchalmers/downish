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

#[derive(Debug, Clone, Copy, Default)]
struct InlineFlags {
    bold: bool,
    italic: bool,
    strikethrough: bool,
}

impl InlineFlags {
    fn to_segment_style(self) -> SegmentStyle {
        if self.strikethrough {
            return SegmentStyle::Strikethrough;
        }
        match (self.bold, self.italic) {
            (true, true) => SegmentStyle::BoldItalic,
            (true, false) => SegmentStyle::Bold,
            (false, true) => SegmentStyle::Italic,
            (false, false) => SegmentStyle::Plain,
        }
    }

    fn to_inline_span(self, text: String) -> InlineSpan {
        if self.strikethrough {
            return InlineSpan::Strikethrough(text);
        }
        match (self.bold, self.italic) {
            (true, true) => InlineSpan::BoldItalic(text),
            (true, false) => InlineSpan::Bold(text),
            (false, true) => InlineSpan::Italic(text),
            (false, false) => InlineSpan::Text(text),
        }
    }
}

struct InlineMatch {
    span_end: usize,
    segments: Vec<StyledSegment>,
    spans: Vec<InlineSpan>,
}

fn find_closing_stars(input: &str, content_start: usize, delim_len: usize) -> Option<usize> {
    let bytes = input.as_bytes();
    let mut i = content_start;
    while i < bytes.len() {
        if bytes[i] != b'*' {
            i += 1;
            continue;
        }
        let run_start = i;
        while i < bytes.len() && bytes[i] == b'*' {
            i += 1;
        }
        let run_len = i - run_start;
        if run_start == content_start {
            continue;
        }
        match delim_len {
            1 => {
                if run_len == 1 {
                    return Some(run_start);
                }
                if run_len >= 3 {
                    return Some(i - 1);
                }
            }
            2 => {
                if run_len >= 2 {
                    return Some(i - 2);
                }
            }
            3 => {
                if run_len >= 3 {
                    return Some(run_start);
                }
            }
            _ => {}
        }
    }
    None
}

fn match_star_delimited(
    input: &str,
    pos: usize,
    delim_len: usize,
    flags: InlineFlags,
) -> Option<InlineMatch> {
    let bytes = input.as_bytes();
    let mut run = 0;
    while pos + run < bytes.len() && bytes[pos + run] == b'*' {
        run += 1;
    }
    if run != delim_len {
        return None;
    }
    if (delim_len == 2 && flags.bold)
        || (delim_len == 1 && flags.italic)
        || (delim_len == 3 && flags.bold && flags.italic)
    {
        return None;
    }

    let content_start = pos + delim_len;
    let content_end = find_closing_stars(input, content_start, delim_len)?;
    if content_end == content_start {
        return None;
    }
    let span_end = content_end + delim_len;
    let span_range = pos..span_end;

    let inner_flags = InlineFlags {
        bold: flags.bold || delim_len >= 2,
        italic: flags.italic || delim_len == 1 || delim_len == 3,
        strikethrough: flags.strikethrough,
    };

    let (inner_spans, inner_segments) =
        scan_inline_with_flags(input, content_start, content_end, inner_flags);

    let mut segments = Vec::with_capacity(inner_segments.len() + 2);
    segments.push(StyledSegment {
        range: pos..content_start,
        style: SegmentStyle::Delimiter,
        span_range: span_range.clone(),
    });
    segments.extend(inner_segments);
    segments.push(StyledSegment {
        range: content_end..span_end,
        style: SegmentStyle::Delimiter,
        span_range,
    });

    Some(InlineMatch {
        span_end,
        segments,
        spans: inner_spans,
    })
}

fn match_literal_delimited(
    input: &str,
    pos: usize,
    end_limit: usize,
    delim: &str,
    style: SegmentStyle,
    build_span: fn(String) -> InlineSpan,
) -> Option<InlineMatch> {
    let rest = &input[pos..end_limit];
    if !rest.starts_with(delim) {
        return None;
    }
    let content_start = pos + delim.len();
    let rel_close = input[content_start..end_limit].find(delim)?;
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
        spans: vec![build_span(content)],
    })
}

fn match_link(input: &str, pos: usize, end_limit: usize) -> Option<InlineMatch> {
    let rest = &input[pos..end_limit];
    if !rest.starts_with('[') {
        return None;
    }
    let label_start = pos + 1;
    let rel_label_end = input[label_start..end_limit].find("](")?;
    if rel_label_end == 0 {
        return None;
    }
    let label_end = label_start + rel_label_end;
    let url_start = label_end + 2;
    let rel_url_end = input[url_start..end_limit].find(')')?;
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
        spans: vec![InlineSpan::Link {
            label: input[label_start..label_end].to_string(),
            url: input[url_start..url_end].to_string(),
        }],
    })
}

fn try_match_at(
    input: &str,
    pos: usize,
    end_limit: usize,
    flags: InlineFlags,
) -> Option<InlineMatch> {
    match_literal_delimited(input, pos, end_limit, "`", SegmentStyle::Code, InlineSpan::Code)
        .or_else(|| {
            match_star_delimited(&input[..end_limit], pos, 3, flags)
        })
        .or_else(|| {
            match_star_delimited(&input[..end_limit], pos, 2, flags)
        })
        .or_else(|| {
            match_literal_delimited(
                input,
                pos,
                end_limit,
                "~~",
                SegmentStyle::Strikethrough,
                InlineSpan::Strikethrough,
            )
        })
        .or_else(|| {
            match_star_delimited(&input[..end_limit], pos, 1, flags)
        })
        .or_else(|| match_link(input, pos, end_limit))
}

fn scan_inline_with_flags(
    input: &str,
    start: usize,
    end: usize,
    flags: InlineFlags,
) -> (Vec<InlineSpan>, Vec<StyledSegment>) {
    let mut spans = Vec::new();
    let mut segments = Vec::new();
    let mut plain_start = start;
    let mut pos = start;

    while pos < end {
        if let Some(found) = try_match_at(input, pos, end, flags) {
            if plain_start < pos {
                spans.push(flags.to_inline_span(input[plain_start..pos].to_string()));
                segments.push(StyledSegment {
                    range: plain_start..pos,
                    style: flags.to_segment_style(),
                    span_range: plain_start..pos,
                });
            }
            spans.extend(found.spans);
            segments.extend(found.segments);
            pos = found.span_end;
            plain_start = pos;
            continue;
        }
        let ch_len = input[pos..end].chars().next().map_or(1, char::len_utf8);
        pos += ch_len;
    }

    if plain_start < end {
        spans.push(flags.to_inline_span(input[plain_start..end].to_string()));
        segments.push(StyledSegment {
            range: plain_start..end,
            style: flags.to_segment_style(),
            span_range: plain_start..end,
        });
    }

    (spans, segments)
}

fn scan_inline(input: &str) -> (Vec<InlineSpan>, Vec<StyledSegment>) {
    scan_inline_with_flags(input, 0, input.len(), InlineFlags::default())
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
