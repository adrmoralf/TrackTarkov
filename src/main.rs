#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! TrackTarkov: tracker local de misiones y hideout.
mod auto;
mod exits;
mod images;
mod labyrinth;
mod logs;
mod market;
mod model;
mod progress;
mod raid;
mod shots;
mod store;
mod sync;
mod tarkovdev;
mod ui;
mod update;
mod wiki;

use eframe::egui;

/// Dos ventanas a la vez se pisarían el progreso.
struct Busy;

impl eframe::App for Busy {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(30.0);
                ui.label("TrackTarkov ya está abierto en otra ventana.");
                ui.label("Ciérrala antes de abrir esta para no perder progreso.");
                ui.add_space(10.0);
                if ui.button("Cerrar").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }
}

/// `None` si otra ventana ya tiene el progreso. Se suelta sola al cerrar el programa.
fn claim() -> Option<Option<std::fs::File>> {
    let _ = std::fs::create_dir_all(store::dir());
    let Ok(f) = std::fs::File::create(store::dir().join("abierto.lock")) else { return Some(None) };
    match f.try_lock() {
        Err(std::fs::TryLockError::WouldBlock) => None,
        _ => Some(Some(f)),
    }
}

/// El icono de la ventana y de la barra de tareas; el del .exe lo pone `build.rs`.
fn icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icono-ventana.png")).unwrap_or_default()
}

fn main() -> eframe::Result {
    let Some(lock) = claim() else {
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_title("TrackTarkov").with_icon(icon()).with_inner_size([440.0, 160.0]).with_resizable(false),
            ..Default::default()
        };
        return eframe::run_native("TrackTarkov aviso", options, Box::new(|_| Ok(Box::new(Busy))));
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("TrackTarkov")
            .with_icon(icon())
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1020.0, 620.0]),
        ..Default::default()
    };
    let end = eframe::run_native("TrackTarkov", options, Box::new(|cc| Ok(Box::new(ui::App::new(&cc.egui_ctx)))));
    // La versión nueva necesita el progreso libre para abrirse.
    drop(lock);
    update::finish();
    end
}
