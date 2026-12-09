#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading { level: u8, text: String },
    Paragraph { text: String },
    BulletItem { indent: u8, text: String },
    OrderedItem { indent: u8, number: u32, text: String },
    TaskItem { indent: u8, checked: bool, text: String },
    Blockquote { text: String },
    CodeBlock { language: String, code: String },
    HorizontalRule,
    Table { headers: Vec<String>, rows: Vec<Vec<String>> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentStats {
    pub words: usize,
    pub chars: usize,
    pub lines: usize,
    pub blocks: usize,
    pub reading_minutes: usize,
    pub tasks_done: usize,
    pub tasks_total: usize,
}

impl Block {
    pub fn plain_text(&self) -> String {
        match self {
            Block::Heading { text, .. }
            | Block::Paragraph { text }
            | Block::BulletItem { text, .. }
            | Block::OrderedItem { text, .. }
            | Block::TaskItem { text, .. }
            | Block::Blockquote { text } => text.clone(),
            Block::CodeBlock { code, .. } => code.clone(),
            Block::HorizontalRule => String::new(),
            Block::Table { headers, rows } => {
                let header_line = headers.join(" ");
                let row_lines: Vec<String> = rows.iter().map(|r| r.join(" ")).collect();
                if row_lines.is_empty() {
                    header_line
                } else {
                    format!("{header_line}\n{}", row_lines.join("\n"))
                }
            }
        }
    }
}

impl Document {
    pub fn empty() -> Self {
        Self {
            blocks: vec![Block::Paragraph {
                text: String::new(),
            }],
        }
    }

    pub fn stats(&self) -> DocumentStats {
        let serialized = serialize_markdown(self);
        let words: usize = self
            .blocks
            .iter()
            .map(|b| b.plain_text().split_whitespace().count())
            .sum();
        let chars = serialized.chars().count();
        let lines = if serialized.is_empty() {
            1
        } else {
            serialized.lines().count()
        };
        let (tasks_done, tasks_total) = self.blocks.iter().fold((0usize, 0usize), |(done, total), b| {
            match b {
                Block::TaskItem { checked, .. } => (done + usize::from(*checked), total + 1),
                _ => (done, total),
            }
        });
        let reading_minutes = if words == 0 { 0 } else { words.div_ceil(220) };
        DocumentStats {
            words,
            chars,
            lines,
            blocks: self.blocks.len(),
            reading_minutes,
            tasks_done,
            tasks_total,
        }
    }
}

fn is_horizontal_rule(trimmed: &str) -> bool {
    if trimmed.len() < 3 {
        return false;
    }
    let bytes = trimmed.as_bytes();
    let first = bytes[0];
    if first != b'-' && first != b'*' && first != b'_' {
        return false;
    }
    trimmed
        .chars()
        .all(|c| c == first as char || c == ' ')
        && trimmed.chars().filter(|&c| c == first as char).count() >= 3
}

fn parse_heading(line: &str) -> Option<Block> {
    let hashes = line.bytes().take_while(|&b| b == b'#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = &line[hashes..];
    if !rest.starts_with(' ') && !rest.is_empty() {
        return None;
    }
    Some(Block::Heading {
        level: hashes as u8,
        text: rest.trim_start_matches(' ').to_string(),
    })
}

fn leading_indent(line: &str) -> (u8, &str) {
    let spaces = line.bytes().take_while(|&b| b == b' ').count();
    let tabs = line.bytes().take_while(|&b| b == b'\t').count();
    let indent = ((spaces / 2) + tabs).min(u8::MAX as usize) as u8;
    (indent, line.trim_start_matches([' ', '\t']))
}

fn parse_task_item(line: &str) -> Option<Block> {
    let (indent, rest) = leading_indent(line);
    let after_bullet = rest
        .strip_prefix("- ")
        .or_else(|| rest.strip_prefix("* "))
        .or_else(|| rest.strip_prefix("+ "))?;
    if let Some(text) = after_bullet.strip_prefix("[ ] ") {
        return Some(Block::TaskItem {
            indent,
            checked: false,
            text: text.to_string(),
        });
    }
    if let Some(text) = after_bullet
        .strip_prefix("[x] ")
        .or_else(|| after_bullet.strip_prefix("[X] "))
    {
        return Some(Block::TaskItem {
            indent,
            checked: true,
            text: text.to_string(),
        });
    }
    None
}

fn parse_bullet_item(line: &str) -> Option<Block> {
    let (indent, rest) = leading_indent(line);
    let text = rest
        .strip_prefix("- ")
        .or_else(|| rest.strip_prefix("* "))
        .or_else(|| rest.strip_prefix("+ "))?;
    Some(Block::BulletItem {
        indent,
        text: text.to_string(),
    })
}

fn parse_ordered_item(line: &str) -> Option<Block> {
    let (indent, rest) = leading_indent(line);
    let dot_idx = rest.find(". ")?;
    let digits = &rest[..dot_idx];
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let number = digits.parse::<u32>().ok()?;
    Some(Block::OrderedItem {
        indent,
        number,
        text: rest[dot_idx + 2..].to_string(),
    })
}

fn parse_table_row(line: &str) -> Option<Vec<String>> {
    let trimmed = line.trim();
    if !trimmed.starts_with('|') || !trimmed.ends_with('|') || trimmed.len() < 3 {
        return None;
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    Some(inner.split('|').map(|cell| cell.trim().to_string()).collect())
}

fn is_table_separator(line: &str) -> bool {
    let Some(cells) = parse_table_row(line) else {
        return false;
    };
    !cells.is_empty()
        && cells.iter().all(|cell| {
            let t = cell.trim_matches(':');
            !t.is_empty() && t.chars().all(|c| c == '-')
        })
}

pub fn parse_markdown(source: &str) -> Document {
    let normalized = source.replace("\r\n", "\n");
    if normalized.trim().is_empty() {
        return Document::empty();
    }

    let lines: Vec<&str> = normalized.lines().collect();
    let mut blocks = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        if let Some(lang) = trimmed.strip_prefix("```") {
            let language = lang.trim().to_string();
            i += 1;
            let mut code_lines = Vec::new();
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                code_lines.push(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                i += 1;
            }
            blocks.push(Block::CodeBlock {
                language,
                code: code_lines.join("\n"),
            });
            continue;
        }

        if i + 1 < lines.len() && is_table_separator(lines[i + 1]) {
            if let Some(headers) = parse_table_row(line) {
                i += 2;
                let mut rows = Vec::new();
                while i < lines.len() {
                    if let Some(row) = parse_table_row(lines[i]) {
                        rows.push(row);
                        i += 1;
                    } else {
                        break;
                    }
                }
                blocks.push(Block::Table { headers, rows });
                continue;
            }
        }

        if is_horizontal_rule(trimmed) {
            blocks.push(Block::HorizontalRule);
            i += 1;
            continue;
        }

        if let Some(block) = parse_heading(line)
            .or_else(|| parse_task_item(line))
            .or_else(|| parse_bullet_item(line))
            .or_else(|| parse_ordered_item(line))
        {
            blocks.push(block);
            i += 1;
            continue;
        }

        if let Some(quote) = line.strip_prefix("> ").or_else(|| line.strip_prefix('>')) {
            let mut quote_lines = vec![quote.to_string()];
            i += 1;
            while i < lines.len() {
                if let Some(next_q) = lines[i]
                    .strip_prefix("> ")
                    .or_else(|| lines[i].strip_prefix('>'))
                {
                    quote_lines.push(next_q.to_string());
                    i += 1;
                } else {
                    break;
                }
            }
            blocks.push(Block::Blockquote {
                text: quote_lines.join("\n"),
            });
            continue;
        }

        let mut para_lines = vec![line];
        i += 1;
        while i < lines.len() {
            let next = lines[i];
            let next_trimmed = next.trim();
            let starts_new_block = next_trimmed.is_empty()
                || next_trimmed.starts_with("```")
                || is_horizontal_rule(next_trimmed)
                || parse_heading(next).is_some()
                || parse_task_item(next).is_some()
                || parse_bullet_item(next).is_some()
                || parse_ordered_item(next).is_some()
                || next.starts_with('>');
            if starts_new_block {
                break;
            }
            para_lines.push(next);
            i += 1;
        }
        blocks.push(Block::Paragraph {
            text: para_lines.join("\n"),
        });
    }

    if blocks.is_empty() {
        Document::empty()
    } else {
        Document { blocks }
    }
}

fn is_list_like(block: &Block) -> bool {
    matches!(
        block,
        Block::BulletItem { .. } | Block::OrderedItem { .. } | Block::TaskItem { .. }
    )
}

fn serialize_block(block: &Block) -> String {
    match block {
        Block::Heading { level, text } => {
            let hashes = "#".repeat((*level).clamp(1, 6) as usize);
            format!("{hashes} {text}")
        }
        Block::Paragraph { text } => text.clone(),
        Block::BulletItem { indent, text } => {
            format!("{}- {text}", "  ".repeat(*indent as usize))
        }
        Block::OrderedItem {
            indent,
            number,
            text,
        } => {
            format!("{}{number}. {text}", "  ".repeat(*indent as usize))
        }
        Block::TaskItem {
            indent,
            checked,
            text,
        } => {
            let mark = if *checked { "x" } else { " " };
            format!("{}- [{mark}] {text}", "  ".repeat(*indent as usize))
        }
        Block::Blockquote { text } => text
            .lines()
            .map(|l| format!("> {l}"))
            .collect::<Vec<_>>()
            .join("\n"),
        Block::CodeBlock { language, code } => {
            format!("```{language}\n{code}\n```")
        }
        Block::HorizontalRule => "---".to_string(),
        Block::Table { headers, rows } => {
            let header_row = format!("| {} |", headers.join(" | "));
            let sep_row = format!(
                "| {} |",
                headers.iter().map(|_| "---").collect::<Vec<_>>().join(" | ")
            );
            let data_rows: Vec<String> = rows
                .iter()
                .map(|r| format!("| {} |", r.join(" | ")))
                .collect();
            let mut all = vec![header_row, sep_row];
            all.extend(data_rows);
            all.join("\n")
        }
    }
}

pub fn serialize_markdown(doc: &Document) -> String {
    if doc.blocks.len() == 1 {
        if let Block::Paragraph { text } = &doc.blocks[0] {
            if text.is_empty() {
                return String::new();
            }
        }
    }

    let mut out = String::new();
    for (idx, block) in doc.blocks.iter().enumerate() {
        if idx > 0 {
            let prev = &doc.blocks[idx - 1];
            let tight = is_list_like(prev) && is_list_like(block);
            out.push_str(if tight { "\n" } else { "\n\n" });
        }
        out.push_str(&serialize_block(block));
    }
    out
}
