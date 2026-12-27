//! Próxima raid: el plano, qué hacer allí y lo que hay que llevar.
use super::{Action, Ctx, theme::*};
use crate::{model::*, raid::{self, Raid, Stop}};
use eframe::egui::*;
use std::sync::Arc;

pub struct State {
    hover: Option<usize>,
    zoom: f32,
    pan: Vec2,
    shown: String,
}

impl Default for State {
    fn default() -> Self {
        Self { hover: None, zoom: 1.0, pan: Vec2::ZERO, shown: String::new() }
    }
}

pub const PLANS_URL: &str = "https://github.com/the-hideout/tarkov-dev-svg-maps";
/// Ancho de la lista de mapas.
const NAV: f32 = 172.0;

impl State {
    pub fn show(&mut self, ui: &mut Ui, cx: &mut Ctx) {
        let mut all: Vec<(&MapInfo, Raid)> = cx.cat.atlas.iter().map(|m| (m, raid::plan(cx.cat, cx.p, cx.d, &m.name))).collect();
        all.sort_by(|a, b| b.1.stops.len().cmp(&a.1.stops.len()).then_with(|| a.0.name.cmp(&b.0.name)));
        let at = all.iter().position(|(m, _)| m.name == cx.p.raid_map).unwrap_or(0);
        let Some((map, now)) = all.get(at) else {
            CentralPanel::default().frame(panel(BG, 20)).show(ui, |ui| ui.label("Todavía no hay datos de los mapas. Pulsa Actualizar."));
            return;
        };
        if self.shown != map.name {
            *self = Self { shown: map.name.clone(), ..Default::default() };
        }

        let side = (ui.available_width() * 0.27).clamp(310.0, 470.0);
        Panel::bottom("equipo").exact_size(if now.kit.is_empty() { 58.0 } else { 178.0 }).resizable(false).show_separator_line(false)
            .frame(Frame::new().fill(DEEP).inner_margin(Margin { left: 26, right: 26, top: 14, bottom: 8 }))
            .show(ui, |ui| kit(ui, cx, now));
        let over = Panel::right("fichas").exact_size(side).resizable(false).show_separator_line(false)
            .frame(Frame::new().fill(BG).inner_margin(Margin { left: 8, right: 16, top: 14, bottom: 0 }))
            .show(ui, |ui| self.cards(ui, cx, map, now)).inner;
        let hot = CentralPanel::default().frame(Frame::new().fill(BG).inner_margin(Margin { left: 26, right: 12, top: 14, bottom: 8 }))
            .show(ui, |ui| self.stage(ui, cx, &all, at)).inner;
        let next = hot.or(over);
        if next != self.hover {
            self.hover = next;
            ui.ctx().request_repaint();
        }
    }

    /// Nombre del mapa, lista de mapas y plano. Devuelve la ficha cuyo punto está bajo el ratón.
    fn stage(&mut self, ui: &mut Ui, cx: &mut Ctx, all: &[(&MapInfo, Raid)], at: usize) -> Option<usize> {
        let (map, now) = &all[at];
        let area = ui.available_rect_before_wrap();
        let mut facts = vec![format!("{} min", map.minutes)];
        if !map.players.is_empty() {
            facts.push(format!("{} jugadores", map.players.replace('-', " a ")));
        }
        let p = ui.painter().clone();
        let full = p.layout_no_wrap(map.name.clone(), display(62.0), TEXT).size().x;
        let name = p.layout_no_wrap(map.name.clone(), display((62.0 * area.width() / full).min(62.0).floor()), TEXT);
        let facts = p.layout_no_wrap(facts.join(", "), FontId::proportional(16.0), MUTED);
        let end = area.left() + name.size().x.max(facts.size().x).max(NAV) + 24.0;
        let below = area.top() + 104.0;

        // El plano va al lado del nombre o debajo, donde quepa más grande.
        let low = Rect::from_min_max(pos2(area.left() + NAV + 24.0, below), area.max);
        let mut spot = low;
        if let Some(plan) = &map.plan {
            let beside = Rect::from_min_max(pos2(end, area.top()), area.max);
            let wide = |r: Rect| r.width().min(r.height() * plan.ratio());
            if wide(beside) > wide(low) {
                spot = beside;
            }
        }
        let hot = match &map.plan {
            Some(plan) => self.canvas(ui, cx, plan, map, now, spot),
            None => {
                let mut c = ui.new_child(UiBuilder::new().max_rect(low).id_salt("sin plano"));
                c.label(muted("No hay un plano dibujado de este mapa."));
                exits(&mut c, map);
                None
            }
        };
        p.galley(area.min - vec2(2.0, 14.0), name, TEXT);
        p.galley(area.min + vec2(0.0, 64.0), facts, MUTED);

        let nav = Rect::from_min_max(pos2(area.left() - 10.0, below), pos2(area.left() + NAV, area.bottom()));
        let mut c = ui.new_child(UiBuilder::new().max_rect(nav).id_salt("mapas"));
        ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| maps(ui, cx, all, at));
        hot
    }

    /// Dibuja el plano. Devuelve la ficha cuyo punto está bajo el ratón.
    fn canvas(&mut self, ui: &mut Ui, cx: &mut Ctx, plan: &Plan, map: &MapInfo, now: &Raid, rect: Rect) -> Option<usize> {
        let r = ui.interact(rect, ui.scope_id().with("plano"), Sense::click_and_drag());
        let fit = vec2(rect.width(), rect.width() / plan.ratio());
        let fit = if fit.y > rect.height() { vec2(rect.height() * plan.ratio(), rect.height()) } else { fit };
        if r.double_clicked() {
            (self.zoom, self.pan) = (1.0, Vec2::ZERO);
        }
        if let Some(m) = ui.input(|i| i.pointer.hover_pos()).filter(|m| r.contains_pointer() && rect.contains(*m)) {
            let k = ui.input(|i| (i.smooth_scroll_delta().y * 0.0025).exp() * i.zoom_delta());
            let z = (self.zoom * k).clamp(1.0, 6.0);
            let from = m - rect.center();
            self.pan = from - (from - self.pan) * (z / self.zoom);
            self.zoom = z;
        }
        self.pan += r.drag_delta();
        let slack = (fit * self.zoom - rect.size()).max(Vec2::ZERO) / 2.0;
        self.pan = self.pan.clamp(-slack, slack);
        let sheet = Rect::from_center_size(rect.center() + self.pan, fit * self.zoom);
        let to = |(x, z): (f32, f32)| {
            let (u, v) = plan.place(x, z);
            sheet.min + sheet.size() * vec2(u, v)
        };
        let p = ui.painter_at(rect);
        match cx.imgs.get(&plan.key) {
            Ok(Some(t)) => {
                p.image(t.id(), sheet, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            Ok(None) => {
                p.text(rect.center(), Align2::CENTER_CENTER, "Dibujando el plano", medium(16.0), MUTED);
            }
            Err(()) => {
                p.text(rect.center(), Align2::CENTER_CENTER, "No se ha podido dibujar el plano. Pulsa Actualizar.", medium(16.0), MUTED);
            }
        }

        let radius = 12.0;
        let mut pins: Vec<(usize, Pos2)> = Vec::new();
        for (n, s) in now.stops.iter().enumerate() {
            for at in s.spots.iter().map(|s| to(*s)) {
                if !pins.iter().any(|(m, q)| *m == n && q.distance(at) < radius * 2.2) {
                    pins.push((n, at));
                }
            }
        }
        spread(&mut pins, radius * 2.0 + 3.0);

        // Las extracciones van debajo de los objetivos y su nombre busca un hueco libre.
        let mut busy: Vec<Rect> = pins.iter().map(|(_, c)| Rect::from_center_size(*c, Vec2::splat(radius * 2.0))).collect();
        let credit = ui.put(Rect::from_min_size(rect.left_bottom() - vec2(0.0, 18.0), vec2(150.0, 18.0)), |ui: &mut Ui| {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.hyperlink_to(RichText::new("Plano: the-hideout").size(12.5).color(MUTED), PLANS_URL)).inner
        });
        busy.push(credit.rect);
        credit.on_hover_text("De tarkov-dev-svg-maps, por Shebuka y colaboradores. Licencia CC BY-NC-SA 4.0. Colores cambiados.");
        let pointer = r.hover_pos();
        for e in &map.exits {
            let c = to((e.x, e.z));
            if !rect.contains(c) {
                continue;
            }
            let tip = vec![c + vec2(0.0, -6.0), c + vec2(6.0, 5.0), c + vec2(-6.0, 5.0)];
            p.add(Shape::convex_polygon(tip, ICE, Stroke::new(1.5, DEEP)));
            let g = p.layout_no_wrap(e.name.en.clone(), medium(13.0), ICE);
            let s = g.size();
            let spots = [vec2(10.0, -s.y / 2.0), vec2(-10.0 - s.x, -s.y / 2.0), vec2(-s.x / 2.0, 8.0), vec2(-s.x / 2.0, -9.0 - s.y)];
            let free = spots.iter().map(|d| Rect::from_min_size(c + *d, s))
                .find(|b| rect.shrink(2.0).contains_rect(*b) && !busy.iter().any(|o| o.intersects(*b)));
            if let Some(b) = free {
                for d in [vec2(1.0, 1.0), vec2(-1.0, 1.0), vec2(1.0, -1.0), vec2(-1.0, -1.0)] {
                    p.galley_with_override_text_color(b.min + d, g.clone(), DEEP);
                }
                p.galley(b.min, g, ICE);
                busy.push(b);
            } else if pointer.is_some_and(|m| m.distance(c) < 12.0) {
                r.clone().on_hover_text(format!("Extracción: {}", &e.name.en));
            }
            busy.push(Rect::from_center_size(c, Vec2::splat(14.0)));
        }

        let hot = pointer.and_then(|m| pins.iter().rev().find(|(_, c)| c.distance(m) < radius + 2.0)).map(|p| p.0);
        for (n, c) in &pins {
            badge(&p, *c, n + 1, now.stops[*n].ready, if hot.or(self.hover) == Some(*n) { radius + 3.0 } else { radius });
        }
        if let Some(n) = hot {
            let s = &now.stops[n];
            let t = &cx.cat.tasks[s.task];
            ui.set_cursor_icon(CursorIcon::PointingHand);
            if r.clicked() {
                cx.out.push(Action::Open(s.task));
            }
            r.on_hover_ui_at_pointer(|ui| {
                ui.set_max_width(320.0);
                ui.label(head(&t.name.en, 17.0));
                for k in &s.goals {
                    ui.label(t.objectives[*k].text.get(cx.p.lang));
                }
                if !s.ready {
                    ui.label(RichText::new("Te falta algo de lo que hay que llevar").color(AMBER));
                }
            });
        }
        hot
    }

    /// Misiones del mapa. Devuelve la que está bajo el ratón.
    fn cards(&mut self, ui: &mut Ui, cx: &mut Ctx, map: &MapInfo, now: &Raid) -> Option<usize> {
        let mut over = None;
        ScrollArea::vertical().id_salt(("fichas", &map.name)).auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            hand_in(ui, cx);
            if now.stops.is_empty() {
                ui.label(RichText::new(format!("No te queda nada por hacer en {}.", map.name)).size(16.5));
                ui.add_space(8.0);
            }
            for (list, numbered) in [(&now.stops, true), (&now.anywhere, false)] {
                if !numbered && !list.is_empty() {
                    ui.add_space(14.0);
                    ui.label(head("En cualquier mapa", 19.0));
                    ui.add_space(4.0);
                }
                for (n, s) in list.iter().enumerate() {
                    let c = Card::new(ui, cx, s, ui.available_width());
                    let (rect, _) = ui.allocate_exact_size(c.size, Sense::hover());
                    if ui.is_rect_visible(rect) {
                        let lit = numbered && self.hover == Some(n);
                        if c.show(ui, cx, rect, numbered.then_some(n + 1), &map.name, lit) && numbered {
                            over = Some(n);
                        }
                    }
                }
            }
            ui.add_space(14.0);
        });
        over
    }
}

/// Los mapas, con cuántas misiones tienes en cada uno.
fn maps(ui: &mut Ui, cx: &mut Ctx, all: &[(&MapInfo, Raid)], at: usize) {
    ui.spacing_mut().item_spacing.y = 1.0;
    for (i, (m, r)) in all.iter().enumerate() {
        let (on, n) = (i == at, r.stops.len());
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
        r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, &m.name));
        if on || r.hovered() {
            ui.painter().rect_filled(rect, 5.0, if on { HOVER } else { PANEL });
        }
        focus(ui, rect, &r, 5.0);
        let color = if on { TEXT } else if n > 0 { MUTED } else { EDGE };
        let font = if on { medium(15.5) } else { FontId::proportional(15.5) };
        ui.painter().text(rect.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, &m.name, font.clone(), color);
        if n > 0 {
            ui.painter().text(rect.right_center() - vec2(10.0, 0.0), Align2::RIGHT_CENTER, n.to_string(), font, color);
        }
        if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            cx.out.push(Action::Map(m.name.clone()));
        }
    }
}

/// La franja con lo que hay que llevar.
fn kit(ui: &mut Ui, cx: &mut Ctx, now: &Raid) {
    ui.spacing_mut().item_spacing.y = 8.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 26.0;
        ui.label(head("Qué llevar", 19.0));
        ui.add_space(6.0);
        let (text, color) = match (now.kit.len(), now.missing()) {
            (0, _) if now.stops.is_empty() => ("Aquí no tienes misiones pendientes.".into(), MUTED),
            (0, _) => ("Tus misiones aquí no piden llevar nada.".into(), MUTED),
            (_, 0) => ("Lo tienes todo".into(), GREEN),
            (n, 1) => (format!("Falta 1 de {n}"), AMBER),
            (n, k) => (format!("Faltan {k} de {n}"), AMBER),
        };
        ui.label(RichText::new(text).font(medium(15.5)).color(color));
    });
    if now.kit.is_empty() {
        return;
    }
    let (n, gap) = (now.kit.len() as f32, 24.0);
    let w = ((ui.available_width() + gap) / n - gap).clamp(132.0, 230.0);
    ScrollArea::horizontal().auto_shrink(false).show(ui, |ui| {
        let (area, _) = ui.allocate_exact_size(vec2(n * (w + gap) - gap, SLOT_H), Sense::hover());
        for (i, k) in now.kit.iter().enumerate() {
            let rect = Rect::from_min_size(area.min + vec2(i as f32 * (w + gap), 0.0), vec2(w, SLOT_H));
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let names: Vec<&str> = k.items.iter().map(|i| cx.cat.item_name(i)).collect();
            let name = if names.len() <= 2 { names.join(" o ") } else { format!("{} u otro de {}", names[0], names.len()) };
            let icon = cx.cat.items.get(&k.items[0]).map_or("", |i| &i.icon);
            let change = slot(ui, cx.imgs, rect, Slot { icon, name: &name, have: k.have, need: k.need, fir: k.fir });
            if change != 0 {
                // Al quitar una llave con varias opciones, se quita de la que haya.
                let key = k.items.iter().find(|i| change < 0 && k.items.len() > 1 && cx.p.stock.get(*i).is_some_and(|s| s.fir + s.other > 0));
                let key = key.unwrap_or(&k.key);
                let s = cx.p.stock.get(key).copied().unwrap_or_default();
                cx.out.push(Action::Stock(key.clone(), restock(s, k.fir, change)));
            }
        }
    });
}

/// Las extracciones, cuando no hay plano en el que señalarlas.
fn exits(ui: &mut Ui, map: &MapInfo) {
    if map.exits.is_empty() {
        return;
    }
    title(ui, "Extracciones");
    ScrollArea::vertical().id_salt("extracciones").auto_shrink(false).show(ui, |ui| {
        for e in &map.exits {
            ui.label(&e.name.en);
        }
    });
}

/// Número de una misión: relleno si está lista, solo el borde si falta algo.
fn badge(p: &Painter, c: Pos2, n: usize, ready: bool, r: f32) {
    let rect = Rect::from_center_size(c, Vec2::splat(r * 2.0));
    let (fill, line, ink) = if ready { (ACCENT, DEEP, INK) } else { (DEEP, AMBER, AMBER) };
    p.rect(rect, 4.0, fill, Stroke::new(1.8, line), StrokeKind::Inside);
    p.text(c, Align2::CENTER_CENTER, n.to_string(), bold(if n > 9 { r * 1.1 } else { r * 1.25 }), ink);
}

/// Separa los puntos que quedarían unos encima de otros.
fn spread(pins: &mut [(usize, Pos2)], gap: f32) {
    for _ in 0..12 {
        let mut moved = false;
        for i in 0..pins.len() {
            for j in i + 1..pins.len() {
                let d = pins[j].1 - pins[i].1;
                let len = d.length();
                if len < gap {
                    let dir = if len < 0.5 { Vec2::angled((i * 7 + j) as f32) } else { d / len };
                    let push = dir * ((gap - len) / 2.0 + 0.1);
                    pins[i].1 -= push;
                    pins[j].1 += push;
                    moved = true;
                }
            }
        }
        if !moved {
            return;
        }
    }
}

struct Card {
    task: usize,
    goals: Vec<(usize, Arc<Galley>)>,
    title: Arc<Galley>,
    ready: bool,
    size: Vec2,
}

const PAD: f32 = 11.0;
/// Columnas del número y de la casilla.
const NUM: f32 = 38.0;
const BOX: f32 = 34.0;
const TOP: f32 = 26.0;

impl Card {
    fn new(ui: &Ui, cx: &Ctx, s: &Stop, w: f32) -> Self {
        let t = &cx.cat.tasks[s.task];
        let title = para(ui, &t.name.en, serif(17.0), TEXT, w - NUM - BOX - 6.0, 2);
        let many = s.goals.len() > 1;
        let goals: Vec<_> = s.goals.iter().map(|k| {
            let o = &t.objectives[*k];
            (*k, para(ui, o.text.get(cx.p.lang), FontId::proportional(14.5), MUTED, w - NUM - 14.0 - if many { 28.0 } else { 0.0 }, 3))
        }).collect();
        let body: f32 = goals.iter().map(|(k, g)| g.size().y.max(if many { 22.0 } else { 0.0 }) + 7.0 + if t.objectives[*k].count > 1 { 34.0 } else { 0.0 }).sum();
        let h = PAD * 2.0 + title.size().y.max(TOP) + 5.0 + body - 7.0;
        Self { task: s.task, goals, title, ready: s.ready, size: vec2(w, h) }
    }

    /// `true` si el ratón está encima.
    fn show(self, ui: &mut Ui, cx: &mut Ctx, rect: Rect, n: Option<usize>, map: &str, lit: bool) -> bool {
        let t = &cx.cat.tasks[self.task];
        let name = &t.name.en;
        let cut = self.title.elided;
        let base = ui.scope_id().with(("ficha", &t.id, n.is_some()));
        let r = ui.interact(rect, base, Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        let over = ui.rect_contains_pointer(rect);
        if lit || over {
            ui.painter().rect_filled(rect, 5.0, PANEL);
        } else {
            rule(ui, rect);
        }
        focus(ui, rect, &r, 5.0);

        let inner = rect.shrink2(vec2(6.0, PAD));
        let head_h = self.title.size().y.max(TOP);
        let c = pos2(inner.left() + 13.0, inner.top() + TOP / 2.0);
        match n {
            Some(n) => badge(ui.painter(), c, n, self.ready, 13.0),
            None => paint(ui, cx.imgs, cx.cat.trader(&t.trader).map_or("", |t| &t.image), Rect::from_center_size(c, Vec2::splat(26.0)), Color32::WHITE),
        }
        ui.painter().galley(pos2(inner.left() + NUM, inner.top() + (head_h - self.title.size().y) / 2.0), self.title, TEXT);
        let all: Vec<usize> = self.goals.iter().map(|g| g.0).collect();
        if check(ui, pos2(inner.right() - 11.0, c.y), 22.0, false, base.with("todo"), "Hecho").on_hover_text("Hecho en esta raid").clicked() {
            cx.out.push(Action::Here { task: self.task, goals: all, map: map.to_owned() });
        }

        let many = self.goals.len() > 1;
        let mut y = inner.top() + head_h + 5.0;
        for (k, g) in self.goals {
            let o = &t.objectives[k];
            let h = g.size().y.max(if many { 22.0 } else { 0.0 });
            let mut x = inner.left() + NUM;
            if many {
                if check(ui, pos2(x + 9.0, y + 10.0), 18.0, false, base.with(k), "Objetivo hecho").clicked() {
                    cx.out.push(Action::Here { task: self.task, goals: vec![k], map: map.to_owned() });
                }
                x += 28.0;
            }
            if g.elided {
                ui.interact(Rect::from_min_size(pos2(x, y), g.size()), base.with((k, "texto")), Sense::hover()).on_hover_text(o.text.get(cx.p.lang));
            }
            ui.painter().galley(pos2(x, y), g, MUTED);
            y += h;
            if o.count > 1 {
                let line = Rect::from_min_size(pos2(x, y + 5.0), vec2(inner.right() - x, 28.0));
                if let Some(v) = tally(ui, line, cx.p.objective(o), o.count, base.with((k, "cuenta"))) {
                    cx.out.push(Action::Objective(self.task, k, v));
                }
                y += 34.0;
            }
            y += 7.0;
        }
        let r = if cut { r.on_hover_text(name) } else { r };
        if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            cx.out.push(Action::Open(self.task));
        }
        over
    }
}

/// Avance de un objetivo con varias unidades: un tramo por unidad y botones.
fn tally(ui: &mut Ui, rect: Rect, have: u32, need: u32, id: Id) -> Option<u32> {
    let mut out = None;
    for (at, text, on, v) in [
        (rect.left() + 12.0, "−", have > 0, have.saturating_sub(1)),
        (rect.right() - 12.0, "+", have < need, have + 1),
    ] {
        if sign(ui, pos2(at, rect.center().y), text, on, id.with(text), PANEL).clicked() {
            out = Some(v);
        }
    }
    let label = ui.painter().text(rect.center() - vec2(0.0, 3.0), Align2::CENTER_CENTER, format!("{have} de {need}"), medium(14.0), TEXT);
    let (a, b, y) = (rect.left() + 34.0, rect.right() - 34.0, label.bottom());
    if need <= 12 && b - a > 60.0 {
        let step = (b - a) / need as f32;
        for i in 0..need {
            let bit = Rect::from_min_size(pos2(a + step * i as f32 + 1.0, y), vec2(step - 2.0, 3.0));
            ui.painter().rect_filled(bit, 1.5, if i < have { GREEN } else { LINE });
        }
    } else {
        let track = Rect::from_min_max(pos2(a, y), pos2(b, y + 3.0));
        ui.painter().rect_filled(track, 1.5, LINE);
        ui.painter().rect_filled(track.with_max_x(a + (b - a) * have as f32 / need as f32), 1.5, GREEN);
    }
    out
}

/// Lo que se puede cerrar hablando con un comerciante, antes de salir.
fn hand_in(ui: &mut Ui, cx: &mut Ctx) {
    let list = raid::to_hand_in(cx.cat, cx.p, cx.d);
    if list.is_empty() {
        return;
    }
    ui.label(head("Para entregar", 19.0));
    ui.add_space(4.0);
    for i in list {
        let t = &cx.cat.tasks[i];
        let name = &t.name.en;
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Entregar {name}")));
        row_fill(ui, rect, &r, false);
        let text = para(ui, name, medium(15.5), TEXT, rect.width() - 50.0, 1);
        ui.painter().galley(rect.min + vec2(6.0, 5.0), text, TEXT);
        ui.painter().text(rect.min + vec2(6.0, 26.0), Align2::LEFT_TOP, cx.cat.trader_name(&t.trader), FontId::proportional(14.0), GREEN);
        let done = check(ui, pos2(rect.right() - 17.0, rect.center().y), 22.0, false, ui.scope_id().with(("entregar", &t.id)), "Entregada");
        if done.on_hover_text("Marcar como entregada y completar la misión").clicked() {
            cx.out.push(Action::Toggle(i));
        } else if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            cx.out.push(Action::Open(i));
        }
    }
    ui.add_space(16.0);
    ui.label(head("Qué hacer", 19.0));
    ui.add_space(4.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_pins_are_separated() {
        let mut pins = vec![(0, pos2(100.0, 100.0)), (1, pos2(100.0, 100.0)), (2, pos2(108.0, 100.0)), (3, pos2(300.0, 50.0))];
        spread(&mut pins, 29.0);
        assert_eq!(pins[3].1, pos2(300.0, 50.0));
        for i in 0..3 {
            for j in i + 1..3 {
                assert!(pins[i].1.distance(pins[j].1) > 26.0, "{pins:?}");
            }
        }
    }
}
