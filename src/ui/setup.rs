//! Datos del personaje: primera apertura, cambios y temporada nueva.
use super::theme::*;
use crate::{images::Images, logs, model::*, progress::*, shots};
use eframe::egui::*;
use std::{collections::BTreeMap, path::PathBuf};

const WIDTH: f32 = 780.0;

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
    still: bool,
    auto: bool,
    folder: String,
    /// Dónde están los registros del juego, si se han encontrado.
    logs: Option<PathBuf>,
    shots: bool,
    shots_folder: String,
    stations: BTreeMap<String, u8>,
    confirm: bool,
}

impl State {
    pub fn new(p: &Progress, editing: bool) -> Self {
        Self {
            editing, faction: p.faction.clone(), level: p.level, refs: p.refs_builders,
            advanced: p.advanced_hideout, still: p.still, stations: p.stations.clone(), confirm: false,
            auto: p.auto.on, folder: p.auto.folder.clone(), logs: if p.auto.on { logs::find(&p.auto.folder) } else { None },
            shots: p.auto.shots, shots_folder: p.auto.shots_folder.clone(),
        }
    }

    pub fn write(&self, p: &mut Progress, cat: &Catalog) {
        p.faction = self.faction.clone();
        p.level = self.level;
        p.refs_builders = self.refs;
        p.advanced_hideout = self.advanced;
        p.still = self.still;
        p.auto.on = self.auto;
        p.auto.folder = self.folder.trim().to_owned();
        p.auto.shots = self.shots;
        p.auto.shots_folder = self.shots_folder.trim().to_owned();
        if !self.auto {
            p.auto.stop();
        }
        for s in &cat.stations {
            if let Some(n) = self.stations.get(&s.id) && *n != p.station(s) {
                p.set_station(s, *n, false);
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, cat: &Catalog, imgs: &mut Images) -> Result {
        let mut out = Result::Open;
        CentralPanel::default().frame(Frame::new().fill(BG).inner_margin(Margin { left: 24, right: 20, top: 28, bottom: 20 })).show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                let side = ((ui.available_width() - WIDTH) / 2.0).max(0.0);
                ui.horizontal_top(|ui| {
                    ui.add_space(side);
                    ui.vertical(|ui| {
                        ui.set_max_width(WIDTH);
                        ui.label(head("Tu personaje de temporada", 38.0));
                        if let Some(s) = &cat.season {
                            ui.label(muted(format!("Temporada {}: {}", s.number, s.name)));
                        }

                        section(ui, "Facción y nivel");
                        ui.horizontal(|ui| {
                            for f in ["BEAR", "USEC"] {
                                ui.selectable_value(&mut self.faction, f.to_owned(), f);
                            }
                            ui.add_space(16.0);
                            ui.add(DragValue::new(&mut self.level).range(1..=79).speed(0.1).prefix("Nivel  "));
                        });

                        section(ui, "Modificadores que cambian el hideout");
                        toggle(ui, &mut self.refs, "Ref's Builders");
                        ui.label(muted("Los módulos se construyen con monedas GP y medallas Lega, salvo el alijo. Las cantidades no están publicadas: las anotas tú en cada módulo."));
                        ui.add_space(4.0);
                        toggle(ui, &mut self.advanced, "Advanced Hideout");
                        ui.label(muted("Empiezas con módulos ya construidos. Indica abajo cuáles tienes."));

                        if self.advanced || self.editing {
                            section(ui, "Nivel actual de cada módulo");
                            let mut order: Vec<&Station> = cat.stations.iter().collect();
                            order.sort_by_cached_key(|s| fold(&s.name.en));
                            Grid::new("modulos").num_columns(4).spacing([18.0, 6.0]).show(ui, |ui| {
                                for (k, s) in order.into_iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        icon(ui, imgs, &s.image, 30.0);
                                        ui.label(&s.name.en);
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

                        section(ui, "Marcado automático");
                        let mut look = toggle(ui, &mut self.auto, "Marcar las misiones leyendo los registros del juego").changed();
                        ui.label(muted("Cuando entregas una misión en el juego, se marca aquí. Al entrar en una raid, se abre su mapa y arriba sale cuánto queda, más o menos. Los objetivos sueltos se siguen marcando a mano."));
                        ui.label(muted("Solo lee los archivos de texto que el juego deja en su carpeta Logs. Battlestate no ha dicho si lo permite: actívalo solo si te parece bien."));
                        if self.auto {
                            ui.horizontal(|ui| {
                                ui.label("Carpeta del juego");
                                look |= ui.add(TextEdit::singleline(&mut self.folder).hint_text("Se busca sola").desired_width(420.0)).changed();
                            });
                            if look {
                                self.logs = logs::find(&self.folder);
                            }
                            match &self.logs {
                                Some(p) => ui.label(muted(format!("Registros encontrados en {}", p.display()))),
                                None => ui.label(RichText::new("No encuentro los registros. Escribe la carpeta donde está instalado el juego.").color(AMBER)),
                            };
                        }

                        section(ui, "Dónde estoy");
                        toggle(ui, &mut self.shots, "Señalar mi posición en el plano al hacer una captura");
                        ui.label(muted("Pulsa en la raid la tecla de captura del juego, que suele ser Impr Pant, y el plano te señala con una flecha hacia donde miras. Se actualiza con cada captura."));
                        ui.label(muted("El juego escribe la posición en el nombre de la captura, y solo se lee ese nombre. Battlestate no ha dicho si lo permite: actívalo solo si te parece bien."));
                        if self.shots {
                            ui.horizontal(|ui| {
                                ui.label("Carpeta de las capturas");
                                ui.add(TextEdit::singleline(&mut self.shots_folder).hint_text("La del juego").desired_width(420.0));
                            });
                            // Buscarla pregunta a Windows: no en cada fotograma.
                            let known = Id::unique("carpeta de capturas");
                            let (asked, path) = ui.data(|d| d.get_temp::<(String, PathBuf)>(known)).filter(|k| k.0 == self.shots_folder)
                                .unwrap_or_else(|| (self.shots_folder.clone(), shots::place(&self.shots_folder)));
                            ui.label(muted(if path.is_dir() { format!("Capturas en {}", path.display()) } else { format!("Se espera a que aparezca {}", path.display()) }));
                            ui.data_mut(|d| d.insert_temp(known, (asked, path)));
                        }

                        section(ui, "Aspecto");
                        toggle(ui, &mut self.still, "Quitar las animaciones");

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
                        section(ui, "Créditos");
                        ui.label(muted("Misiones y guías: wiki oficial de Escape from Tarkov (CC BY-NC-SA). Objetivos, objetos y hideout: tarkov.dev. Planos: tarkov-dev-svg-maps, por Shebuka y colaboradores (CC BY-NC-SA 4.0), con los colores cambiados. Búnkeres de Reserve: a partir de tarkov.dev. Trampas de The Labyrinth: mapa de re3mr (CC BY-NC-SA 4.0). Letras: Source Serif 4 y Source Sans 3, de Adobe (OFL)."));
                        ui.horizontal(|ui| {
                            ui.hyperlink_to("Wiki", "https://escapefromtarkov.fandom.com");
                            ui.hyperlink_to("tarkov.dev", "https://tarkov.dev");
                            ui.hyperlink_to("Planos", super::raid::PLANS_URL);
                        });
                    });
                });
            });
        });
        out
    }
}

#[cfg(test)]
impl State {
    pub fn set_shots(&mut self, folder: &str) {
        self.shots_folder = folder.to_owned();
    }

    pub fn set_folder(&mut self, folder: &str) {
        self.folder = folder.to_owned();
        self.logs = logs::find(folder);
    }
}

fn section(ui: &mut Ui, s: &str) {
    ui.add_space(18.0);
    ui.label(head(s, 21.0));
}
