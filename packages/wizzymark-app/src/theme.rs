use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, Stroke, Visuals};

pub fn font_family_bold() -> FontFamily {
    FontFamily::Name("wizzymark_bold".into())
}

pub fn font_family_italic() -> FontFamily {
    FontFamily::Name("wizzymark_italic".into())
}

pub fn font_family_bold_italic() -> FontFamily {
    FontFamily::Name("wizzymark_bold_italic".into())
}

fn load_windows_font(file_name: &str) -> Option<Arc<FontData>> {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
    let path = PathBuf::from(windir).join("Fonts").join(file_name);
    let bytes = fs::read(path).ok()?;
    Some(Arc::new(FontData::from_owned(bytes)))
}

pub fn install_native_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let default_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let default_mono = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    if let Some(regular) = load_windows_font("segoeui.ttf") {
        fonts.font_data.insert("segoe_regular".into(), regular);
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe_regular".into());
    }

    let mut bold_chain = default_prop.clone();
    if let Some(bold) =
        load_windows_font("segoeuib.ttf").or_else(|| load_windows_font("seguisb.ttf"))
    {
        fonts.font_data.insert("segoe_bold".into(), bold);
        bold_chain.insert(0, "segoe_bold".into());
    }
    fonts.families.insert(font_family_bold(), bold_chain);

    let mut italic_chain = default_prop.clone();
    if let Some(italic) = load_windows_font("segoeuii.ttf") {
        fonts.font_data.insert("segoe_italic".into(), italic);
        italic_chain.insert(0, "segoe_italic".into());
    }
    fonts.families.insert(font_family_italic(), italic_chain);

    let mut bold_italic_chain = default_prop;
    if let Some(bold_italic) = load_windows_font("segoeuiz.ttf") {
        fonts
            .font_data
            .insert("segoe_bold_italic".into(), bold_italic);
        bold_italic_chain.insert(0, "segoe_bold_italic".into());
    }
    fonts
        .families
        .insert(font_family_bold_italic(), bold_italic_chain);

    let mut mono_chain = default_mono;
    if let Some(mono) = load_windows_font("consola.ttf") {
        fonts.font_data.insert("consolas".into(), mono);
        mono_chain.insert(0, "consolas".into());
    }
    fonts.families.insert(FontFamily::Monospace, mono_chain);

    ctx.set_fonts(fonts);
}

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
    pub text_code: Color32,
    pub accent: Color32,
    pub quote_bar: Color32,
    pub border: Color32,
    pub dirty_dot: Color32,
    pub success: Color32,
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
                text_code: Color32::from_rgb(159, 18, 57),
                accent: Color32::from_rgb(37, 99, 235),
                quote_bar: Color32::from_rgb(148, 163, 184),
                border: Color32::from_rgb(218, 222, 230),
                dirty_dot: Color32::from_rgb(234, 88, 12),
                success: Color32::from_rgb(22, 163, 74),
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
                text_code: Color32::from_rgb(229, 192, 123),
                accent: Color32::from_rgb(96, 165, 250),
                quote_bar: Color32::from_rgb(96, 115, 145),
                border: Color32::from_rgb(48, 52, 63),
                dirty_dot: Color32::from_rgb(251, 146, 60),
                success: Color32::from_rgb(74, 222, 128),
                error_text: Color32::from_rgb(248, 113, 113),
            },
        }
    }

    pub fn system_theme(self) -> egui::SystemTheme {
        match self {
            ThemeMode::Light => egui::SystemTheme::Light,
            ThemeMode::Dark => egui::SystemTheme::Dark,
        }
    }

    pub fn theme_preference(self) -> egui::ThemePreference {
        match self {
            ThemeMode::Light => egui::ThemePreference::Light,
            ThemeMode::Dark => egui::ThemePreference::Dark,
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
        ctx.set_theme(self.theme_preference());
        ctx.set_visuals(visuals);
        ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(self.system_theme()));
    }
}

pub fn build_app_icon() -> egui::IconData {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];
    let set_px = |buf: &mut [u8], x: usize, y: usize, r: u8, g: u8, b: u8, a: u8| {
        if x < size && y < size {
            let idx = (y * size + x) * 4;
            buf[idx] = r;
            buf[idx + 1] = g;
            buf[idx + 2] = b;
            buf[idx + 3] = a;
        }
    };

    // Rounded slate square background (#1E222B) with subtle accent border (#60A5FA)
    for y in 0..size {
        for x in 0..size {
            let dx = x.min(size - 1 - x);
            let dy = y.min(size - 1 - y);
            let in_corner_cut = dx + dy < 5;
            if in_corner_cut {
                continue;
            }
            let is_border = dx == 0 || dy == 0 || dx + dy == 5;
            if is_border {
                set_px(&mut rgba, x, y, 96, 165, 250, 255);
            } else {
                set_px(&mut rgba, x, y, 30, 34, 43, 255);
            }
        }
    }

    // Crisp geometric "W" monogram
    let draw_seg = |buf: &mut [u8], x0: f32, y0: f32, x1: f32, y1: f32, color: [u8; 3]| {
        for step in 0..=40 {
            let t = step as f32 / 40.0;
            let cx = x0 + (x1 - x0) * t;
            let cy = y0 + (y1 - y0) * t;
            for oy in -1..=1 {
                for ox in -1..=1 {
                    let px = (cx + ox as f32).round() as isize;
                    let py = (cy + oy as f32).round() as isize;
                    if px >= 0 && py >= 0 {
                        set_px(buf, px as usize, py as usize, color[0], color[1], color[2], 255);
                    }
                }
            }
        }
    };

    let fg = [235, 239, 246];
    let accent = [96, 165, 250];
    draw_seg(&mut rgba, 6.0, 9.0, 10.5, 23.0, fg);
    draw_seg(&mut rgba, 10.5, 23.0, 16.0, 13.0, accent);
    draw_seg(&mut rgba, 16.0, 13.0, 21.5, 23.0, accent);
    draw_seg(&mut rgba, 21.5, 23.0, 26.0, 9.0, fg);

    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}

pub fn heading_font_size(level: u8) -> f32 {
    match level {
        1 => 28.0,
        2 => 22.0,
        3 => 18.5,
        4 => 16.5,
        5 => 15.5,
        _ => 14.5,
    }
}

pub fn heading_top_space(level: u8) -> f32 {
    match level {
        1 => 18.0,
        2 => 16.0,
        3 => 12.0,
        4 => 10.0,
        _ => 8.0,
    }
}
