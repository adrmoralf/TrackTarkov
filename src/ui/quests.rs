//! Lista de misiones con filtros y panel de detalle.
use super::{Action, Ctx, guide, reason, theme::*, wiki_url};
use crate::{images::wiki_key, model::*, progress::*, wiki::Block as Guide};
use eframe::egui::*;

#[derive(Clone, Copy, PartialEq, Default)]
enum Show {
    #[default]
    Available,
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

const ROW: f32 = 58.0;

impl State {
    /// Abre una misión desde otra vista, quitando los filtros que la ocultarían.
    pub fn open(&mut self, i: usize) {
        *self = Self { selected: Some(i), show: Show::All, scroll_to: true, ..Default::default() };
    }

    pub fn show(&mut self, ui: &mut Ui, cx: &mut Ctx) {
        Panel::left("comerciantes").exact_size(226.0).resizable(false).frame(panel(PANEL, 8))
            .show(ui, |ui| self.traders(ui, cx));
        let w = ui.available_width();
        Panel::right("detalle").default_size(w * 0.56).size_range(380.0..=w - 340.0).frame(panel(BG, 0))
            .show(ui, |ui| self.detail(ui, cx));
        CentralPanel::default().frame(panel(BG, 10)).show(ui, |ui| self.list(ui, cx));
    }

    fn traders(&mut self, ui: &mut Ui, cx: &mut Ctx) {
        let count = |id: Option<&str>| {
            cx.cat.tasks.iter().enumerate()
                .filter(|(i, t)| cx.d.visible[*i] && !t.prestige && id.is_none_or(|id| t.trader == id))
                .fold((0, 0), |(a, b), (i, _)| (a + usize::from(cx.d.status[i] == Status::Done), b + 1))
        };
        ScrollArea::vertical().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let (a, b) = count(None);
            let r = ui.add_sized([ui.available_width(), 32.0], Button::selectable(self.trader.is_none(), format!("Todos  {a}/{b}")));
            if r.clicked() {
                self.trader = None;
            }
            for t in &cx.cat.traders {
                let (a, b) = count(Some(&t.id));
                if b == 0 {
                    continue;
                }
                let on = self.trader.as_ref() == Some(&t.id);
                let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::click());
                r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, &t.name));
                let fill = if on { Color32::from_rgb(58, 52, 37) } else if r.hovered() { HOVER } else { PANEL };
                ui.painter().rect_filled(rect, 3.0, fill);
                let face = Rect::from_min_size(rect.min + vec2(4.0, 4.0), Vec2::splat(42.0));
                paint(ui, cx.imgs, &t.image, face, Color32::WHITE);
                let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(face.right() + 8.0, rect.top() + 4.0), rect.max - vec2(4.0, 2.0))));
                c.spacing_mut().item_spacing.y = 1.0;
                c.label(head(&t.name, 15.0).color(if on { GOLD } else { TEXT }));
                c.horizontal(|ui| {
                    ui.label(muted(format!("{a}/{b}")));
                    if t.max_level > 1 {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            ui.spacing_mut().button_padding = vec2(5.0, 0.0);
                            ui.spacing_mut().interact_size.y = 20.0;
                            for n in (1..=t.max_level).rev() {
                                let lit = n <= cx.p.ll(&t.id);
                                let b = Button::new(RichText::new(n.to_string()).size(12.0).color(if lit { GOLD } else { MUTED }));
                                if ui.add(b).on_hover_text(format!("Tu nivel de lealtad con {}: {n}", t.name)).clicked() {
                                    cx.out.push(Action::Loyalty(t.id.clone(), n));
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
            for (v, n) in [(Show::Available, "Disponibles"), (Show::Locked, "Bloqueadas"), (Show::Done, "Completadas"), (Show::All, "Todas")] {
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
            (!t.seasonal, order(&t.trader), t.ll, t.player_level, t.name.get(cx.lang()).to_owned())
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
        ui.spacing_mut().item_spacing.y = 4.0;
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, ROW, rows.len(), |ui, range| {
            if let Some(n) = target {
                let y = ui.min_rect().top() + (n as f32 - range.start as f32) * (ROW + 4.0);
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
        r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, t.name.get(cx.p.lang)));
        let fill = if on { Color32::from_rgb(58, 52, 37) } else if r.hovered() { HOVER } else { PANEL };
        ui.painter().rect_filled(rect, 3.0, fill);
        if r.clicked() {
            self.selected = Some(i);
        }
        let check = Rect::from_center_size(rect.left_center() + vec2(22.0, 0.0), Vec2::splat(22.0));
        if checkbox(ui, check, s, Id::unique(("marcar", &t.id))).clicked() {
            cx.out.push(Action::Toggle(i));
        }
        let face = Rect::from_min_size(rect.min + vec2(42.0, 9.0), Vec2::splat(40.0));
        let image = cx.cat.trader(&t.trader).map_or("", |t| &t.image);
        let dim = !matches!(s, Status::Available);
        paint(ui, cx.imgs, image, face, if dim { Color32::from_gray(130) } else { Color32::WHITE });
        let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(face.right() + 10.0, rect.top() + 7.0), rect.max - vec2(8.0, 4.0))));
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
                tag(ui, "Kappa", GOLD);
            }
            ui.add(Label::new(RichText::new(t.name.get(cx.lang())).size(15.0).color(color)).truncate());
        });
        let info = match s {
            Status::Locked(b) => b.first().map_or("Bloqueada".into(), |x| {
                let more = if b.len() > 1 { format!(" y {} más", b.len() - 1) } else { String::new() };
                format!("Falta: {}{more}", reason(cx.cat, x, cx.p.lang))
            }),
            Status::Failed => "Fallida".into(),
            _ => maps_label(t),
        };
        c.add(Label::new(muted(info)).truncate());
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
            Frame::new().inner_margin(Margin::symmetric(20, 16)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                self.body(ui, cx, i);
            });
        });
    }

    fn body(&mut self, ui: &mut Ui, cx: &mut Ctx, i: usize) {
        let (t, s, lang) = (&cx.cat.tasks[i], &cx.d.status[i], cx.lang());
        ui.add(Label::new(head(t.name.get(lang), 27.0)).wrap());
        let other = if lang == Lang::Es { &t.name.en } else { &t.name.es };
        if other != t.name.get(lang) {
            ui.label(muted(other));
        }
        ui.horizontal_wrapped(|ui| {
            tag(ui, &format!("{} NL{}", cx.cat.trader_name(&t.trader), t.ll), GOLD);
            tag(ui, &maps_label(t), MUTED);
            if let Some(f) = &t.faction {
                tag(ui, &format!("Solo {f}"), MUTED);
            }
            if t.seasonal {
                tag(ui, "Exclusiva de temporada", BLUE);
            }
            if t.kappa {
                tag(ui, "Necesaria para Kappa", GOLD);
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
        if let Status::Locked(b) = s {
            needs.extend(b.iter().map(|b| (reason(cx.cat, b, lang), if let Block::Task(j, _) = b { Some(*j) } else { None })));
        }
        let mut notes: Vec<String> = t.talk_to.iter().map(|x| format!("Habla antes con {}", cx.cat.trader_name(x))).collect();
        notes.extend(t.reputation.iter().map(|r| format!("Reputación con {} {} {}", cx.cat.trader_name(&r.trader), r.op, r.value)));
        notes.extend(t.notes.iter().cloned());
        if !needs.is_empty() || (!notes.is_empty() && *s != Status::Done) {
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
                ui.add(Label::new(format!("{} × {}", thousands(*n), cx.cat.item_name(id, lang))).truncate());
            });
        }

        let after = &cx.d.next[i];
        if !after.is_empty() {
            title(ui, "Lleva a");
            for &j in after.iter().filter(|j| cx.d.visible[**j]) {
                if ui.link(cx.cat.tasks[j].name.get(lang)).clicked() {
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
            ui.painter().rect_filled(rect, 3.0, PANEL);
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

fn title(ui: &mut Ui, s: &str) {
    ui.add_space(12.0);
    ui.label(head(s, 17.0).color(GOLD));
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
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

fn checkbox(ui: &mut Ui, rect: Rect, s: &Status, id: Id) -> Response {
    let r = ui.interact(rect.expand(6.0), id, Sense::click());
    let on = *s == Status::Done;
    r.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, "Completada"));
    let p = ui.painter();
    p.rect(rect, 3.0, if on { GREEN } else { BG }, Stroke::new(1.5, if r.hovered() { GOLD } else if on { GREEN } else { MUTED }), StrokeKind::Inside);
    let c = rect.center();
    if on {
        p.line(vec![c + vec2(-5.0, 0.0), c + vec2(-1.5, 4.0), c + vec2(5.5, -4.5)], Stroke::new(2.2, BG));
    } else if *s == Status::Failed {
        p.line_segment([c - vec2(4.0, 4.0), c + vec2(4.0, 4.0)], Stroke::new(2.0, RED));
        p.line_segment([c + vec2(-4.0, 4.0), c + vec2(4.0, -4.0)], Stroke::new(2.0, RED));
    }
    r
}

fn objective(ui: &mut Ui, cx: &mut Ctx, task: usize, k: usize, o: &Objective) {
    let closed = cx.d.status[task] == Status::Done;
    let have = if closed && !o.optional { o.count } else { cx.p.objective(o) };
    let full = have >= o.count;
    Frame::new().fill(PANEL).corner_radius(3).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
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
                if (1..=4).contains(&o.items.len()) {
                    ui.horizontal_wrapped(|ui| {
                        for id in &o.items {
                            icon(ui, cx.imgs, cx.cat.items.get(id).map_or("", |i| &i.icon), 34.0).on_hover_text(cx.cat.item_name(id, cx.p.lang));
                        }
                        if o.fir {
                            tag(ui, "Encontrado en raid", GOLD);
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
