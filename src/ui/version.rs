//! Aviso, botón e instalación de versiones nuevas del programa.
use super::theme::*;
use crate::update::{self, Msg, Release};
use eframe::egui::*;
use std::sync::mpsc::{Receiver, TryRecvError};

enum Phase {
    Quiet,
    Looking,
    Latest,
    Found(Release),
    Getting(Release, f32),
    Failed(String),
}

pub struct State {
    phase: Phase,
    job: Option<Receiver<Msg>>,
    /// La franja de arriba: sale al encontrar una versión y se quita con «Ahora no».
    notice: bool,
    /// Los fallos de la búsqueda automática no se enseñan.
    asked: bool,
}

impl State {
    pub fn new(ctx: &Context) -> Self {
        // Las pruebas no buscan versiones.
        let job = (!cfg!(test)).then(|| update::check(ctx.clone()));
        Self { phase: Phase::Quiet, job, notice: false, asked: false }
    }

    pub fn waiting(&self) -> bool {
        matches!(self.phase, Phase::Found(_) | Phase::Getting(..))
    }

    fn look(&mut self, ctx: &Context) {
        (self.phase, self.asked) = (Phase::Looking, true);
        self.job = Some(update::check(ctx.clone()));
    }

    fn install(&mut self, ctx: &Context) {
        if let Phase::Found(r) = &self.phase {
            let r = r.clone();
            self.job = Some(update::install(ctx.clone(), r.clone()));
            (self.phase, self.notice, self.asked) = (Phase::Getting(r, 0.0), true, true);
        }
    }

    pub fn poll(&mut self, ctx: &Context) {
        while let Some(rx) = &self.job {
            let msg = match rx.try_recv() {
                Ok(m) => m,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => Msg::Failed("La búsqueda se ha parado sin terminar".into()),
            };
            if let Msg::Progress(f) = msg {
                if let Phase::Getting(_, k) = &mut self.phase {
                    *k = f;
                }
                continue;
            }
            self.job = None;
            match msg {
                Msg::Checked(Some(r)) => (self.phase, self.notice) = (Phase::Found(r), true),
                Msg::Checked(None) => self.phase = Phase::Latest,
                Msg::Failed(e) => self.phase = if self.asked { Phase::Failed(e) } else { Phase::Quiet },
                Msg::Ready(exe) => {
                    update::reopen(exe);
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                Msg::Progress(_) => {}
            }
        }
    }

    /// Franja con la versión nueva, encima de todas las pantallas.
    pub fn banner(&mut self, ui: &mut Ui) {
        if !self.notice {
            return;
        }
        Panel::top("version").show_separator_line(false).frame(Frame::new().fill(HOVER).inner_margin(Margin::symmetric(26, 9))).show(ui, |ui| {
            ui.horizontal(|ui| match &self.phase {
                Phase::Found(r) => {
                    ui.label(RichText::new(format!("Hay una versión nueva de TrackTarkov: {}.", update::show(r.version))).font(medium(15.5)));
                    ui.label(muted(format!("Tienes la {}. Tu progreso se conserva.", update::show(update::current()))));
                    let (go, later) = (primary(ui, "Actualizar").clicked(), ui.button("Ahora no").clicked());
                    if go {
                        self.install(&ui.ctx().clone());
                    } else if later {
                        self.notice = false;
                    }
                }
                Phase::Getting(r, k) => {
                    ui.label(RichText::new(format!("Descargando la versión {}", update::show(r.version))).font(medium(15.5)));
                    progress(ui, *k);
                    ui.label(muted("El programa se cerrará y volverá a abrirse solo."));
                }
                Phase::Failed(e) => {
                    ui.label(e);
                    ui.hyperlink_to("Bajarla a mano", update::PAGE);
                    if ui.button("Cerrar").clicked() {
                        self.notice = false;
                    }
                }
                _ => {}
            });
        });
    }

    /// Lo que sale al pulsar el icono de la versión.
    pub fn menu(&mut self, ui: &mut Ui) {
        ui.set_width(280.0);
        ui.label(head(format!("TrackTarkov {}", update::show(update::current())), 17.0));
        let ctx = ui.ctx().clone();
        let mut look = false;
        match &self.phase {
            Phase::Looking => {
                ui.label(muted("Buscando actualizaciones"));
            }
            Phase::Found(r) => {
                ui.label(format!("Ya está la versión {}.", update::show(r.version)));
                if !r.notes.trim().is_empty() {
                    ScrollArea::vertical().max_height(180.0).show(ui, |ui| ui.add(Label::new(muted(r.notes.trim())).wrap()));
                }
                if primary(ui, "Actualizar ahora").clicked() {
                    self.install(&ctx);
                }
            }
            Phase::Getting(_, k) => {
                progress(ui, *k);
            }
            Phase::Quiet => look = ui.button("Buscar actualizaciones").clicked(),
            Phase::Latest => {
                ui.label(muted("Tienes la última versión."));
                look = ui.button("Buscar actualizaciones").clicked();
            }
            Phase::Failed(e) => {
                ui.add(Label::new(RichText::new(e).color(RED)).wrap());
                look = ui.button("Volver a buscar").clicked();
            }
        }
        if look {
            self.look(&ctx);
        }
    }
}

fn progress(ui: &mut Ui, k: f32) {
    let k = k.clamp(0.0, 1.0);
    bar(ui, 180.0, (k * 1000.0) as usize, 1000);
    ui.label(RichText::new(format!("{:.0} %", k * 100.0)).font(medium(14.5)));
}

#[cfg(test)]
impl State {
    pub fn found(&mut self, r: Release) {
        (self.phase, self.notice) = (Phase::Found(r), true);
    }
}
