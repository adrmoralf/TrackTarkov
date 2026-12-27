//! Lista de misiones con filtros y panel de detalle.
use super::{Action, Ctx, condition, guide, reason, theme::*, wiki_url};
use crate::{images::wiki_key, model::*, progress::*, wiki::Block as Guide};
use eframe::egui::*;

#[derive(Clone, Copy, PartialEq, Default)]
enum Show {
    #[default]
    Available,
    /// Aceptadas en el juego.
    Active,
    Locked,
    Done,
    All,
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Goal {
    #[default]
    Any,
    Kappa,
    Lightkeeper,
    Season,
}

#[derive(Default)]
pub struct State {
    pub selected: Option<usize>,
    pub guide: Option<(usize, Vec<Guide>)>,
    search: String,
    trader: Option<String>,
    map: Option<String>,
    show: Show,
    goal: Goal,
    scroll_to: bool,
}

const ROW: f32 = 64.0;

impl State {
    /// Abre una misión desde otra vista, quitando los filtros que la ocultarían.
    pub fn open(&mut self, i: usize) {
        *self = Self { selected: Some(i), show: Show::All, scroll_to: true, ..Default::default() };
    }

    pub fn show(&mut self, ui: &mut Ui, cx: &mut Ctx) {
        Panel::left("comerciantes").exact_size(248.0).resizable(false).show_separator_line(false).frame(panel(BG, 0).inner_margin(Margin { left: 18, right: 0, top: 12, bottom: 16 }))
            .show(ui, |ui| self.traders(ui, cx));
        let w = ui.available_width();
        Panel::right("detalle").default_size(w * 0.56).size_range(400.0..=w - 360.0).show_separator_line(false).frame(panel(BG, 0).inner_margin(Margin { left: 0, right: 18, top: 12, bottom: 16 }))
            .show(ui, |ui| self.detail(ui, cx));
        CentralPanel::default().frame(panel(BG, 0).inner_margin(Margin { left: 16, right: 16, top: 12, bottom: 0 })).show(ui, |ui| self.list(ui, cx));
    }

    fn traders(&mut self, ui: &mut Ui, cx: &mut Ctx) {
        let count = |id: Option<&str>| {
            cx.cat.tasks.iter().enumerate()
                .filter(|(i, t)| cx.d.visible[*i] && !t.prestige && id.is_none_or(|id| t.trader == id))
                .fold((0, 0), |(a, b), (i, _)| (a + usize::from(cx.d.status[i] == Status::Done), b + 1))
        };
        ScrollArea::vertical().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            let (a, b) = count(None);
            let r = ui.add_sized([ui.available_width(), 36.0], Button::selectable(self.trader.is_none(), format!("Todos  {a}/{b}")).fill(if self.trader.is_none() { ACCENT } else { PANEL }));
            if r.clicked() {
                self.trader = None;
            }
            for t in &cx.cat.traders {
                let (a, b) = count(Some(&t.id));
                if b == 0 {
                    continue;
                }
                let on = self.trader.as_ref() == Some(&t.id);
                let closed = cx.d.closed.contains(&t.id);
                let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
                r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, &t.name));
                row_fill(ui, rect, &r, on);
                let face = Rect::from_min_size(rect.min + vec2(8.0, 8.0), Vec2::splat(42.0));
                paint(ui, cx.imgs, &t.image, face, if closed { Color32::from_gray(110) } else { Color32::WHITE });
                let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(face.right() + 10.0, rect.top() + 3.0), rect.max - vec2(8.0, 2.0))));
                c.spacing_mut().item_spacing.y = 1.0;
                c.label(RichText::new(&t.name).font(medium(16.0)).color(if closed { MUTED } else { TEXT }));
                c.horizontal(|ui| {
                    ui.label(RichText::new(format!("{a}/{b}")).size(14.0).color(MUTED));
                    if closed {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().button_padding = vec2(8.0, 0.0);
                            ui.spacing_mut().interact_size.y = 23.0;
                            let b = Button::new(RichText::new("Ya lo tengo").font(medium(13.5)).color(MUTED)).fill(DEEP).stroke(Stroke::NONE).corner_radius(4);
                            if ui.add(b).on_hover_text(format!("{} se abre con la historia", t.name)).clicked() {
                                cx.out.push(Action::Loyalty(t.id.clone(), 1));
                            }
                        });
                    } else if t.max_level > 1 {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            ui.spacing_mut().button_padding = vec2(7.0, 0.0);
                            ui.spacing_mut().interact_size.y = 23.0;
                            for n in (1..=t.max_level).rev() {
                                let lit = n <= cx.p.ll(&t.id);
                                let b = Button::new(RichText::new(n.to_string()).font(medium(13.5)).color(if lit { INK } else { MUTED }))
                                    .fill(if lit { ACCENT } else { DEEP }).stroke(Stroke::NONE).corner_radius(4);
                                // Volver a pulsar el 1 quita el acceso a quien se abre con la historia.
                                let close = n == 1 && t.story.is_some() && cx.p.ll(&t.id) == 1;
                                let hint = if close { "Pulsa para marcar que aún no tienes acceso".into() } else { format!("Tu nivel de lealtad con {}: {n}", t.name) };
                                if ui.add(b).on_hover_text(hint).clicked() {
                                    cx.out.push(Action::Loyalty(t.id.clone(), if close { 0 } else { n }));
                                }
                            }
                        });
                    }
                });
                if r.clicked() {
                    self.trader = if on { None } else { Some(t.id.clone()) };
                }
            }
        });
    }

    fn list(&mut self, ui: &mut Ui, cx: &mut Ctx) {
        ui.add(TextEdit::singleline(&mut self.search).hint_text("Buscar misión, objetivo u objeto").desired_width(f32::INFINITY));
        ui.horizontal_wrapped(|ui| {
            for (v, n) in [(Show::Available, "Disponibles"), (Show::Active, "En curso"), (Show::Locked, "Bloqueadas"), (Show::Done, "Hechas"), (Show::All, "Todas")] {
                // Solo se sabe con el marcado automático.
                if v == Show::Active && !cx.p.auto.on && self.show != v {
                    continue;
                }
                ui.selectable_value(&mut self.show, v, n);
            }
        });
        ui.horizontal(|ui| {
            ComboBox::from_id_salt("mapa").width(150.0).selected_text(self.map.as_deref().unwrap_or("Todos los mapas")).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.map, None, "Todos los mapas");
                for m in &cx.cat.maps {
                    ui.selectable_value(&mut self.map, Some(m.clone()), m);
                }
            });
            let goals = [(Goal::Any, "Cualquier meta"), (Goal::Kappa, "Para Kappa"), (Goal::Lightkeeper, "Para Lightkeeper"), (Goal::Season, "De temporada")];
            let name = goals.iter().find(|g| g.0 == self.goal).map_or("", |g| g.1);
            ComboBox::from_id_salt("meta").width(140.0).selected_text(name).show_ui(ui, |ui| {
                for (v, n) in goals {
                    ui.selectable_value(&mut self.goal, v, n);
                }
            });
        });

        let needle = fold(self.search.trim());
        let mut rows: Vec<usize> = (0..cx.cat.tasks.len()).filter(|&i| {
            let (t, s) = (&cx.cat.tasks[i], &cx.d.status[i]);
            cx.d.visible[i]
                && match self.show {
                    Show::Available => *s == Status::Available,
                    Show::Active => *s == Status::Available && cx.p.auto.active.contains(&t.id),
                    Show::Locked => matches!(s, Status::Locked(_)),
                    Show::Done => matches!(s, Status::Done | Status::Failed),
                    Show::All => true,
                }
                && self.trader.as_ref().is_none_or(|x| t.trader == *x)
                && self.map.as_ref().is_none_or(|m| t.maps.contains(m))
                && match self.goal {
                    Goal::Any => true,
                    Goal::Kappa => cx.d.kappa.contains(&i),
                    Goal::Lightkeeper => cx.d.lightkeeper.contains(&i),
                    Goal::Season => t.seasonal,
                }
                && (needle.is_empty() || t.name.matches(&needle) || t.objectives.iter().any(|o| {
                    o.text.matches(&needle)
                        || o.items.len() < 6 && o.items.iter().filter_map(|i| cx.cat.items.get(i)).any(|i| i.name.matches(&needle))
                }))
        }).collect();
        let order = |t: &str| cx.cat.traders.iter().position(|x| x.id == t).unwrap_or(99);
        rows.sort_by_cached_key(|&i| {
            let t = &cx.cat.tasks[i];
            (!t.seasonal, order(&t.trader), t.ll, t.player_level, t.name.en.clone())
        });

        ui.label(muted(if rows.len() == 1 { "1 misión".into() } else { format!("{} misiones", rows.len()) }));
        if rows.is_empty() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label("Ninguna misión cumple estos filtros.");
                if ui.button("Quitar filtros").clicked() {
                    *self = Self { selected: self.selected, show: Show::All, ..Default::default() };
                }
            });
            return;
        }
        let target = std::mem::take(&mut self.scroll_to).then(|| rows.iter().position(|i| Some(*i) == self.selected)).flatten();
        ui.spacing_mut().item_spacing.y = 3.0;
        ScrollArea::vertical().id_salt("misiones").auto_shrink(false).show_rows(ui, ROW, rows.len(), |ui, range| {
            if let Some(n) = target {
                let y = ui.min_rect().top() + (n as f32 - range.start as f32) * (ROW + 3.0);
                let row = Rect::from_min_size(pos2(ui.min_rect().left(), y), vec2(1.0, ROW));
                ui.scroll_to_rect_animation(row, Some(Align::Center), style::ScrollAnimation::none());
            }
            for &i in &rows[range] {
                self.row(ui, cx, i);
            }
        });
    }

    fn row(&mut self, ui: &mut Ui, cx: &mut Ctx, i: usize) {
        let (t, s) = (&cx.cat.tasks[i], &cx.d.status[i]);
        let on = self.selected == Some(i);
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
        r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, &t.name.en));
        row_fill(ui, rect, &r, on);
        if r.clicked() {
            self.selected = Some(i);
        }
        let check = Rect::from_center_size(rect.left_center() + vec2(26.0, 0.0), Vec2::splat(22.0));
        if checkbox(ui, check, s, Id::unique(("marcar", &t.id))).clicked() {
            cx.out.push(Action::Toggle(i));
        }
        let face = Rect::from_min_size(rect.min + vec2(50.0, 11.0), Vec2::splat(42.0));
        let image = cx.cat.trader(&t.trader).map_or("", |t| &t.image);
        let dim = !matches!(s, Status::Available);
        paint(ui, cx.imgs, image, face, if dim { Color32::from_gray(130) } else { Color32::WHITE });
        let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(face.right() + 12.0, rect.top() + 6.0), rect.max - vec2(12.0, 4.0))));
        c.spacing_mut().item_spacing.y = 2.0;
        let color = match s {
            Status::Available => TEXT,
            Status::Failed => RED,
            _ => MUTED,
        };
        c.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 20.0;
            if t.seasonal {
                tag(ui, "Temporada", BLUE);
            }
            if t.kappa {
                tag(ui, "Kappa", ICE);
            }
            if *s == Status::Available && cx.p.auto.active.contains(&t.id) {
                tag(ui, "En curso", TEXT);
            }
            ui.add(Label::new(RichText::new(&t.name.en).font(medium(16.0)).color(color)).truncate());
        });
        let info = match s {
            Status::Locked(b) => b.first().map_or("Bloqueada".into(), |x| {
                let more = if b.len() > 1 { format!(" y {} más", b.len() - 1) } else { String::new() };
                format!("Falta: {}{more}", reason(cx.cat, x, cx.p.lang))
            }),
            Status::Failed => "Fallida".into(),
            _ => maps_label(t),
        };
        c.add(Label::new(RichText::new(info).size(14.0).color(MUTED)).truncate());
    }

    fn detail(&mut self, ui: &mut Ui, cx: &mut Ctx) {
        let Some(i) = self.selected.filter(|i| *i < cx.cat.tasks.len()) else {
            ui.centered_and_justified(|ui| ui.label(muted("Elige una misión para ver sus objetivos y su guía.")));
            return;
        };
        if self.guide.as_ref().is_none_or(|g| g.0 != i) {
            self.guide = Some((i, guide(cx.wiki, &cx.cat.tasks[i].wiki_title)));
        }
        ScrollArea::vertical().id_salt(("detalle", i)).auto_shrink(false).show(ui, |ui| {
            card(DEEP, 24).show(ui, |ui| {
                ui.set_width(ui.available_width());
                self.body(ui, cx, i);
            });
        });
    }

    fn body(&mut self, ui: &mut Ui, cx: &mut Ctx, i: usize) {
        let (t, s, lang) = (&cx.cat.tasks[i], &cx.d.status[i], cx.lang());
        ui.add(Label::new(head(&t.name.en, 32.0)).wrap());
        ui.horizontal_wrapped(|ui| {
            tag(ui, &format!("{} NL{}", cx.cat.trader_name(&t.trader), t.ll), TEXT);
            tag(ui, &maps_label(t), MUTED);
            if let Some(f) = &t.faction {
                tag(ui, &format!("Solo {f}"), MUTED);
            }
            if t.seasonal {
                tag(ui, "Exclusiva de temporada", BLUE);
            }
            if t.kappa {
                tag(ui, "Necesaria para Kappa", ICE);
            }
            if *s == Status::Available && cx.p.auto.on {
                match cx.p.auto.active.contains(&t.id) {
                    true => tag(ui, "En curso", TEXT),
                    false => tag(ui, "Sin aceptar en el juego", AMBER),
                };
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            match s {
                Status::Done | Status::Failed => {
                    let what = if *s == Status::Done { ("Completada", GREEN) } else { ("Fallida", RED) };
                    ui.label(RichText::new(what.0).color(what.1).strong());
                    if ui.button("Volver a pendiente").clicked() {
                        cx.out.push(Action::Toggle(i));
                    }
                }
                _ => {
                    if primary(ui, "Completar misión").clicked() {
                        cx.out.push(Action::Toggle(i));
                    }
                    if ui.button("Marcar como fallida").clicked() {
                        cx.out.push(Action::Fail(i));
                    }
                }
            }
            if ui.button("Ver en el árbol").clicked() {
                cx.out.push(Action::ShowInTree(i));
            }
            ui.hyperlink_to("Abrir en la wiki", wiki_url(&t.wiki_title));
        });

        let mut needs: Vec<(String, Option<usize>)> = Vec::new();
        let mut shut = false;
        if let Status::Locked(b) = s {
            shut = b.iter().any(|b| matches!(b, Block::Trader(_)));
            needs.extend(b.iter().filter(|b| !matches!(b, Block::Confirm(_))).map(|b| (reason(cx.cat, b, lang), if let Block::Task(j, _) = b { Some(*j) } else { None })));
        }
        let checks = if matches!(s, Status::Available | Status::Locked(_)) { conditions(cx.cat, t) } else { Vec::new() };
        let notes: Vec<String> = t.talk_to.iter().map(|x| format!("Habla antes con {}", cx.cat.trader_name(x))).collect();
        if !needs.is_empty() || !checks.is_empty() || (!notes.is_empty() && *s != Status::Done) {
            title(ui, "Para desbloquearla");
            for (n, link) in needs {
                match link {
                    Some(j) => {
                        if ui.link(n).clicked() {
                            self.open(j);
                        }
                    }
                    None => {
                        ui.label(n);
                    }
                }
            }
            if shut && ui.button(format!("Ya tengo acceso a {}", cx.cat.trader_name(&t.trader))).clicked() {
                cx.out.push(Action::Loyalty(t.trader.clone(), 1));
            }
            for c in checks {
                let mut on = cx.p.confirmed.contains(&c);
                if toggle(ui, &mut on, condition(&c, lang)).on_hover_text("Márcalo cuando lo cumplas; el programa no puede comprobarlo").changed() {
                    cx.out.push(Action::Confirm(c, on));
                }
            }
            for n in notes {
                ui.label(muted(n));
            }
        }

        title(ui, "Objetivos");
        for (k, o) in t.objectives.iter().enumerate() {
            objective(ui, cx, i, k, o);
        }

        let r = &t.rewards;
        title(ui, "Recompensas");
        let mut line = Vec::new();
        if r.xp > 0 {
            line.push(format!("{} EXP", thousands(r.xp)));
        }
        line.extend(r.standing.iter().map(|(who, n)| format!("{} {n:+}", cx.cat.trader_name(who))));
        if !line.is_empty() {
            ui.label(line.join("   "));
        }
        for x in &r.text {
            ui.label(x);
        }
        for (id, n) in &r.items {
            ui.horizontal(|ui| {
                icon(ui, cx.imgs, cx.cat.items.get(id).map_or("", |i| &i.icon), 28.0);
                ui.add(Label::new(format!("{} × {}", thousands(*n), cx.cat.item_name(id))).truncate());
            });
        }

        let after = &cx.d.next[i];
        if !after.is_empty() {
            title(ui, "Lleva a");
            for &j in after.iter().filter(|j| cx.d.visible[**j]) {
                if ui.link(&cx.cat.tasks[j].name.en).clicked() {
                    self.open(j);
                }
            }
        }

        let Some((_, g)) = &self.guide else { return };
        ui.add_space(10.0);
        ui.separator();
        if g.is_empty() {
            ui.label(muted("La wiki todavía no tiene guía para esta misión."));
        }
        for b in g {
            match b {
                Guide::Heading(h) => title(ui, if h == "Guide" { "Guía de la wiki" } else { h }),
                Guide::Text(x) => {
                    ui.label(x);
                }
                Guide::Bullet(d, x) => {
                    ui.horizontal_top(|ui| {
                        ui.add_space((*d as f32 - 1.0) * 16.0);
                        ui.label("•");
                        ui.add(Label::new(x).wrap());
                    });
                }
                Guide::Row { text, header } => {
                    ui.label(if *header { muted(text) } else { RichText::new(text) });
                }
                Guide::Image { file, caption } => picture(ui, cx, file, caption),
            }
        }
        if !g.is_empty() {
            ui.add_space(8.0);
            ui.label(muted("Texto e imágenes de la Escape from Tarkov Wiki, CC BY-NC-SA."));
        }
    }
}

fn picture(ui: &mut Ui, cx: &mut Ctx, file: &str, caption: &str) {
    let w = ui.available_width().min(620.0);
    let guess = vec2(w, w * 9.0 / 16.0);
    // Fuera de la vista no se pide: hay guías con decenas de imágenes.
    let near = ui.is_rect_visible(Rect::from_min_size(ui.cursor().min, guess).expand(300.0));
    let key = wiki_key(file);
    match if near || cx.imgs.is_ready(&key) { cx.imgs.get(&key) } else { Ok(None) } {
        Ok(Some(t)) => {
            let s = t.resolution_vec2();
            let (rect, _) = ui.allocate_exact_size(s * (w / s.x).min(1.0), Sense::hover());
            paint(ui, cx.imgs, &key, rect, Color32::WHITE);
        }
        Ok(None) => {
            let (rect, _) = ui.allocate_exact_size(guess, Sense::hover());
            ui.painter().rect_filled(rect, 4.0, PANEL);
        }
        Err(()) => {
            ui.label(muted("No se pudo cargar esta imagen."));
        }
    }
    if !caption.is_empty() {
        ui.label(muted(caption));
    }
    ui.add_space(6.0);
}

fn maps_label(t: &Task) -> String {
    match t.maps.len() {
        0 => "Cualquier mapa".into(),
        1..=3 => t.maps.join(", "),
        n => format!("{n} mapas"),
    }
}

pub fn thousands(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

fn checkbox(ui: &mut Ui, rect: Rect, s: &Status, id: Id) -> Response {
    let r = check(ui, rect.center(), rect.width(), *s == Status::Done, id, "Completada");
    if *s == Status::Failed {
        let (c, p) = (rect.center(), ui.painter());
        p.line_segment([c - vec2(4.0, 4.0), c + vec2(4.0, 4.0)], Stroke::new(2.4, RED));
        p.line_segment([c + vec2(-4.0, 4.0), c + vec2(4.0, -4.0)], Stroke::new(2.4, RED));
    }
    r
}

fn objective(ui: &mut Ui, cx: &mut Ctx, task: usize, k: usize, o: &Objective) {
    let closed = cx.d.status[task] == Status::Done;
    let have = if closed && !o.optional { o.count } else { cx.p.objective(o) };
    let full = have >= o.count;
    card(PANEL, 12).corner_radius(5).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
            let st = if full { Status::Done } else { Status::Available };
            if checkbox(ui, rect, &st, ui.scope_id().with(("obj", &o.id))).clicked() && !closed {
                cx.out.push(Action::Objective(task, k, if full { 0 } else { o.count }));
            }
            ui.vertical(|ui| {
                let color = if full { MUTED } else { TEXT };
                let mut text = o.text.get(cx.p.lang).to_owned();
                if o.optional && !text.to_lowercase().contains("(opt") && !text.to_lowercase().contains("(opc") {
                    text.push_str(" (opcional)");
                }
                ui.add(Label::new(RichText::new(text).color(color)).wrap());
                for group in &o.keys {
                    ui.horizontal(|ui| {
                        icon(ui, cx.imgs, cx.cat.items.get(&group[0]).map_or("", |i| &i.icon), 34.0);
                        let names: Vec<_> = group.iter().map(|i| cx.cat.item_name(i)).collect();
                        ui.add(Label::new(muted(names.join(" o "))).wrap());
                    });
                }
                if (1..=4).contains(&o.items.len()) {
                    ui.horizontal_wrapped(|ui| {
                        for id in &o.items {
                            icon(ui, cx.imgs, cx.cat.items.get(id).map_or("", |i| &i.icon), 34.0);
                            ui.label(muted(cx.cat.item_name(id)));
                        }
                        if o.fir {
                            tag(ui, "Encontrado en raid", ICE);
                        }
                    });
                }
                if o.count > 1 && !closed {
                    ui.horizontal(|ui| {
                        if let Some(v) = stepper(ui, have, o.count) {
                            cx.out.push(Action::Objective(task, k, v));
                        }
                        ui.label(muted(format!("de {}", thousands(o.count))));
                    });
                }
            });
        });
    });
}
