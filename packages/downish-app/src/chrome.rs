use eframe::egui::{
    self, Align, Button, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Key,
    Layout, Margin, RichText, ScrollArea, Sense, Stroke, TextEdit, Vec2,
    scroll_area::ScrollBarVisibility,
};
use downish_core::editor::BlockKind;
use downish_core::markdown::{Block, DocumentStats};
use downish_core::strings::{ShortcutEntry, Strings};
use downish_core::tabs::{EditorMode, TabWorkspace};

use crate::theme::{ThemeMode, ThemePalette, font_family_bold};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChromeAction {
    SelectTab(usize),
    CloseTab(usize),
    NewTab,
    OpenFile,
    SaveFile,
    SaveFileAs,
    ToggleMode,
    ToggleTheme,
    ToggleToolbar,
    ToggleHelp,
    ToggleFind,
    FindQueryChanged(String),
    FindNext,
    FindPrev,
    CloseFind,
    WrapInline(&'static str),
    InsertLink,
    ConvertBlock(BlockKind),
    DismissError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsavedDecision {
    Save,
    Discard,
    Cancel,
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

fn ghost_action_button(
    ui: &mut egui::Ui,
    id_salt: &str,
    label: &str,
    font_size: f32,
    accented: bool,
    tooltip: &str,
    palette: &ThemePalette,
) -> bool {
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::new(font_size, FontFamily::Proportional),
        palette.text_primary,
    );
    let pad = Vec2::new(8.0, 3.0);
    let desired = galley.size() + pad * 2.0;
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    let hovered = resp.hovered();
    let pressed = resp.is_pointer_button_down_on();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let id = ui.make_persistent_id(id_salt);
    let hover_t = ui.ctx().animate_bool_with_time(id.with("h"), hovered, 0.12);
    let press_t = ui.ctx().animate_bool_with_time(id.with("p"), pressed, 0.06);

    let bg_base = if accented {
        palette.accent
    } else {
        palette.text_primary
    };
    let bg_alpha = if accented {
        0.10 + 0.10 * hover_t + 0.08 * press_t
    } else {
        0.09 * hover_t + 0.08 * press_t
    };

    if bg_alpha > 0.005 {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(5),
            bg_base.linear_multiply(bg_alpha),
        );
    }
    if hover_t > 0.01 || press_t > 0.01 {
        let border_col = if accented {
            palette.accent.linear_multiply(0.45 * hover_t.max(press_t))
        } else {
            palette.border.linear_multiply(0.8 * hover_t.max(press_t))
        };
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(5),
            Stroke::new(1.0, border_col),
            egui::StrokeKind::Inside,
        );
    }

    let text_color = if accented {
        palette.accent
    } else {
        lerp_color(palette.text_muted, palette.text_primary, hover_t.max(press_t))
    };
    let text_galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::new(font_size, FontFamily::Proportional),
        text_color,
    );
    let text_pos = egui::pos2(
        rect.center().x - text_galley.size().x * 0.5,
        rect.center().y - text_galley.size().y * 0.5 + press_t,
    );
    ui.painter().galley(text_pos, text_galley, text_color);

    resp.on_hover_text(tooltip).clicked()
}

pub fn render_tab_bar(
    ui: &mut egui::Ui,
    workspace: &TabWorkspace,
    scroll_active_into_view: bool,
    palette: &ThemePalette,
    strings: &Strings,
) -> Option<ChromeAction> {
    let mut action = None;

    Frame::NONE
        .fill(palette.bg_chrome)
        .inner_margin(Margin {
            left: 8,
            right: 8,
            top: 5,
            bottom: 0,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let reserved_right = 205.0_f32;
                let strip_width = (ui.available_width() - reserved_right).max(140.0);

                ui.allocate_ui_with_layout(
                    Vec2::new(strip_width, 28.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ScrollArea::horizontal()
                            .id_salt("tab_strip_scroll")
                            .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    for (idx, tab) in workspace.tabs.iter().enumerate() {
                                        let is_active = idx == workspace.active_index;
                                        let fill = if is_active {
                                            palette.bg_tab_active
                                        } else {
                                            palette.bg_tab_inactive
                                        };
                                        let stroke = if is_active {
                                            Stroke::new(1.0, palette.border)
                                        } else {
                                            Stroke::NONE
                                        };

                                        let tab_frame = Frame::NONE
                                            .fill(fill)
                                            .stroke(stroke)
                                            .corner_radius(CornerRadius {
                                                nw: 6,
                                                ne: 6,
                                                sw: 0,
                                                se: 0,
                                            })
                                            .inner_margin(Margin::symmetric(10, 5));

                                        let resp = tab_frame.show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                if tab.is_dirty() {
                                                    ui.label(
                                                        RichText::new("•")
                                                            .size(14.0)
                                                            .color(palette.dirty_dot),
                                                    );
                                                }
                                                let title =
                                                    tab.display_title(&strings.untitled_tab);
                                                let label_color = if is_active {
                                                    palette.text_primary
                                                } else {
                                                    palette.text_muted
                                                };
                                                let title_resp = ui.add_sized(
                                                    Vec2::new(
                                                        (title.len() as f32 * 7.2).clamp(44.0, 145.0),
                                                        18.0,
                                                    ),
                                                    egui::Label::new(
                                                        RichText::new(title)
                                                            .size(13.0)
                                                            .color(label_color),
                                                    )
                                                    .truncate()
                                                    .sense(egui::Sense::click()),
                                                );
                                                if title_resp.clicked() {
                                                    action = Some(ChromeAction::SelectTab(idx));
                                                }
                                                if title_resp.middle_clicked() {
                                                    action = Some(ChromeAction::CloseTab(idx));
                                                }
                                                if let Some(path) = &tab.path {
                                                    title_resp
                                                        .on_hover_text(path.display().to_string());
                                                }

                                                let close_btn = ui
                                                    .add(
                                                        Button::new(
                                                            RichText::new("×")
                                                                .size(13.0)
                                                                .color(palette.text_muted),
                                                        )
                                                        .frame(false)
                                                        .min_size(Vec2::new(16.0, 16.0)),
                                                    )
                                                    .on_hover_text(&strings.close_tab_tooltip);
                                                if close_btn.clicked() {
                                                    action = Some(ChromeAction::CloseTab(idx));
                                                }
                                            });
                                        });
                                        if is_active {
                                            if scroll_active_into_view {
                                                resp.response.scroll_to_me(None);
                                            }
                                            let r = resp.response.rect;
                                            ui.painter().line_segment(
                                                [
                                                    egui::pos2(r.left() + 6.0, r.top() + 1.0),
                                                    egui::pos2(r.right() - 6.0, r.top() + 1.0),
                                                ],
                                                Stroke::new(2.0, palette.accent),
                                            );
                                        }
                                        if resp.response.clicked() && action.is_none() {
                                            action = Some(ChromeAction::SelectTab(idx));
                                        }
                                    }

                                    let new_btn = ui
                                        .add(
                                            Button::new(
                                                RichText::new("+")
                                                    .size(15.0)
                                                    .color(palette.text_primary),
                                            )
                                            .frame(false)
                                            .min_size(Vec2::new(24.0, 24.0)),
                                        )
                                        .on_hover_text(&strings.new_tab_tooltip);
                                    if new_btn.clicked() {
                                        action = Some(ChromeAction::NewTab);
                                    }
                                });
                            });
                    },
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if ghost_action_button(
                        ui,
                        "chrome_save_as",
                        &strings.save_as,
                        12.0,
                        false,
                        &strings.save_as_tooltip,
                        palette,
                    ) {
                        action = Some(ChromeAction::SaveFileAs);
                    }
                    if ghost_action_button(
                        ui,
                        "chrome_save",
                        &strings.save_file,
                        12.0,
                        false,
                        &strings.save_file_tooltip,
                        palette,
                    ) {
                        action = Some(ChromeAction::SaveFile);
                    }
                    if ghost_action_button(
                        ui,
                        "chrome_open",
                        &strings.open_file,
                        12.0,
                        false,
                        &strings.open_file_tooltip,
                        palette,
                    ) {
                        action = Some(ChromeAction::OpenFile);
                    }
                });
            });
        });

    action
}

fn tool_btn(
    ui: &mut egui::Ui,
    label: &str,
    tooltip: &str,
    active: bool,
    palette: &ThemePalette,
) -> bool {
    let text_color = if active {
        palette.accent
    } else {
        palette.text_muted
    };
    let mut btn = Button::new(RichText::new(label).size(12.0).color(text_color))
        .min_size(Vec2::new(26.0, 22.0));
    if active {
        btn = btn
            .fill(palette.accent.linear_multiply(0.16))
            .corner_radius(CornerRadius::same(4));
    } else {
        btn = btn.frame(false);
    }
    ui.add(btn).on_hover_text(tooltip).clicked()
}

pub fn render_formatting_bar(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    strings: &Strings,
    mode: EditorMode,
    active_block: Option<&Block>,
) -> Option<ChromeAction> {
    if mode == EditorMode::Source {
        return None;
    }

    let mut action = None;
    let is_h = |lvl: u8| matches!(active_block, Some(Block::Heading { level, .. }) if *level == lvl);
    let is_bullet = matches!(active_block, Some(Block::BulletItem { .. }));
    let is_task = matches!(active_block, Some(Block::TaskItem { .. }));
    let is_quote = matches!(active_block, Some(Block::Blockquote { .. }));
    let is_code = matches!(active_block, Some(Block::CodeBlock { .. }));

    Frame::NONE
        .fill(palette.bg_canvas)
        .stroke(Stroke::new(0.5, palette.border))
        .inner_margin(Margin::symmetric(12, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;

                if tool_btn(ui, "B", &strings.toolbar_bold_tooltip, false, palette) {
                    action = Some(ChromeAction::WrapInline("**"));
                }
                if tool_btn(ui, "I", &strings.toolbar_italic_tooltip, false, palette) {
                    action = Some(ChromeAction::WrapInline("*"));
                }
                if tool_btn(ui, "`", &strings.toolbar_code_tooltip, false, palette) {
                    action = Some(ChromeAction::WrapInline("`"));
                }
                if tool_btn(ui, "S", &strings.toolbar_strike_tooltip, false, palette) {
                    action = Some(ChromeAction::WrapInline("~~"));
                }
                if tool_btn(ui, "Link", &strings.toolbar_link_tooltip, false, palette) {
                    action = Some(ChromeAction::InsertLink);
                }

                ui.separator();

                if tool_btn(ui, "H1", &strings.toolbar_h1_tooltip, is_h(1), palette) {
                    action = Some(ChromeAction::ConvertBlock(BlockKind::Heading(1)));
                }
                if tool_btn(ui, "H2", &strings.toolbar_h2_tooltip, is_h(2), palette) {
                    action = Some(ChromeAction::ConvertBlock(BlockKind::Heading(2)));
                }
                if tool_btn(ui, "H3", &strings.toolbar_h3_tooltip, is_h(3), palette) {
                    action = Some(ChromeAction::ConvertBlock(BlockKind::Heading(3)));
                }

                ui.separator();

                if tool_btn(ui, "•", &strings.toolbar_bullet_tooltip, is_bullet, palette) {
                    action = Some(ChromeAction::ConvertBlock(BlockKind::BulletItem));
                }
                if tool_btn(ui, "☐", &strings.toolbar_task_tooltip, is_task, palette) {
                    action = Some(ChromeAction::ConvertBlock(BlockKind::TaskItem));
                }
                if tool_btn(ui, "❝", &strings.toolbar_quote_tooltip, is_quote, palette) {
                    action = Some(ChromeAction::ConvertBlock(BlockKind::Blockquote));
                }
                if tool_btn(
                    ui,
                    "</>",
                    &strings.toolbar_code_block_tooltip,
                    is_code,
                    palette,
                ) {
                    action = Some(ChromeAction::ConvertBlock(BlockKind::CodeBlock));
                }
                if tool_btn(ui, "—", &strings.toolbar_hr_tooltip, false, palette) {
                    action = Some(ChromeAction::ConvertBlock(BlockKind::HorizontalRule));
                }
            });
        });
    action
}

pub fn render_find_bar(
    ui: &mut egui::Ui,
    query: &str,
    active_match: Option<usize>,
    total_matches: usize,
    focus_input: bool,
    palette: &ThemePalette,
    strings: &Strings,
) -> Option<ChromeAction> {
    let mut action = None;
    Frame::NONE
        .fill(palette.bg_chrome)
        .stroke(Stroke::new(1.0, palette.border))
        .inner_margin(Margin::symmetric(12, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let mut draft = query.to_string();
                let resp = ui.add(
                    TextEdit::singleline(&mut draft)
                        .desired_width(220.0)
                        .hint_text(&strings.find_placeholder),
                );
                if focus_input {
                    resp.request_focus();
                }
                if resp.changed() {
                    action = Some(ChromeAction::FindQueryChanged(draft));
                }
                if resp.has_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    let shift = ui.input(|i| i.modifiers.shift);
                    action = Some(if shift {
                        ChromeAction::FindPrev
                    } else {
                        ChromeAction::FindNext
                    });
                }
                if ui.input(|i| i.key_pressed(Key::Escape)) {
                    action = Some(ChromeAction::CloseFind);
                }

                let counter_text = if query.is_empty() {
                    String::new()
                } else if total_matches == 0 {
                    strings.find_no_matches.clone()
                } else {
                    let current_display = active_match.map_or(1, |i| i + 1).to_string();
                    let total_display = total_matches.to_string();
                    Strings::format_template(
                        &strings.find_match_counter,
                        &[("current", &current_display), ("total", &total_display)],
                    )
                };
                ui.label(RichText::new(counter_text).size(12.0).color(palette.text_muted));

                if ui
                    .button("▲")
                    .on_hover_text(&strings.find_prev_tooltip)
                    .clicked()
                {
                    action = Some(ChromeAction::FindPrev);
                }
                if ui
                    .button("▼")
                    .on_hover_text(&strings.find_next_tooltip)
                    .clicked()
                {
                    action = Some(ChromeAction::FindNext);
                }
                if ui
                    .button("×")
                    .on_hover_text(&strings.find_close_tooltip)
                    .clicked()
                {
                    action = Some(ChromeAction::CloseFind);
                }
            });
        });
    action
}

#[allow(clippy::too_many_arguments)]
pub fn render_status_bar(
    ui: &mut egui::Ui,
    stats: DocumentStats,
    is_dirty: bool,
    saved_recently: bool,
    mode: EditorMode,
    theme: ThemeMode,
    toolbar_visible: bool,
    error_banner: Option<&str>,
    palette: &ThemePalette,
    strings: &Strings,
) -> Option<ChromeAction> {
    let mut action = None;
    Frame::NONE
        .fill(palette.bg_chrome)
        .stroke(Stroke::new(0.5, palette.border))
        .inner_margin(Margin::symmetric(12, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let words = stats.words.to_string();
                let chars = stats.chars.to_string();
                let lines = stats.lines.to_string();
                let blocks = stats.blocks.to_string();

                let mut summary = format!(
                    "{}  ·  {}  ·  {}  ·  {}",
                    Strings::format_template(&strings.status_words, &[("count", &words)]),
                    Strings::format_template(&strings.status_chars, &[("count", &chars)]),
                    Strings::format_template(&strings.status_lines, &[("count", &lines)]),
                    Strings::format_template(&strings.status_blocks, &[("count", &blocks)]),
                );
                if stats.words >= 150 {
                    let mins = stats.reading_minutes.to_string();
                    summary.push_str(&format!(
                        "  ·  {}",
                        Strings::format_template(&strings.status_read_time, &[("mins", &mins)])
                    ));
                }
                ui.label(RichText::new(summary).size(11.5).color(palette.text_muted));

                if stats.tasks_total > 0 {
                    ui.separator();
                    let done = stats.tasks_done.to_string();
                    let total = stats.tasks_total.to_string();
                    let all_done = stats.tasks_done == stats.tasks_total;
                    let task_text = Strings::format_template(
                        &strings.status_tasks,
                        &[("done", &done), ("total", &total)],
                    );
                    let task_color = if all_done {
                        palette.success
                    } else {
                        palette.text_muted
                    };
                    ui.label(RichText::new(task_text).size(11.5).color(task_color));
                }

                if let Some(err) = error_banner {
                    ui.separator();
                    ui.label(RichText::new(err).size(11.5).color(palette.error_text));
                    if ui
                        .add(
                            Button::new(RichText::new("×").size(12.0).color(palette.error_text))
                                .frame(false)
                                .min_size(Vec2::new(16.0, 16.0)),
                        )
                        .on_hover_text(&strings.error_dismiss_tooltip)
                        .clicked()
                    {
                        action = Some(ChromeAction::DismissError);
                    }
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if ghost_action_button(
                        ui,
                        "status_help",
                        &strings.help_button_label,
                        11.5,
                        false,
                        &strings.help_button_tooltip,
                        palette,
                    ) {
                        action = Some(ChromeAction::ToggleHelp);
                    }

                    let theme_label = match theme {
                        ThemeMode::Dark => &strings.theme_dark,
                        ThemeMode::Light => &strings.theme_light,
                    };
                    if ghost_action_button(
                        ui,
                        "status_theme",
                        theme_label,
                        11.5,
                        false,
                        &strings.toggle_theme_tooltip,
                        palette,
                    ) {
                        action = Some(ChromeAction::ToggleTheme);
                    }

                    if ghost_action_button(
                        ui,
                        "status_toolbar",
                        &strings.toolbar_label,
                        11.5,
                        toolbar_visible,
                        &strings.toggle_toolbar_tooltip,
                        palette,
                    ) {
                        action = Some(ChromeAction::ToggleToolbar);
                    }

                    let mode_label = match mode {
                        EditorMode::Wysiwyg => &strings.mode_wysiwyg,
                        EditorMode::Source => &strings.mode_source,
                    };
                    if ghost_action_button(
                        ui,
                        "status_mode",
                        mode_label,
                        11.5,
                        true,
                        &strings.toggle_mode_tooltip,
                        palette,
                    ) {
                        action = Some(ChromeAction::ToggleMode);
                    }

                    ui.separator();

                    let (state_text, state_color) = if is_dirty {
                        (&strings.status_unsaved, palette.dirty_dot)
                    } else if saved_recently {
                        (&strings.status_saved, palette.accent)
                    } else {
                        (&strings.status_saved, palette.text_muted)
                    };
                    ui.label(RichText::new(state_text).size(11.5).color(state_color));
                });
            });
        });
    action
}

fn render_shortcut_section(
    ui: &mut egui::Ui,
    id_salt: &str,
    title: &str,
    items: &[ShortcutEntry],
    palette: &ThemePalette,
) {
    ui.label(
        RichText::new(title)
            .font(FontId::new(13.0, font_family_bold()))
            .color(palette.accent),
    );
    ui.add_space(4.0);
    egui::Grid::new(id_salt)
        .num_columns(2)
        .spacing(Vec2::new(12.0, 6.0))
        .show(ui, |ui| {
            for item in items {
                Frame::NONE
                    .fill(palette.bg_code)
                    .stroke(Stroke::new(1.0, palette.border))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::symmetric(7, 2))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(&item.keys)
                                .font(FontId::new(11.5, FontFamily::Monospace))
                                .color(palette.text_primary),
                        );
                    });
                ui.label(
                    RichText::new(&item.desc)
                        .size(12.5)
                        .color(palette.text_muted),
                );
                ui.end_row();
            }
        });
}

pub fn render_shortcuts_modal(
    ctx: &egui::Context,
    palette: &ThemePalette,
    strings: &Strings,
) -> bool {
    let mut should_close = ctx.input(|i| i.key_pressed(Key::Escape));
    egui::Window::new(&strings.help_modal_title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .min_width(620.0)
        .frame(
            Frame::window(&ctx.style())
                .fill(palette.bg_canvas)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.add_space(4.0);
            ui.columns(2, |cols| {
                render_shortcut_section(
                    &mut cols[0],
                    "shortcuts_files",
                    &strings.help_section_files,
                    &strings.help_files_items,
                    palette,
                );
                cols[0].add_space(16.0);
                render_shortcut_section(
                    &mut cols[0],
                    "shortcuts_prefixes",
                    &strings.help_section_prefixes,
                    &strings.help_prefixes_items,
                    palette,
                );

                render_shortcut_section(
                    &mut cols[1],
                    "shortcuts_editing",
                    &strings.help_section_editing,
                    &strings.help_editing_items,
                    palette,
                );
            });

            ui.add_space(14.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(&strings.help_esc_hint)
                        .size(11.5)
                        .color(palette.text_muted),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            Button::new(
                                RichText::new(&strings.help_close)
                                    .size(12.0)
                                    .color(palette.accent),
                            )
                            .fill(palette.accent.linear_multiply(0.14))
                            .corner_radius(CornerRadius::same(5))
                            .min_size(Vec2::new(64.0, 24.0)),
                        )
                        .clicked()
                    {
                        should_close = true;
                    }
                });
            });
        });
    should_close
}

pub fn render_unsaved_dialog(
    ctx: &egui::Context,
    tab_name: &str,
    strings: &Strings,
) -> Option<UnsavedDecision> {
    let mut decision = None;
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        return Some(UnsavedDecision::Cancel);
    }
    if ctx.input(|i| i.key_pressed(Key::Enter)) {
        return Some(UnsavedDecision::Save);
    }
    egui::Window::new(&strings.dialog_unsaved_title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            let body = Strings::format_template(&strings.dialog_unsaved_body, &[("name", tab_name)]);
            ui.label(body);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.button(&strings.dialog_save).clicked() {
                    decision = Some(UnsavedDecision::Save);
                }
                if ui.button(&strings.dialog_discard).clicked() {
                    decision = Some(UnsavedDecision::Discard);
                }
                if ui.button(&strings.dialog_cancel).clicked() {
                    decision = Some(UnsavedDecision::Cancel);
                }
            });
        });
    decision
}
