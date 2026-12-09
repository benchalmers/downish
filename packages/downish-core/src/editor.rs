use crate::markdown::{Block, Document};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    Heading(u8),
    BulletItem,
    OrderedItem,
    TaskItem,
    Blockquote,
    CodeBlock,
    HorizontalRule,
}

pub fn detect_block_shortcut(text: &str) -> Option<Block> {
    let trimmed = text.trim();
    if trimmed == "---" || trimmed == "***" || trimmed == "___" {
        return Some(Block::HorizontalRule);
    }

    if let Some(lang) = text.strip_prefix("```") {
        return Some(Block::CodeBlock {
            language: lang.trim().to_string(),
            code: String::new(),
        });
    }

    let hashes = text.bytes().take_while(|&b| b == b'#').count();
    if (1..=6).contains(&hashes) {
        if let Some(rest) = text[hashes..].strip_prefix(' ') {
            return Some(Block::Heading {
                level: hashes as u8,
                text: rest.to_string(),
            });
        }
    }

    if let Some(rest) = text
        .strip_prefix("- [ ] ")
        .or_else(|| text.strip_prefix("* [ ] "))
    {
        return Some(Block::TaskItem {
            indent: 0,
            checked: false,
            text: rest.to_string(),
        });
    }

    if let Some(rest) = text
        .strip_prefix("- [x] ")
        .or_else(|| text.strip_prefix("- [X] "))
        .or_else(|| text.strip_prefix("* [x] "))
        .or_else(|| text.strip_prefix("* [X] "))
    {
        return Some(Block::TaskItem {
            indent: 0,
            checked: true,
            text: rest.to_string(),
        });
    }

    if let Some(rest) = text
        .strip_prefix("- ")
        .or_else(|| text.strip_prefix("* "))
        .or_else(|| text.strip_prefix("+ "))
    {
        return Some(Block::BulletItem {
            indent: 0,
            text: rest.to_string(),
        });
    }

    if let Some(dot_idx) = text.find(". ") {
        let digits = &text[..dot_idx];
        if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
            if let Ok(number) = digits.parse::<u32>() {
                return Some(Block::OrderedItem {
                    indent: 0,
                    number,
                    text: text[dot_idx + 2..].to_string(),
                });
            }
        }
    }

    if let Some(rest) = text.strip_prefix("> ") {
        return Some(Block::Blockquote {
            text: rest.to_string(),
        });
    }

    None
}

fn clamp_boundary(text: &str, idx: usize) -> usize {
    let mut pos = idx.min(text.len());
    while pos > 0 && !text.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

pub fn split_block(doc: &Document, index: usize, split_at: usize) -> (Document, usize) {
    let Some(block) = doc.blocks.get(index) else {
        return (doc.clone(), index);
    };

    let mut blocks = doc.blocks.clone();
    match block {
        Block::BulletItem { indent, text } => {
            if text.is_empty() {
                blocks[index] = Block::Paragraph {
                    text: String::new(),
                };
                return (Document { blocks }, index);
            }
            let pos = clamp_boundary(text, split_at);
            blocks[index] = Block::BulletItem {
                indent: *indent,
                text: text[..pos].to_string(),
            };
            blocks.insert(
                index + 1,
                Block::BulletItem {
                    indent: *indent,
                    text: text[pos..].to_string(),
                },
            );
            (Document { blocks }, index + 1)
        }
        Block::OrderedItem {
            indent,
            number,
            text,
        } => {
            if text.is_empty() {
                blocks[index] = Block::Paragraph {
                    text: String::new(),
                };
                return (Document { blocks }, index);
            }
            let pos = clamp_boundary(text, split_at);
            blocks[index] = Block::OrderedItem {
                indent: *indent,
                number: *number,
                text: text[..pos].to_string(),
            };
            blocks.insert(
                index + 1,
                Block::OrderedItem {
                    indent: *indent,
                    number: number.saturating_add(1),
                    text: text[pos..].to_string(),
                },
            );
            (Document { blocks }, index + 1)
        }
        Block::TaskItem {
            indent,
            checked,
            text,
        } => {
            if text.is_empty() {
                blocks[index] = Block::Paragraph {
                    text: String::new(),
                };
                return (Document { blocks }, index);
            }
            let pos = clamp_boundary(text, split_at);
            blocks[index] = Block::TaskItem {
                indent: *indent,
                checked: *checked,
                text: text[..pos].to_string(),
            };
            blocks.insert(
                index + 1,
                Block::TaskItem {
                    indent: *indent,
                    checked: false,
                    text: text[pos..].to_string(),
                },
            );
            (Document { blocks }, index + 1)
        }
        Block::Heading { level, text } => {
            let pos = clamp_boundary(text, split_at);
            blocks[index] = Block::Heading {
                level: *level,
                text: text[..pos].to_string(),
            };
            blocks.insert(
                index + 1,
                Block::Paragraph {
                    text: text[pos..].to_string(),
                },
            );
            (Document { blocks }, index + 1)
        }
        Block::Paragraph { text } => {
            let pos = clamp_boundary(text, split_at);
            blocks[index] = Block::Paragraph {
                text: text[..pos].to_string(),
            };
            blocks.insert(
                index + 1,
                Block::Paragraph {
                    text: text[pos..].to_string(),
                },
            );
            (Document { blocks }, index + 1)
        }
        Block::Blockquote { text } => {
            if text.is_empty() {
                blocks[index] = Block::Paragraph {
                    text: String::new(),
                };
                return (Document { blocks }, index);
            }
            let pos = clamp_boundary(text, split_at);
            blocks[index] = Block::Blockquote {
                text: text[..pos].to_string(),
            };
            blocks.insert(
                index + 1,
                Block::Paragraph {
                    text: text[pos..].to_string(),
                },
            );
            (Document { blocks }, index + 1)
        }
        Block::HorizontalRule | Block::CodeBlock { .. } | Block::Table { .. } => {
            blocks.insert(
                index + 1,
                Block::Paragraph {
                    text: String::new(),
                },
            );
            (Document { blocks }, index + 1)
        }
    }
}

fn append_text(block: &Block, suffix: &str) -> Option<(Block, usize)> {
    match block {
        Block::Heading { level, text } => {
            let col = text.len();
            Some((
                Block::Heading {
                    level: *level,
                    text: format!("{text}{suffix}"),
                },
                col,
            ))
        }
        Block::Paragraph { text } => {
            let col = text.len();
            Some((
                Block::Paragraph {
                    text: format!("{text}{suffix}"),
                },
                col,
            ))
        }
        Block::BulletItem { indent, text } => {
            let col = text.len();
            Some((
                Block::BulletItem {
                    indent: *indent,
                    text: format!("{text}{suffix}"),
                },
                col,
            ))
        }
        Block::OrderedItem {
            indent,
            number,
            text,
        } => {
            let col = text.len();
            Some((
                Block::OrderedItem {
                    indent: *indent,
                    number: *number,
                    text: format!("{text}{suffix}"),
                },
                col,
            ))
        }
        Block::TaskItem {
            indent,
            checked,
            text,
        } => {
            let col = text.len();
            Some((
                Block::TaskItem {
                    indent: *indent,
                    checked: *checked,
                    text: format!("{text}{suffix}"),
                },
                col,
            ))
        }
        Block::Blockquote { text } => {
            let col = text.len();
            Some((
                Block::Blockquote {
                    text: format!("{text}{suffix}"),
                },
                col,
            ))
        }
        Block::CodeBlock { .. } | Block::HorizontalRule | Block::Table { .. } => None,
    }
}

pub fn merge_with_previous(doc: &Document, index: usize) -> (Document, usize, usize) {
    let Some(current) = doc.blocks.get(index) else {
        return (doc.clone(), index, 0);
    };

    let mut blocks = doc.blocks.clone();
    match current {
        Block::Heading { text, .. }
        | Block::BulletItem { text, .. }
        | Block::OrderedItem { text, .. }
        | Block::TaskItem { text, .. }
        | Block::Blockquote { text } => {
            blocks[index] = Block::Paragraph { text: text.clone() };
            return (Document { blocks }, index, 0);
        }
        Block::HorizontalRule => {
            if blocks.len() > 1 {
                blocks.remove(index);
                let target = index.saturating_sub(1);
                return (Document { blocks }, target, 0);
            }
            blocks[index] = Block::Paragraph {
                text: String::new(),
            };
            return (Document { blocks }, 0, 0);
        }
        Block::Paragraph { text } => {
            if index == 0 {
                return (doc.clone(), 0, 0);
            }
            let prev = &blocks[index - 1];
            if let Some((merged, col)) = append_text(prev, text) {
                blocks[index - 1] = merged;
                blocks.remove(index);
                return (Document { blocks }, index - 1, col);
            }
            if text.is_empty() {
                blocks.remove(index);
                return (Document { blocks }, index - 1, 0);
            }
            (doc.clone(), index, 0)
        }
        Block::CodeBlock { code, .. } => {
            if code.is_empty() {
                blocks[index] = Block::Paragraph {
                    text: String::new(),
                };
            }
            (Document { blocks }, index, 0)
        }
        Block::Table { .. } => (doc.clone(), index, 0),
    }
}

pub fn toggle_task(doc: &Document, index: usize) -> Document {
    let blocks = doc
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| match (i == index, b) {
            (
                true,
                Block::TaskItem {
                    indent,
                    checked,
                    text,
                },
            ) => Block::TaskItem {
                indent: *indent,
                checked: !checked,
                text: text.clone(),
            },
            _ => b.clone(),
        })
        .collect();
    Document { blocks }
}

pub fn convert_block_type(doc: &Document, index: usize, target: BlockKind) -> Document {
    let Some(existing) = doc.blocks.get(index) else {
        return doc.clone();
    };
    let text = existing.plain_text();
    let replacement = match target {
        BlockKind::Paragraph => Block::Paragraph { text },
        BlockKind::Heading(level) => Block::Heading {
            level: level.clamp(1, 6),
            text,
        },
        BlockKind::BulletItem => Block::BulletItem { indent: 0, text },
        BlockKind::OrderedItem => Block::OrderedItem {
            indent: 0,
            number: 1,
            text,
        },
        BlockKind::TaskItem => Block::TaskItem {
            indent: 0,
            checked: false,
            text,
        },
        BlockKind::Blockquote => Block::Blockquote { text },
        BlockKind::CodeBlock => Block::CodeBlock {
            language: String::new(),
            code: text,
        },
        BlockKind::HorizontalRule => Block::HorizontalRule,
    };

    let blocks = doc
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| if i == index { replacement.clone() } else { b.clone() })
        .collect();
    Document { blocks }
}

pub fn ensure_trailing_paragraph(doc: &Document) -> (Document, usize) {
    if let Some(Block::Paragraph { .. }) = doc.blocks.last() {
        return (doc.clone(), doc.blocks.len() - 1);
    }
    let mut blocks = doc.blocks.clone();
    blocks.push(Block::Paragraph {
        text: String::new(),
    });
    let last_idx = blocks.len() - 1;
    (Document { blocks }, last_idx)
}

pub fn exit_block_below(doc: &Document, index: usize) -> (Document, usize) {
    if index + 1 < doc.blocks.len() {
        return (doc.clone(), index + 1);
    }
    let mut blocks = doc.blocks.clone();
    blocks.push(Block::Paragraph {
        text: String::new(),
    });
    let next_idx = blocks.len() - 1;
    (Document { blocks }, next_idx)
}

pub fn add_table_row(doc: &Document, index: usize) -> Document {
    let blocks = doc
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| match (i == index, b) {
            (true, Block::Table { headers, rows }) => {
                let mut next_rows = rows.clone();
                next_rows.push(vec![String::new(); headers.len().max(1)]);
                Block::Table {
                    headers: headers.clone(),
                    rows: next_rows,
                }
            }
            _ => b.clone(),
        })
        .collect();
    Document { blocks }
}

pub fn add_table_column(doc: &Document, index: usize, header: &str) -> Document {
    let blocks = doc
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| match (i == index, b) {
            (true, Block::Table { headers, rows }) => {
                let mut next_headers = headers.clone();
                next_headers.push(header.to_string());
                let next_rows = rows
                    .iter()
                    .map(|row| {
                        let mut r = row.clone();
                        r.push(String::new());
                        r
                    })
                    .collect();
                Block::Table {
                    headers: next_headers,
                    rows: next_rows,
                }
            }
            _ => b.clone(),
        })
        .collect();
    Document { blocks }
}

fn block_inline_text(block: &Block) -> Option<&str> {
    match block {
        Block::Heading { text, .. }
        | Block::Paragraph { text }
        | Block::BulletItem { text, .. }
        | Block::OrderedItem { text, .. }
        | Block::TaskItem { text, .. }
        | Block::Blockquote { text } => Some(text.as_str()),
        Block::CodeBlock { .. } | Block::HorizontalRule | Block::Table { .. } => None,
    }
}

fn is_wrapped_with(text: &str, marker: &str) -> bool {
    text.len() >= marker.len() * 2 && text.starts_with(marker) && text.ends_with(marker)
}

fn replace_inline_text(block: &Block, new_text: String) -> Block {
    match block {
        Block::Heading { level, .. } => Block::Heading {
            level: *level,
            text: new_text,
        },
        Block::Paragraph { .. } => Block::Paragraph { text: new_text },
        Block::BulletItem { indent, .. } => Block::BulletItem {
            indent: *indent,
            text: new_text,
        },
        Block::OrderedItem { indent, number, .. } => Block::OrderedItem {
            indent: *indent,
            number: *number,
            text: new_text,
        },
        Block::TaskItem {
            indent, checked, ..
        } => Block::TaskItem {
            indent: *indent,
            checked: *checked,
            text: new_text,
        },
        Block::Blockquote { .. } => Block::Blockquote { text: new_text },
        _ => block.clone(),
    }
}

pub fn toggle_inline_wrap_across_blocks(
    doc: &Document,
    start_block: usize,
    end_block: usize,
    marker: &str,
) -> Document {
    if doc.blocks.is_empty() || marker.is_empty() {
        return doc.clone();
    }
    let last_valid = doc.blocks.len() - 1;
    let lo = start_block.min(end_block).min(last_valid);
    let hi = start_block.max(end_block).min(last_valid);

    let non_empty_texts: Vec<&str> = doc.blocks[lo..=hi]
        .iter()
        .filter_map(block_inline_text)
        .filter(|t| !t.is_empty())
        .collect();

    if non_empty_texts.is_empty() {
        return doc.clone();
    }

    let unwrap_all = non_empty_texts.iter().all(|t| is_wrapped_with(t, marker));
    let m = marker.len();

    let blocks = doc
        .blocks
        .iter()
        .enumerate()
        .map(|(i, block)| {
            if i < lo || i > hi {
                return block.clone();
            }
            let Some(text) = block_inline_text(block) else {
                return block.clone();
            };
            if text.is_empty() {
                return block.clone();
            }
            let updated = if unwrap_all {
                text[m..text.len() - m].to_string()
            } else if is_wrapped_with(text, marker) {
                text.to_string()
            } else {
                format!("{marker}{text}{marker}")
            };
            replace_inline_text(block, updated)
        })
        .collect();

    Document { blocks }
}

pub fn update_block_text(doc: &Document, index: usize, new_text: String) -> Document {
    let blocks = doc
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| {
            if i != index {
                return b.clone();
            }
            match b {
                Block::Heading { level, .. } => Block::Heading {
                    level: *level,
                    text: new_text.clone(),
                },
                Block::Paragraph { .. } => Block::Paragraph {
                    text: new_text.clone(),
                },
                Block::BulletItem { indent, .. } => Block::BulletItem {
                    indent: *indent,
                    text: new_text.clone(),
                },
                Block::OrderedItem { indent, number, .. } => Block::OrderedItem {
                    indent: *indent,
                    number: *number,
                    text: new_text.clone(),
                },
                Block::TaskItem {
                    indent, checked, ..
                } => Block::TaskItem {
                    indent: *indent,
                    checked: *checked,
                    text: new_text.clone(),
                },
                Block::Blockquote { .. } => Block::Blockquote {
                    text: new_text.clone(),
                },
                Block::CodeBlock { language, .. } => Block::CodeBlock {
                    language: language.clone(),
                    code: new_text.clone(),
                },
                Block::HorizontalRule => Block::HorizontalRule,
                Block::Table { headers, rows } => Block::Table {
                    headers: headers.clone(),
                    rows: rows.clone(),
                },
            }
        })
        .collect();
    Document { blocks }
}
