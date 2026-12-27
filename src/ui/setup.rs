//! Datos del personaje: primera apertura, cambios y temporada nueva.
use super::theme::*;
use crate::{images::Images, model::*, progress::*};
use eframe::egui::*;
use std::collections::BTreeMap;

pub enum Result {
    Open,
    Save,
    Cancel,
    Reset,
}

pub struct State {
    editing: bool,
    faction: String,
    level: u32,
    refs: bool,
    advanced: bool,
    stations: BTreeMap<String, u8>,
    confirm: bool,
}

impl State {
    pub fn new(p: &Progress, editing: bool) -> Self {
        Self {
            editing, faction: p.faction.clone(), level: p.level, refs: p.refs_builders,
            advanced: p.advanced_hideout, stations: p.stations.clone(), confirm: false,
        }
    }

    pub fn write(&self, p: &mut Progress, cat: &Catalog) {
        p.faction = self.faction.clone();
        p.level = self.level;
        p.refs_builders = self.refs;
        p.advanced_hideout = self.advanced;
        for s in &cat.stations {
            if let Some(n) = self.stations.get(&s.id) && *n != p.station(s) {
                p.set_station(s, *n, false);
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, cat: &Catalog, imgs: &mut Images, lang: Lang) -> Result {
        let mut out = Result::Open;
        CentralPanel::default().frame(panel(BG, 24)).show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.set_max_width(820.0);
                ui.label(head("Tu personaje de temporada", 30.0));
                if let Some(s) = &cat.season {
                    ui.label(muted(format!("Temporada {}: {}", s.number, s.name)));
                }

                section(ui, "Facción y nivel");
                ui.horizontal(|ui| {
                    for f in ["BEAR", "USEC"] {
                        ui.selectable_value(&mut self.faction, f.to_owned(), f);
                    }
                    ui.add_space(16.0);
                    ui.add(DragValue::new(&mut self.level).range(1..=79).speed(0.1).prefix("Nivel "));
                });

                section(ui, "Modificadores que cambian el hideout");
                ui.checkbox(&mut self.refs, "Ref's Builders");
                ui.label(muted("Los módulos se construyen con monedas GP y medallas Lega, salvo el alijo. Las cantidades no están publicadas: las anotas tú en cada módulo."));
                ui.add_space(4.0);
                ui.checkbox(&mut self.advanced, "Advanced Hideout");
                ui.label(muted("Empiezas con módulos ya construidos. Indica abajo cuáles tienes."));

                if self.advanced || self.editing {
                    section(ui, "Nivel actual de cada módulo");
                    let mut order: Vec<&Station> = cat.stations.iter().collect();
                    order.sort_by_cached_key(|s| fold(s.name.get(lang)));
                    Grid::new("modulos").num_columns(4).spacing([18.0, 6.0]).show(ui, |ui| {
                        for (k, s) in order.into_iter().enumerate() {
                            ui.horizontal(|ui| {
                                icon(ui, imgs, &s.image, 30.0);
                                ui.label(s.name.get(lang));
                            });
                            let now = self.stations.get(&s.id).copied().unwrap_or(u8::from(s.is_stash()));
                            ui.push_id(&s.id, |ui| ui.horizontal(|ui| {
                                if let Some(n) = stepper(ui, u32::from(now), u32::from(s.max())) {
                                    self.stations.insert(s.id.clone(), n as u8);
                                }
                            }));
                            if k % 2 == 1 {
                                ui.end_row();
                            }
                        }
                    });
                }

                ui.add_space(20.0);
                ui.horizontal(|ui| {
                    if primary(ui, if self.editing { "Guardar" } else { "Empezar" }).clicked() {
                        out = Result::Save;
                    }
                    if self.editing && ui.button("Cancelar").clicked() {
                        out = Result::Cancel;
                    }
                });

                if self.editing {
                    section(ui, "Temporada nueva");
                    ui.label(muted("Borra el progreso y empieza de cero. Antes se guarda una copia del progreso actual."));
                    if !self.confirm {
                        self.confirm = ui.button("Empezar temporada nueva").clicked();
                    } else {
                        ui.horizontal(|ui| {
                            ui.label("¿Seguro que quieres empezar de cero?");
                            if ui.button(RichText::new("Sí, empezar de cero").color(RED)).clicked() {
                                out = Result::Reset;
                            }
                            if ui.button("No").clicked() {
                                self.confirm = false;
                            }
                        });
                    }
                }
            });
        });
        out
    }
}

fn section(ui: &mut Ui, s: &str) {
    ui.add_space(18.0);
    ui.label(head(s, 18.0).color(GOLD));
}
