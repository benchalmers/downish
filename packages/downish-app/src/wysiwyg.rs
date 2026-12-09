use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, CornerRadius, FontFamily, FontId, Frame, Id, Key, Margin, RichText, Stroke,
    TextEdit, TextFormat, Vec2,
    text::{CCursor, CCursorRange, LayoutJob},
};
use downish_core::editor::{
    add_table_column, add_table_row, detect_block_shortcut, ensure_trailing_paragraph,
    exit_block_below, merge_with_previous, split_block, toggle_task, update_block_text,
};
use downish_core::inline::{
    InlineSpan, SegmentStyle, display_char_idx_to_raw_char_idx, parse_inline,
    tokenize_inline_segments,
};
use downish_core::markdown::{Block, Document};
use downish_core::search::SearchMatch;
use downish_core::strings::Strings;

use crate::theme::{
    ThemePalette, font_family_bold, font_family_bold_italic, font_family_italic,
    heading_font_size, heading_top_space,
};

pub struct WysiwygOutput {
    pub updated_doc: Option<Document>,
    pub record_history: bool,
    pub next_active_block: Option<usize>,
    pub request_focus_block: Option<(usize, Option<(usize, usize)>)>,
    pub selection_range: Option<(usize, usize)>,
    pub selected_blocks_change: Option<Option<(usize, usize)>>,
    pub drag_anchor_change: Option<Option<usize>>,
    pub drag_anchor_char_change: Option<Option<usize>>,
}

impl WysiwygOutput {
    fn none() -> Self {
        Self {
            updated_doc: None,
            record_history: false,
            next_active_block: None,
            request_focus_block: None,
            selection_range: None,
            selected_blocks_change: None,
            drag_anchor_change: None,
            drag_anchor_char_change: None,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_inline_display_job(
    text: &str,
    base_size: f32,
    bold_base: bool,
    italic_base: bool,
    dim_strikethrough: bool,
    palette: &ThemePalette,
    search_query: &str,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    let spans = parse_inline(text);
    let query_lower = search_query.to_lowercase();
    let base_family = match (bold_base, italic_base) {
        (true, true) => font_family_bold_italic(),
        (true, false) => font_family_bold(),
        (false, true) => font_family_italic(),
        (false, false) => FontFamily::Proportional,
    };
    let text_color = if dim_strikethrough {
        palette.text_muted
    } else {
        palette.text_primary
    };
    let strike = if dim_strikethrough {
        Stroke::new(1.1, palette.text_muted)
    } else {
        Stroke::NONE
    };

    for span in spans {
        let (content, fmt) = match span {
            InlineSpan::Text(s) => (
                s,
                TextFormat {
                    font_id: FontId::new(base_size, base_family.clone()),
                    color: text_color,
                    strikethrough: strike,
                    ..Default::default()
                },
            ),
            InlineSpan::Bold(s) => (
                s,
                TextFormat {
                    font_id: FontId::new(
                        base_size,
                        if italic_base {
                            font_family_bold_italic()
                        } else {
                            font_family_bold()
                        },
                    ),
                    color: text_color,
                    strikethrough: strike,
                    ..Default::default()
                },
            ),
            InlineSpan::Italic(s) => (
                s,
                TextFormat {
                    font_id: FontId::new(
                        base_size,
                        if bold_base {
                            font_family_bold_italic()
                        } else {
                            font_family_italic()
                        },
                    ),
                    color: text_color,
                    strikethrough: strike,
                    ..Default::default()
                },
            ),
            InlineSpan::BoldItalic(s) => (
                s,
                TextFormat {
                    font_id: FontId::new(base_size, font_family_bold_italic()),
                    color: text_color,
                    strikethrough: strike,
                    ..Default::default()
                },
            ),
            InlineSpan::Code(s) => (
                s,
                TextFormat {
                    font_id: FontId::new((base_size - 1.5).max(12.5), FontFamily::Monospace),
                    color: if dim_strikethrough {
                        palette.text_muted
                    } else {
                        palette.text_code
                    },
                    background: palette.bg_inline_code,
                    strikethrough: strike,
                    ..Default::default()
                },
            ),
            InlineSpan::Strikethrough(s) => (
                s,
                TextFormat {
                    font_id: FontId::new(base_size, base_family.clone()),
                    color: palette.text_muted,
                    strikethrough: Stroke::new(1.2, palette.text_muted),
                    ..Default::default()
                },
            ),
            InlineSpan::Link { label, .. } => (
                label,
                TextFormat {
                    font_id: FontId::new(base_size, base_family.clone()),
                    color: if dim_strikethrough {
                        palette.text_muted
                    } else {
                        palette.accent
                    },
                    underline: Stroke::new(1.0, palette.accent),
                    strikethrough: strike,
                    ..Default::default()
                },
            ),
        };

        if !query_lower.is_empty() && content.to_lowercase().contains(&query_lower) {
            let mut highlighted = fmt.clone();
            highlighted.background = palette.bg_search_hit;
            job.append(&content, 0.0, highlighted);
        } else {
            job.append(&content, 0.0, fmt);
        }
    }

    if job.is_empty() {
        job.append(
            " ",
            0.0,
            TextFormat {
                font_id: FontId::new(base_size, FontFamily::Proportional),
                color: palette.text_muted,
                ..Default::default()
            },
        );
    }
    job
}

fn build_inline_edit_job(
    text: &str,
    base_size: f32,
    bold_base: bool,
    italic_base: bool,
    palette: &ThemePalette,
    wrap_width: f32,
) -> LayoutJob {
    let mut job = LayoutJob {
        wrap: egui::text::TextWrapping {
            max_width: wrap_width,
            ..Default::default()
        },
        ..Default::default()
    };
    let base_family = match (bold_base, italic_base) {
        (true, true) => font_family_bold_italic(),
        (true, false) => font_family_bold(),
        (false, true) => font_family_italic(),
        (false, false) => FontFamily::Proportional,
    };

    let segments = tokenize_inline_segments(text);
    for seg in segments {
        let slice = &text[seg.range.clone()];
        let fmt = match seg.style {
            SegmentStyle::Plain => TextFormat {
                font_id: FontId::new(base_size, base_family.clone()),
                color: palette.text_primary,
                ..Default::default()
            },
            SegmentStyle::Delimiter => TextFormat {
                font_id: FontId::new((base_size * 0.85).max(11.0), FontFamily::Monospace),
                color: palette.text_delimiter,
                ..Default::default()
            },
            SegmentStyle::Bold => TextFormat {
                font_id: FontId::new(
                    base_size,
                    if italic_base {
                        font_family_bold_italic()
                    } else {
                        font_family_bold()
                    },
                ),
                color: palette.text_primary,
                ..Default::default()
            },
            SegmentStyle::Italic => TextFormat {
                font_id: FontId::new(
                    base_size,
                    if bold_base {
                        font_family_bold_italic()
                    } else {
                        font_family_italic()
                    },
                ),
                color: palette.text_primary,
                ..Default::default()
            },
            SegmentStyle::BoldItalic => TextFormat {
                font_id: FontId::new(base_size, font_family_bold_italic()),
                color: palette.text_primary,
                ..Default::default()
            },
            SegmentStyle::Code => TextFormat {
                font_id: FontId::new((base_size - 1.5).max(12.5), FontFamily::Monospace),
                color: palette.text_code,
                background: palette.bg_inline_code,
                ..Default::default()
            },
            SegmentStyle::Strikethrough => TextFormat {
                font_id: FontId::new(base_size, base_family.clone()),
                color: palette.text_muted,
                strikethrough: Stroke::new(1.2, palette.text_muted),
                ..Default::default()
            },
            SegmentStyle::LinkLabel => TextFormat {
                font_id: FontId::new(base_size, base_family.clone()),
                color: palette.accent,
                underline: Stroke::new(1.0, palette.accent),
                ..Default::default()
            },
            SegmentStyle::LinkUrl => TextFormat {
                font_id: FontId::new((base_size * 0.85).max(11.0), FontFamily::Monospace),
                color: palette.text_muted,
                ..Default::default()
            },
        };
        job.append(slice, 0.0, fmt);
    }

    job
}

pub fn block_edit_id(tab_id: u64, block_index: usize) -> Id {
    Id::new(("downish_block", tab_id, block_index))
}

#[allow(clippy::too_many_arguments)]
fn render_editable_text(
    ui: &mut egui::Ui,
    tab_id: u64,
    block_index: usize,
    text: &str,
    base_size: f32,
    bold_base: bool,
    italic_base: bool,
    hint: &str,
    palette: &ThemePalette,
    focus_request: Option<Option<(usize, usize)>>,
    live_drag_anchor_char: Option<usize>,
) -> (String, egui::text_edit::TextEditOutput) {
    let mut draft = text.to_string();
    let palette_copy = *palette;
    let mut layouter = move |ui: &egui::Ui, buf: &str, wrap_width: f32| {
        let job = build_inline_edit_job(
            buf,
            base_size,
            bold_base,
            italic_base,
            &palette_copy,
            wrap_width,
        );
        ui.fonts(|f| f.layout_job(job))
    };

    let edit = TextEdit::multiline(&mut draft)
        .id(block_edit_id(tab_id, block_index))
        .frame(false)
        .desired_rows(1)
        .min_size(Vec2::new(ui.available_width(), base_size * 1.55))
        .desired_width(ui.available_width())
        .hint_text(RichText::new(hint).color(palette.text_muted).size(base_size))
        .layouter(&mut layouter);

    let mut output = edit.show(ui);
    let max_c = draft.chars().count();

    if let Some(anchor_c) = live_drag_anchor_char {
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
            let local = pos - output.galley_pos;
            let current_c = output.galley.cursor_from_pos(local).ccursor.index.min(max_c);
            let anchor_clamped = anchor_c.min(max_c);
            let range = CCursorRange::two(CCursor::new(anchor_clamped), CCursor::new(current_c));
            output.response.request_focus();
            let mut state = output.state.clone();
            state.cursor.set_char_range(Some(range));
            state.store(ui.ctx(), output.response.id);
            output.cursor_range = Some(egui::text::CursorRange {
                primary: output.galley.from_ccursor(CCursor::new(current_c)),
                secondary: output.galley.from_ccursor(CCursor::new(anchor_clamped)),
            });
        }
    } else if let Some(target_range) = focus_request {
        output.response.request_focus();
        if let Some((start_c, end_c)) = target_range {
            let s = start_c.min(max_c);
            let e = end_c.min(max_c);
            let mut state = output.state.clone();
            let range = if s == e {
                CCursorRange::one(CCursor::new(s))
            } else {
                CCursorRange::two(CCursor::new(s), CCursor::new(e))
            };
            state.cursor.set_char_range(Some(range));
            state.store(ui.ctx(), output.response.id);
        }
    }
    (draft, output)
}

fn first_link_url(text: &str) -> Option<String> {
    parse_inline(text).into_iter().find_map(|span| match span {
        InlineSpan::Link { url, .. } if !url.is_empty() => Some(url),
        _ => None,
    })
}

#[allow(clippy::too_many_arguments)]
fn render_unfocused_rich_label(
    ui: &mut egui::Ui,
    text: &str,
    base_size: f32,
    bold_base: bool,
    italic_base: bool,
    dim_strikethrough: bool,
    idx: usize,
    palette: &ThemePalette,
    strings: &Strings,
    search_query: &str,
    out: &mut WysiwygOutput,
) {
    let mut job = build_inline_display_job(
        text,
        base_size,
        bold_base,
        italic_base,
        dim_strikethrough,
        palette,
        search_query,
    );
    job.wrap.max_width = ui.available_width();
    let galley = ui.fonts(|f| f.layout_job(job));
    let resp = ui.add(egui::Label::new(galley.clone()).sense(egui::Sense::click()));

    let link_url = first_link_url(text);
    let resp = if let Some(url) = &link_url {
        let tip = Strings::format_template(&strings.link_open_tooltip, &[("url", url)]);
        resp.on_hover_text(tip)
    } else {
        resp
    };

    let just_pressed = resp.hovered() && ui.input(|i| i.pointer.primary_pressed());
    let ctrl_held = ui.input(|i| i.modifiers.command);

    if resp.clicked() && ctrl_held {
        if let Some(url) = link_url {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            return;
        }
    }

    if (resp.clicked() || just_pressed) && !ctrl_held {
        let target_char = resp
            .interact_pointer_pos()
            .or_else(|| ui.input(|i| i.pointer.interact_pos()))
            .map(|pos| {
                let local = pos - resp.rect.min;
                let display_idx = galley.cursor_from_pos(local).ccursor.index;
                display_char_idx_to_raw_char_idx(text, display_idx)
            });
        out.next_active_block = Some(idx);
        out.request_focus_block = Some((idx, target_char.map(|c| (c, c))));
        if just_pressed {
            out.drag_anchor_change = Some(Some(idx));
            out.drag_anchor_char_change = Some(target_char);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_wysiwyg_document(
    ui: &mut egui::Ui,
    tab_id: u64,
    doc: &Document,
    active_block: usize,
    selected_blocks: Option<(usize, usize)>,
    drag_anchor_block: Option<usize>,
    drag_anchor_char: Option<usize>,
    pending_focus: Option<(usize, Option<(usize, usize)>)>,
    palette: &ThemePalette,
    strings: &Strings,
    search_query: &str,
    search_matches: &[SearchMatch],
    active_match: Option<usize>,
    scroll_to_active_match: bool,
) -> WysiwygOutput {
    let mut out = WysiwygOutput::none();
    let enter_pressed = ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift && !i.modifiers.command);
    let ctrl_enter_pressed = ui.input(|i| i.key_pressed(Key::Enter) && i.modifiers.command);
    let tab_pressed = ui.input(|i| i.key_pressed(Key::Tab) && !i.modifiers.shift && !i.modifiers.command);
    let backspace_pressed = ui.input(|i| i.key_pressed(Key::Backspace));
    let shift_held = ui.input(|i| i.modifiers.shift);
    let up_pressed = ui.input(|i| i.key_pressed(Key::ArrowUp) && !i.modifiers.shift);
    let down_pressed = ui.input(|i| i.key_pressed(Key::ArrowDown) && !i.modifiers.shift);
    let (pointer_pos, primary_pressed, primary_down) = ui.input(|i| {
        (
            i.pointer.interact_pos(),
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
        )
    });
    if !primary_down && (drag_anchor_block.is_some() || drag_anchor_char.is_some()) {
        out.drag_anchor_change = Some(None);
        out.drag_anchor_char_change = Some(None);
    }
    if ui.input(|i| i.key_pressed(Key::Escape)) && selected_blocks.is_some() {
        out.selected_blocks_change = Some(None);
    }

    let highlighted_block = active_match
        .and_then(|idx| search_matches.get(idx))
        .map(|m| m.block_index);

    for (idx, block) in doc.blocks.iter().enumerate() {
        let is_active = idx == active_block;
        let focus_request = match pending_focus {
            Some((target_idx, cursor_opt)) if target_idx == idx => Some(cursor_opt),
            _ => None,
        };
        let live_drag_char = if primary_down
            && drag_anchor_block == Some(idx)
            && selected_blocks.is_none()
        {
            drag_anchor_char
        } else {
            None
        };
        let is_search_target = highlighted_block == Some(idx);
        let is_multi_selected = selected_blocks
            .map(|(lo, hi)| idx >= lo && idx <= hi)
            .unwrap_or(false);

        let v_margin = match block {
            Block::BulletItem { .. } | Block::OrderedItem { .. } | Block::TaskItem { .. } => 2,
            _ => 5,
        };
        let block_frame = if is_multi_selected {
            Frame::NONE
                .fill(palette.accent.linear_multiply(0.20))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::symmetric(4, v_margin))
        } else if is_search_target {
            Frame::NONE
                .fill(palette.bg_search_hit.linear_multiply(0.25))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::symmetric(4, v_margin))
        } else {
            Frame::NONE.inner_margin(Margin::symmetric(0, v_margin))
        };

        let block_resp = block_frame.show(ui, |ui| match block {
            Block::Heading { level, text } => {
                let size = heading_font_size(*level);
                ui.add_space(heading_top_space(*level));
                if is_active {
                    let top_left = ui.cursor().left_top();
                    ui.painter().text(
                        egui::pos2(top_left.x - 24.0, top_left.y + size * 0.45),
                        egui::Align2::LEFT_CENTER,
                        format!("H{level}"),
                        FontId::new(10.5, FontFamily::Monospace),
                        palette.text_delimiter,
                    );
                    let (draft, edit_out) = render_editable_text(
                        ui,
                        tab_id,
                        idx,
                        text,
                        size,
                        true,
                        false,
                        &strings.placeholder_heading,
                        palette,
                        focus_request,
                        live_drag_char,
                    );
                    handle_block_edit_events(
                        doc,
                        idx,
                        text,
                        draft,
                        &edit_out,
                        enter_pressed,
                        backspace_pressed,
                        up_pressed,
                        down_pressed,
                        false,
                        &mut out,
                    );
                } else {
                    render_unfocused_rich_label(
                        ui,
                        text,
                        size,
                        true,
                        false,
                        false,
                        idx,
                        palette,
                        strings,
                        search_query,
                        &mut out,
                    );
                }
                if *level <= 2 {
                    let rect = ui.available_rect_before_wrap();
                    ui.painter().line_segment(
                        [
                            egui::pos2(rect.left(), rect.top() + 3.0),
                            egui::pos2(rect.right(), rect.top() + 3.0),
                        ],
                        Stroke::new(1.0, palette.border),
                    );
                    ui.add_space(6.0);
                } else {
                    ui.add_space(2.0);
                }
            }
            Block::Paragraph { text } => {
                let hint = if doc.blocks.len() == 1 && text.is_empty() {
                    strings.placeholder_empty_doc.as_str()
                } else {
                    ""
                };
                if is_active {
                    let (draft, edit_out) = render_editable_text(
                        ui,
                        tab_id,
                        idx,
                        text,
                        15.5,
                        false,
                        false,
                        hint,
                        palette,
                        focus_request,
                        live_drag_char,
                    );
                    handle_block_edit_events(
                        doc,
                        idx,
                        text,
                        draft,
                        &edit_out,
                        enter_pressed,
                        backspace_pressed,
                        up_pressed,
                        down_pressed,
                        true,
                        &mut out,
                    );
                } else {
                    render_unfocused_rich_label(
                        ui,
                        text,
                        15.5,
                        false,
                        false,
                        false,
                        idx,
                        palette,
                        strings,
                        search_query,
                        &mut out,
                    );
                }
            }
            Block::BulletItem { indent, text } => {
                ui.horizontal(|ui| {
                    ui.add_space((*indent as f32) * 18.0 + 6.0);
                    ui.label(RichText::new("•").size(16.0).color(palette.accent));
                    if is_active {
                        let (draft, edit_out) = render_editable_text(
                            ui,
                            tab_id,
                            idx,
                            text,
                            15.5,
                            false,
                            false,
                            "",
                            palette,
                            focus_request,
                            live_drag_char,
                        );
                        handle_block_edit_events(
                            doc,
                            idx,
                            text,
                            draft,
                            &edit_out,
                            enter_pressed,
                            backspace_pressed,
                            up_pressed,
                            down_pressed,
                            false,
                            &mut out,
                        );
                    } else {
                        render_unfocused_rich_label(
                            ui,
                            text,
                            15.5,
                            false,
                            false,
                            false,
                            idx,
                            palette,
                            strings,
                            search_query,
                            &mut out,
                        );
                    }
                });
            }
            Block::OrderedItem {
                indent,
                number,
                text,
            } => {
                ui.horizontal(|ui| {
                    ui.add_space((*indent as f32) * 18.0 + 4.0);
                    ui.label(
                        RichText::new(format!("{number}."))
                            .size(15.0)
                            .color(palette.text_muted),
                    );
                    if is_active {
                        let (draft, edit_out) = render_editable_text(
                            ui,
                            tab_id,
                            idx,
                            text,
                            15.5,
                            false,
                            false,
                            "",
                            palette,
                            focus_request,
                            live_drag_char,
                        );
                        handle_block_edit_events(
                            doc,
                            idx,
                            text,
                            draft,
                            &edit_out,
                            enter_pressed,
                            backspace_pressed,
                            up_pressed,
                            down_pressed,
                            false,
                            &mut out,
                        );
                    } else {
                        render_unfocused_rich_label(
                            ui,
                            text,
                            15.5,
                            false,
                            false,
                            false,
                            idx,
                            palette,
                            strings,
                            search_query,
                            &mut out,
                        );
                    }
                });
            }
            Block::TaskItem {
                indent,
                checked,
                text,
            } => {
                ui.horizontal(|ui| {
                    ui.add_space((*indent as f32) * 18.0 + 4.0);
                    let mut checked_val = *checked;
                    if ui.checkbox(&mut checked_val, "").changed() {
                        out.updated_doc = Some(toggle_task(doc, idx));
                        out.record_history = true;
                    }
                    if is_active {
                        let (draft, edit_out) = render_editable_text(
                            ui,
                            tab_id,
                            idx,
                            text,
                            15.5,
                            false,
                            false,
                            "",
                            palette,
                            focus_request,
                            live_drag_char,
                        );
                        handle_block_edit_events(
                            doc,
                            idx,
                            text,
                            draft,
                            &edit_out,
                            enter_pressed,
                            backspace_pressed,
                            up_pressed,
                            down_pressed,
                            false,
                            &mut out,
                        );
                    } else {
                        render_unfocused_rich_label(
                            ui,
                            text,
                            15.5,
                            false,
                            false,
                            *checked,
                            idx,
                            palette,
                            strings,
                            search_query,
                            &mut out,
                        );
                    }
                });
            }
            Block::Blockquote { text } => {
                let response = Frame::NONE
                    .inner_margin(Margin {
                        left: 14,
                        right: 6,
                        top: 4,
                        bottom: 4,
                    })
                    .show(ui, |ui| {
                        if is_active {
                            let (draft, edit_out) = render_editable_text(
                                ui,
                                tab_id,
                                idx,
                                text,
                                15.5,
                                false,
                                true,
                                &strings.placeholder_quote,
                                palette,
                                focus_request,
                                live_drag_char,
                            );
                            handle_block_edit_events(
                                doc,
                                idx,
                                text,
                                draft,
                                &edit_out,
                                enter_pressed,
                                backspace_pressed,
                                up_pressed,
                                down_pressed,
                                false,
                                &mut out,
                            );
                        } else {
                            render_unfocused_rich_label(
                                ui,
                                text,
                                15.5,
                                false,
                                true,
                                false,
                                idx,
                                palette,
                                strings,
                                search_query,
                                &mut out,
                            );
                        }
                    });
                let rect = response.response.rect;
                ui.painter().rect_filled(
                    egui::Rect::from_min_max(
                        egui::pos2(rect.left() + 2.0, rect.top() + 2.0),
                        egui::pos2(rect.left() + 5.0, rect.bottom() - 2.0),
                    ),
                    CornerRadius::same(2),
                    palette.quote_bar,
                );
            }
            Block::CodeBlock { language, code } => {
                let copy_key = Id::new(("downish_code_copied", tab_id, idx));
                let copied_until: Option<Instant> =
                    ui.ctx().data(|d| d.get_temp::<Instant>(copy_key));
                let just_copied = match copied_until {
                    Some(until) if Instant::now() < until => {
                        ui.ctx().request_repaint_after(Duration::from_millis(200));
                        true
                    }
                    _ => false,
                };

                Frame::NONE
                    .fill(palette.bg_code)
                    .stroke(Stroke::new(1.0, palette.border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        let card_hovered = ui.rect_contains_pointer(ui.max_rect());
                        ui.horizontal(|ui| {
                            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                if just_copied || card_hovered || is_active {
                                    let (copy_lbl, copy_color) = if just_copied {
                                        (&strings.code_copied, palette.success)
                                    } else {
                                        (&strings.code_copy, palette.text_muted)
                                    };
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(copy_lbl)
                                                    .size(11.0)
                                                    .color(copy_color),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text(&strings.code_copy_tooltip)
                                        .clicked()
                                    {
                                        ui.ctx().copy_text(code.clone());
                                        ui.ctx().data_mut(|d| {
                                            d.insert_temp(
                                                copy_key,
                                                Instant::now() + Duration::from_millis(1500),
                                            );
                                        });
                                    }
                                    ui.add_space(6.0);
                                }
                                let mut lang = language.clone();
                                let lang_width = ((lang.len().max(4) as f32) * 7.5).clamp(36.0, 96.0);
                                let lang_edit = TextEdit::singleline(&mut lang)
                                    .frame(false)
                                    .horizontal_align(Align::Max)
                                    .desired_width(lang_width)
                                    .hint_text(
                                        RichText::new(&strings.placeholder_code_lang)
                                            .size(11.5)
                                            .color(palette.text_muted),
                                    )
                                    .font(FontId::new(11.5, FontFamily::Monospace));
                                if ui.add(lang_edit).changed() {
                                    let mut next = doc.clone();
                                    next.blocks[idx] = Block::CodeBlock {
                                        language: lang,
                                        code: code.clone(),
                                    };
                                    out.updated_doc = Some(next);
                                    out.record_history = true;
                                }
                            });
                        });

                        let mut code_draft = code.clone();
                        let edit_out = TextEdit::multiline(&mut code_draft)
                            .id(block_edit_id(tab_id, idx))
                            .frame(false)
                            .code_editor()
                            .desired_rows(code.lines().count().clamp(2, 30))
                            .desired_width(ui.available_width())
                            .show(ui);
                        if focus_request.is_some() {
                            edit_out.response.request_focus();
                        }
                        if edit_out.response.gained_focus() {
                            out.next_active_block = Some(idx);
                        }
                        let cursor_byte = edit_out
                            .cursor_range
                            .map(|cr| char_idx_to_byte_idx(&code_draft, cr.primary.ccursor.index))
                            .unwrap_or(code_draft.len());
                        if edit_out.response.has_focus() && ctrl_enter_pressed {
                            let (next_doc, next_idx) = exit_block_below(doc, idx);
                            if next_doc != *doc {
                                out.updated_doc = Some(next_doc);
                                out.record_history = true;
                            }
                            out.next_active_block = Some(next_idx);
                            out.request_focus_block = Some((next_idx, Some((0, 0))));
                        } else if edit_out.response.has_focus()
                            && down_pressed
                            && cursor_byte >= code_draft.len()
                        {
                            let (next_doc, next_idx) = exit_block_below(doc, idx);
                            if next_doc != *doc {
                                out.updated_doc = Some(next_doc);
                                out.record_history = true;
                            }
                            out.next_active_block = Some(next_idx);
                            out.request_focus_block = Some((next_idx, Some((0, 0))));
                        } else if edit_out.response.has_focus()
                            && up_pressed
                            && cursor_byte == 0
                            && idx > 0
                        {
                            out.next_active_block = Some(idx - 1);
                            out.request_focus_block = Some((idx - 1, None));
                        } else if code_draft != *code {
                            out.updated_doc = Some(update_block_text(doc, idx, code_draft));
                            out.record_history = true;
                        }
                    });
            }
            Block::HorizontalRule => {
                ui.add_space(6.0);
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 10.0), egui::Sense::click());
                let y = rect.center().y;
                ui.painter().line_segment(
                    [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                    Stroke::new(1.5, if is_active { palette.accent } else { palette.border }),
                );
                if resp.clicked() {
                    out.next_active_block = Some(idx);
                }
                if is_active && backspace_pressed {
                    let (merged, target, _) = merge_with_previous(doc, idx);
                    out.updated_doc = Some(merged);
                    out.record_history = true;
                    out.next_active_block = Some(target);
                    out.request_focus_block = Some((target, None));
                } else if is_active && (enter_pressed || ctrl_enter_pressed) {
                    let (next_doc, next_idx) = exit_block_below(doc, idx);
                    if next_doc != *doc {
                        out.updated_doc = Some(next_doc);
                        out.record_history = true;
                    }
                    out.next_active_block = Some(next_idx);
                    out.request_focus_block = Some((next_idx, Some((0, 0))));
                }
                ui.add_space(6.0);
            }
            Block::Table { headers, rows } => {
                let border_color = if is_active {
                    palette.accent
                } else {
                    palette.border
                };
                let frame_resp = Frame::NONE
                    .stroke(Stroke::new(1.0, border_color))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        let mut next_headers = headers.clone();
                        let mut next_rows = rows.clone();
                        let mut changed = false;
                        let mut append_row_requested = false;
                        let mut append_col_requested = false;
                        let row_count = next_rows.len();
                        let col_count = next_headers.len();

                        egui::Grid::new(("table", tab_id, idx))
                            .striped(true)
                            .spacing(Vec2::new(12.0, 6.0))
                            .show(ui, |ui| {
                                for (col_idx, h) in next_headers.iter_mut().enumerate() {
                                    if is_active {
                                        let edit = TextEdit::singleline(h)
                                            .id(Id::new(("tbl_h", tab_id, idx, col_idx)))
                                            .frame(false)
                                            .font(FontId::new(14.0, font_family_bold()))
                                            .desired_width(110.0);
                                        let cell_resp = ui.add(edit);
                                        if cell_resp.changed() {
                                            changed = true;
                                        }
                                        if row_count == 0
                                            && col_idx + 1 == col_count
                                            && cell_resp.has_focus()
                                            && tab_pressed
                                        {
                                            append_row_requested = true;
                                        }
                                    } else {
                                        let resp = ui
                                            .add(
                                                egui::Label::new(
                                                    RichText::new(h.as_str())
                                                        .font(FontId::new(14.0, font_family_bold()))
                                                        .color(palette.text_primary),
                                                )
                                                .sense(egui::Sense::click()),
                                            )
                                            .on_hover_text(&strings.table_edit_hint);
                                        if resp.clicked() {
                                            out.next_active_block = Some(idx);
                                        }
                                    }
                                }
                                ui.end_row();
                                for (row_idx, row) in next_rows.iter_mut().enumerate() {
                                    let this_row_cols = row.len();
                                    for (col_idx, cell) in row.iter_mut().enumerate() {
                                        if is_active {
                                            let edit = TextEdit::singleline(cell)
                                                .id(Id::new(("tbl_c", tab_id, idx, row_idx, col_idx)))
                                                .frame(false)
                                                .font(FontId::new(14.0, FontFamily::Proportional))
                                                .desired_width(110.0);
                                            let cell_resp = ui.add(edit);
                                            if cell_resp.changed() {
                                                changed = true;
                                            }
                                            if row_idx + 1 == row_count
                                                && col_idx + 1 == this_row_cols
                                                && cell_resp.has_focus()
                                                && tab_pressed
                                            {
                                                append_row_requested = true;
                                            }
                                        } else {
                                            let resp = ui
                                                .add(
                                                    egui::Label::new(
                                                        RichText::new(cell.as_str())
                                                            .size(14.0)
                                                            .color(palette.text_primary),
                                                    )
                                                    .sense(egui::Sense::click()),
                                                )
                                                .on_hover_text(&strings.table_edit_hint);
                                            if resp.clicked() {
                                                out.next_active_block = Some(idx);
                                            }
                                        }
                                    }
                                    ui.end_row();
                                }
                            });

                        if is_active {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(&strings.table_add_row)
                                                .size(11.5)
                                                .color(palette.text_muted),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    append_row_requested = true;
                                }
                                ui.separator();
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(&strings.table_add_col)
                                                .size(11.5)
                                                .color(palette.text_muted),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    append_col_requested = true;
                                }
                            });
                        }

                        let mut updated = if changed {
                            let mut next = doc.clone();
                            next.blocks[idx] = Block::Table {
                                headers: next_headers,
                                rows: next_rows,
                            };
                            Some(next)
                        } else {
                            None
                        };

                        if append_row_requested {
                            let base = updated.as_ref().unwrap_or(doc);
                            let next_doc = add_table_row(base, idx);
                            let new_row_idx = rows.len();
                            ui.ctx().memory_mut(|m| {
                                m.request_focus(Id::new(("tbl_c", tab_id, idx, new_row_idx, 0)));
                            });
                            updated = Some(next_doc);
                        }
                        if append_col_requested {
                            let base = updated.as_ref().unwrap_or(doc);
                            updated = Some(add_table_column(
                                base,
                                idx,
                                &strings.table_new_col_header,
                            ));
                        }

                        if let Some(next_doc) = updated {
                            out.updated_doc = Some(next_doc);
                            out.record_history = true;
                        }
                    });

                if is_active && ctrl_enter_pressed {
                    let (next_doc, next_idx) = exit_block_below(doc, idx);
                    if next_doc != *doc {
                        out.updated_doc = Some(next_doc);
                        out.record_history = true;
                    }
                    out.next_active_block = Some(next_idx);
                    out.request_focus_block = Some((next_idx, Some((0, 0))));
                } else if frame_resp.response.clicked() {
                    out.next_active_block = Some(idx);
                }
            }
        });
        if is_search_target && scroll_to_active_match {
            block_resp.response.scroll_to_me(Some(Align::Center));
        }

        if let Some(pos) = pointer_pos {
            let rect = block_resp.response.rect;
            let vertically_inside = pos.y >= rect.top() && pos.y <= rect.bottom();
            if vertically_inside {
                if primary_pressed {
                    if shift_held {
                        let anchor = drag_anchor_block.unwrap_or(active_block);
                        out.selected_blocks_change = Some(Some((anchor.min(idx), anchor.max(idx))));
                    } else {
                        out.drag_anchor_change = Some(Some(idx));
                        if selected_blocks.is_some() {
                            out.selected_blocks_change = Some(None);
                        }
                    }
                } else if primary_down {
                    if let Some(anchor) = drag_anchor_block {
                        if idx != anchor {
                            out.selected_blocks_change =
                                Some(Some((anchor.min(idx), anchor.max(idx))));
                        } else if selected_blocks.is_some() {
                            out.selected_blocks_change = Some(None);
                        }
                    }
                }
            }
        }
    }

    // Clicking empty space below the last block focuses the trailing paragraph
    // (creating one if the document ends with a code block, table, or horizontal rule)
    let remaining = ui.available_size();
    let click_height = remaining.y.max(120.0);
    let (_, resp) = ui.allocate_exact_size(
        Vec2::new(remaining.x.max(100.0), click_height),
        egui::Sense::click(),
    );
    if resp.clicked() {
        let (next_doc, target_idx) = ensure_trailing_paragraph(doc);
        if next_doc != *doc {
            out.updated_doc = Some(next_doc);
            out.record_history = true;
        }
        out.next_active_block = Some(target_idx);
        out.request_focus_block = Some((target_idx, None));
    }

    out
}

#[allow(clippy::too_many_arguments)]
fn handle_block_edit_events(
    doc: &Document,
    idx: usize,
    original_text: &str,
    draft: String,
    edit_out: &egui::text_edit::TextEditOutput,
    enter_pressed: bool,
    backspace_pressed: bool,
    up_pressed: bool,
    down_pressed: bool,
    allow_shortcuts: bool,
    out: &mut WysiwygOutput,
) {
    if edit_out.response.gained_focus() {
        out.next_active_block = Some(idx);
    }

    let cursor_byte = edit_out
        .cursor_range
        .map(|cr| char_idx_to_byte_idx(&draft, cr.primary.ccursor.index))
        .unwrap_or(draft.len());

    if let Some(cr) = edit_out.cursor_range {
        let a = char_idx_to_byte_idx(&draft, cr.primary.ccursor.index);
        let b = char_idx_to_byte_idx(&draft, cr.secondary.ccursor.index);
        out.selection_range = Some((a.min(b), a.max(b)));
    }

    if edit_out.response.has_focus() && enter_pressed {
        let cleaned = draft.replacen('\n', "", 1);
        let split_pos = cursor_byte.saturating_sub(1).min(cleaned.len());
        let doc_with_clean = update_block_text(doc, idx, cleaned);
        let (split_doc, next_idx) = split_block(&doc_with_clean, idx, split_pos);
        out.updated_doc = Some(split_doc);
        out.record_history = true;
        out.next_active_block = Some(next_idx);
        out.request_focus_block = Some((next_idx, Some((0, 0))));
        return;
    }

    if edit_out.response.has_focus() && backspace_pressed && cursor_byte == 0 && draft == original_text
    {
        let (merged, target_idx, merge_byte_col) = merge_with_previous(doc, idx);
        if merged != *doc {
            let merge_char_col = merged.blocks.get(target_idx).map(|b| {
                let c = b.plain_text()[..merge_byte_col.min(b.plain_text().len())]
                    .chars()
                    .count();
                (c, c)
            });
            out.updated_doc = Some(merged);
            out.record_history = true;
            out.next_active_block = Some(target_idx);
            out.request_focus_block = Some((target_idx, merge_char_col));
            return;
        }
    }

    if edit_out.response.has_focus() && up_pressed && cursor_byte == 0 && idx > 0 {
        out.next_active_block = Some(idx - 1);
        out.request_focus_block = Some((idx - 1, None));
        return;
    }

    if edit_out.response.has_focus()
        && down_pressed
        && cursor_byte >= draft.len()
        && idx + 1 < doc.blocks.len()
    {
        out.next_active_block = Some(idx + 1);
        out.request_focus_block = Some((idx + 1, Some((0, 0))));
        return;
    }

    if draft != original_text {
        if allow_shortcuts {
            if let Some(converted) = detect_block_shortcut(&draft) {
                let mut next = doc.clone();
                next.blocks[idx] = converted;
                out.updated_doc = Some(next);
                out.record_history = true;
                out.request_focus_block = Some((idx, None));
                return;
            }
        }
        out.updated_doc = Some(update_block_text(doc, idx, draft));
        out.record_history = true;
    }
}

pub fn char_idx_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map_or(s.len(), |(byte_idx, _)| byte_idx)
}

pub fn render_source_editor(
    ui: &mut egui::Ui,
    tab_id: u64,
    source: &str,
    palette: &ThemePalette,
) -> Option<String> {
    let mut draft = source.to_string();
    let palette_copy = *palette;
    let mut layouter = move |ui: &egui::Ui, text: &str, wrap_width: f32| {
        let mut job = LayoutJob {
            wrap: egui::text::TextWrapping {
                max_width: wrap_width,
                ..Default::default()
            },
            ..Default::default()
        };
        for (idx, line) in text.split('\n').enumerate() {
            if idx > 0 {
                job.append(
                    "\n",
                    0.0,
                    TextFormat {
                        font_id: FontId::new(14.0, FontFamily::Monospace),
                        color: palette_copy.text_primary,
                        ..Default::default()
                    },
                );
            }
            let color = if line.starts_with('#') {
                palette_copy.accent
            } else if line.starts_with('>') || line.starts_with("```") {
                palette_copy.text_muted
            } else {
                palette_copy.text_primary
            };
            job.append(
                line,
                0.0,
                TextFormat {
                    font_id: FontId::new(14.0, FontFamily::Monospace),
                    color,
                    ..Default::default()
                },
            );
        }
        ui.fonts(|f| f.layout_job(job))
    };

    let output = TextEdit::multiline(&mut draft)
        .id(Id::new(("downish_source", tab_id)))
        .frame(false)
        .desired_width(ui.available_width())
        .desired_rows(30)
        .layouter(&mut layouter)
        .show(ui);

    if output.response.changed() {
        Some(draft)
    } else {
        None
    }
}
