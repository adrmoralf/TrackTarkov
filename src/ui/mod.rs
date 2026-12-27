//! Ventana principal: barra superior, pestañas y aplicación de acciones.
mod hideout;
mod items;
mod news;
mod quests;
mod raid;
mod setup;
mod theme;
mod tree;
mod version;
#[cfg(test)]
mod tests;

use crate::{images::Images, model::*, progress::*, store, sync::{self, Change, Msg}, wiki::{self, Wiki}};
use eframe::egui::{self, *};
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
    Refresh,
    Setup,
}

/// Lo que las vistas pueden leer.
pub struct Ctx<'a> {
    pub cat: &'a Catalog,
    pub p: &'a Progress,
    pub d: &'a Derived,
    pub wiki: &'a Wiki,
    pub imgs: &'a mut Images,
    pub out: &'a mut Vec<Action>,
}

impl Ctx<'_> {
    pub fn lang(&self) -> Lang {
        self.p.lang
    }
}

struct Toast {
    text: String,
    until: Instant,
    undo: bool,
    /// Cuándo ha salido, en el reloj de egui.
    born: Option<f64>,
}

pub struct App {
    cat: Catalog,
    wiki: Wiki,
    p: Progress,
    d: Derived,
    undo: Option<Progress>,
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
        Self {
            d, cat, p, error, setup,
            wiki: sync::load_wiki(),
            undo: None,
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
        }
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
                    self.error = Some(e);
                    self.job = None;
                    self.next_sync = Instant::now() + RETRY_AFTER;
                }
                Msg::Done(o) => {
                    self.job = None;
                    let ok = o.warnings.is_empty();
                    self.next_sync = Instant::now() + if ok { SYNC_EVERY } else { RETRY_AFTER };
                    self.error = (!ok).then(|| o.warnings.join("\n"));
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
                    self.d = Derived::new(&self.cat, &self.p);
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

    fn say(&mut self, text: String, undo: bool) {
        self.toast = Some(Toast { text, undo, until: Instant::now() + Duration::from_secs(6), born: None });
    }

    fn undo(&mut self) {
        if let Some(p) = self.undo.take() {
            let (raid_map, map_layers) = (std::mem::take(&mut self.p.raid_map), self.p.map_layers);
            self.p = Progress { raid_map, map_layers, ..p };
            self.d = Derived::new(&self.cat, &self.p);
            self.report(self.p.save());
            self.toast = None;
        }
    }

    fn apply(&mut self, actions: Vec<Action>, ctx: &egui::Context) {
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
                Action::Refresh => self.refresh(ctx),
                Action::Setup => self.setup = Some(setup::State::new(&self.p, true)),
            }
        }
        if self.p != before {
            self.undo = Some(before);
            self.d = Derived::new(&self.cat, &self.p);
            self.report(self.p.save());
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
            let mut page = self.page(ui);
            self.show_setup(&mut page);
            return;
        }
        Panel::top("cabecera").exact_size(54.0).show_separator_line(false)
            .frame(Frame::new().fill(DEEP).inner_margin(Margin { left: 26, right: 16, top: 0, bottom: 0 })).show(ui, |ui| self.header(ui, &mut out));
        self.version.banner(ui);
        if !self.cat.tasks.is_empty() && matches!(self.tab, Tab::Quests | Tab::Tree) {
            Panel::top("marcha").show_separator_line(false)
                .frame(Frame::new().fill(BG).inner_margin(Margin { left: 20, right: 20, top: 12, bottom: 2 })).show(ui, |ui| self.season_strip(ui));
        }
        if let Some(e) = self.error.clone() {
            Panel::top("error").frame(panel(Color32::from_rgb(82, 40, 42), 10)).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(e);
                    if ui.button("Cerrar").clicked() {
                        self.error = None;
                    }
                });
            });
        }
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
                cat: &self.cat, p: &self.p, d: &self.d, wiki: &self.wiki, imgs: &mut self.imgs, out: &mut out,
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
        let mut undo = false;
        // En la raid se pone por encima de la franja de equipo.
        let up = if self.tab == Tab::Raid && self.setup.is_none() { 190.0 } else { 18.0 };
        Area::new(Id::unique("aviso")).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -up + 22.0 * (1.0 - come))).order(Order::Foreground).show(ctx, |ui| {
            ui.multiply_opacity(come * go);
            Frame::new().fill(TEXT).corner_radius(6).inner_margin(Margin::symmetric(16, 9)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&t.text).font(medium(16.0)).color(DEEP));
                    undo = t.undo && self.undo.is_some() && ui.button("Deshacer").clicked();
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
                self.undo = Some(before);
                self.setup = None;
                self.d = Derived::new(&self.cat, &self.p);
                self.report(self.p.save());
            }
            setup::Result::Reset => match self.p.archive() {
                Ok(path) => {
                    self.p = Progress { lang: self.p.lang, still: self.p.still, ..Default::default() };
                    self.undo = None;
                    self.setup = Some(setup::State::new(&self.p, false));
                    self.d = Derived::new(&self.cat, &self.p);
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
