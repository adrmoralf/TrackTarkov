#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! TrackTarkov: tracker local de misiones y hideout.
mod images;
mod model;
mod progress;
mod raid;
mod store;
mod sync;
mod tarkovdev;
mod ui;
mod wiki;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("TrackTarkov")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1020.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native("TrackTarkov", options, Box::new(|cc| Ok(Box::new(ui::App::new(&cc.egui_ctx)))))
}
