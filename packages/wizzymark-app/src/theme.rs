use eframe::egui::{self, Color32, Stroke, Visuals};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub bg_canvas: Color32,
    pub bg_chrome: Color32,
    pub bg_tab_active: Color32,
    pub bg_tab_inactive: Color32,
    pub bg_code: Color32,
    pub bg_inline_code: Color32,
    pub bg_search_hit: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub text_delimiter: Color32,
    pub accent: Color32,
    pub quote_bar: Color32,
    pub border: Color32,
    pub dirty_dot: Color32,
    pub error_text: Color32,
}

impl ThemeMode {
    pub fn toggle(self) -> Self {
        match self {
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::Light,
        }
    }

    pub fn palette(self) -> ThemePalette {
        match self {
            ThemeMode::Light => ThemePalette {
                bg_canvas: Color32::from_rgb(252, 252, 250),
                bg_chrome: Color32::from_rgb(241, 242, 245),
                bg_tab_active: Color32::from_rgb(252, 252, 250),
                bg_tab_inactive: Color32::from_rgb(232, 234, 239),
                bg_code: Color32::from_rgb(243, 244, 247),
                bg_inline_code: Color32::from_rgb(235, 237, 242),
                bg_search_hit: Color32::from_rgb(255, 230, 138),
                text_primary: Color32::from_rgb(30, 34, 42),
                text_muted: Color32::from_rgb(112, 118, 130),
                text_delimiter: Color32::from_rgb(175, 180, 190),
                accent: Color32::from_rgb(37, 99, 235),
                quote_bar: Color32::from_rgb(148, 163, 184),
                border: Color32::from_rgb(218, 222, 230),
                dirty_dot: Color32::from_rgb(234, 88, 12),
                error_text: Color32::from_rgb(200, 40, 40),
            },
            ThemeMode::Dark => ThemePalette {
                bg_canvas: Color32::from_rgb(24, 26, 31),
                bg_chrome: Color32::from_rgb(18, 20, 24),
                bg_tab_active: Color32::from_rgb(24, 26, 31),
                bg_tab_inactive: Color32::from_rgb(30, 33, 40),
                bg_code: Color32::from_rgb(32, 35, 43),
                bg_inline_code: Color32::from_rgb(42, 46, 56),
                bg_search_hit: Color32::from_rgb(120, 92, 24),
                text_primary: Color32::from_rgb(228, 232, 240),
                text_muted: Color32::from_rgb(138, 145, 160),
                text_delimiter: Color32::from_rgb(90, 96, 110),
                accent: Color32::from_rgb(96, 165, 250),
                quote_bar: Color32::from_rgb(96, 115, 145),
                border: Color32::from_rgb(48, 52, 63),
                dirty_dot: Color32::from_rgb(251, 146, 60),
                error_text: Color32::from_rgb(248, 113, 113),
            },
        }
    }

    pub fn apply(self, ctx: &egui::Context) {
        let p = self.palette();
        let mut visuals = match self {
            ThemeMode::Light => Visuals::light(),
            ThemeMode::Dark => Visuals::dark(),
        };
        visuals.panel_fill = p.bg_canvas;
        visuals.window_fill = p.bg_chrome;
        visuals.extreme_bg_color = p.bg_code;
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_primary);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
        visuals.selection.bg_fill = p.accent.linear_multiply(0.35);
        ctx.set_visuals(visuals);
    }
}

pub fn heading_font_size(level: u8) -> f32 {
    match level {
        1 => 28.0,
        2 => 22.0,
        3 => 18.5,
        4 => 16.5,
        5 => 15.0,
        _ => 14.0,
    }
}
