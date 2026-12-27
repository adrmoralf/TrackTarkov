//! Qué ha cambiado en las misiones desde la última actualización.
use super::{Action, Ctx, ago, theme::*};
use crate::sync::{Change, ChangeKind};
use eframe::egui::*;

pub fn show(ui: &mut Ui, cx: &mut Ctx, changes: &[Change]) {
    CentralPanel::default().frame(panel(BG, 18)).show(ui, |ui| {
        ui.label(head("Novedades", 27.0));
        ui.label(muted("Misiones añadidas, modificadas o retiradas, y páginas editadas en la wiki."));
        ui.add_space(8.0);
        if changes.is_empty() {
            ui.label("Todavía no hay cambios. Aparecerán aquí cuando se actualicen las misiones.");
            return;
        }
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, 30.0, changes.len(), |ui, range| {
            for c in &changes[range] {
                ui.horizontal(|ui| {
                    ui.set_height(30.0);
                    let color = match c.kind {
                        ChangeKind::Added => GREEN,
                        ChangeKind::Changed => GOLD,
                        ChangeKind::Removed => RED,
                        ChangeKind::WikiEdited => BLUE,
                    };
                    tag(ui, &c.detail, color);
                    let name = c.name.get(cx.p.lang);
                    match cx.cat.index.get(&c.task) {
                        Some(&i) => {
                            if ui.link(name).clicked() {
                                cx.out.push(Action::Open(i));
                            }
                        }
                        None => {
                            ui.label(name);
                        }
                    }
                    ui.label(muted(ago(c.when)));
                });
            }
        });
    });
}
