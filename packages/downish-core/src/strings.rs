use serde::Deserialize;

const DEFAULT_EN_JSON: &str = include_str!("../locales/en.json");

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct ShortcutEntry {
    pub keys: String,
    pub desc: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Strings {
    pub app_title: String,
    pub untitled_tab: String,
    pub new_tab_tooltip: String,
    pub close_tab_tooltip: String,
    pub open_file: String,
    pub open_file_tooltip: String,
    pub save_file: String,
    pub save_file_tooltip: String,
    pub save_as: String,
    pub save_as_tooltip: String,
    pub mode_wysiwyg: String,
    pub mode_source: String,
    pub toggle_mode_tooltip: String,
    pub theme_dark: String,
    pub theme_light: String,
    pub toggle_theme_tooltip: String,
    pub find_placeholder: String,
    pub find_tooltip: String,
    pub find_prev_tooltip: String,
    pub find_next_tooltip: String,
    pub find_close_tooltip: String,
    pub find_no_matches: String,
    pub find_match_counter: String,
    pub status_words: String,
    pub status_chars: String,
    pub status_lines: String,
    pub status_blocks: String,
    pub status_read_time: String,
    pub status_tasks: String,
    pub code_copy: String,
    pub code_copied: String,
    pub code_copy_tooltip: String,
    pub status_unsaved: String,
    pub status_saved: String,
    pub dialog_unsaved_title: String,
    pub dialog_unsaved_body: String,
    pub dialog_save: String,
    pub dialog_discard: String,
    pub dialog_cancel: String,
    pub placeholder_empty_doc: String,
    pub placeholder_heading: String,
    pub placeholder_code_lang: String,
    pub placeholder_quote: String,
    pub toolbar_bold_tooltip: String,
    pub toolbar_italic_tooltip: String,
    pub toolbar_code_tooltip: String,
    pub toolbar_strike_tooltip: String,
    pub toolbar_link_tooltip: String,
    pub toolbar_h1_tooltip: String,
    pub toolbar_h2_tooltip: String,
    pub toolbar_h3_tooltip: String,
    pub toolbar_bullet_tooltip: String,
    pub toolbar_task_tooltip: String,
    pub toolbar_quote_tooltip: String,
    pub toolbar_code_block_tooltip: String,
    pub toolbar_hr_tooltip: String,
    pub error_open_failed: String,
    pub error_save_failed: String,
    pub error_dismiss_tooltip: String,
    pub recovery_restored_notice: String,
    pub toggle_toolbar_tooltip: String,
    pub toolbar_label: String,
    pub link_open_tooltip: String,
    pub table_edit_hint: String,
    pub table_add_row: String,
    pub table_add_col: String,
    pub table_new_col_header: String,
    pub help_button_label: String,
    pub help_button_tooltip: String,
    pub help_modal_title: String,
    pub help_close: String,
    pub help_section_files: String,
    pub help_section_editing: String,
    pub help_section_prefixes: String,
    pub help_esc_hint: String,
    pub help_files_items: Vec<ShortcutEntry>,
    pub help_editing_items: Vec<ShortcutEntry>,
    pub help_prefixes_items: Vec<ShortcutEntry>,
    pub file_filter_markdown: String,
    pub file_filter_all: String,
    pub welcome_title: String,
    pub welcome_body: String,
}

impl Strings {
    pub fn load_default() -> Self {
        serde_json::from_str(DEFAULT_EN_JSON).expect("embedded locales/en.json must be valid JSON")
    }

    pub fn format_template(template: &str, replacements: &[(&str, &str)]) -> String {
        replacements.iter().fold(template.to_string(), |acc, (key, val)| {
            acc.replace(&format!("{{{key}}}"), val)
        })
    }
}
