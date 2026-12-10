use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Key, Margin, Modifiers, ScrollArea, TopBottomPanel};
use downish_core::editor::{
    BlockKind, convert_block_type, toggle_inline_wrap_across_blocks, update_block_text,
};
use downish_core::inline::{insert_markdown_link, smart_paste_url, toggle_inline_wrap};
use downish_core::recovery::{
    capture_recovery, deserialize_recovery, restore_workspace, serialize_recovery,
};
use downish_core::search::{SearchMatch, find_matches, next_match_index, prev_match_index};
use downish_core::strings::Strings;
use downish_core::tabs::{EditorMode, TabWorkspace};

use crate::chrome::{
    ChromeAction, UnsavedDecision, render_find_bar, render_formatting_bar, render_shortcuts_modal,
    render_status_bar, render_tab_bar, render_unsaved_dialog,
};
use crate::prefs;
use crate::theme::{ThemeMode, install_native_fonts};
use crate::wysiwyg::{
    block_edit_id, char_idx_to_byte_idx, render_source_editor, render_wysiwyg_document,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PendingClose {
    Tab(usize),
    Window(usize),
}

pub struct DownishApp {
    workspace: TabWorkspace,
    strings: Strings,
    theme: ThemeMode,
    show_formatting_bar: bool,
    show_shortcuts_help: bool,
    scroll_active_tab_pending: bool,
    saved_flash_until: Option<Instant>,
    pending_focus_block: Option<(usize, Option<(usize, usize)>)>,
    last_selection: Option<(usize, usize)>,
    selected_blocks: Option<(usize, usize)>,
    drag_anchor_block: Option<usize>,
    drag_anchor_char: Option<usize>,
    find_open: bool,
    find_focus_pending: bool,
    find_scroll_pending: bool,
    find_query: String,
    find_matches: Vec<SearchMatch>,
    find_active: Option<usize>,
    pending_close: Option<PendingClose>,
    allow_window_close: bool,
    recovery_dirty_since: Option<Instant>,
    error_banner: Option<String>,
}

impl DownishApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        initial_files: Vec<PathBuf>,
        initial_theme: ThemeMode,
    ) -> Self {
        let strings = Strings::load_default();
        let theme = initial_theme;
        install_native_fonts(&cc.egui_ctx);
        theme.apply(&cc.egui_ctx);

        let mut workspace = TabWorkspace::new();
        let mut error_banner = None;

        if let Some(raw_recovery) = prefs::load_recovery_json() {
            if let Ok(state) = deserialize_recovery(&raw_recovery) {
                if !state.tabs.is_empty() {
                    workspace = restore_workspace(&state);
                    error_banner = Some(strings.recovery_restored_notice.clone());
                }
            }
        }

        let cwd = std::env::current_dir().ok();
        for raw_path in initial_files {
            let path = if raw_path.is_absolute() {
                raw_path
            } else if let Some(dir) = &cwd {
                dir.join(&raw_path)
            } else {
                raw_path
            };
            match fs::read_to_string(&path) {
                Ok(content) => {
                    workspace = workspace.open_document(path, &content);
                }
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                    workspace = workspace.open_new_file(path);
                }
                Err(err) => {
                    error_banner = Some(Strings::format_template(
                        &strings.error_open_failed,
                        &[("error", &err.to_string())],
                    ));
                }
            }
        }

        Self {
            workspace,
            strings,
            theme,
            show_formatting_bar: false,
            show_shortcuts_help: false,
            scroll_active_tab_pending: false,
            saved_flash_until: None,
            pending_focus_block: Some((0, Some((0, 0)))),
            last_selection: None,
            selected_blocks: None,
            drag_anchor_block: None,
            drag_anchor_char: None,
            find_open: false,
            find_focus_pending: false,
            find_scroll_pending: false,
            find_query: String::new(),
            find_matches: Vec::new(),
            find_active: None,
            pending_close: None,
            allow_window_close: false,
            recovery_dirty_since: None,
            error_banner,
        }
    }

    fn mark_recovery_needed(&mut self) {
        if self.workspace.first_dirty_tab().is_some() {
            self.recovery_dirty_since = Some(Instant::now());
        } else {
            self.recovery_dirty_since = None;
            prefs::clear_recovery_file();
        }
    }

    fn flush_recovery_if_due(&mut self, ctx: &egui::Context) {
        let Some(since) = self.recovery_dirty_since else {
            return;
        };
        let debounce = Duration::from_secs(2);
        let elapsed = since.elapsed();
        if elapsed < debounce {
            ctx.request_repaint_after(debounce - elapsed);
            return;
        }
        self.recovery_dirty_since = None;
        match capture_recovery(&self.workspace) {
            Some(state) => {
                if let Ok(json) = serialize_recovery(&state) {
                    prefs::save_recovery_json(&json);
                }
            }
            None => prefs::clear_recovery_file(),
        }
    }

    fn open_file_dialog(&mut self) {
        let dialog = rfd::FileDialog::new()
            .add_filter(&self.strings.file_filter_markdown, &["md", "markdown", "txt"])
            .add_filter(&self.strings.file_filter_all, &["*"]);

        if let Some(paths) = dialog.pick_files() {
            for path in paths {
                self.open_path(path);
            }
        }
    }

    fn open_path(&mut self, path: PathBuf) {
        match fs::read_to_string(&path) {
            Ok(content) => {
                self.workspace = self.workspace.open_document(path, &content);
                self.pending_focus_block = Some((0, Some((0, 0))));
                self.scroll_active_tab_pending = true;
                self.selected_blocks = None;
                self.error_banner = None;
                self.refresh_search();
            }
            Err(err) => {
                self.error_banner = Some(Strings::format_template(
                    &self.strings.error_open_failed,
                    &[("error", &err.to_string())],
                ));
            }
        }
    }

    fn save_active(&mut self, force_dialog: bool) -> bool {
        let target_path = if force_dialog {
            None
        } else {
            self.workspace.active_tab().path.clone()
        };

        let path = match target_path {
            Some(p) => p,
            None => {
                let picked = rfd::FileDialog::new()
                    .add_filter(&self.strings.file_filter_markdown, &["md", "markdown"])
                    .add_filter(&self.strings.file_filter_all, &["*"])
                    .set_file_name("untitled.md")
                    .save_file();
                match picked {
                    Some(p) => p,
                    None => return false,
                }
            }
        };

        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }

        let content = self.workspace.active_tab().source_text.clone();
        match fs::write(&path, content) {
            Ok(()) => {
                self.workspace = self.workspace.mark_active_saved(Some(path));
                self.saved_flash_until = Some(Instant::now() + Duration::from_millis(1500));
                self.error_banner = None;
                self.mark_recovery_needed();
                true
            }
            Err(err) => {
                self.error_banner = Some(Strings::format_template(
                    &self.strings.error_save_failed,
                    &[("error", &err.to_string())],
                ));
                false
            }
        }
    }

    fn request_close_tab(&mut self, index: usize) {
        if let Some(tab) = self.workspace.tabs.get(index) {
            if tab.is_dirty() {
                self.workspace = self.workspace.select_tab(index);
                self.pending_close = Some(PendingClose::Tab(index));
                return;
            }
        }
        self.workspace = self.workspace.close_tab(index);
        self.refresh_search();
    }

    fn refresh_search(&mut self) {
        if !self.find_open || self.find_query.is_empty() {
            self.find_matches.clear();
            self.find_active = None;
            return;
        }
        self.find_matches = find_matches(&self.workspace.active_tab().document, &self.find_query);
        self.find_active = if self.find_matches.is_empty() {
            None
        } else {
            Some(0)
        };
    }

    fn live_block_selection(&self, ctx: &egui::Context, tab_id: u64, idx: usize, text: &str) -> Option<(usize, usize)> {
        let id = block_edit_id(tab_id, idx);
        egui::TextEdit::load_state(ctx, id)
            .and_then(|state| state.cursor.char_range())
            .map(|cr| {
                let a = char_idx_to_byte_idx(text, cr.primary.index);
                let b = char_idx_to_byte_idx(text, cr.secondary.index);
                (a.min(b), a.max(b))
            })
    }

    fn apply_inline_wrap(&mut self, ctx: &egui::Context, marker: &str) {
        let tab = self.workspace.active_tab();
        if tab.mode != EditorMode::Wysiwyg {
            return;
        }
        if let Some((start_blk, end_blk)) = self.selected_blocks {
            if start_blk != end_blk {
                let doc = toggle_inline_wrap_across_blocks(&tab.document, start_blk, end_blk, marker);
                self.workspace = self.workspace.update_active_document(doc, true);
                self.mark_recovery_needed();
                return;
            }
        }
        let tab_id = tab.id;
        let idx = tab.active_block;
        let Some(block) = tab.document.blocks.get(idx) else {
            return;
        };
        let text = block.plain_text();
        let (start, end) = self
            .live_block_selection(ctx, tab_id, idx, &text)
            .or(self.last_selection)
            .unwrap_or((text.len(), text.len()));
        let (updated, new_s, new_e) = toggle_inline_wrap(&text, start, end, marker);
        let s_char = updated[..new_s].chars().count();
        let e_char = updated[..new_e].chars().count();
        let doc = update_block_text(&tab.document, idx, updated);
        self.workspace = self.workspace.update_active_document(doc, true);
        self.mark_recovery_needed();
        self.last_selection = Some((new_s, new_e));
        self.pending_focus_block = Some((idx, Some((s_char, e_char))));
    }

    fn apply_insert_link(&mut self, ctx: &egui::Context) {
        let tab = self.workspace.active_tab();
        if tab.mode != EditorMode::Wysiwyg {
            return;
        }
        let tab_id = tab.id;
        let idx = tab.active_block;
        let Some(block) = tab.document.blocks.get(idx) else {
            return;
        };
        let text = block.plain_text();
        let (start, end) = self
            .live_block_selection(ctx, tab_id, idx, &text)
            .or(self.last_selection)
            .unwrap_or((text.len(), text.len()));
        let (updated, new_s, new_e) = insert_markdown_link(&text, start, end, "https://");
        let s_char = updated[..new_s].chars().count();
        let e_char = updated[..new_e].chars().count();
        let doc = update_block_text(&tab.document, idx, updated);
        self.workspace = self.workspace.update_active_document(doc, true);
        self.mark_recovery_needed();
        self.last_selection = Some((new_s, new_e));
        self.pending_focus_block = Some((idx, Some((s_char, e_char))));
    }

    fn apply_convert_block(&mut self, kind: BlockKind) {
        let tab = self.workspace.active_tab();
        if tab.mode != EditorMode::Wysiwyg {
            return;
        }
        let idx = tab.active_block;
        let doc = convert_block_type(&tab.document, idx, kind);
        self.workspace = self.workspace.update_active_document(doc, true);
        self.mark_recovery_needed();
        self.pending_focus_block = Some((idx, None));
    }

    fn handle_chrome_action(&mut self, ctx: &egui::Context, action: ChromeAction) {
        match action {
            ChromeAction::SelectTab(idx) => {
                self.workspace = self.workspace.select_tab(idx);
                self.scroll_active_tab_pending = true;
                self.selected_blocks = None;
                self.refresh_search();
            }
            ChromeAction::CloseTab(idx) => {
                self.selected_blocks = None;
                self.request_close_tab(idx);
            }
            ChromeAction::NewTab => {
                self.workspace = self.workspace.new_tab();
                self.pending_focus_block = Some((0, Some((0, 0))));
                self.scroll_active_tab_pending = true;
                self.selected_blocks = None;
                self.refresh_search();
            }
            ChromeAction::OpenFile => self.open_file_dialog(),
            ChromeAction::SaveFile => {
                self.save_active(false);
            }
            ChromeAction::SaveFileAs => {
                self.save_active(true);
            }
            ChromeAction::ToggleMode => {
                self.workspace = self.workspace.toggle_active_mode();
            }
            ChromeAction::ToggleTheme => {
                self.theme = self.theme.toggle();
                self.theme.apply(ctx);
                prefs::save_theme(self.theme);
            }
            ChromeAction::ToggleToolbar => {
                self.show_formatting_bar = !self.show_formatting_bar;
            }
            ChromeAction::ToggleHelp => {
                self.show_shortcuts_help = !self.show_shortcuts_help;
            }
            ChromeAction::ToggleFind => {
                self.find_open = !self.find_open;
                self.find_focus_pending = self.find_open;
                self.refresh_search();
            }
            ChromeAction::FindQueryChanged(q) => {
                self.find_query = q;
                self.refresh_search();
                self.find_scroll_pending = true;
            }
            ChromeAction::FindNext => {
                self.find_active = next_match_index(self.find_active, self.find_matches.len());
                self.find_scroll_pending = true;
            }
            ChromeAction::FindPrev => {
                self.find_active = prev_match_index(self.find_active, self.find_matches.len());
                self.find_scroll_pending = true;
            }
            ChromeAction::CloseFind => {
                self.find_open = false;
                self.find_matches.clear();
                self.find_active = None;
                self.find_scroll_pending = false;
            }
            ChromeAction::WrapInline(marker) => self.apply_inline_wrap(ctx, marker),
            ChromeAction::InsertLink => self.apply_insert_link(ctx),
            ChromeAction::ConvertBlock(kind) => self.apply_convert_block(kind),
            ChromeAction::DismissError => {
                self.error_banner = None;
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) -> Option<ChromeAction> {
        let is_wysiwyg = self.workspace.active_tab().mode == EditorMode::Wysiwyg;
        let mut did_undo = false;
        let mut did_redo = false;
        let mut select_all_blocks = false;
        let mut deferred_format = None;

        if is_wysiwyg {
            ctx.input_mut(|i| {
                if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                    || i.consume_key(Modifiers::COMMAND, Key::Y)
                {
                    did_redo = true;
                } else if i.consume_key(Modifiers::COMMAND, Key::Z) {
                    did_undo = true;
                } else if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::A) {
                    select_all_blocks = true;
                } else if i.consume_key(Modifiers::COMMAND, Key::B) {
                    deferred_format = Some(ChromeAction::WrapInline("**"));
                } else if i.consume_key(Modifiers::COMMAND, Key::I) {
                    deferred_format = Some(ChromeAction::WrapInline("*"));
                } else if i.consume_key(Modifiers::COMMAND, Key::Backtick) {
                    deferred_format = Some(ChromeAction::WrapInline("`"));
                } else if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::X) {
                    deferred_format = Some(ChromeAction::WrapInline("~~"));
                } else if i.consume_key(Modifiers::COMMAND, Key::K) {
                    deferred_format = Some(ChromeAction::InsertLink);
                }
            });
        }

        if did_undo {
            self.workspace = self.workspace.undo_active();
            self.mark_recovery_needed();
            return None;
        }
        if did_redo {
            self.workspace = self.workspace.redo_active();
            self.mark_recovery_needed();
            return None;
        }
        if select_all_blocks {
            let last = self.workspace.active_tab().document.blocks.len().saturating_sub(1);
            self.selected_blocks = Some((0, last));
            return None;
        }
        if deferred_format.is_some() {
            return deferred_format;
        }

        let mut triggered = None;
        ctx.input(|i| {
            let ctrl = i.modifiers.command;
            let shift = i.modifiers.shift;

            if i.key_pressed(Key::F1) {
                triggered = Some(ChromeAction::ToggleHelp);
            } else if ctrl && shift && i.key_pressed(Key::T) {
                triggered = Some(ChromeAction::ToggleToolbar);
            } else if ctrl && i.key_pressed(Key::T) {
                triggered = Some(ChromeAction::NewTab);
            } else if ctrl && i.key_pressed(Key::W) {
                triggered = Some(ChromeAction::CloseTab(self.workspace.active_index));
            } else if ctrl && i.key_pressed(Key::O) {
                triggered = Some(ChromeAction::OpenFile);
            } else if ctrl && shift && i.key_pressed(Key::S) {
                triggered = Some(ChromeAction::SaveFileAs);
            } else if ctrl && i.key_pressed(Key::S) {
                triggered = Some(ChromeAction::SaveFile);
            } else if ctrl && i.key_pressed(Key::Slash) {
                triggered = Some(ChromeAction::ToggleMode);
            } else if ctrl && i.key_pressed(Key::F) {
                triggered = Some(ChromeAction::ToggleFind);
            } else if ctrl && i.key_pressed(Key::Num1) {
                triggered = Some(ChromeAction::ConvertBlock(BlockKind::Heading(1)));
            } else if ctrl && i.key_pressed(Key::Num2) {
                triggered = Some(ChromeAction::ConvertBlock(BlockKind::Heading(2)));
            } else if ctrl && i.key_pressed(Key::Num3) {
                triggered = Some(ChromeAction::ConvertBlock(BlockKind::Heading(3)));
            } else if ctrl && i.key_pressed(Key::Num0) {
                triggered = Some(ChromeAction::ConvertBlock(BlockKind::Paragraph));
            } else if ctrl && i.key_pressed(Key::Tab) {
                self.workspace = if shift {
                    self.workspace.prev_tab()
                } else {
                    self.workspace.next_tab()
                };
                self.scroll_active_tab_pending = true;
                self.selected_blocks = None;
            }
        });

        if let Some(action) = triggered {
            self.handle_chrome_action(ctx, action);
        }
        None
    }

    fn handle_smart_url_paste(&mut self, ctx: &egui::Context) {
        let tab = self.workspace.active_tab();
        if tab.mode != EditorMode::Wysiwyg {
            return;
        }
        let tab_id = tab.id;
        let idx = tab.active_block;
        let Some(block) = tab.document.blocks.get(idx) else {
            return;
        };
        let text = block.plain_text();
        let Some((start, end)) = self.live_block_selection(ctx, tab_id, idx, &text) else {
            return;
        };
        if start == end {
            return;
        }

        let mut pasted_url = None;
        ctx.input_mut(|i| {
            let mut match_idx = None;
            for (ev_idx, ev) in i.events.iter().enumerate() {
                if let egui::Event::Paste(s) = ev {
                    if let Some(result) = smart_paste_url(&text, start, end, s) {
                        pasted_url = Some(result);
                        match_idx = Some(ev_idx);
                        break;
                    }
                }
            }
            if let Some(ev_idx) = match_idx {
                i.events.remove(ev_idx);
            }
        });

        if let Some((updated, new_s, new_e)) = pasted_url {
            let s_char = updated[..new_s].chars().count();
            let e_char = updated[..new_e].chars().count();
            let doc = update_block_text(&self.workspace.active_tab().document, idx, updated);
            self.workspace = self.workspace.update_active_document(doc, true);
            self.mark_recovery_needed();
            self.last_selection = Some((new_s, new_e));
            self.pending_focus_block = Some((idx, Some((s_char, e_char))));
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        for path in dropped {
            self.open_path(path);
        }
    }
}

impl eframe::App for DownishApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_window_close {
            if let Some(dirty_idx) = self.workspace.first_dirty_tab() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.workspace = self.workspace.select_tab(dirty_idx);
                self.pending_close = Some(PendingClose::Window(dirty_idx));
            } else {
                prefs::clear_recovery_file();
            }
        }

        self.flush_recovery_if_due(ctx);
        self.handle_smart_url_paste(ctx);
        let deferred_format = self.handle_shortcuts(ctx);
        self.handle_dropped_files(ctx);

        let palette = self.theme.palette();
        let active_title = self
            .workspace
            .active_tab()
            .display_title(&self.strings.untitled_tab);
        let dirty_prefix = if self.workspace.active_tab().is_dirty() {
            "• "
        } else {
            ""
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!(
            "{dirty_prefix}{active_title} — {}",
            self.strings.app_title
        )));

        let mut pending_action = None;

        let scroll_tab = self.scroll_active_tab_pending;
        self.scroll_active_tab_pending = false;

        TopBottomPanel::top("tab_bar")
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                if let Some(act) =
                    render_tab_bar(ui, &self.workspace, scroll_tab, &palette, &self.strings)
                {
                    pending_action = Some(act);
                }
                if self.show_formatting_bar {
                    let active_tab = self.workspace.active_tab();
                    let active_blk = active_tab.document.blocks.get(active_tab.active_block);
                    if let Some(act) = render_formatting_bar(
                        ui,
                        &palette,
                        &self.strings,
                        active_tab.mode,
                        active_blk,
                    ) {
                        pending_action = Some(act);
                    }
                }
                if self.find_open {
                    let focus_find = self.find_focus_pending;
                    self.find_focus_pending = false;
                    if let Some(act) = render_find_bar(
                        ui,
                        &self.find_query,
                        self.find_active,
                        self.find_matches.len(),
                        focus_find,
                        &palette,
                        &self.strings,
                    ) {
                        pending_action = Some(act);
                    }
                }
            });

        let saved_recently = match self.saved_flash_until {
            Some(until) if Instant::now() < until => {
                ctx.request_repaint_after(Duration::from_millis(200));
                true
            }
            Some(_) => {
                self.saved_flash_until = None;
                false
            }
            None => false,
        };

        TopBottomPanel::bottom("status_bar")
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let tab = self.workspace.active_tab();
                let stats = tab.document.stats();
                if let Some(act) = render_status_bar(
                    ui,
                    stats,
                    tab.is_dirty(),
                    saved_recently,
                    tab.mode,
                    self.theme,
                    self.show_formatting_bar,
                    self.error_banner.as_deref(),
                    &palette,
                    &self.strings,
                ) {
                    pending_action = Some(act);
                }
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg_canvas)
                    .inner_margin(Margin::symmetric(0, 8)),
            )
            .show(ctx, |ui| {
                let panel_rect = ui.max_rect();
                let scroll_out = ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let max_doc_width = 760.0_f32;
                    let side_pad = ((ui.available_width() - max_doc_width) * 0.5).max(28.0);
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.add_space(side_pad);
                        ui.vertical(|ui| {
                            ui.set_max_width(max_doc_width);
                            let tab = self.workspace.active_tab().clone();
                            match tab.mode {
                                EditorMode::Wysiwyg => {
                                    let focus_req = self.pending_focus_block.take();
                                    let had_explicit_cursor =
                                        matches!(focus_req, Some((_, Some(_))));
                                    let scroll_match = self.find_scroll_pending;
                                    self.find_scroll_pending = false;
                                    let wysiwyg_out = render_wysiwyg_document(
                                        ui,
                                        tab.id,
                                        &tab.document,
                                        tab.active_block,
                                        self.selected_blocks,
                                        self.drag_anchor_block,
                                        self.drag_anchor_char,
                                        focus_req,
                                        &palette,
                                        &self.strings,
                                        &self.find_query,
                                        &self.find_matches,
                                        self.find_active,
                                        scroll_match,
                                    );
                                    if !had_explicit_cursor {
                                        if let Some(sel) = wysiwyg_out.selection_range {
                                            self.last_selection = Some(sel);
                                        }
                                    }
                                    if let Some(sb) = wysiwyg_out.selected_blocks_change {
                                        self.selected_blocks = sb;
                                    }
                                    if let Some(da) = wysiwyg_out.drag_anchor_change {
                                        self.drag_anchor_block = da;
                                    }
                                    if let Some(dc) = wysiwyg_out.drag_anchor_char_change {
                                        self.drag_anchor_char = dc;
                                    }
                                    if let Some(next_doc) = wysiwyg_out.updated_doc {
                                        self.workspace = self
                                            .workspace
                                            .update_active_document(next_doc, wysiwyg_out.record_history);
                                        self.mark_recovery_needed();
                                        self.refresh_search();
                                    }
                                    if let Some(next_block) = wysiwyg_out.next_active_block {
                                        self.workspace = self.workspace.set_active_block(next_block);
                                    }
                                    if let Some(focus_block) = wysiwyg_out.request_focus_block {
                                        self.pending_focus_block = Some(focus_block);
                                    }
                                }
                                EditorMode::Source => {
                                    if let Some(next_src) =
                                        render_source_editor(ui, tab.id, &tab.source_text, &palette)
                                    {
                                        self.workspace = self.workspace.update_active_source(next_src);
                                        self.mark_recovery_needed();
                                    }
                                }
                            }
                            ui.add_space(48.0);
                        });
                    });
                });

                let max_scroll = scroll_out.content_size.y - scroll_out.inner_rect.height();
                if max_scroll > 40.0 {
                    let ratio = (scroll_out.state.offset.y / max_scroll).clamp(0.0, 1.0);
                    if ratio > 0.005 {
                        let bar_rect = egui::Rect::from_min_max(
                            egui::pos2(panel_rect.left(), panel_rect.top() - 8.0),
                            egui::pos2(
                                panel_rect.left() + panel_rect.width() * ratio,
                                panel_rect.top() - 6.0,
                            ),
                        );
                        ui.painter()
                            .rect_filled(bar_rect, 0.0, palette.accent.linear_multiply(0.75));
                    }
                }
            });

        if let Some(action) = pending_action.or(deferred_format) {
            self.handle_chrome_action(ctx, action);
        }

        if self.show_shortcuts_help
            && render_shortcuts_modal(ctx, &palette, &self.strings)
        {
            self.show_shortcuts_help = false;
        }

        if let Some(pending) = self.pending_close {
            let (tab_idx, closing_window) = match pending {
                PendingClose::Tab(idx) => (idx, false),
                PendingClose::Window(idx) => (idx, true),
            };
            let name = self
                .workspace
                .tabs
                .get(tab_idx)
                .map(|t| t.display_title(&self.strings.untitled_tab))
                .unwrap_or_else(|| self.strings.untitled_tab.clone());
            if let Some(decision) = render_unsaved_dialog(ctx, &name, &self.strings) {
                match decision {
                    UnsavedDecision::Save => {
                        if self.save_active(false) {
                            if closing_window {
                                if let Some(next_dirty) = self.workspace.first_dirty_tab() {
                                    self.workspace = self.workspace.select_tab(next_dirty);
                                    self.pending_close = Some(PendingClose::Window(next_dirty));
                                } else {
                                    prefs::clear_recovery_file();
                                    self.pending_close = None;
                                    self.allow_window_close = true;
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                            } else {
                                self.workspace = self.workspace.close_tab(tab_idx);
                                self.pending_close = None;
                            }
                        }
                    }
                    UnsavedDecision::Discard => {
                        self.workspace = self.workspace.close_tab(tab_idx);
                        if closing_window {
                            if let Some(next_dirty) = self.workspace.first_dirty_tab() {
                                self.workspace = self.workspace.select_tab(next_dirty);
                                self.pending_close = Some(PendingClose::Window(next_dirty));
                            } else {
                                prefs::clear_recovery_file();
                                self.pending_close = None;
                                self.allow_window_close = true;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        } else {
                            self.pending_close = None;
                        }
                    }
                    UnsavedDecision::Cancel => {
                        self.pending_close = None;
                    }
                }
            }
        }
    }
}
