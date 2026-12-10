use std::path::PathBuf;

use downish_core::editor::{
    BlockKind, add_table_column, add_table_row, convert_block_type, detect_block_shortcut,
    ensure_trailing_paragraph, exit_block_below, merge_with_previous, split_block,
    toggle_inline_wrap_across_blocks, toggle_task, update_block_text,
};
use downish_core::history::History;
use downish_core::inline::{
    InlineSpan, SegmentStyle, display_char_idx_to_raw_char_idx, insert_markdown_link, parse_inline,
    smart_paste_url, toggle_inline_wrap, tokenize_inline_segments,
};
use downish_core::markdown::{Block, Document, parse_markdown, serialize_markdown};
use downish_core::recovery::{
    capture_recovery, deserialize_recovery, restore_workspace, serialize_recovery,
};
use downish_core::search::{find_matches, next_match_index, prev_match_index};
use downish_core::strings::Strings;
use downish_core::tabs::{EditorMode, TabWorkspace};

#[test]
fn strings_loads_embedded_locale_and_formats_templates() {
    let s = Strings::load_default();
    assert_eq!(s.app_title, "Downish");
    assert_eq!(s.untitled_tab, "Untitled");
    assert_eq!(
        Strings::format_template(&s.status_words, &[("count", "42")]),
        "42 words"
    );
    assert_eq!(
        Strings::format_template(&s.find_match_counter, &[("current", "2"), ("total", "7")]),
        "2 of 7"
    );
}

#[test]
fn parse_and_serialize_markdown_blocks_roundtrip() {
    let md = [
        "# Title",
        "",
        "Hello **world** and `code`.",
        "",
        "## Subtitle",
        "",
        "- First bullet",
        "- Second bullet",
        "",
        "1. Step one",
        "2. Step two",
        "",
        "- [ ] Unchecked task",
        "- [x] Checked task",
        "",
        "> A thoughtful quote",
        "",
        "```rust",
        "fn main() {}",
        "```",
        "",
        "---",
        "",
        "| Name | Role |",
        "| --- | --- |",
        "| Ben | Author |",
    ]
    .join("\n");

    let doc = parse_markdown(&md);
    assert_eq!(doc.blocks.len(), 13);
    assert_eq!(
        doc.blocks[0],
        Block::Heading {
            level: 1,
            text: "Title".into()
        }
    );
    assert_eq!(
        doc.blocks[1],
        Block::Paragraph {
            text: "Hello **world** and `code`.".into()
        }
    );
    assert_eq!(
        doc.blocks[2],
        Block::Heading {
            level: 2,
            text: "Subtitle".into()
        }
    );
    assert_eq!(
        doc.blocks[3],
        Block::BulletItem {
            indent: 0,
            text: "First bullet".into()
        }
    );
    assert_eq!(
        doc.blocks[5],
        Block::OrderedItem {
            indent: 0,
            number: 1,
            text: "Step one".into()
        }
    );
    assert_eq!(
        doc.blocks[7],
        Block::TaskItem {
            indent: 0,
            checked: false,
            text: "Unchecked task".into()
        }
    );
    assert_eq!(
        doc.blocks[8],
        Block::TaskItem {
            indent: 0,
            checked: true,
            text: "Checked task".into()
        }
    );
    assert_eq!(
        doc.blocks[9],
        Block::Blockquote {
            text: "A thoughtful quote".into()
        }
    );
    assert_eq!(
        doc.blocks[10],
        Block::CodeBlock {
            language: "rust".into(),
            code: "fn main() {}".into()
        }
    );
    assert_eq!(doc.blocks[11], Block::HorizontalRule);
    assert_eq!(
        doc.blocks[12],
        Block::Table {
            headers: vec!["Name".into(), "Role".into()],
            rows: vec![vec!["Ben".into(), "Author".into()]]
        }
    );

    let serialized = serialize_markdown(&doc);
    let reparsed = parse_markdown(&serialized);
    assert_eq!(doc, reparsed);
}

#[test]
fn parse_empty_markdown_produces_single_empty_paragraph() {
    let doc = parse_markdown("");
    assert_eq!(doc, Document::empty());
    assert_eq!(serialize_markdown(&doc), "");
}

#[test]
fn document_stats_counts_words_chars_lines_and_blocks() {
    let doc = parse_markdown("# Hello World\n\nThis is **fast**.");
    let stats = doc.stats();
    assert_eq!(stats.blocks, 2);
    assert_eq!(stats.words, 5);
    assert!(stats.chars > 0);
    assert!(stats.lines >= 2);
}

#[test]
fn parse_inline_handles_rich_formatting_and_links() {
    let spans = parse_inline(
        "Say **bold**, *italic*, ***both***, ~~gone~~, `code`, and [site](https://example.com)!",
    );
    assert_eq!(
        spans,
        vec![
            InlineSpan::Text("Say ".into()),
            InlineSpan::Bold("bold".into()),
            InlineSpan::Text(", ".into()),
            InlineSpan::Italic("italic".into()),
            InlineSpan::Text(", ".into()),
            InlineSpan::BoldItalic("both".into()),
            InlineSpan::Text(", ".into()),
            InlineSpan::Strikethrough("gone".into()),
            InlineSpan::Text(", ".into()),
            InlineSpan::Code("code".into()),
            InlineSpan::Text(", and ".into()),
            InlineSpan::Link {
                label: "site".into(),
                url: "https://example.com".into(),
            },
            InlineSpan::Text("!".into()),
        ]
    );
}

#[test]
fn tokenize_inline_segments_covers_entire_input_without_gaps() {
    let input = "Hi **bold** `fn()` [docs](https://rust-lang.org)";
    let segments = tokenize_inline_segments(input);
    assert!(!segments.is_empty());

    let reconstructed: String = segments
        .iter()
        .map(|seg| &input[seg.range.clone()])
        .collect();
    assert_eq!(reconstructed, input);
    assert!(segments.iter().any(|s| s.style == SegmentStyle::Bold));
    assert!(segments.iter().any(|s| s.style == SegmentStyle::Delimiter));
    assert!(segments.iter().any(|s| s.style == SegmentStyle::Code));
    assert!(segments.iter().any(|s| s.style == SegmentStyle::LinkLabel));
    assert!(segments.iter().any(|s| s.style == SegmentStyle::LinkUrl));
}

#[test]
fn toggle_inline_wrap_wraps_and_unwraps_selection() {
    let (wrapped, start, end) = toggle_inline_wrap("hello world", 6, 11, "**");
    assert_eq!(wrapped, "hello **world**");
    assert_eq!((start, end), (8, 13));

    let (unwrapped, u_start, u_end) = toggle_inline_wrap(&wrapped, start, end, "**");
    assert_eq!(unwrapped, "hello world");
    assert_eq!((u_start, u_end), (6, 11));
}

#[test]
fn insert_markdown_link_wraps_selected_text() {
    let (res, start, end) = insert_markdown_link("visit Rust now", 6, 10, "https://rust-lang.org");
    assert_eq!(res, "visit [Rust](https://rust-lang.org) now");
    assert!(end > start);
}

#[test]
fn detect_block_shortcut_recognizes_typora_prefixes() {
    assert_eq!(
        detect_block_shortcut("# Hello"),
        Some(Block::Heading {
            level: 1,
            text: "Hello".into()
        })
    );
    assert_eq!(
        detect_block_shortcut("### "),
        Some(Block::Heading {
            level: 3,
            text: String::new()
        })
    );
    assert_eq!(
        detect_block_shortcut("- item"),
        Some(Block::BulletItem {
            indent: 0,
            text: "item".into()
        })
    );
    assert_eq!(
        detect_block_shortcut("1. first"),
        Some(Block::OrderedItem {
            indent: 0,
            number: 1,
            text: "first".into()
        })
    );
    assert_eq!(
        detect_block_shortcut("- [ ] todo"),
        Some(Block::TaskItem {
            indent: 0,
            checked: false,
            text: "todo".into()
        })
    );
    assert_eq!(
        detect_block_shortcut("- [x] done"),
        Some(Block::TaskItem {
            indent: 0,
            checked: true,
            text: "done".into()
        })
    );
    assert_eq!(
        detect_block_shortcut("> quote"),
        Some(Block::Blockquote {
            text: "quote".into()
        })
    );
    assert_eq!(
        detect_block_shortcut("```rust"),
        Some(Block::CodeBlock {
            language: "rust".into(),
            code: String::new()
        })
    );
    assert_eq!(detect_block_shortcut("---"), Some(Block::HorizontalRule));
    assert_eq!(detect_block_shortcut("plain text"), None);
}

#[test]
fn split_and_merge_blocks_behave_seamlessly() {
    let doc = parse_markdown("Hello world");
    let (split_doc, new_idx) = split_block(&doc, 0, 5);
    assert_eq!(new_idx, 1);
    assert_eq!(split_doc.blocks.len(), 2);
    assert_eq!(
        split_doc.blocks[0],
        Block::Paragraph {
            text: "Hello".into()
        }
    );
    assert_eq!(
        split_doc.blocks[1],
        Block::Paragraph {
            text: " world".into()
        }
    );

    let (merged_doc, focus_idx, cursor_col) = merge_with_previous(&split_doc, 1);
    assert_eq!(focus_idx, 0);
    assert_eq!(cursor_col, 5);
    assert_eq!(merged_doc.blocks.len(), 1);
    assert_eq!(
        merged_doc.blocks[0],
        Block::Paragraph {
            text: "Hello world".into()
        }
    );
}

#[test]
fn split_on_list_continues_or_exits_empty_item() {
    let doc = Document {
        blocks: vec![Block::BulletItem {
            indent: 0,
            text: "One".into(),
        }],
    };
    let (continued, idx) = split_block(&doc, 0, 3);
    assert_eq!(idx, 1);
    assert_eq!(
        continued.blocks[1],
        Block::BulletItem {
            indent: 0,
            text: String::new()
        }
    );

    let (exited, exit_idx) = split_block(&continued, 1, 0);
    assert_eq!(exit_idx, 1);
    assert_eq!(
        exited.blocks[1],
        Block::Paragraph {
            text: String::new()
        }
    );
}

#[test]
fn toggle_task_and_convert_block_type_work_immutably() {
    let doc = Document {
        blocks: vec![Block::TaskItem {
            indent: 0,
            checked: false,
            text: "Ship it".into(),
        }],
    };
    let toggled = toggle_task(&doc, 0);
    assert_eq!(
        toggled.blocks[0],
        Block::TaskItem {
            indent: 0,
            checked: true,
            text: "Ship it".into()
        }
    );

    let as_h2 = convert_block_type(&toggled, 0, BlockKind::Heading(2));
    assert_eq!(
        as_h2.blocks[0],
        Block::Heading {
            level: 2,
            text: "Ship it".into()
        }
    );

    let edited = update_block_text(&as_h2, 0, "Shipped".into());
    assert_eq!(
        edited.blocks[0],
        Block::Heading {
            level: 2,
            text: "Shipped".into()
        }
    );
}

#[test]
fn history_supports_bounded_undo_and_redo() {
    let h = History::new(2);
    assert!(!h.can_undo());
    assert!(!h.can_redo());

    let h = h.push("v1".to_string());
    let h = h.push("v2".to_string());
    let h = h.push("v3".to_string()); // max_depth = 2 drops v1

    let (h, val) = h.undo("v4".to_string()).expect("undo 1");
    assert_eq!(val, "v3");
    let (h, val) = h.undo(val).expect("undo 2");
    assert_eq!(val, "v2");
    assert!(h.undo(val.clone()).is_none());

    let (h, val) = h.redo(val).expect("redo 1");
    assert_eq!(val, "v3");
    let (_, val) = h.redo(val).expect("redo 2");
    assert_eq!(val, "v4");
}

#[test]
fn search_finds_case_insensitive_matches_and_wraps() {
    let doc = parse_markdown("# Rust Editor\n\nFast rust markdown in RUST.");
    let matches = find_matches(&doc, "rust");
    assert_eq!(matches.len(), 3);
    assert_eq!(matches[0].block_index, 0);
    assert_eq!(matches[1].block_index, 1);
    assert_eq!(matches[2].block_index, 1);

    assert_eq!(next_match_index(None, 3), Some(0));
    assert_eq!(next_match_index(Some(2), 3), Some(0));
    assert_eq!(prev_match_index(Some(0), 3), Some(2));
    assert_eq!(next_match_index(None, 0), None);
}

#[test]
fn tab_workspace_manages_multiple_files_modes_dirty_and_undo() {
    let ws = TabWorkspace::new();
    assert_eq!(ws.tabs.len(), 1);
    assert!(!ws.active_tab().is_dirty());
    assert_eq!(ws.active_tab().display_title("Untitled"), "Untitled");

    let path_a = PathBuf::from("C:/docs/notes.md");
    let ws = ws.open_document(path_a.clone(), "# Notes\n\nHello");
    assert_eq!(ws.tabs.len(), 1); // replaces pristine empty initial tab!
    assert_eq!(ws.active_tab().display_title("Untitled"), "notes.md");
    assert!(!ws.active_tab().is_dirty());

    let path_b = PathBuf::from("C:/docs/todo.md");
    let ws = ws.open_document(path_b.clone(), "- [ ] Write code");
    assert_eq!(ws.tabs.len(), 2);
    assert_eq!(ws.active_index, 1);

    // Re-opening path_a focuses existing tab instead of duplicating
    let ws = ws.open_document(path_a.clone(), "# Notes\n\nHello");
    assert_eq!(ws.tabs.len(), 2);
    assert_eq!(ws.active_index, 0);

    // Editing marks dirty and supports undo/redo
    let updated_doc = update_block_text(&ws.active_tab().document, 1, "Updated".into());
    let ws = ws.update_active_document(updated_doc, true);
    assert!(ws.active_tab().is_dirty());
    assert_eq!(ws.active_tab().source_text, "# Notes\n\nUpdated");

    let ws = ws.undo_active();
    assert!(!ws.active_tab().is_dirty());
    let ws = ws.redo_active();
    assert!(ws.active_tab().is_dirty());

    // Toggle to Source mode and edit raw markdown
    let ws = ws.toggle_active_mode();
    assert_eq!(ws.active_tab().mode, EditorMode::Source);
    let ws = ws.update_active_source("# Raw Edit\n\nBody".into());
    let ws = ws.toggle_active_mode();
    assert_eq!(ws.active_tab().mode, EditorMode::Wysiwyg);
    assert_eq!(
        ws.active_tab().document.blocks[0],
        Block::Heading {
            level: 1,
            text: "Raw Edit".into()
        }
    );

    // Mark saved clears dirty
    let ws = ws.mark_active_saved(None);
    assert!(!ws.active_tab().is_dirty());

    // Cycle and close tabs
    let ws = ws.next_tab();
    assert_eq!(ws.active_index, 1);
    let ws = ws.prev_tab();
    assert_eq!(ws.active_index, 0);
    let ws = ws.close_tab(0);
    assert_eq!(ws.tabs.len(), 1);
    let ws = ws.close_tab(0);
    assert_eq!(ws.tabs.len(), 1); // always keeps at least one empty tab
    assert_eq!(ws.active_tab().path, None);
}

#[test]
fn editor_handles_ordered_task_heading_quote_hr_and_code_block_transitions() {
    // Ordered list continues with incremented number, then exits on empty item
    let ordered = Document {
        blocks: vec![Block::OrderedItem {
            indent: 0,
            number: 1,
            text: "First".into(),
        }],
    };
    let (next_ord, idx) = split_block(&ordered, 0, 5);
    assert_eq!(idx, 1);
    assert_eq!(
        next_ord.blocks[1],
        Block::OrderedItem {
            indent: 0,
            number: 2,
            text: String::new()
        }
    );
    let (exited_ord, _) = split_block(&next_ord, 1, 0);
    assert_eq!(
        exited_ord.blocks[1],
        Block::Paragraph {
            text: String::new()
        }
    );

    // Task item continues unchecked, exits when empty
    let task = Document {
        blocks: vec![Block::TaskItem {
            indent: 0,
            checked: true,
            text: "Done".into(),
        }],
    };
    let (next_task, idx) = split_block(&task, 0, 4);
    assert_eq!(idx, 1);
    assert_eq!(
        next_task.blocks[1],
        Block::TaskItem {
            indent: 0,
            checked: false,
            text: String::new()
        }
    );
    let (exited_task, _) = split_block(&next_task, 1, 0);
    assert_eq!(
        exited_task.blocks[1],
        Block::Paragraph {
            text: String::new()
        }
    );

    // Heading and blockquote split into paragraph; demote on merge_with_previous
    let h = Document {
        blocks: vec![Block::Heading {
            level: 2,
            text: "Head".into(),
        }],
    };
    let (split_h, idx) = split_block(&h, 0, 4);
    assert_eq!(idx, 1);
    assert_eq!(
        split_h.blocks[1],
        Block::Paragraph {
            text: String::new()
        }
    );
    let (demoted_h, _, _) = merge_with_previous(&h, 0);
    assert_eq!(
        demoted_h.blocks[0],
        Block::Paragraph {
            text: "Head".into()
        }
    );

    let q = Document {
        blocks: vec![Block::Blockquote {
            text: "Quote".into(),
        }],
    };
    let (split_q, _) = split_block(&q, 0, 5);
    assert_eq!(split_q.blocks.len(), 2);
    let (exited_q, _) = split_block(
        &Document {
            blocks: vec![Block::Blockquote {
                text: String::new(),
            }],
        },
        0,
        0,
    );
    assert_eq!(
        exited_q.blocks[0],
        Block::Paragraph {
            text: String::new()
        }
    );

    // Horizontal rule & code block split inserts paragraph; HR deletes cleanly
    let hr_doc = Document {
        blocks: vec![
            Block::Paragraph {
                text: "Above".into(),
            },
            Block::HorizontalRule,
        ],
    };
    let (after_hr_split, idx) = split_block(&hr_doc, 1, 0);
    assert_eq!(idx, 2);
    assert_eq!(after_hr_split.blocks.len(), 3);
    let (after_hr_del, focus, _) = merge_with_previous(&hr_doc, 1);
    assert_eq!(focus, 0);
    assert_eq!(after_hr_del.blocks.len(), 1);
}

#[test]
fn convert_block_type_covers_all_block_kinds() {
    let base = parse_markdown("Sample text");
    for kind in [
        BlockKind::Paragraph,
        BlockKind::Heading(1),
        BlockKind::Heading(6),
        BlockKind::BulletItem,
        BlockKind::OrderedItem,
        BlockKind::TaskItem,
        BlockKind::Blockquote,
        BlockKind::CodeBlock,
        BlockKind::HorizontalRule,
    ] {
        let converted = convert_block_type(&base, 0, kind);
        assert_eq!(converted.blocks.len(), 1);
    }
    // Out-of-bounds index is a safe no-op
    assert_eq!(convert_block_type(&base, 99, BlockKind::Heading(1)), base);
}

#[test]
fn inline_handles_unicode_reversed_ranges_and_unclosed_delimiters() {
    let spans = parse_inline("Unclosed `code and *italic and [broken](url");
    assert_eq!(spans.len(), 1);

    let (wrapped, s, e) = toggle_inline_wrap("café latte", 5, 0, "**");
    assert_eq!(wrapped, "**café** latte");
    assert_eq!((s, e), (2, 7));

    let (link, ls, le) = insert_markdown_link("go ", 3, 3, "https://example.com");
    assert_eq!(link, "go [link](https://example.com)");
    assert_eq!((ls, le), (4, 8));
}

#[test]
fn search_and_tabs_handle_empty_and_boundary_cases() {
    let doc = Document::empty();
    assert!(find_matches(&doc, "").is_empty());
    assert_eq!(prev_match_index(None, 0), None);
    assert_eq!(prev_match_index(None, 3), Some(2));

    let ws = TabWorkspace::default().new_tab();
    assert_eq!(ws.tabs.len(), 2);
    assert_eq!(ws.select_tab(99).active_index, 1);
    assert_eq!(ws.close_tab(99).tabs.len(), 2);
    let ws = ws.set_active_block(50);
    assert_eq!(ws.active_tab().active_block, 0);
    // Undo/redo on empty history is a safe no-op
    assert_eq!(ws.undo_active(), ws);
    assert_eq!(ws.redo_active(), ws);
}

#[test]
fn ensure_trailing_paragraph_appends_paragraph_after_code_block_or_hr() {
    let code_at_end = Document {
        blocks: vec![Block::CodeBlock {
            language: "rust".into(),
            code: "fn main() {}".into(),
        }],
    };
    let (with_para, focus_idx) = ensure_trailing_paragraph(&code_at_end);
    assert_eq!(focus_idx, 1);
    assert_eq!(with_para.blocks.len(), 2);
    assert_eq!(
        with_para.blocks[1],
        Block::Paragraph {
            text: String::new()
        }
    );

    // Calling again when last block is already a paragraph does not duplicate it
    let (unchanged, focus_idx2) = ensure_trailing_paragraph(&with_para);
    assert_eq!(focus_idx2, 1);
    assert_eq!(unchanged.blocks.len(), 2);
}

#[test]
fn exit_block_below_creates_paragraph_at_end_or_moves_to_next() {
    let code_at_end = Document {
        blocks: vec![Block::CodeBlock {
            language: "rust".into(),
            code: "let x = 1;".into(),
        }],
    };
    let (next_doc, idx) = exit_block_below(&code_at_end, 0);
    assert_eq!(idx, 1);
    assert_eq!(next_doc.blocks.len(), 2);
    assert_eq!(
        next_doc.blocks[1],
        Block::Paragraph {
            text: String::new()
        }
    );

    // When a block already exists below, moves focus to it without inserting
    let (moved_doc, moved_idx) = exit_block_below(&next_doc, 0);
    assert_eq!(moved_idx, 1);
    assert_eq!(moved_doc.blocks.len(), 2);
}

#[test]
fn tab_workspace_first_dirty_tab_finds_unsaved_tabs_for_window_close_guard() {
    let ws = TabWorkspace::new();
    assert_eq!(ws.first_dirty_tab(), None);

    let ws = ws.new_tab();
    let ws = ws.update_active_source("unsaved edit".into());
    assert_eq!(ws.first_dirty_tab(), Some(1));

    let ws = ws.select_tab(0);
    assert_eq!(ws.first_dirty_tab(), Some(1));

    let ws = ws.select_tab(1).mark_active_saved(None);
    assert_eq!(ws.first_dirty_tab(), None);
}

#[test]
fn add_table_row_and_column_extend_table_immutably() {
    let doc = parse_markdown("| Name | Role |\n| --- | --- |\n| Ben | Author |");
    let with_row = add_table_row(&doc, 0);
    assert_eq!(
        with_row.blocks[0],
        Block::Table {
            headers: vec!["Name".into(), "Role".into()],
            rows: vec![
                vec!["Ben".into(), "Author".into()],
                vec![String::new(), String::new()],
            ],
        }
    );

    let with_col = add_table_column(&with_row, 0, "Notes");
    assert_eq!(
        with_col.blocks[0],
        Block::Table {
            headers: vec!["Name".into(), "Role".into(), "Notes".into()],
            rows: vec![
                vec!["Ben".into(), "Author".into(), String::new()],
                vec![String::new(), String::new(), String::new()],
            ],
        }
    );
}

#[test]
fn recovery_captures_only_when_dirty_and_roundtrips_workspace() {
    let clean_ws = TabWorkspace::new();
    assert!(capture_recovery(&clean_ws).is_none());

    let path_a = PathBuf::from("C:/notes/draft.md");
    let ws = clean_ws
        .open_document(path_a.clone(), "# Draft\n\nOriginal")
        .new_tab()
        .update_active_source("# Scratch\n\nUnsaved thought".into());
    let ws = ws.select_tab(0);
    let updated_doc = update_block_text(&ws.active_tab().document, 1, "Edited body".into());
    let ws = ws.update_active_document(updated_doc, true).select_tab(1);

    let snapshot = capture_recovery(&ws).expect("dirty workspace should capture recovery");
    let json = serialize_recovery(&snapshot).expect("serialize recovery");
    let decoded = deserialize_recovery(&json).expect("deserialize recovery");
    let restored = restore_workspace(&decoded);

    assert_eq!(restored.tabs.len(), 2);
    assert_eq!(restored.active_index, 1);
    assert_eq!(restored.tabs[0].path, Some(path_a));
    assert!(restored.tabs[0].is_dirty());
    assert_eq!(restored.tabs[0].source_text, "# Draft\n\nEdited body");
    assert!(restored.tabs[1].is_dirty());
    assert_eq!(restored.tabs[1].source_text, "# Scratch\n\nUnsaved thought");
}

#[test]
fn toggle_inline_wrap_across_blocks_bolds_and_unbolds_selection_and_supports_single_undo() {
    let md = "# Title\n\nFirst paragraph\n\n- Bullet item\n\n---\n\nSecond paragraph";
    let ws = TabWorkspace::new().open_document(PathBuf::from("C:/docs/multi.md"), md);

    // Bold across blocks 1..=4 (First paragraph, Bullet item, HR skipped, Second paragraph)
    let bolded = toggle_inline_wrap_across_blocks(&ws.active_tab().document, 1, 4, "**");
    assert_eq!(
        bolded.blocks[0],
        Block::Heading {
            level: 1,
            text: "Title".into()
        }
    );
    assert_eq!(
        bolded.blocks[1],
        Block::Paragraph {
            text: "**First paragraph**".into()
        }
    );
    assert_eq!(
        bolded.blocks[2],
        Block::BulletItem {
            indent: 0,
            text: "**Bullet item**".into()
        }
    );
    assert_eq!(bolded.blocks[3], Block::HorizontalRule);
    assert_eq!(
        bolded.blocks[4],
        Block::Paragraph {
            text: "**Second paragraph**".into()
        }
    );

    // Calling again when all text blocks in range are already bold unwraps them cleanly
    let unbolded = toggle_inline_wrap_across_blocks(&bolded, 4, 1, "**");
    assert_eq!(unbolded, ws.active_tab().document);

    // Single Ctrl+Z undo reverts the entire multi-block bold in one step
    let ws = ws.update_active_document(bolded, true);
    assert!(ws.active_tab().is_dirty());
    let ws = ws.undo_active();
    assert!(!ws.active_tab().is_dirty());
    assert_eq!(
        ws.active_tab().document.blocks[1],
        Block::Paragraph {
            text: "First paragraph".into()
        }
    );
}

#[test]
fn display_char_idx_maps_accurately_to_raw_markdown_char_idx() {
    // Plain text: 1:1 mapping
    assert_eq!(display_char_idx_to_raw_char_idx("Hello world", 0), 0);
    assert_eq!(display_char_idx_to_raw_char_idx("Hello world", 5), 5);
    assert_eq!(display_char_idx_to_raw_char_idx("Hello world", 99), 11);

    // Bold: "Hello **world**!" -> displayed "Hello world!"
    // Displayed char 8 = "Hello wo|rld!" -> raw char 10 = "Hello **wo|rld**!"
    assert_eq!(display_char_idx_to_raw_char_idx("Hello **world**!", 8), 10);
    // Displayed char 11 = "Hello world|!" -> raw char 15 = "Hello **world**|!"
    assert_eq!(display_char_idx_to_raw_char_idx("Hello **world**!", 11), 15);

    // Link: "See [Rust](https://rust-lang.org) now" -> displayed "See Rust now"
    // Displayed char 6 = "See Ru|st now" -> raw char 7 = "See [Ru|st](...)"
    assert_eq!(
        display_char_idx_to_raw_char_idx("See [Rust](https://rust-lang.org) now", 6),
        7
    );
    // Displayed char 9 = "See Rust |now" -> raw char 34 = "See [Rust](https://rust-lang.org) |now"
    assert_eq!(
        display_char_idx_to_raw_char_idx("See [Rust](https://rust-lang.org) now", 9),
        34
    );

    // Unicode: "café **latte**" -> displayed "café latte"
    assert_eq!(display_char_idx_to_raw_char_idx("café **latte**", 7), 9);
}

#[test]
fn toggle_inline_wrap_empty_selection_places_cursor_inside_and_toggles_cleanly_back() {
    // At end of text
    let (once, s1, e1) = toggle_inline_wrap("hello ", 6, 6, "**");
    assert_eq!(once, "hello ****");
    assert_eq!((s1, e1), (8, 8));
    let (twice, s2, e2) = toggle_inline_wrap(&once, s1, e1, "**");
    assert_eq!(twice, "hello ");
    assert_eq!((s2, e2), (6, 6));

    // In empty block
    let (once_empty, se1, ee1) = toggle_inline_wrap("", 0, 0, "**");
    assert_eq!(once_empty, "****");
    assert_eq!((se1, ee1), (2, 2));
    let (twice_empty, se2, ee2) = toggle_inline_wrap(&once_empty, se1, ee1, "**");
    assert_eq!(twice_empty, "");
    assert_eq!((se2, ee2), (0, 0));

    // In middle of text
    let (once_mid, sm1, em1) = toggle_inline_wrap("hello world", 5, 5, "**");
    assert_eq!(once_mid, "hello**** world");
    assert_eq!((sm1, em1), (7, 7));
    let (twice_mid, sm2, em2) = toggle_inline_wrap(&once_mid, sm1, em1, "**");
    assert_eq!(twice_mid, "hello world");
    assert_eq!((sm2, em2), (5, 5));
}

#[test]
fn smart_paste_url_wraps_selection_and_ignores_non_urls_or_empty_selection() {
    let (res, s, e) = smart_paste_url("check Rust docs", 6, 10, "https://rust-lang.org")
        .expect("should wrap selected text with pasted URL");
    assert_eq!(res, "check [Rust](https://rust-lang.org) docs");
    assert_eq!((s, e), (7, 11));

    // Empty selection -> None (normal paste should run)
    assert!(smart_paste_url("check Rust", 5, 5, "https://rust-lang.org").is_none());

    // Non-URL text -> None (normal paste should run)
    assert!(smart_paste_url("check Rust", 6, 10, "not a url").is_none());
}

#[test]
fn document_stats_tracks_task_progress_and_reading_time() {
    let md = "# Plan\n\n- [x] Build core\n- [x] Polish UI\n- [ ] Celebrate\n\n";
    let body = "word ".repeat(260);
    let doc = parse_markdown(&format!("{md}{body}"));
    let stats = doc.stats();
    assert_eq!(stats.tasks_done, 2);
    assert_eq!(stats.tasks_total, 3);
    assert_eq!(stats.reading_minutes, 2);
}

#[test]
fn parse_and_tokenize_nested_bold_and_italic_combinations() {
    // Italic inside bold
    let spans = parse_inline("**bold *both* end**");
    assert_eq!(
        spans,
        vec![
            InlineSpan::Bold("bold ".into()),
            InlineSpan::BoldItalic("both".into()),
            InlineSpan::Bold(" end".into()),
        ]
    );

    // Bold inside italic
    let spans = parse_inline("*italic **both** end*");
    assert_eq!(
        spans,
        vec![
            InlineSpan::Italic("italic ".into()),
            InlineSpan::BoldItalic("both".into()),
            InlineSpan::Italic(" end".into()),
        ]
    );

    // Trailing shared closing stars: **bold *both***
    let spans = parse_inline("**bold *both***");
    assert_eq!(
        spans,
        vec![
            InlineSpan::Bold("bold ".into()),
            InlineSpan::BoldItalic("both".into()),
        ]
    );

    // Trailing shared closing stars: *italic **both***
    let spans = parse_inline("*italic **both***");
    assert_eq!(
        spans,
        vec![
            InlineSpan::Italic("italic ".into()),
            InlineSpan::BoldItalic("both".into()),
        ]
    );

    // Segments must reconstruct exact input with no gaps and include BoldItalic
    let input = "**bold *both* end**";
    let segs = tokenize_inline_segments(input);
    let rebuilt: String = segs.iter().map(|s| &input[s.range.clone()]).collect();
    assert_eq!(rebuilt, input);
    assert!(segs.iter().any(|s| s.style == SegmentStyle::BoldItalic));
}

#[test]
fn tab_workspace_open_new_file_binds_nonexistent_path_to_empty_tab() {
    let path = PathBuf::from("C:/notes/brand-new.md");
    let ws = TabWorkspace::new().open_new_file(path.clone());

    assert_eq!(ws.tabs.len(), 1);
    assert_eq!(ws.active_tab().path, Some(path.clone()));
    assert_eq!(ws.active_tab().display_title("Untitled"), "brand-new.md");
    assert_eq!(ws.active_tab().document, Document::empty());
    assert!(!ws.active_tab().is_dirty());

    // Editing marks it dirty and keeps the target path ready for Ctrl+S
    let edited = update_block_text(&ws.active_tab().document, 0, "# Fresh note".into());
    let ws = ws.update_active_document(edited, true);
    assert!(ws.active_tab().is_dirty());
    assert_eq!(ws.active_tab().path, Some(path));
}
