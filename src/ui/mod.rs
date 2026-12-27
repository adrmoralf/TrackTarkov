//! Ventana principal: barra superior, pestañas y aplicación de acciones.
mod hideout;
mod items;
mod news;
mod quests;
mod raid;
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
    Raid,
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
    /// Objetivos hechos en la raid de ese mapa.
    Here { task: usize, goals: Vec<usize>, map: String },
    Map(String),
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
            let raid_map = std::mem::take(&mut self.p.raid_map);
            self.p = Progress { raid_map, ..p };
            self.d = Derived::new(&self.cat, &self.p);
            self.report(self.p.save());
            self.toast = None;
        }
    }

    fn apply(&mut self, actions: Vec<Action>, ctx: &egui::Context) {
        let before = self.p.clone();
        let mut map = None;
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
                    let text = format!("{}: fallida", &cat.tasks[i].name.en);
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
                Action::Stock(k, s) => {
                    if s == Stock::default() { self.p.stock.remove(&k); } else { self.p.stock.insert(k, s); }
                }
                Action::Station { station, level, spend } => {
                    let s = &cat.stations[station];
                    self.p.set_station(s, level, spend);
                    let text = format!("{}: nivel {level}", &s.name.en);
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
            let news = if self.unseen > 0 { format!("Novedades {}", self.unseen) } else { "Novedades".into() };
            for (tab, name) in [
                (Tab::Raid, "Raid"), (Tab::Quests, "Misiones"), (Tab::Items, "Objetos"), (Tab::Tree, "Árbol"),
                (Tab::Hideout, "Hideout"), (Tab::News, news.as_str()),
            ] {
                let on = self.tab == tab;
                let text = RichText::new(name).font(medium(16.0)).color(if on { INK } else { MUTED });
                let r = ui.add(Button::new(text).fill(if on { ACCENT } else { DEEP }).stroke(Stroke::NONE));
                if r.clicked() {
                    self.tab = tab;
                    if tab == Tab::News {
                        self.unseen = 0;
                    }
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                quiet(ui);
                if ui.button("Personaje").clicked() {
                    out.push(Action::Setup);
                }
                let (now, other) = if self.p.lang == Lang::Es { ("ES", Lang::En) } else { ("EN", Lang::Es) };
                if ui.button(now).on_hover_text("Idioma de las explicaciones de las misiones").clicked() {
                    out.push(Action::Language(other));
                }
                let mut level = self.p.level;
                let drag = DragValue::new(&mut level).range(1..=79).speed(0.1).prefix("Nivel  ").update_while_editing(false);
                if ui.add(drag).on_hover_text("Tu nivel. Arrastra o haz clic para escribirlo.").changed() {
                    out.push(Action::Level(level));
                }
                if self.job.is_some() {
                    ui.add(Label::new(muted(&self.status)).truncate());
                    ui.add(Spinner::new().size(16.0).color(ICE));
                } else {
                    if ui.button("Actualizar").on_hover_text(format!("Datos de {}", ago(self.cat.updated_at))).clicked() {
                        out.push(Action::Refresh);
                    }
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

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        fit(ctx);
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
        Panel::top("cabecera").exact_size(54.0).show_separator_line(false)
            .frame(Frame::new().fill(DEEP).inner_margin(Margin { left: 26, right: 16, top: 0, bottom: 0 })).show(ui, |ui| self.header(ui, &mut out));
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
        let Some(t) = &self.toast else { return };
        let now = Instant::now();
        if now >= t.until {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(t.until - now);
        let mut undo = false;
        // En la raid se pone por encima de la franja de equipo.
        let up = if self.tab == Tab::Raid && self.setup.is_none() { 190.0 } else { 18.0 };
        Area::new(Id::unique("aviso")).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -up)).order(Order::Foreground).show(ctx, |ui| {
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
