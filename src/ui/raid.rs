//! Próxima raid: el plano, qué hacer allí y lo que hay que llevar.
use super::{Action, Ctx, theme::*};
use crate::{buildings::{self, Building}, model::*, raid::{self, Raid, Stop}};
use eframe::egui::*;
use std::sync::Arc;

pub struct State {
    hover: Option<usize>,
    zoom: f32,
    pan: Vec2,
    shown: String,
    /// Planta que se ve; 0 es la principal.
    floor: usize,
    /// Hacia dónde se mueve la vista con los botones.
    goal: Option<(f32, Vec2)>,
    /// Cuándo se ha abierto el mapa, con qué dibujo y cuándo han salido las marcas.
    opened: f64,
    drawn: (String, f64),
    marks: Option<f64>,
    /// El edificio que se está viendo por dentro.
    inside: Option<Inside>,
}

struct Inside {
    /// Cuál es, en la lista de su mapa.
    at: usize,
    since: f64,
    /// Zoom con el que se ve entero.
    zoom: f32,
    /// Zoom, posición y planta que tenía el mapa antes de entrar.
    back: (f32, Vec2, usize),
}

impl Default for State {
    fn default() -> Self {
        Self { hover: None, zoom: 1.0, pan: Vec2::ZERO, shown: String::new(), floor: 0, goal: None, opened: 0.0, drawn: (String::new(), 0.0), marks: None, inside: None }
    }
}

pub const PLANS_URL: &str = "https://github.com/the-hideout/tarkov-dev-svg-maps";
/// Ancho de la lista de mapas.
const NAV: f32 = 172.0;
/// Zoom máximo del mapa.
const NEAR: f32 = 8.0;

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
            *self = Self { shown: map.name.clone(), opened: clock(ui.ctx()), ..Default::default() };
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
            facts.push(match map.players.split_once('-') {
                Some((a, b)) if a != b => format!("{a} a {b} jugadores"),
                Some((n, _)) => format!("{n} jugadores"),
                None => format!("{} jugadores", map.players),
            });
        }
        let p = ui.painter().clone();
        let full = p.layout_no_wrap(map.name.clone(), display(62.0), TEXT).size().x;
        let name = p.layout_no_wrap(map.name.clone(), display((62.0 * area.width() / full).min(62.0).floor()), TEXT);
        let facts = p.layout_no_wrap(facts.join(", "), FontId::proportional(16.0), MUTED);
        let end = area.left() + name.size().x.max(facts.size().x).max(NAV) + 24.0;
        let below = area.top() + 104.0;
        // Los botones de las plantas van entre la lista de mapas y el plano.
        let column = map.plan.as_ref().filter(|p| !p.floors.is_empty()).map_or(0.0, |plan| {
            let names = (0..=plan.floors.len()).map(|f| p.layout_no_wrap(plan.floor(f).name.clone(), medium(14.0), TEXT).size().x);
            names.fold(0.0, f32::max) + 46.0
        });
        let nav_end = area.left() + NAV + 24.0 + if column > 0.0 { column + 8.0 } else { 0.0 };
        let end = end.max(nav_end);

        // El plano va al lado del nombre o debajo, donde quepa más grande.
        let low = Rect::from_min_max(pos2(nav_end, below), area.max);
        let mut spot = low;
        if let Some(plan) = &map.plan {
            let beside = Rect::from_min_max(pos2(end, area.top()), area.max);
            let view = extent(plan, map);
            let ratio = plan.ratio() * view.width() / view.height();
            let wide = |r: Rect| r.width().min((r.height() - BAR) * ratio);
            if wide(beside) > wide(low) {
                spot = beside;
            }
        }
        let hot = match &map.plan {
            Some(plan) => {
                let stairs = Rect::from_min_max(pos2(area.left() + NAV + 18.0, below), pos2(area.left() + NAV + 18.0 + column, area.bottom()));
                self.canvas(ui, cx, plan, map, now, spot, stairs)
            }
            None => {
                let mut c = ui.new_child(UiBuilder::new().max_rect(low).id_salt("sin plano"));
                c.label(muted("No hay un plano dibujado de este mapa."));
                exits(&mut c, cx, map);
                None
            }
        };
        let t = ease(since(ui.ctx(), self.opened, 0.3));
        let mut title = p.clone();
        title.multiply_opacity(t);
        title.galley(area.min - vec2(2.0 + 16.0 * (1.0 - t), 14.0), name, TEXT);
        title.galley(area.min + vec2(-16.0 * (1.0 - t), 64.0), facts, MUTED);

        let nav = Rect::from_min_max(pos2(area.left() - 10.0, below), pos2(area.left() + NAV, area.bottom()));
        let mut c = ui.new_child(UiBuilder::new().max_rect(nav).id_salt("mapas"));
        ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| maps(ui, cx, all, at));
        hot
    }

    /// Dibuja el plano. Devuelve la ficha cuyo punto está bajo el ratón.
    #[expect(clippy::too_many_arguments, reason = "solo la usa `stage`")]
    fn canvas(&mut self, ui: &mut Ui, cx: &mut Ctx, plan: &Plan, map: &MapInfo, now: &Raid, rect: Rect, stairs: Rect) -> Option<usize> {
        let (bar, rect) = rect.split_top_bottom_at_y(rect.top() + BAR);
        let r = ui.interact(rect, ui.scope_id().with("plano"), Sense::click_and_drag());
        // El dibujo, con margen para las salidas que quedan fuera de él.
        let view = extent(plan, map);
        let ratio = plan.ratio() * view.width() / view.height();
        let fit = vec2(rect.width(), rect.width() / ratio);
        let fit = if fit.y > rect.height() { vec2(rect.height() * ratio, rect.height()) } else { fit };
        let ctx = ui.ctx().clone();
        let known = buildings::of(&map.name);
        if self.inside.is_some() && !Popup::is_any_open(&ctx) && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.leave();
        }
        if r.double_clicked() {
            match &self.inside {
                // El segundo clic de quien entra con un doble clic no lo saca.
                Some(i) if clock(&ctx) - i.since < 0.6 => {}
                Some(_) => self.leave(),
                None => self.goal = Some((1.0, Vec2::ZERO)),
            }
        }
        let far = self.inside.as_ref().map_or(NEAR, |i| i.zoom * 3.0);
        if let Some(m) = ui.input(|i| i.pointer.hover_pos()).filter(|m| r.contains_pointer() && rect.contains(*m)) {
            let k = ui.input(|i| (i.smooth_scroll_delta().y * 0.0025).exp() * i.zoom_delta());
            if k != 1.0 {
                let (z, from) = ((self.zoom * k).clamp(1.0, far), m - rect.center());
                self.pan = from - (from - self.pan) * (z / self.zoom);
                (self.zoom, self.goal) = (z, None);
                self.leave_if_far(k, z);
            }
        }
        // Por dentro se puede arrastrar más: un edificio del borde también se ve centrado.
        let slack = |zoom: f32, inside: bool| (fit * zoom - rect.size()).max(Vec2::ZERO) / 2.0 + if inside { rect.size() / 2.0 } else { Vec2::ZERO };
        let frame = |b: &Building| {
            let [(a, b), (c, d)] = [plan.place(b.area[0], b.area[1]), plan.place(b.area[2], b.area[3])];
            Rect::from_two_pos(pos2(a, b), pos2(c, d))
        };
        let work = |b: &Building| now.stops.iter().filter(|s| s.spots.iter().any(|s| b.holds(s.0, s.1))).count();
        let mut enter = None;
        match self.toolbar(ui, cx, known, &work, bar) {
            Some(Tool::Zoom(k)) => {
                let (zoom, pan) = self.goal.unwrap_or((self.zoom, self.pan));
                let z = (zoom * k).clamp(1.0, far);
                let edge = slack(z, self.inside.is_some());
                self.goal = Some((z, (pan * (z / zoom)).clamp(-edge, edge)));
                self.leave_if_far(k, z);
            }
            Some(Tool::Enter(i)) => enter = Some(i),
            Some(Tool::Leave) => self.leave(),
            None => {}
        }
        if r.dragged() {
            self.goal = None;
        }
        self.pan += r.drag_delta();
        if let Some(g) = self.goal && chase(&ctx, &mut self.zoom, &mut self.pan, g) {
            self.goal = None;
        }
        // Al salir, el tope de siempre no cuenta hasta que la vista llega.
        let slack = slack(self.zoom, self.inside.is_some() || self.goal.is_some());
        self.pan = self.pan.clamp(-slack, slack);
        let sheet = Rect::from_center_size(rect.center() + self.pan, fit * self.zoom);
        let at = |uv: Pos2| sheet.min + sheet.size() * ((uv - view.min) / view.size());
        let to = |x: f32, z: f32| {
            let (u, v) = plan.place(x, z);
            at(pos2(u, v))
        };
        let p = ui.painter_at(rect);
        let open = self.inside.as_ref().and_then(|i| known.get(i.at));
        // Las plantas del edificio se cargan todas juntas: así se pasa de una a otra al momento.
        let levels: Vec<usize> = plan.stack().into_iter().filter(|f| *f == 0 || open.is_none_or(|b| b.floors.contains(&plan.floor(*f).rank))).collect();
        let rooms: Vec<(usize, Patch)> = open.iter().flat_map(|b| levels.iter().filter_map(|f| Some((*f, plan.close_up(*f, &b.area)?)))).collect();
        // Con un edificio abierto, el mapa de alrededor se queda como estaba.
        let whole = self.inside.as_ref().map_or(self.floor, |i| i.back.2);
        let (image, over) = (plan.image(whole), plan.overlay(whole));
        let mut used = vec![plan.key.clone(), image.clone()];
        used.extend(over.iter().chain(rooms.iter().map(|r| &r.1)).map(|p| p.key.clone()));
        cx.imgs.keep_plans(&used);
        let patch = |p: &Patch| Rect::from_min_max(at(pos2(p.min.0, p.min.1)), at(pos2(p.max.0, p.max.1)));
        let whole_uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        match cx.imgs.get(&image) {
            Ok(Some(t)) => {
                let name = over.as_ref().map_or(&image, |o| &o.key);
                if self.drawn.0 != *name {
                    self.drawn = (name.clone(), clock(&ctx));
                }
                self.marks.get_or_insert(clock(&ctx) + 0.12);
                let come = ease(since(&ctx, self.drawn.1, 0.4));
                let sheet = Rect::from_min_max(at(whole_uv.min), at(whole_uv.max)).scale_from_center(0.96 + 0.04 * come);
                // Una planta sin dibujo va encima del mapa apagado.
                p.image(t.id(), sheet, whole_uv, Color32::WHITE.gamma_multiply(come * if over.is_some() { 0.4 } else { 1.0 }));
                if let Some(o) = &over {
                    match cx.imgs.get(&o.key) {
                        Ok(Some(t)) => { p.image(t.id(), patch(o), whole_uv, Color32::WHITE.gamma_multiply(come)); }
                        Ok(None) => { p.text(rect.center(), Align2::CENTER_CENTER, "Descargando la planta", medium(16.0), TEXT); }
                        Err(()) => { p.text(rect.center(), Align2::CENTER_CENTER, "No se ha podido descargar esta planta. Pulsa Actualizar.", medium(16.0), TEXT); }
                    }
                }
            }
            Ok(None) => {
                p.text(rect.center(), Align2::CENTER_CENTER, "Dibujando el plano", medium(16.0), MUTED);
            }
            Err(()) => {
                self.marks.get_or_insert(clock(&ctx));
                p.text(rect.center(), Align2::CENTER_CENTER, "No se ha podido dibujar el plano. Pulsa Actualizar.", medium(16.0), MUTED);
            }
        }

        // El edificio abierto: lo de alrededor se apaga y dentro se ve la planta elegida.
        let dim = flip(&ctx, r.id.with("dentro"), open.is_some(), 0.25);
        if dim > 0.0 {
            p.rect_filled(rect, 0.0, DEEP.gamma_multiply(0.72 * dim));
        }
        let hall = open.map(|b| { let f = frame(b); Rect::from_min_max(at(f.min), at(f.max)) });
        if let Some(hall) = hall {
            let q = p.with_clip_rect(rect.intersect(hall));
            q.rect_filled(hall, 0.0, PANEL.gamma_multiply(dim));
            let mut paint = |floor: usize, k: f32| match rooms.iter().find(|r| r.0 == floor).map(|(_, p)| (cx.imgs.get(&p.key), patch(p))) {
                Some((Ok(Some(t)), at)) => { q.image(t.id(), at, whole_uv, Color32::WHITE.gamma_multiply(k * dim)); None }
                Some((Ok(None), _)) => Some("Descargando la planta"),
                _ => Some("No se ha podido descargar esta planta. Pulsa Actualizar."),
            };
            if self.floor > 0 {
                paint(0, 0.22);
            }
            if let Some(text) = paint(self.floor, 1.0) {
                p.text(hall.intersect(rect).center(), Align2::CENTER_CENTER, text, medium(16.0), TEXT);
            }
            p.rect_stroke(hall, 0.0, Stroke::new(2.0, ACCENT.gamma_multiply(dim)), StrokeKind::Outside);
        }
        // Qué se ve de una marca: con una planta elegida, lo de las demás se aparta.
        let picked = open.is_some() || self.floor > 0;
        let (floor, here) = (self.floor, |x: f32, z: f32| open.is_none_or(|b| b.holds(x, z)));
        let same = |x: f32, z: f32, y: Option<f32>| !picked || plan.level(x, z, y).is_none_or(|l| l == floor);
        let story = |x: f32, z: f32, y: Option<f32>| plan.level(x, z, y).filter(|l| *l > 0 || open.is_some()).map(|l| plan.floor(l).name.as_str());

        // Las marcas saltan una tras otra cuando ya se ve el plano.
        let on = if self.marks.is_some() { cx.p.map_layers } else { MapLayers::NONE };
        let start = self.marks.unwrap_or_default();
        let jump = |i: usize| pop(since(&ctx, start + i.min(24) as f64 * 0.02, 0.3)).max(0.0);
        let radius = 12.0;
        let mut pins: Vec<(usize, Pos2)> = Vec::new();
        // De cada marca, si es de la planta que se ve y cómo se llama la suya.
        let mut level: Vec<(bool, Option<&str>)> = Vec::new();
        for (n, s) in now.stops.iter().enumerate().filter(|_| on.goals) {
            for mine in [true, false] {
                for (x, z, y) in s.spots.iter().copied().filter(|(x, z, y)| here(*x, *z) && same(*x, *z, *y) == mine) {
                    let at = to(x, z);
                    if !pins.iter().any(|(m, q)| *m == n && q.distance(at) < radius * 2.2) {
                        pins.push((n, at));
                        level.push((mine, story(x, z, y)));
                    }
                }
            }
        }
        spread(&mut pins, radius * 2.0 + 3.0);
        let count = |f: usize| now.stops.iter().filter(|s| on.goals && s.spots.iter().any(|(x, z, y)| here(*x, *z) && plan.level(*x, *z, *y) == Some(f))).count();
        self.column(ui, plan, &levels, &count, stairs);

        let mut busy: Vec<Rect> = pins.iter().map(|(_, c)| Rect::from_center_size(*c, Vec2::splat(radius * 2.0))).collect();
        let photo = rooms.iter().find(|r| r.0 == self.floor).map(|r| &r.1).or(over.as_ref()).is_some_and(|p| p.key.starts_with(INSIDE));
        let credit = ui.put(Rect::from_min_size(rect.left_bottom() - vec2(0.0, 18.0), vec2(150.0, 18.0)), |ui: &mut Ui| {
            let (text, url) = if plan.key.starts_with(TILES) { ("Plano: tarkov.dev", "https://tarkov.dev") } else { ("Plano: the-hideout", PLANS_URL) };
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.hyperlink_to(RichText::new(text).size(12.5).color(MUTED), url)).inner
        });
        busy.push(credit.rect);
        if photo {
            // El dibujo sigue debajo: se nombran los dos.
            let r = ui.put(Rect::from_min_size(credit.rect.right_top() + vec2(14.0, 0.0), vec2(150.0, 18.0)), |ui: &mut Ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.hyperlink_to(RichText::new("Interior: tarkov.dev").size(12.5).color(MUTED), "https://tarkov.dev")).inner
            });
            busy.push(r.rect);
        }
        if !plan.key.starts_with(TILES) {
            credit.on_hover_text("De tarkov-dev-svg-maps, por Shebuka y colaboradores. Licencia CC BY-NC-SA 4.0. Colores cambiados.");
        }

        // Las marcas van debajo de los objetivos. Primero se colocan todas y luego los
        // nombres, por orden de importancia, donde quede un hueco.
        let mut tips: Vec<(Pos2, Tip)> = Vec::new();
        let mut names: Vec<(Pos2, &str, Color32)> = Vec::new();
        // Los edificios que se pueden abrir, con su contorno.
        let mut doors: Vec<(usize, Rect)> = Vec::new();
        if on.buildings && open.is_none() {
            for (i, b) in known.iter().enumerate() {
                let f = frame(b);
                let f = Rect::from_min_max(at(f.min), at(f.max));
                doors.push((i, Rect::from_center_size(f.center(), f.size().max(Vec2::splat(16.0)))));
            }
        }
        let wanted: Vec<&str> = now.kit.iter().flat_map(|k| &k.items).map(String::as_str).collect();
        for e in map.exits.iter().filter(|e| ((on.pmc && e.pmc) || (on.scav && e.scav)) && here(e.x, e.z)) {
            let c = to(e.x, e.z);
            let color = if e.pmc { ICE } else { MUTED };
            names.push((c, &e.name.en, color));
            tips.push((c, Tip { sign: Sign::Exit { scav: !e.pmc, open: e.needs.is_empty() }, title: &e.name.en, about: side(e).into(), needs: &e.needs, item: e.item.as_deref(), floor: story(e.x, e.z, e.y) }));
        }
        for q in map.places.iter().filter(|q| here(q.x, q.z) && same(q.x, q.z, q.y)) {
            let (show, sign, about) = match q.kind {
                Kind::Transit => (on.transits, Sign::Transit, "Paso a otro mapa".to_owned()),
                Kind::Lock => {
                    let mine = wanted.contains(&q.name.as_str());
                    (on.locks || open.is_some() || (on.goals && mine), Sign::Lock, if mine { "La pide una de tus misiones" } else { "Cerradura" }.to_owned())
                }
                Kind::Switch => (on.switches, Sign::Switch, "Palanca o botón".to_owned()),
                Kind::Boss => (on.bosses, Sign::Boss, format!("Aparece aquí en el {} % de las raids", (q.size * 100.0).round().max(1.0))),
                Kind::Name => (false, Sign::Lock, String::new()),
            };
            if !show {
                continue;
            }
            let c = to(q.x, q.z);
            let title = if q.kind == Kind::Lock { cx.cat.item_name(&q.name) } else { &q.name };
            match q.kind {
                Kind::Transit => names.push((c, title, BLUE)),
                Kind::Boss => names.push((c, title, RED)),
                // Por dentro hay sitio para decir qué abre cada una.
                Kind::Lock if open.is_some() => names.push((c, short(title), TEXT)),
                _ => {}
            }
            tips.push((c, Tip { sign, title, about, needs: &q.needs, item: if q.kind == Kind::Lock { None } else { q.item.as_deref() }, floor: story(q.x, q.z, q.y) }));
        }
        tips.retain(|(c, _)| rect.contains(*c));
        // Las salidas van las primeras de la lista: al revés quedan encima de lo demás.
        for (i, (c, t)) in tips.iter().enumerate().rev() {
            t.sign.draw(&p, *c, jump(i));
            busy.push(Rect::from_center_size(*c, Vec2::splat(15.0)));
        }
        let mut ink = p.clone();
        ink.multiply_opacity(ease(since(&ctx, start + 0.25, 0.35)));
        for (c, name, color) in names {
            let s = p.layout_no_wrap(name.to_owned(), medium(13.0), color).size();
            let around = [vec2(11.0, -s.y / 2.0), vec2(-11.0 - s.x, -s.y / 2.0), vec2(-s.x / 2.0, 8.0), vec2(-s.x / 2.0, -9.0 - s.y)];
            if rect.contains(c) {
                write(&ink, rect, &mut busy, c, &around, name, medium(13.0), color);
            }
        }
        let pointer = r.hover_pos();
        doors.retain(|(_, f)| rect.intersects(*f));
        let aim = pointer.and_then(|m| doors.iter().filter(|(_, f)| f.contains(m)).min_by(|a, b| a.1.area().total_cmp(&b.1.area()))).map(|d| d.0);
        for (i, f) in &doors {
            let k = flip(&ctx, r.id.with(("edificio", i)), aim == Some(*i), 0.12);
            ink.rect(*f, 2.0, ACCENT.gamma_multiply(0.22 * k), Stroke::new(1.2 + 0.8 * k, TEXT.gamma_multiply(0.45 + 0.55 * k)), StrokeKind::Outside);
            let (name, font) = (known[*i].name, medium(13.5));
            let s = p.layout_no_wrap(name.to_owned(), font.clone(), TEXT).size();
            let c = f.intersect(rect).center();
            write(&ink, rect, &mut busy, c, &[-s / 2.0, vec2(-s.x / 2.0, f.height() / 2.0 + 3.0), vec2(-s.x / 2.0, -f.height() / 2.0 - s.y - 3.0)], name, font, TEXT);
        }
        if on.names {
            // Lo que hay dentro de un edificio se lee al abrirlo.
            let shut = |q: &Place| open.is_none() && on.buildings && known.iter().any(|b| b.holds(q.x, q.z));
            let mut zones: Vec<&Place> = map.places.iter().filter(|q| q.kind == Kind::Name && here(q.x, q.z) && same(q.x, q.z, q.y) && !shut(q) && open.is_none_or(|b| b.name != q.name)).collect();
            zones.sort_by(|a, b| b.size.total_cmp(&a.size));
            for q in zones {
                let font = FontId::proportional((q.size * 0.14).clamp(11.5, 15.0));
                let s = p.layout_no_wrap(q.name.clone(), font.clone(), TEXT).size();
                write(&ink, rect, &mut busy, to(q.x, q.z), &[-s / 2.0], &q.name, font, TEXT.gamma_multiply(0.82));
            }
        }

        let hot = pointer.and_then(|m| pins.iter().rev().find(|(_, c)| c.distance(m) < radius + 2.0)).map(|p| p.0);
        let floor_of = pointer.and_then(|m| pins.iter().rposition(|(_, c)| c.distance(m) < radius + 2.0)).and_then(|i| level[i].1);
        let mut faint = p.clone();
        faint.multiply_opacity(0.4);
        for (i, (n, c)) in pins.iter().enumerate() {
            let p = if level[i].0 { &p } else { &faint };
            let near = flip(&ctx, r.id.with(("marca", n)), hot.or(self.hover) == Some(*n), 0.12);
            badge(p, *c, n + 1, now.stops[*n].ready, (radius + 4.0 * near) * jump(i));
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
                if let Some(f) = floor_of {
                    ui.label(RichText::new(f).color(BLUE));
                }
                for k in &s.goals {
                    ui.label(t.objectives[*k].text.get(cx.p.lang));
                }
                if !s.ready {
                    ui.label(RichText::new("Te falta algo de lo que hay que llevar").color(AMBER));
                }
            });
        } else if let Some(m) = pointer {
            // Dos salidas pueden compartir sitio: se cuentan todas.
            let mut under: Vec<&(Pos2, Tip)> = tips.iter().filter(|(c, _)| c.distance(m) < 12.0).collect();
            under.truncate(4);
            if let Some(i) = aim {
                ui.set_cursor_icon(CursorIcon::PointingHand);
                if r.clicked() {
                    enter = Some(i);
                }
            } else if r.clicked() && hall.is_some_and(|h| !h.contains(m)) && self.inside.as_ref().is_some_and(|i| clock(&ctx) - i.since > 0.6) {
                self.leave();
            }
            if !under.is_empty() {
                r.on_hover_ui_at_pointer(|ui| {
                    ui.set_max_width(320.0);
                    for (i, (_, t)) in under.into_iter().enumerate() {
                        if i > 0 {
                            ui.separator();
                        }
                        t.show(ui, cx);
                    }
                });
            } else if let Some(b) = aim.map(|i| &known[i]) {
                r.on_hover_ui_at_pointer(|ui| {
                    ui.label(head(b.name, 17.0));
                    ui.label(muted("Pulsa para verlo por dentro"));
                    match work(b) {
                        0 => {}
                        1 => { ui.label("1 de tus misiones pasa por aquí"); }
                        n => { ui.label(format!("{n} de tus misiones pasan por aquí")); }
                    }
                });
            }
        }
        if let Some(i) = enter && let Some(b) = known.get(i) {
            let f = frame(b);
            let room = (rect.size() - vec2(40.0, 40.0)).max(Vec2::splat(120.0));
            let zoom = (room / (fit * f.size() / view.size())).min_elem();
            let pan = -fit * zoom * ((f.center() - view.min) / view.size() - Vec2::splat(0.5));
            let back = self.inside.as_ref().map_or((self.zoom.min(NEAR), self.pan, self.floor), |i| i.back);
            if !b.floors.contains(&plan.floor(self.floor).rank) {
                self.floor = 0;
            }
            self.inside = Some(Inside { at: i, since: clock(&ctx), zoom, back });
            self.goal = Some((zoom, pan));
            ctx.request_repaint();
        }
        hot
    }

    /// Vuelve al mapa, tal como estaba antes de entrar en el edificio.
    fn leave(&mut self) {
        if let Some(i) = self.inside.take() {
            self.goal = Some((i.back.0, i.back.1));
            self.floor = i.back.2;
        }
    }
    /// Alejarse de un edificio es salir de él.
    fn leave_if_far(&mut self, k: f32, zoom: f32) {
        if k < 1.0 && self.inside.as_ref().is_some_and(|i| zoom < i.zoom * 0.6) {
            self.leave();
        }
    }

    /// Las plantas, una encima de otra, con cuántas misiones tienes en cada una.
    fn column(&mut self, ui: &mut Ui, plan: &Plan, levels: &[usize], count: &dyn Fn(usize) -> usize, rect: Rect) {
        if levels.len() < 2 {
            return;
        }
        let row = ((rect.height() - 16.0) / levels.len() as f32).clamp(20.0, 30.0);
        let area = Rect::from_min_size(rect.min, vec2(rect.width(), row * levels.len() as f32 + 8.0));
        ui.painter().rect(area, 6.0, DEEP, Stroke::new(1.0, LINE), StrokeKind::Inside);
        for (i, f) in levels.iter().enumerate() {
            let (name, on, n) = (&plan.floor(*f).name, *f == self.floor, count(*f));
            let b = Rect::from_min_size(area.min + vec2(4.0, 4.0 + i as f32 * row), vec2(area.width() - 8.0, row)).shrink2(vec2(0.0, 1.0));
            let r = ui.interact(b, ui.scope_id().with(("planta", name)), Sense::click());
            r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, name));
            let over = flip(ui.ctx(), r.id.with("encima"), r.hovered(), 0.12);
            ui.painter().rect_filled(b, 4.0, if on { ACCENT } else { HOVER.gamma_multiply(over) });
            focus(ui, b, &r, 4.0);
            let ink = if on { INK } else { TEXT };
            let text = para(ui, name, medium(14.0), ink, b.width() - 14.0 - if n > 0 { 20.0 } else { 0.0 }, 1);
            ui.painter().galley(pos2(b.left() + 8.0, b.center().y - text.size().y / 2.0), text, ink);
            if n > 0 {
                let c = b.right_center() - vec2(13.0, 0.0);
                ui.painter().rect_filled(Rect::from_center_size(c, vec2(18.0, 17.0)), 4.0, if on { INK } else { ACCENT });
                ui.painter().text(c, Align2::CENTER_CENTER, n.to_string(), bold(12.5), if on { ACCENT } else { INK });
            }
            let help = match n { 0 => name.clone(), 1 => format!("{name}: 1 de tus misiones"), _ => format!("{name}: {n} de tus misiones") };
            if r.on_hover_text(help).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                self.floor = *f;
            }
        }
    }

    /// Filtros, edificios y zoom, encima del plano.
    fn toolbar(&mut self, ui: &mut Ui, cx: &mut Ctx, known: &[Building], work: &dyn Fn(&Building) -> usize, rect: Rect) -> Option<Tool> {
        let mut out = None;
        let mut c = ui.new_child(UiBuilder::new().max_rect(rect.with_max_y(rect.top() + 30.0)).id_salt("barra").layout(Layout::right_to_left(Align::Center)));
        let ui = &mut c;
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.spacing_mut().interact_size.y = 28.0;
        ui.spacing_mut().button_padding = vec2(11.0, 3.0);
        let r = ui.button("Filtros");
        Popup::from_toggle_button_response(&r).close_behavior(PopupCloseBehavior::CloseOnClickOutside).width(270.0)
            .frame(Frame::popup(ui.style()).fill(PANEL).stroke(Stroke::new(1.0, EDGE)).inner_margin(Margin::same(14)))
            .show(|ui| layers(ui, cx));
        for (sign, name, k) in [("+", "Acercar", 1.5), ("−", "Alejar", 1.0 / 1.5)] {
            let r = ui.add_enabled(if k > 1.0 { self.zoom < self.inside.as_ref().map_or(NEAR, |i| i.zoom * 3.0) } else { self.zoom > 1.0 }, Button::new(sign).min_size(vec2(30.0, 28.0)));
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
            if r.on_hover_text(name).clicked() {
                out = Some(Tool::Zoom(k));
            }
        }
        if !known.is_empty() {
            let now = self.inside.as_ref().map(|i| i.at);
            ComboBox::from_id_salt("edificio").width(150.0).height(460.0).selected_text(now.map_or("Edificios", |i| known[i].name)).show_ui(ui, |ui| {
                for (i, b) in known.iter().enumerate() {
                    let text = match work(b) { 0 => b.name.to_owned(), n => format!("{} ({n})", b.name) };
                    let r = ui.selectable_label(now == Some(i), text);
                    if r.on_hover_text("Verlo por dentro. Entre paréntesis, cuántas de tus misiones pasan por él").clicked() && now != Some(i) {
                        out = Some(Tool::Enter(i));
                    }
                }
            });
            if now.is_some() && ui.button("Volver al mapa").on_hover_text("También con Esc o alejando la vista").clicked() {
                out = Some(Tool::Leave);
            }
        }
        out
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
    // El fondo del mapa elegido se desliza por la lista.
    let (pill, top) = (ui.painter().add(Shape::Noop), ui.cursor().top());
    for (i, (m, r)) in all.iter().enumerate() {
        let (on, n) = (i == at, r.stops.len());
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
        r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, &m.name));
        if on {
            let y = glide(ui.ctx(), Id::unique("mapa elegido"), rect.top() - top, 0.22);
            ui.painter().set(pill, Shape::rect_filled(rect.translate(vec2(0.0, top + y - rect.top())), 5.0, HOVER));
        }
        let over = flip(ui.ctx(), r.id.with("encima"), r.hovered() && !on, 0.12);
        ui.painter().rect_filled(rect, 5.0, PANEL.gamma_multiply(over));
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

enum Tool {
    /// Cuánto acercar.
    Zoom(f32),
    Enter(usize),
    Leave,
}

/// Alto de la barra que va sobre el plano.
const BAR: f32 = 38.0;

/// Parte del plano que se ve sin zoom, de 0 a 1, ampliada hasta las salidas de fuera.
fn extent(plan: &Plan, map: &MapInfo) -> Rect {
    let mut out = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let limit = out.expand(0.12);
    let transits = map.places.iter().filter(|p| p.kind == Kind::Transit).map(|p| (p.x, p.z));
    for (x, z) in map.exits.iter().map(|e| (e.x, e.z)).chain(transits) {
        let (u, v) = plan.place(x, z);
        if limit.contains(pos2(u, v)) {
            out.extend_with(pos2(u, v));
        }
    }
    let grow = |edge: f32, base: f32| if (edge - base).abs() > 0.0 { 0.02 } else { 0.0 };
    out.min -= vec2(grow(out.min.x, 0.0), grow(out.min.y, 0.0));
    out.max += vec2(grow(out.max.x, 1.0), grow(out.max.y, 1.0));
    out
}

/// Una llave dentro de su edificio: sin lo que ya se sabe.
fn short(key: &str) -> &str {
    let key = key.strip_suffix(" key").unwrap_or(key);
    ["Health Resort west wing ", "Health Resort east wing ", "Dorm "].iter().find_map(|p| key.strip_prefix(p)).unwrap_or(key)
}

fn side(e: &Exit) -> &'static str {
    match (e.pmc, e.scav) {
        (true, true) => "Salida para PMC y Scav",
        (false, true) => "Salida para Scav",
        _ => "Salida para PMC",
    }
}

#[derive(Clone, Copy)]
enum Sign {
    /// `open`: no pide nada para salir.
    Exit { scav: bool, open: bool },
    Transit,
    Lock,
    Switch,
    Boss,
}

impl Sign {
    /// `k`: tamaño; 1 es el normal.
    fn draw(self, p: &Painter, c: Pos2, k: f32) {
        if k < 0.1 {
            return;
        }
        let v = |x: f32, y: f32| c + vec2(x, y) * k;
        match self {
            Self::Exit { scav, open } => {
                let color = if scav { MUTED } else { ICE };
                let shape = if scav { vec![v(0.0, -6.5), v(6.5, 0.0), v(0.0, 6.5), v(-6.5, 0.0)] } else { vec![v(0.0, -7.0), v(7.0, 5.5), v(-7.0, 5.5)] };
                p.add(Shape::convex_polygon(shape.clone(), DEEP, Stroke::new(4.0, DEEP)));
                p.add(Shape::convex_polygon(shape, if open { color } else { DEEP }, Stroke::new(1.8, color)));
            }
            Self::Transit => {
                p.circle(c, 8.0 * k, BLUE, Stroke::new(1.5, DEEP));
                for x in [-3.6, 0.4] {
                    p.line(vec![v(x, -3.6), v(x + 3.2, 0.0), v(x, 3.6)], Stroke::new(1.8, DEEP));
                }
            }
            Self::Lock => {
                p.circle(c, 8.5 * k, DEEP, Stroke::new(1.2, BLUE));
                mark(p, c, 9.0 * k, Mark::Key);
            }
            Self::Switch => {
                p.rect(Rect::from_center_size(c, Vec2::splat(14.0 * k)), 3.0, DEEP, Stroke::new(1.2, TEXT), StrokeKind::Inside);
                p.line_segment([v(0.0, 3.0), v(3.2, -3.2)], Stroke::new(1.8, TEXT));
                p.circle_filled(v(3.2, -3.2), 1.9, TEXT);
                p.line_segment([v(-3.0, 3.4), v(3.0, 3.4)], Stroke::new(1.6, TEXT));
            }
            Self::Boss => {
                p.circle(c, 9.0 * k, DEEP, Stroke::new(1.2, RED));
                // Una corona.
                p.rect_filled(Rect::from_min_max(v(-4.6, 1.4), v(4.6, 4.0)), 0.0, RED);
                for x in [-3.2, 0.0, 3.2] {
                    p.add(Shape::convex_polygon(vec![v(x, -4.4), v(x + 1.7, 1.8), v(x - 1.7, 1.8)], RED, Stroke::NONE));
                }
            }
        }
    }
}

/// Lo que se cuenta de una marca al pasar el ratón.
struct Tip<'a> {
    sign: Sign,
    title: &'a str,
    about: String,
    needs: &'a [Text],
    item: Option<&'a str>,
    floor: Option<&'a str>,
}

impl Tip<'_> {
    fn show(&self, ui: &mut Ui, cx: &mut Ctx) {
        ui.label(head(self.title, 17.0));
        ui.label(muted(&self.about));
        if let Some(f) = self.floor {
            ui.label(RichText::new(f).color(BLUE));
        }
        for n in self.needs {
            ui.label(n.get(cx.p.lang));
        }
        if let Some(i) = self.item.and_then(|i| cx.cat.items.get(i)) {
            ui.horizontal(|ui| {
                icon(ui, cx.imgs, &i.icon, 34.0);
                ui.label(muted(&i.name.en));
            });
        }
    }
}

/// Escribe un nombre junto a su marca si hay hueco, con borde oscuro para que se lea.
#[expect(clippy::too_many_arguments, reason = "solo la usa el plano")]
fn write(p: &Painter, rect: Rect, busy: &mut Vec<Rect>, c: Pos2, around: &[Vec2], text: &str, font: FontId, color: Color32) {
    let g = p.layout_no_wrap(text.to_owned(), font, color);
    let free = around.iter().map(|d| Rect::from_min_size(c + *d, g.size()))
        .find(|b| rect.shrink(2.0).contains_rect(*b) && !busy.iter().any(|o| o.intersects(*b)));
    if let Some(b) = free {
        for d in [vec2(1.0, 1.0), vec2(-1.0, 1.0), vec2(1.0, -1.0), vec2(-1.0, -1.0), vec2(0.0, 1.5), vec2(0.0, -1.5)] {
            p.galley_with_override_text_color(b.min + d, g.clone(), DEEP);
        }
        p.galley(b.min, g, color);
        busy.push(b);
    }
}

/// Qué se señala en el plano; sirve también de leyenda.
fn layers(ui: &mut Ui, cx: &mut Ctx) {
    let mut on = cx.p.map_layers;
    ui.spacing_mut().item_spacing.y = 5.0;
    ui.label(head("Ver en el plano", 17.0));
    let open = |scav| Some(Sign::Exit { scav, open: true });
    for (value, name, sign, help) in [
        (&mut on.goals, "Mis objetivos", None, "Con las cerraduras que piden tus misiones"),
        (&mut on.pmc, "Salidas de PMC", open(false), "Pasa el ratón por una para ver qué pide"),
        (&mut on.scav, "Salidas de Scav", open(true), "Pasa el ratón por una para ver qué pide"),
        (&mut on.transits, "Pasos a otros mapas", Some(Sign::Transit), "Disponibles desde el minuto 1 de la raid"),
        (&mut on.buildings, "Edificios", None, "Pulsa uno en el plano para verlo por dentro"),
        (&mut on.names, "Nombres de las zonas", None, "Al acercar el plano salen más"),
        (&mut on.locks, "Todas las cerraduras", Some(Sign::Lock), "Pasa el ratón para ver qué llave abre cada una"),
        (&mut on.switches, "Palancas y botones", Some(Sign::Switch), "Para abrir salidas o dar la luz"),
        (&mut on.bosses, "Jefes", Some(Sign::Boss), "Dónde aparecen y con qué probabilidad"),
    ] {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(22.0, 26.0), Sense::hover());
            match sign {
                Some(s) => s.draw(ui.painter(), rect.center(), 1.0),
                None if name == "Mis objetivos" => badge(ui.painter(), rect.center(), 1, true, 9.0),
                None if name == "Edificios" => { ui.painter().rect_stroke(Rect::from_center_size(rect.center(), vec2(16.0, 12.0)), 2.0, Stroke::new(1.5, TEXT), StrokeKind::Inside); }
                None => { ui.painter().text(rect.center(), Align2::CENTER_CENTER, "Aa", medium(13.0), TEXT); }
            }
            toggle(ui, value, name).on_hover_text(help);
        });
    }
    ui.horizontal(|ui| {
        for scav in [false, true] {
            let (rect, _) = ui.allocate_exact_size(vec2(if scav { 14.0 } else { 22.0 }, 20.0), Sense::hover());
            Sign::Exit { scav, open: false }.draw(ui.painter(), rect.center(), 1.0);
        }
        ui.label(RichText::new("Hueca: pide algo para salir").color(MUTED));
    });
    if ui.add_enabled(on != MapLayers::default(), Button::new("Volver a lo habitual")).clicked() {
        on = MapLayers::default();
    }
    if on != cx.p.map_layers {
        cx.out.push(Action::Layers(on));
    }
}

/// Las extracciones, cuando no hay plano en el que señalarlas.
fn exits(ui: &mut Ui, cx: &mut Ctx, map: &MapInfo) {
    if map.exits.is_empty() {
        return;
    }
    title(ui, "Extracciones");
    ScrollArea::vertical().id_salt("extracciones").auto_shrink(false).show(ui, |ui| {
        for e in &map.exits {
            Tip { sign: Sign::Lock, title: &e.name.en, about: side(e).into(), needs: &e.needs, item: e.item.as_deref(), floor: None }.show(ui, cx);
            ui.add_space(12.0);
        }
    });
}

/// Número de una misión: relleno si está lista, solo el borde si falta algo.
fn badge(p: &Painter, c: Pos2, n: usize, ready: bool, r: f32) {
    if r < 1.0 {
        return;
    }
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
    /// Aún no se ha aceptado en el juego: ahí no contaría.
    offer: Option<Arc<Galley>>,
    size: Vec2,
}

const PAD: f32 = 11.0;
/// Columnas del número y de la casilla.
const NUM: f32 = 38.0;
const BOX: f32 = 34.0;
const TOP: f32 = 26.0;
const OFFER: f32 = 22.0;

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
        let offer = (cx.p.auto.on && !cx.p.auto.active.contains(&t.id))
            .then(|| para(ui, &format!("Acéptala antes con {}", cx.cat.trader_name(&t.trader)), medium(14.0), AMBER, w - NUM - 14.0, 1));
        let h = PAD * 2.0 + title.size().y.max(TOP) + 5.0 + body - 7.0 + if offer.is_some() { OFFER } else { 0.0 };
        Self { task: s.task, goals, title, ready: s.ready, offer, size: vec2(w, h) }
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
        let near = flip(ui.ctx(), base.with("encima"), lit || over, 0.12);
        if near < 1.0 {
            rule(ui, rect);
        }
        ui.painter().rect_filled(rect, 5.0, PANEL.gamma_multiply(near));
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
        if let Some(g) = self.offer {
            ui.painter().galley(pos2(inner.left() + NUM, y - 2.0), g, AMBER);
            y += OFFER;
        }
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
    fn keys_are_short_inside_their_building() {
        assert_eq!(short("Dorm room 114 key"), "room 114");
        assert_eq!(short("Health Resort west wing room 203 key"), "room 203");
        assert_eq!(short("RB-MP22 key"), "RB-MP22");
    }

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
