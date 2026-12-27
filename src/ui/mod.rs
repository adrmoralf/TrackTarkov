//! Ventana principal: barra superior, pestañas y aplicación de acciones.
mod hideout;
mod items;
mod news;
mod quests;
mod setup;
mod theme;
mod tree;
#[cfg(test)]
mod tests;

use crate::{images::Images, model::*, progress::*, store, sync::{self, Change, Msg}, wiki::{self, Wiki}};
use eframe::egui::{self, *};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use theme::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Tab {
    Quests,
    Items,
    Tree,
    Hideout,
    News,
}

/// Lo que piden las vistas; se aplica al terminar de dibujar.
pub enum Action {
    Toggle(usize),
    Fail(usize),
    Objective(usize, usize, u32),
    Stock(String, Stock),
    Station { station: usize, level: u8, spend: bool },
    RefCost(String, (u32, u32)),
    Loyalty(String, u8),
    Level(u32),
    Language(Lang),
    Open(usize),
    ShowInTree(usize),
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
}

pub struct App {
    cat: Catalog,
    wiki: Wiki,
    p: Progress,
    d: Derived,
    undo: Option<Progress>,
    imgs: Images,
    tab: Tab,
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
            tab: Tab::Quests,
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
        while let Some(msg) = self.job.as_ref().and_then(|r| r.try_recv().ok()) {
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
        self.toast = Some(Toast { text, undo, until: Instant::now() + Duration::from_secs(6) });
    }

    fn undo(&mut self) {
        if let Some(p) = self.undo.take() {
            self.p = p;
            self.d = Derived::new(&self.cat, &self.p);
            self.report(self.p.save());
            self.toast = None;
        }
    }

    fn apply(&mut self, actions: Vec<Action>, ctx: &egui::Context) {
        let before = self.p.clone();
        for a in actions {
            let cat = &self.cat;
            match a {
                Action::Toggle(i) => {
                    let t = &cat.tasks[i];
                    let name = t.name.get(self.p.lang).to_owned();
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
                    let text = format!("{}: fallida", cat.tasks[i].name.get(self.p.lang));
                    self.say(text, true);
                }
                Action::Objective(t, o, v) => self.p.set_objective(&cat.tasks[t].objectives[o], v),
                Action::Stock(k, s) => {
                    if s == Stock::default() { self.p.stock.remove(&k); } else { self.p.stock.insert(k, s); }
                }
                Action::Station { station, level, spend } => {
                    let s = &cat.stations[station];
                    self.p.set_station(s, level, spend);
                    let text = format!("{}: nivel {level}", s.name.get(self.p.lang));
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
                Action::Refresh => self.refresh(ctx),
                Action::Setup => self.setup = Some(setup::State::new(&self.p, true)),
            }
        }
        if self.p != before {
            self.undo = Some(before);
            self.d = Derived::new(&self.cat, &self.p);
            self.report(self.p.save());
        }
    }

    fn header(&mut self, ui: &mut Ui, out: &mut Vec<Action>) {
        ui.horizontal(|ui| {
            ui.label(head("TRACKTARKOV", 20.0).color(GOLD));
            ui.add_space(14.0);
            let news = if self.unseen > 0 { format!("Novedades ({})", self.unseen) } else { "Novedades".into() };
            for (tab, name) in [
                (Tab::Quests, "Misiones"), (Tab::Items, "Objetos"), (Tab::Tree, "Árbol"),
                (Tab::Hideout, "Hideout"), (Tab::News, news.as_str()),
            ] {
                let on = self.tab == tab;
                let r = ui.add(Button::new(head(name, 16.0).color(if on { GOLD } else { TEXT })).frame(false));
                if on {
                    ui.painter().hline(r.rect.x_range(), r.rect.bottom() + 5.0, Stroke::new(2.0, GOLD));
                }
                if r.clicked() {
                    self.tab = tab;
                    if tab == Tab::News {
                        self.unseen = 0;
                    }
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Personaje").clicked() {
                    out.push(Action::Setup);
                }
                let (now, other) = if self.p.lang == Lang::Es { ("ES", Lang::En) } else { ("EN", Lang::Es) };
                if ui.button(now).on_hover_text("Idioma de misiones y objetos").clicked() {
                    out.push(Action::Language(other));
                }
                let mut level = self.p.level;
                if ui.add(DragValue::new(&mut level).range(1..=79).speed(0.1).prefix("Nivel ").update_while_editing(false)).changed() {
                    out.push(Action::Level(level));
                }
                if self.job.is_some() {
                    ui.label(muted(&self.status));
                    ui.add(Spinner::new().size(14.0).color(GOLD));
                } else {
                    if ui.button("Actualizar").clicked() {
                        out.push(Action::Refresh);
                    }
                    ui.label(muted(format!("Datos de {}", ago(self.cat.updated_at))));
                }
            });
        });
    }

    fn season_strip(&self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if let Some(s) = &self.cat.season {
                ui.label(RichText::new(format!("Temporada {}: {}", s.number, s.name)).size(13.0));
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
                    bar(ui, 90.0, a, b);
                    ui.label(RichText::new(format!("{a}/{b}")).size(13.0));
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

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        let typing = ctx.memory(|m| m.focused().is_some());
        if !typing && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
            self.undo();
        }
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let mut out = Vec::new();

        if self.setup.is_some() && !self.cat.tasks.is_empty() {
            self.show_setup(ui);
            return;
        }
        Panel::top("cabecera").frame(panel(PANEL, 10)).show(ui, |ui| {
            self.header(ui, &mut out);
            if !self.cat.tasks.is_empty() {
                ui.add_space(4.0);
                self.season_strip(ui);
            }
        });
        if let Some(e) = self.error.clone() {
            Panel::top("error").frame(panel(Color32::from_rgb(58, 32, 27), 8)).show(ui, |ui| {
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
            Panel::top("temporada").frame(panel(Color32::from_rgb(58, 50, 32), 8)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(format!("Ha empezado la temporada {}: {}. Tu progreso sigue siendo el de la temporada {}.", s.number, s.name, self.p.season));
                    if ui.button("Empezar temporada nueva").clicked() {
                        out.push(Action::Setup);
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
            let mut cx = Ctx {
                cat: &self.cat, p: &self.p, d: &self.d, wiki: &self.wiki, imgs: &mut self.imgs, out: &mut out,
            };
            match self.tab {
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
        let Some(t) = &self.toast else { return };
        let now = Instant::now();
        if now >= t.until {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(t.until - now);
        let mut undo = false;
        Area::new(Id::unique("aviso")).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -18.0)).order(Order::Foreground).show(ctx, |ui| {
            Frame::new().fill(RAISED).stroke(Stroke::new(1.0, GOLD)).corner_radius(4).inner_margin(10).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(&t.text);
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
        match s.show(ui, &self.cat, &mut self.imgs, self.p.lang) {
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
                    self.p = Progress { lang: self.p.lang, ..Default::default() };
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
            let name = cat.tasks[*i].name.get(lang);
            match s.as_str() {
                "active" => format!("Tener activa {name}"),
                "failed" => format!("Haber fallado {name}"),
                _ => name.to_owned(),
            }
        }
        Block::AnyTask(v) => {
            let names: Vec<_> = v.iter().map(|i| cat.tasks[*i].name.get(lang)).collect();
            format!("Una de estas: {}", names.join(", "))
        }
        Block::Prestige => "Requiere prestigio".into(),
    }
}

pub fn guide(wiki: &Wiki, title: &str) -> Vec<wiki::Block> {
    wiki.page(title).map(|p| wiki::guide(&p.text)).unwrap_or_default()
}
