#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod chrome;
mod prefs;
mod theme;
mod wysiwyg;

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::ViewportBuilder;
use wizzymark_core::strings::Strings;

use crate::app::WizzymarkApp;

fn main() -> eframe::Result {
    let strings = Strings::load_default();
    let initial_files: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    let initial_theme = prefs::load_saved_theme();

    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(strings.app_title)
            .with_icon(Arc::new(theme::build_app_icon()))
            .with_inner_size([1040.0, 720.0])
            .with_min_inner_size([560.0, 380.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };

    eframe::run_native(
        "wizzymark",
        options,
        Box::new(move |cc| Ok(Box::new(WizzymarkApp::new(cc, initial_files, initial_theme)))),
    )
}
