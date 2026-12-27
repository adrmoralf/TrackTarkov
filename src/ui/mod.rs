//! Ventana principal: barra superior, pestañas y aplicación de acciones.
mod hideout;
mod items;
mod labyrinth;
mod news;
mod quests;
mod raid;
mod setup;
mod theme;
mod tree;
mod version;
#[cfg(test)]
mod tests;

use crate::{auto::Heard, images::Images, logs, model::*, progress::*, raid::{Call, Outlook, calls, outlook}, shots, store, sync::{self, Change, Msg}, wiki::{self, Wiki}};
use eframe::egui::{self, *};
use std::collections::BTreeMap;
use std::f32::consts::PI;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};
use theme::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Tab {
    Raid,
    Quests,
    Items,
    Hideout,
    Tree,
    News,
}

/// Lo que piden las vistas; se aplica al terminar de dibujar.
pub enum Action {
    Toggle(usize),
    Fail(usize),
    Objective(usize, usize, u32),
    /// Objetivos hechos en la raid de ese mapa.
    Here { task: usize, goals: Vec<usize>, map: String },
    Map(String),
    Layers(MapLayers),
    Stock(String, Stock),
    Station { station: usize, level: u8, spend: bool },
    RefCost(String, (u32, u32)),
    Loyalty(String, u8),
    Level(u32),
    Language(Lang),
    Open(usize),
    ShowInTree(usize),
    Module(usize),
    /// El jugador dice que cumple (o ya no) un requisito que no se puede comprobar.
    Confirm(String, bool),
    /// Qué misión es una que el juego da por terminada y no se reconoce.
    Answer(String, Option<String>),
    Refresh,
    Setup,
}

/// Lo que las vistas pueden leer.
pub struct Ctx<'a> {
    pub cat: &'a Catalog,
    pub p: &'a Progress,
    pub d: &'a Derived,
    /// Lo que se saca de ir a cada mapa.
    pub look: &'a BTreeMap<String, Outlook>,
    pub wiki: &'a Wiki,
    pub imgs: &'a mut Images,
    pub out: &'a mut Vec<Action>,
}

impl Ctx<'_> {
    pub fn lang(&self) -> Lang {
        self.p.lang
    }
}

/// La raid en la que se está jugando.
struct Live {
    map: String,
    scav: bool,
    /// Cuándo ha empezado, en segundos desde 1970, y cuántos dura.
    start: i64,
    length: i64,
    calls: Vec<Call>,
    /// Hasta qué segundo se ha avisado ya.
    told: i64,
}

impl Live {
    fn new(map: &MapInfo, start: i64, scav: bool) -> Self {
        // El Scav entra con la raid empezada: no se sabe por qué minuto va.
        let calls = if scav { Vec::new() } else { calls(map) };
        Self { map: map.name.clone(), scav, start, length: i64::from(map.minutes) * 60, calls, told: now() as i64 - start }
    }
}

/// "23:05".
fn span(secs: i64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

struct Toast {
    text: String,
    until: Instant,
    /// Paso que deshace su botón. Si luego cambia otra cosa, el botón desaparece.
    undo: Option<u64>,
    /// Cuándo ha salido, en el reloj de egui.
    born: Option<f64>,
}

/// Progreso antes de un cambio.
struct Step {
    id: u64,
    before: Progress,
    /// Para juntar los toques seguidos sobre el mismo número.
    what: Option<String>,
    at: Instant,
}

/// Cambios que se pueden deshacer.
const STEPS: usize = 30;

pub struct App {
    cat: Catalog,
    wiki: Wiki,
    p: Progress,
    d: Derived,
    look: BTreeMap<String, Outlook>,
    undo: Vec<Step>,
    steps: u64,
    /// Carpeta y fecha con las que se leen los registros del juego.
    ear: Option<((String, i64), logs::Ear)>,
    /// Carpeta en la que se miran las capturas.
    eye: Option<(String, shots::Eye)>,
    live: Option<Live>,
    imgs: Images,
    tab: Tab,
    raid: raid::State,
    quests: quests::State,
    items: items::State,
    tree: tree::State,
    hideout: hideout::State,
    setup: Option<setup::State>,
    changes: Vec<Change>,
    unseen: usize,
    job: Option<Receiver<Msg>>,
    status: String,
    error: Option<String>,
    /// Problemas al bajar los datos: se van solos cuando una descarga sale bien.
    sync_error: Option<String>,
    next_sync: Instant,
    toast: Option<Toast>,
    version: version::State,
    /// Pantalla que se ve, cuándo se ha abierto y desde qué lado entra.
    page: (i8, f64, f32),
    /// Giro del icono de actualizar.
    turn: f32,
}

const SYNC_EVERY: Duration = Duration::from_secs(60 * 60);
const RETRY_AFTER: Duration = Duration::from_secs(5 * 60);

impl App {
    pub fn new(ctx: &egui::Context) -> Self {
        setup(ctx);
        let (mut p, error) = Progress::load();
        let cat = sync::load_catalog().unwrap_or_default();
        let _ = p.migrate(&cat);
        let d = Derived::new(&cat, &p);
        let setup = (!p.setup_done).then(|| setup::State::new(&p, false));
        let mut app = Self {
            d, cat, p, error, setup,
            wiki: sync::load_wiki(),
            undo: Vec::new(),
            steps: 0,
            ear: None,
            eye: None,
            live: None,
            look: BTreeMap::new(),
            sync_error: None,
            imgs: Images::new(ctx),
            tab: Tab::Raid,
            raid: Default::default(),
            quests: Default::default(),
            items: Default::default(),
            tree: Default::default(),
            hideout: Default::default(),
            changes: sync::load_changes(),
            unseen: 0,
            job: Some(sync::spawn(ctx.clone())),
            status: "Buscando actualizaciones".into(),
            next_sync: Instant::now() + SYNC_EVERY,
            toast: None,
            version: version::State::new(ctx),
            page: (i8::MIN, 0.0, 0.0),
            turn: 0.0,
        };
        app.derive();
        app
    }

    /// Lo que se calcula a partir del progreso y del catálogo.
    fn derive(&mut self) {
        self.d = Derived::new(&self.cat, &self.p);
        self.look = self.cat.atlas.iter().map(|m| (m.name.clone(), outlook(&self.cat, &self.p, &self.d, &m.name))).collect();
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        if self.job.is_none() {
            self.imgs.retry_failed();
            self.status = "Buscando actualizaciones".into();
            self.job = Some(sync::spawn(ctx.clone()));
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        self.imgs.poll(ctx);
        while let Some(rx) = &self.job {
            let msg = match rx.try_recv() {
                Ok(m) => m,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => Msg::Failed("La actualización se ha parado sin terminar. Vuelve a intentarlo.".into()),
            };
            match msg {
                Msg::Status(s) => self.status = s,
                Msg::Failed(e) => {
                    self.sync_error = Some(e);
                    self.job = None;
                    self.next_sync = Instant::now() + RETRY_AFTER;
                }
                Msg::Done(o) => {
                    self.job = None;
                    let ok = o.warnings.is_empty();
                    self.next_sync = Instant::now() + if ok { SYNC_EVERY } else { RETRY_AFTER };
                    self.sync_error = (!ok).then(|| o.warnings.join("\n"));
                    // Los índices apuntan al catálogo viejo: se conserva la selección por id.
                    let keep = |i: Option<usize>, old: &Catalog| {
                        i.and_then(|i| old.tasks.get(i)).and_then(|t| o.catalog.index.get(&t.id)).copied()
                    };
                    self.quests.selected = keep(self.quests.selected, &self.cat);
                    self.tree.focus = keep(self.tree.focus, &self.cat);
                    self.tree.dirty = true;
                    self.unseen += o.changes.len();
                    if !o.changes.is_empty() {
                        self.changes.splice(0..0, o.changes);
                        self.changes.truncate(400);
                        self.report(store::save(&store::dir().join("novedades.json"), &self.changes, false));
                    }
                    self.cat = o.catalog;
                    self.wiki = o.wiki;
                    self.quests.guide = None;
                    let mut dirty = self.p.migrate(&self.cat);
                    if let Some(s) = &self.cat.season && self.p.setup_done && self.p.season == 0 {
                        (self.p.season, self.p.season_name) = (s.number, s.name.clone());
                        dirty = true;
                    }
                    if dirty {
                        self.report(self.p.save());
                    }
                    self.derive();
                    let before = self.p.clone();
                    let heard = self.p.settle(&self.cat);
                    self.heard(before, &heard);
                }
            }
        }
        if Instant::now() >= self.next_sync {
            self.next_sync = Instant::now() + SYNC_EVERY;
            self.refresh(ctx);
        }
        ctx.request_repaint_after(Duration::from_secs(30));
    }

    fn report(&mut self, r: std::io::Result<()>) {
        if let Err(e) = r {
            self.error = Some(format!("No se pudo guardar en el disco: {e}"));
        }
    }

    /// Lee lo que cuenta el juego, si el jugador lo ha activado y el progreso es el de esta temporada.
    fn listen(&mut self, ctx: &egui::Context) {
        let season = self.cat.season.as_ref().filter(|s| self.p.auto.on && self.p.setup_done && s.number == self.p.season);
        let since = season.map(|s| (s.start.unwrap_or_else(today) * 86_400).max(self.p.auto.from));
        if since != self.ear.as_ref().map(|e| e.0.1) || self.ear.as_ref().is_some_and(|e| e.0.0 != self.p.auto.folder) {
            self.ear = since.map(|t| ((self.p.auto.folder.clone(), t), logs::listen(ctx.clone(), self.p.auto.folder.clone(), t)));
        }
        if self.ear.is_none() {
            self.live = None;
        }
        while let Some(Ok(msg)) = self.ear.as_ref().map(|e| e.1.inbox.try_recv()) {
            match msg {
                logs::Msg::Quests(events) => {
                    let before = self.p.clone();
                    let heard = self.p.hear(&self.cat, &events);
                    self.heard(before, &heard);
                }
                logs::Msg::Raid(r) => {
                    let Some(m) = self.cat.atlas.iter().find(|m| m.ids.iter().any(|x| x.eq_ignore_ascii_case(&r.map))) else { continue };
                    let name = m.name.clone();
                    self.live = r.start.filter(|_| !r.over).map(|start| Live::new(m, start, r.scav));
                    if r.over || r.start.is_none() {
                        self.raid.forget();
                    }
                    if r.over {
                        continue;
                    }
                    if r.start.is_none() {
                        self.say(format!("Entrando en {name}"), false);
                    }
                    self.visit(name);
                }
                logs::Msg::Missing => {
                    self.error = Some("No encuentro los registros del juego. Indica en Personaje dónde está instalado, o quita allí el marcado automático.".into());
                }
            }
        }
    }

    /// Enseña el plano de un mapa.
    fn visit(&mut self, map: String) {
        if map != self.p.raid_map {
            self.p.raid_map = map;
            self.report(self.p.save());
        }
        self.tab = Tab::Raid;
    }

    /// Señala en el plano dónde se ha hecho la última captura, si el jugador lo ha activado.
    fn look_for_me(&mut self, ctx: &egui::Context) {
        let folder = (self.p.auto.shots && self.p.setup_done).then_some(&self.p.auto.shots_folder);
        if folder != self.eye.as_ref().map(|e| &e.0) {
            self.eye = folder.map(|f| (f.clone(), shots::watch(ctx.clone(), f.clone())));
        }
        let Some(fix) = self.eye.as_ref().and_then(|e| e.1.inbox.try_iter().last()) else { return };
        // La captura no dice el mapa: es el de la raid, o el que se está viendo.
        let name = self.live.as_ref().map_or(&self.p.raid_map, |l| &l.map).clone();
        let Some(m) = self.cat.atlas.iter().find(|m| m.name == name) else { return };
        if self.raid.locate(m, fix) {
            self.visit(name);
        } else {
            self.say(format!("Esa captura no es de {name}. Elige antes el mapa en el que estás."), false);
        }
    }

    /// El reloj de la raid: avisa a su hora y se quita al acabar.
    fn tick(&mut self, ctx: &egui::Context) {
        let Some(l) = &mut self.live else { return };
        let t = now() as i64 - l.start;
        if t > l.length + 180 {
            self.live = None;
            self.raid.forget();
            return;
        }
        let due = l.calls.iter().rfind(|c| l.told < c.at && c.at <= t).map(|c| c.now.clone());
        l.told = t;
        let part = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_millis());
        ctx.request_repaint_after(Duration::from_millis(u64::from(1000 - part.min(990))));
        if let Some(text) = due {
            self.say(text, false);
            if let Some(toast) = &mut self.toast {
                // Quien juega mira esta pantalla de vez en cuando.
                toast.until += Duration::from_secs(14);
            }
        }
    }

    /// Lo que queda de raid y lo siguiente que va a pasar, si cabe.
    fn show_clock(&mut self, ui: &mut Ui) {
        let Some(l) = &self.live else { return };
        let t = (now() as i64 - l.start).max(0);
        let left = (l.length - t).max(0);
        let (what, time, color) = if l.scav {
            (format!("{}, dentro desde hace", l.map), span(t), TEXT)
        } else {
            (format!("{}, quedan", l.map), span(left), if left <= 300 { RED } else { TEXT })
        };
        let help = if l.scav {
            "Entras con la raid empezada: los registros no dicen cuánto queda."
        } else {
            "Aproximado: cuenta desde que los registros del juego dicen que empieza la raid."
        };
        // Las cifras no miden lo mismo: con el ancho fijo, el texto no baila.
        let digits = |ui: &mut Ui, s: &str, font: FontId, color: Color32| {
            let wide: String = s.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
            let size = ui.painter().layout_no_wrap(wide, font.clone(), color).size();
            let (rect, r) = ui.allocate_exact_size(size, Sense::click());
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{what} {s}")));
            focus(ui, rect, &r, 3.0);
            ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, s, font, color);
            r
        };
        ui.spacing_mut().item_spacing.x = 7.0;
        ui.add_space(12.0);
        let go = digits(ui, &time, medium(21.0), color).on_hover_text(help).on_hover_cursor(CursorIcon::PointingHand).clicked();
        ui.label(muted(&what));
        if let Some(c) = l.calls.iter().find(|c| c.at > t && !c.until.is_empty()) {
            let need = ui.painter().layout_no_wrap(format!("{} 00:00", c.until), FontId::proportional(15.0), TEXT).size().x + 40.0;
            if ui.available_width() > need {
                ui.add_space(18.0);
                digits(ui, &span(c.at - t), medium(15.5), ICE);
                ui.label(muted(&c.until));
            }
        }
        if go {
            self.visit(self.live.as_ref().map(|l| l.map.clone()).unwrap_or_default());
        }
    }

    /// Guarda y anuncia lo que se ha marcado solo.
    fn heard(&mut self, before: Progress, heard: &Heard) {
        if self.p == before {
            return;
        }
        self.derive();
        self.report(self.p.save());
        if let Some(text) = heard.text(&self.cat) {
            self.say(text, true);
            self.remember(before, None);
        }
    }

    /// Con `undo`, el aviso lleva un botón para deshacer el cambio que se recuerde a continuación.
    fn say(&mut self, text: String, undo: bool) {
        let undo = undo.then_some(self.steps + 1);
        self.toast = Some(Toast { text, undo, until: Instant::now() + Duration::from_secs(6), born: None });
    }

    fn remember(&mut self, before: Progress, what: Option<String>) {
        // Que el juego diga algo no es un cambio que deshacer.
        if (Progress { auto: self.p.auto.clone(), ..before.clone() }) == self.p {
            return;
        }
        if let Some(last) = self.undo.last_mut() && what.is_some() && last.what == what && last.at.elapsed() < Duration::from_millis(1500) {
            last.at = Instant::now();
            return;
        }
        self.steps += 1;
        self.undo.push(Step { id: self.steps, before, what, at: Instant::now() });
        if self.undo.len() > STEPS {
            self.undo.remove(0);
        }
    }

    fn undo(&mut self) {
        if let Some(step) = self.undo.pop() {
            let now = std::mem::take(&mut self.p);
            self.p = Progress { raid_map: now.raid_map, map_layers: now.map_layers, auto: now.auto, ..step.before };
            // Los datos pueden haberse actualizado desde entonces.
            self.p.migrate(&self.cat);
            self.derive();
            self.report(self.p.save());
            self.toast = None;
        }
    }

    fn apply(&mut self, actions: Vec<Action>, ctx: &egui::Context) {
        if actions.is_empty() {
            return;
        }
        let what = match actions.as_slice() {
            [Action::Stock(k, _)] => Some(format!("alijo {k}")),
            [Action::RefCost(id, _)] => Some(format!("coste {id}")),
            [Action::Objective(t, o, _)] => Some(format!("objetivo {t} {o}")),
            [Action::Level(_)] => Some("nivel".to_owned()),
            _ => None,
        };
        let before = self.p.clone();
        let (mut map, mut layers) = (None, self.p.map_layers);
        for a in actions {
            let cat = &self.cat;
            match a {
                Action::Toggle(i) => {
                    let t = &cat.tasks[i];
                    let name = t.name.en.clone();
                    let text = if self.p.done.contains(&t.id) || self.p.failed.contains(&t.id) {
                        self.p.reopen(cat, &t.id);
                        format!("{name}: pendiente de nuevo")
                    } else {
                        match self.p.complete(cat, &t.id) {
                            0 => format!("{name}: completada"),
                            1 => format!("{name}: completada, junto con 1 misión previa"),
                            n => format!("{name}: completada, junto con {n} misiones previas"),
                        }
                    };
                    self.say(text, true);
                }
                Action::Fail(i) => {
                    let id = cat.tasks[i].id.clone();
                    self.p.done.remove(&id);
                    self.p.failed.insert(id);
                    let text = format!("{}: fallida", cat.tasks[i].name.en);
                    self.say(text, true);
                }
                Action::Objective(t, o, v) => self.p.set_objective(&cat.tasks[t].objectives[o], v),
                Action::Here { task, goals, map } => {
                    let t = &cat.tasks[task];
                    for k in goals {
                        self.p.set_objective(&t.objectives[k], t.objectives[k].count);
                    }
                    let name = &t.name.en;
                    let left = t.objectives.iter().filter(|o| !o.optional && self.p.objective(o) < o.count).count();
                    let text = match left {
                        0 => {
                            self.p.complete(cat, &t.id);
                            format!("{name}: completada")
                        }
                        1 => format!("{name}: hecho en {map}. Queda 1 objetivo"),
                        n => format!("{name}: hecho en {map}. Quedan {n} objetivos"),
                    };
                    self.say(text, true);
                }
                Action::Map(m) => map = Some(m),
                Action::Layers(l) => layers = l,
                Action::Stock(k, s) => {
                    if s == Stock::default() { self.p.stock.remove(&k); } else { self.p.stock.insert(k, s); }
                }
                Action::Station { station, level, spend } => {
                    let s = &cat.stations[station];
                    self.p.set_station(s, level, spend);
                    let text = format!("{}: nivel {level}", s.name.en);
                    self.say(text, true);
                }
                Action::RefCost(id, c) => {
                    self.p.ref_costs.insert(id, c);
                }
                Action::Loyalty(t, n) => {
                    self.p.loyalty.insert(t, n);
                }
                Action::Level(n) => self.p.level = n,
                Action::Language(l) => self.p.lang = l,
                Action::Open(i) => {
                    self.tab = Tab::Quests;
                    self.quests.open(i);
                }
                Action::ShowInTree(i) => {
                    self.tab = Tab::Tree;
                    self.tree.show(i);
                }
                Action::Module(i) => {
                    self.tab = Tab::Hideout;
                    self.hideout.select(i);
                }
                Action::Confirm(text, on) => {
                    if on { self.p.confirmed.insert(text); } else { self.p.confirmed.remove(&text); }
                }
                Action::Answer(task, which) => {
                    if let Some(text) = self.p.answer(cat, &task, which.as_deref()).text(cat) {
                        self.say(text, true);
                    }
                }
                Action::Refresh => self.refresh(ctx),
                Action::Setup => self.setup = Some(setup::State::new(&self.p, true)),
            }
        }
        if self.p != before {
            self.derive();
            self.report(self.p.save());
            self.remember(before, what);
        } else if let Some(t) = &mut self.toast && t.undo.is_some_and(|id| id > self.steps) {
            // No ha cambiado nada: no hay nada que deshacer.
            t.undo = None;
        }
        if layers != self.p.map_layers {
            self.p.map_layers = layers;
            self.report(self.p.save());
        }
        // Cambiar de mapa no es algo que deshacer.
        if let Some(m) = map && m != self.p.raid_map {
            self.p.raid_map = m;
            self.report(self.p.save());
        }
    }

    fn header(&mut self, ui: &mut Ui, out: &mut Vec<Action>) {
        ui.horizontal_centered(|ui| {
            ui.label(head("TrackTarkov", 20.0));
            ui.add_space(14.0);
            ui.spacing_mut().item_spacing.x = 4.0;
            // El fondo de la pestaña elegida se desliza de una a otra.
            let (pill, mut here) = (ui.painter().add(Shape::Noop), None);
            let news = if self.unseen > 0 { format!("Novedades {}", self.unseen) } else { "Novedades".into() };
            for (tab, name) in [
                (Tab::Raid, "Raid"), (Tab::Quests, "Misiones"), (Tab::Items, "Objetos"), (Tab::Hideout, "Hideout"),
                (Tab::Tree, "Árbol"), (Tab::News, news.as_str()),
            ] {
                let on = self.tab == tab;
                let id = Id::unique(("pestaña", tab as i8));
                let ink = MUTED.lerp_to_gamma(INK, flip(ui.ctx(), id, on, 0.24).powi(2));
                let back = ui.painter().add(Shape::Noop);
                let r = ui.add(Button::new(RichText::new(name).font(medium(16.0)).color(ink)).fill(Color32::TRANSPARENT).stroke(Stroke::NONE));
                let over = flip(ui.ctx(), id.with("encima"), r.hovered() && !on, 0.12);
                ui.painter().set(back, Shape::rect_filled(r.rect, 5.0, PANEL.gamma_multiply(over)));
                if on {
                    here = Some(r.rect);
                }
                if r.clicked() {
                    self.tab = tab;
                    if tab == Tab::News {
                        self.unseen = 0;
                    }
                }
            }
            if let Some(r) = here {
                let id = Id::unique("pestaña elegida");
                let (x, w) = (glide(ui.ctx(), id, r.left(), 0.24), glide(ui.ctx(), id.with("ancho"), r.width(), 0.24));
                ui.painter().set(pill, Shape::rect_filled(Rect::from_min_size(pos2(x, r.top()), vec2(w, r.height())), 5.0, ACCENT));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if tool(ui, Glyph::Person, "Personaje", false).clicked() {
                    out.push(Action::Setup);
                }
                let (now, other) = if self.p.lang == Lang::Es { ("ES", Lang::En) } else { ("EN", Lang::Es) };
                let name = if self.p.lang == Lang::Es { "Explicaciones en español. Pulsa para verlas en inglés" } else { "Explicaciones en inglés. Pulsa para verlas en español" };
                if tool(ui, Glyph::Speech(now), name, false).clicked() {
                    out.push(Action::Language(other));
                }
                let level = self.p.level;
                let r = tool(ui, Glyph::Level(&level.to_string()), &format!("Nivel {level}. Pulsa para cambiarlo"), false);
                menu(ui, &r).show(|ui| {
                    ui.label(head("Tu nivel", 17.0));
                    if let Some(n) = stepper(ui, level, 79) {
                        out.push(Action::Level(n.max(1)));
                    }
                });
                let name = if self.version.waiting() { "Hay una versión nueva del programa" } else { "Versión del programa" };
                let r = tool(ui, Glyph::Version, name, self.version.waiting());
                menu(ui, &r).show(|ui| self.version.menu(ui));
                let name = if self.job.is_some() { self.status.clone() } else { format!("Actualizar los datos. Son de {}", ago(self.cat.updated_at)) };
                if tool(ui, Glyph::Refresh(self.turn), &name, false).clicked() {
                    out.push(Action::Refresh);
                }
                self.show_clock(ui);
            });
        });
    }

    fn season_strip(&self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if let Some(s) = &self.cat.season {
                ui.label(RichText::new(format!("Temporada {}: {}", s.number, s.name)).font(medium(15.0)));
                if let Some(end) = s.end {
                    let left = end - today();
                    ui.label(muted(match left {
                        i64::MIN..0 => "terminada".into(),
                        0 => "termina hoy".into(),
                        1 => "queda 1 día".into(),
                        n => format!("quedan {n} días"),
                    }));
                }
                ui.separator();
            }
            let count = |f: &dyn Fn(usize) -> bool| {
                let all = (0..self.cat.tasks.len()).filter(|i| self.d.visible[*i] && !self.cat.tasks[*i].prestige && f(*i));
                all.fold((0, 0), |(a, b), i| (a + usize::from(self.d.status[i] == Status::Done), b + 1))
            };
            for (name, (a, b)) in [
                ("Misiones", count(&|_| true)),
                ("Kappa", count(&|i| self.d.kappa.contains(&i))),
                ("Lightkeeper", count(&|i| self.d.lightkeeper.contains(&i))),
            ] {
                if b > 0 {
                    ui.label(muted(name));
                    bar(ui, 120.0, a, b);
                    ui.label(RichText::new(format!("{a}/{b}")).font(medium(14.5)));
                    ui.add_space(10.0);
                }
            }
        });
    }
}

pub fn ago(t: u64) -> String {
    match now().saturating_sub(t) {
        0..60 => "ahora mismo".into(),
        s @ 60..3600 => format!("hace {} min", s / 60),
        s @ 3600..86_400 => format!("hace {} h", s / 3600),
        s => format!("hace {} días", s / 86_400),
    }
}

/// Panel que se abre debajo de un botón.
fn menu<'a>(ui: &Ui, r: &'a Response) -> Popup<'a> {
    Popup::from_toggle_button_response(r).close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .frame(Frame::popup(ui.style()).fill(PANEL).stroke(Stroke::new(1.0, EDGE)).inner_margin(Margin::same(14)))
}

impl App {
    /// Hueco de la pantalla actual, que entra desde el lado de su pestaña.
    fn page(&mut self, ui: &mut Ui) -> Ui {
        let at = if self.setup.is_some() { -1 } else { self.tab as i8 };
        if at != self.page.0 {
            self.page = (at, clock(ui.ctx()), if at > self.page.0 { 1.0 } else { -1.0 });
        }
        let t = ease(since(ui.ctx(), self.page.1, 0.26));
        let area = ui.available_rect_before_wrap();
        ui.painter().rect_filled(area, 0.0, BG);
        let area = area.translate(vec2((1.0 - t) * 30.0 * self.page.2, 0.0));
        let mut page = ui.new_child(UiBuilder::new().id_salt("pantalla").max_rect(area));
        page.multiply_opacity(t);
        page
    }

    /// El icono gira mientras se actualiza y, al acabar, termina la media vuelta.
    fn spin(&mut self, ctx: &egui::Context) {
        let step = ctx.input(|i| i.stable_dt).min(0.1) * 4.5;
        if still(ctx) || self.job.is_none() && self.turn == 0.0 {
            self.turn = 0.0;
            return;
        }
        let end = (self.turn / PI).floor() * PI + PI;
        self.turn += step;
        if self.job.is_none() && self.turn >= end {
            self.turn = 0.0;
        }
        ctx.request_repaint();
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        BG.to_normalized_gamma_f32()
    }

    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        fit(ctx);
        if self.p.still != still(ctx) {
            let secs = if self.p.still { 0.0 } else { 0.12 };
            ctx.all_styles_mut(|s| s.animation_time = secs);
        }
        self.poll(ctx);
        self.listen(ctx);
        self.look_for_me(ctx);
        self.tick(ctx);
        self.version.poll(ctx);
        self.spin(ctx);
        let typing = ctx.memory(|m| m.focused().is_some());
        if !typing && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
            self.undo();
        }
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let mut out = Vec::new();

        if self.setup.is_some() && !self.cat.tasks.is_empty() {
            self.problems(ui);
            let mut page = self.page(ui);
            self.show_setup(&mut page);
            self.show_toast(&ctx);
            return;
        }
        Panel::top("cabecera").exact_size(54.0).show_separator_line(false)
            .frame(Frame::new().fill(DEEP).inner_margin(Margin { left: 26, right: 16, top: 0, bottom: 0 })).show(ui, |ui| self.header(ui, &mut out));
        self.version.banner(ui);
        if !self.cat.tasks.is_empty() && matches!(self.tab, Tab::Quests | Tab::Tree) {
            Panel::top("marcha").show_separator_line(false)
                .frame(Frame::new().fill(BG).inner_margin(Margin { left: 20, right: 20, top: 12, bottom: 2 })).show(ui, |ui| self.season_strip(ui));
        }
        self.problems(ui);
        let new_season = self.cat.season.as_ref().filter(|s| self.p.setup_done && s.number > self.p.season && self.p.season > 0);
        if let Some(s) = new_season {
            Panel::top("temporada").frame(panel(HOVER, 10)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(format!("Ha empezado la temporada {}: {}. Tu progreso sigue siendo el de la temporada {}.", s.number, s.name, self.p.season));
                    if ui.button("Empezar temporada nueva").clicked() {
                        out.push(Action::Setup);
                    }
                });
            });
        }

        let unasked = self.p.unasked(&self.cat);
        if !unasked.is_empty() && matches!(self.tab, Tab::Raid | Tab::Quests | Tab::Tree) {
            Panel::top("accesos").show_separator_line(false).frame(Frame::new().fill(HOVER).inner_margin(Margin::symmetric(20, 9))).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("¿Qué comerciantes tienes ya?").font(medium(15.5)));
                    for t in &unasked {
                        if ui.button(&t.name).clicked() {
                            out.push(Action::Loyalty(t.id.clone(), 1));
                        }
                    }
                    if ui.button("Ninguno más").clicked() {
                        out.extend(unasked.iter().map(|t| Action::Loyalty(t.id.clone(), 0)));
                    }
                    ui.label(muted("Los abre la historia. Hasta entonces, sus misiones salen bloqueadas."));
                });
            });
        }

        if let Some((task, u, list)) = self.p.doubt(&self.cat) {
            Panel::top("duda").show_separator_line(false).frame(Frame::new().fill(HOVER).inner_margin(Margin::symmetric(20, 9))).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("Has terminado una misión de {} que no reconozco. ¿Cuál es?", self.cat.trader_name(&u.trader))).font(medium(15.5)));
                    ComboBox::from_id_salt(("cuál es", task)).width(260.0).selected_text("Elegir misión").show_ui(ui, |ui| {
                        for i in list {
                            let t = &self.cat.tasks[i];
                            if ui.selectable_label(false, &t.name.en).clicked() {
                                out.push(Action::Answer(task.to_owned(), Some(t.id.clone())));
                            }
                        }
                    });
                    if ui.button("Ninguna de estas").clicked() {
                        out.push(Action::Answer(task.to_owned(), None));
                    }
                });
            });
        }

        if self.cat.tasks.is_empty() {
            CentralPanel::default().show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(ui.available_height() * 0.38);
                    if self.job.is_some() {
                        ui.label(head("Preparando los datos por primera vez", 24.0));
                        ui.label(muted(&self.status));
                    } else {
                        ui.label(head("No se han podido descargar los datos", 24.0));
                        ui.label(muted("Comprueba tu conexión y vuelve a intentarlo."));
                        ui.add_space(8.0);
                        if primary(ui, "Reintentar").clicked() {
                            out.push(Action::Refresh);
                        }
                    }
                });
            });
        } else {
            let ui = &mut self.page(ui);
            let mut cx = Ctx {
                cat: &self.cat, p: &self.p, d: &self.d, look: &self.look, wiki: &self.wiki, imgs: &mut self.imgs, out: &mut out,
            };
            match self.tab {
                Tab::Raid => self.raid.show(ui, &mut cx),
                Tab::Quests => self.quests.show(ui, &mut cx),
                Tab::Items => self.items.show(ui, &mut cx),
                Tab::Tree => self.tree.ui(ui, &mut cx),
                Tab::Hideout => self.hideout.show(ui, &mut cx),
                Tab::News => news::show(ui, &mut cx, &self.changes),
            }
        }
        self.apply(out, &ctx);
        self.show_toast(&ctx);
    }
}

impl App {
    /// Lo que ha fallado, encima de cualquier pantalla.
    fn problems(&mut self, ui: &mut Ui) {
        for (id, slot) in [("error", &mut self.error), ("error de datos", &mut self.sync_error)] {
            let Some(text) = slot.clone() else { continue };
            Panel::top(id).show_separator_line(false).frame(panel(Color32::from_rgb(82, 40, 42), 10)).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(text);
                    if ui.button("Cerrar").clicked() {
                        *slot = None;
                    }
                });
            });
        }
    }

    fn show_toast(&mut self, ctx: &egui::Context) {
        let Some(t) = &mut self.toast else { return };
        let now = Instant::now();
        if now >= t.until {
            self.toast = None;
            return;
        }
        // Sube al salir y se apaga al irse.
        let left = t.until - now;
        let come = ease(since(ctx, *t.born.get_or_insert_with(|| clock(ctx)), 0.22));
        let go = if still(ctx) { 1.0 } else { (left.as_secs_f32() / 0.25).min(1.0) };
        ctx.request_repaint_after(if go < 1.0 { Duration::ZERO } else { left.saturating_sub(Duration::from_millis(250)).max(Duration::from_millis(1)) });
        let can_undo = t.undo.is_some() && t.undo == self.undo.last().map(|s| s.id);
        let mut undo = false;
        // En la raid se pone por encima de la franja de equipo.
        let up = if self.tab == Tab::Raid && self.setup.is_none() { 190.0 } else { 18.0 };
        Area::new(Id::unique("aviso")).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -up + 22.0 * (1.0 - come))).order(Order::Foreground).show(ctx, |ui| {
            ui.multiply_opacity(come * go);
            Frame::new().fill(TEXT).corner_radius(6).inner_margin(Margin::symmetric(16, 9)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&t.text).font(medium(16.0)).color(DEEP));
                    undo = can_undo && ui.button("Deshacer").clicked();
                });
            });
        });
        if undo {
            self.undo();
        }
    }

    fn show_setup(&mut self, ui: &mut Ui) {
        let Some(s) = &mut self.setup else { return };
        match s.show(ui, &self.cat, &mut self.imgs) {
            setup::Result::Open => {}
            setup::Result::Cancel => self.setup = None,
            setup::Result::Save => {
                let before = self.p.clone();
                s.write(&mut self.p, &self.cat);
                if self.p.season == 0 && let Some(season) = &self.cat.season {
                    self.p.season = season.number;
                    self.p.season_name = season.name.clone();
                }
                self.p.setup_done = true;
                self.setup = None;
                self.derive();
                self.report(self.p.save());
                self.remember(before, None);
            }
            setup::Result::Reset => match self.p.archive() {
                Ok(path) => {
                    // Si es la misma temporada, lo ya jugado no se vuelve a marcar.
                    let same = self.cat.season.as_ref().is_some_and(|s| s.number == self.p.season);
                    let auto = self.p.auto.fresh(if same { now() as i64 } else { 0 });
                    self.p = Progress { lang: self.p.lang, still: self.p.still, auto, ..Default::default() };
                    self.undo.clear();
                    self.setup = Some(setup::State::new(&self.p, false));
                    self.derive();
                    self.report(self.p.save());
                    self.say(format!("Progreso anterior guardado en {}", path.display()), false);
                }
                Err(e) => self.error = Some(format!("No he reiniciado nada: falló la copia del progreso ({e})")),
            },
        }
    }
}

pub fn wiki_url(title: &str) -> String {
    let mut s = String::from("https://escapefromtarkov.fandom.com/wiki/");
    for b in title.replace(' ', "_").bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.' | b'/' | b':' | b'(' | b')' => s.push(b as char),
            _ => s.push_str(&format!("%{b:02X}")),
        }
    }
    s
}

/// Explica en una frase por qué está bloqueada una misión.
pub fn reason(cat: &Catalog, b: &Block, lang: Lang) -> String {
    match b {
        Block::Level(n) => format!("Nivel {n}"),
        Block::Loyalty(t, n) => format!("{} NL{n}", cat.trader_name(t)),
        Block::Pool { trader, ll, have, need } =>
            format!("{have}/{need} misiones de {} NL{ll}", cat.trader_name(trader)),
        Block::Task(i, s) => {
            let name = &cat.tasks[*i].name.en;
            match s.as_str() {
                "active" => format!("Tener activa {name}"),
                "failed" => format!("Haber fallado {name}"),
                _ => name.to_owned(),
            }
        }
        Block::AnyTask(v) => {
            let names: Vec<_> = v.iter().map(|i| cat.tasks[*i].name.en.as_str()).collect();
            format!("Una de estas: {}", names.join(", "))
        }
        Block::Prestige => "Requiere prestigio".into(),
        Block::Trader(t) => format!("Acceso a {}", cat.trader_name(t)),
        Block::Confirm(text) => condition(text, lang),
    }
}

/// Requisitos de la wiki, que solo están en inglés.
pub fn condition(text: &str, lang: Lang) -> String {
    if lang == Lang::En {
        return text.to_owned();
    }
    if let Some(n) = text.strip_prefix("Scav karma of at least ") {
        return format!("Karma de Scav de {n} o más");
    }
    if let Some(n) = text.strip_prefix("Scav karma of ") {
        return format!("Karma de Scav de {n} o menos");
    }
    if let Some(when) = text.strip_prefix("Getting the Digital secure DSP radio transmitter decoded the ") {
        let when = match when {
            "first time" => "primera",
            "second time" => "segunda",
            "third time" => "tercera",
            _ => return text.to_owned(),
        };
        return format!("Descodificar el Digital secure DSP radio transmitter por {when} vez");
    }
    let known = [
        ("This quest is only available to buyers of the \"Edge of Darkness\"", "Tener la edición Edge of Darkness del juego"),
        ("Talk to the scientist on level 1", "Hablar con el científico del nivel 1 por el interfono"),
        ("Reach the damaged door on level 3", "Llegar a la puerta dañada del nivel 3"),
        ("Hand over the hard drives from compartment C-1", "Entregar a Mechanic los discos duros del compartimento C-1 de Icebreaker, en la historia Boreas"),
        ("Tell Mechanic that you found transport", "Decirle a Mechanic que has encontrado transporte al rompehielos, en la historia Boreas"),
        ("Ask Mechanic about the possibility of working with Lightkeeper", "Preguntar a Mechanic si se puede trabajar con Lightkeeper tras saber lo de Terminal, en la historia Tour"),
    ];
    known.iter().find(|(en, _)| text.starts_with(en)).map_or(text, |(_, es)| es).to_owned()
}

pub fn guide(wiki: &Wiki, title: &str) -> Vec<wiki::Block> {
    wiki.page(title).map(|p| wiki::guide(&p.text)).unwrap_or_default()
}
