//! Módulos del hideout, niveles y materiales.
use super::{Action, Ctx, items::tile, theme::*};
use crate::{model::*, progress::*};
use eframe::egui::*;

#[derive(Default)]
pub struct State {
    selected: usize,
    /// Módulo de la ficha y cuándo se ha abierto.
    shown: (usize, f64),
}

/// Fondo del pasillo.
const FLOOR: Color32 = Color32::from_rgb(23, 32, 46);

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Room,
    /// Zona del pasillo, sin paredes.
    Open,
    /// Al aire libre.
    Outside,
    /// Pared por derribar.
    Wall,
    /// Galería larga, con las calles de tiro.
    Range,
}

/// Sitio de cada módulo en el plano, en casillas: x, y, ancho, alto, y dónde está la puerta.
/// Es un esquema propio, no el plano exacto del juego.
type Place = (&'static str, [f32; 4], (f32, f32), Kind);
const SIZE: Vec2 = vec2(26.0, 18.0);
const CORRIDORS: [[f32; 4]; 3] = [[0.0, 4.0, 26.0, 2.0], [21.0, 6.0, 1.0, 4.0], [0.0, 10.0, 22.0, 2.0]];
const ROOMS: [Place; 27] = [
    ("generator", [0.0, 0.0, 4.0, 4.0], (2.0, 4.0), Kind::Room),
    ("heating", [4.0, 0.0, 3.0, 4.0], (5.5, 4.0), Kind::Room),
    ("water-collector", [7.0, 0.0, 4.0, 4.0], (9.0, 4.0), Kind::Room),
    ("air-filtering-unit", [11.0, 0.0, 4.0, 4.0], (13.0, 4.0), Kind::Room),
    ("vents", [15.0, 0.0, 3.0, 4.0], (16.5, 4.0), Kind::Room),
    ("lavatory", [18.0, 0.0, 3.5, 4.0], (19.75, 4.0), Kind::Room),
    ("solar-power", [22.2, 0.0, 3.8, 3.6], (0.0, 0.0), Kind::Outside),
    ("security", [0.0, 4.0, 5.0, 2.0], (5.0, 5.0), Kind::Room),
    ("illumination", [8.5, 4.0, 5.0, 2.0], (0.0, 0.0), Kind::Open),
    ("christmas-tree", [20.5, 4.0, 5.5, 2.0], (0.0, 0.0), Kind::Open),
    ("stash", [0.0, 6.0, 5.0, 4.0], (2.5, 10.0), Kind::Room),
    ("workbench", [5.0, 6.0, 4.0, 4.0], (7.0, 6.0), Kind::Room),
    ("nutrition-unit", [9.0, 6.0, 4.0, 4.0], (11.0, 6.0), Kind::Room),
    ("rest-space", [13.0, 6.0, 4.5, 4.0], (15.25, 6.0), Kind::Room),
    ("medstation", [17.5, 6.0, 3.5, 4.0], (21.0, 8.0), Kind::Room),
    ("cultist-circle", [22.0, 6.0, 4.0, 4.0], (22.0, 8.0), Kind::Room),
    ("defective-wall", [22.0, 10.0, 4.0, 2.0], (0.0, 0.0), Kind::Wall),
    ("intelligence-center", [0.0, 12.0, 4.0, 3.0], (2.0, 12.0), Kind::Room),
    ("library", [4.0, 12.0, 3.0, 3.0], (5.5, 12.0), Kind::Room),
    ("scav-case", [7.0, 12.0, 3.5, 3.0], (8.75, 12.0), Kind::Room),
    ("bitcoin-farm", [10.5, 12.0, 3.5, 3.0], (12.25, 12.0), Kind::Room),
    ("booze-generator", [14.0, 12.0, 4.0, 3.0], (16.0, 12.0), Kind::Room),
    ("hall-of-fame", [18.0, 12.0, 4.0, 3.0], (20.0, 12.0), Kind::Room),
    ("gym", [22.0, 12.0, 4.0, 6.0], (24.0, 12.0), Kind::Room),
    ("weapon-rack", [0.0, 15.0, 3.0, 3.0], (3.0, 16.5), Kind::Room),
    ("gear-rack", [3.0, 15.0, 3.0, 3.0], (6.0, 16.5), Kind::Room),
    ("shooting-range", [6.0, 15.0, 16.0, 3.0], (20.0, 15.0), Kind::Range),
];

impl State {
    pub fn select(&mut self, i: usize) {
        self.selected = i;
    }

    pub fn show(&mut self, ui: &mut Ui, cx: &mut Ctx) {
        let w = (ui.available_width() * 0.36).clamp(370.0, 580.0);
        Panel::right("modulo").exact_size(w).resizable(false).show_separator_line(false).frame(panel(BG, 0).inner_margin(Margin { left: 0, right: 14, top: 14, bottom: 0 })).show(ui, |ui| {
            let Some(s) = cx.cat.stations.get(self.selected) else { return };
            if self.shown.0 != self.selected {
                self.shown = (self.selected, clock(ui.ctx()));
            }
            let t = ease(since(ui.ctx(), self.shown.1, 0.22));
            ui.multiply_opacity(t);
            ui.add_space(14.0 * (1.0 - t));
            ScrollArea::vertical().id_salt(&s.id).auto_shrink(false).show(ui, |ui| detail(ui, cx, self.selected, s));
        });
        CentralPanel::default().frame(panel(BG, 0).inner_margin(Margin { left: 20, right: 20, top: 16, bottom: 12 })).show(ui, |ui| self.map(ui, cx));
    }

    fn map(&mut self, ui: &mut Ui, cx: &mut Ctx) {
        let (have, all) = cx.cat.stations.iter().fold((0, 0), |(a, b), s| (a + usize::from(cx.p.station(s)), b + usize::from(s.max())));
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{have} de {all} niveles")).font(medium(15.5)));
            bar(ui, 140.0, have, all);
            ui.add_space(16.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
            arrow(ui.painter(), rect.center());
            ui.label(muted("Se puede subir de nivel con lo que tienes"));
        });
        ui.add_space(6.0);

        // Un módulo que añadan en el futuro sale debajo hasta que tenga su sitio.
        let new: Vec<usize> = (0..cx.cat.stations.len()).filter(|i| !ROOMS.iter().any(|r| r.0 == cx.cat.stations[*i].slug)).collect();
        let per = (SIZE.x / 4.0) as usize;
        let size = SIZE + vec2(0.0, if new.is_empty() { 0.0 } else { 0.6 + 3.0 * new.len().div_ceil(per) as f32 });
        let (area, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let k = (area.width() / size.x).min(area.height() / size.y);
        let origin = pos2(area.center().x - size.x * k / 2.0, area.top() + ((area.height() - size.y * k) / 2.0).min(24.0));
        let at = |x: f32, y: f32| origin + vec2(x, y) * k;
        let cell = |c: [f32; 4]| Rect::from_min_size(at(c[0], c[1]), vec2(c[2], c[3]) * k);

        let p = ui.painter().clone();
        for c in CORRIDORS {
            p.rect_filled(cell(c), 0.0, FLOOR);
            p.rect_stroke(cell(c), 0.0, wall(), StrokeKind::Middle);
        }
        // Donde se cruzan los pasillos no hay pared.
        for y in [6.0, 10.0] {
            p.line_segment([at(21.0, y) + vec2(1.5, 0.0), at(22.0, y) - vec2(1.5, 0.0)], Stroke::new(4.0, FLOOR));
        }
        for (slug, c, door, kind) in ROOMS {
            let Some(i) = cx.cat.stations.iter().position(|s| s.slug == slug) else { continue };
            self.room(ui, cx, i, cell(c), kind);
            if matches!(kind, Kind::Room | Kind::Range) {
                let across = door.1 == c[1] || door.1 == c[1] + c[3];
                let half = if across { vec2(0.45, 0.0) } else { vec2(0.0, 0.45) } * k;
                p.line_segment([at(door.0, door.1) - half, at(door.0, door.1) + half], Stroke::new(4.5, FLOOR));
            }
        }
        for (n, i) in new.into_iter().enumerate() {
            let c = [(n % per) as f32 * 4.0, SIZE.y + 0.6 + (n / per) as f32 * 3.0, 4.0, 3.0];
            self.room(ui, cx, i, cell(c), Kind::Room);
        }
    }

    fn room(&mut self, ui: &mut Ui, cx: &mut Ctx, i: usize, rect: Rect, kind: Kind) {
        let s = &cx.cat.stations[i];
        let (have, on) = (cx.p.station(s), self.selected == i);
        let hit = if kind == Kind::Open { rect.shrink(5.0) } else { rect };
        let r = ui.interact(hit, Id::unique(("modulo", &s.id)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, &s.name.en));
        if r.clicked() {
            self.selected = i;
        }
        let p = ui.painter().clone();
        let over = flip(ui.ctx(), r.id.with("encima"), on || r.hovered(), 0.12);
        let fill = if have > 0 { PANEL } else { DEEP }.lerp_to_gamma(HOVER, over);
        // Al subir de nivel se llenan los puntos y sale una onda.
        let lv = glide(ui.ctx(), r.id.with("nivel"), f32::from(have), 0.6);
        match kind {
            Kind::Open => {
                p.rect_filled(hit, 4.0, fill);
            }
            Kind::Outside => {
                p.rect_filled(hit, 4.0, fill);
                let c = [hit.left_top(), hit.right_top(), hit.right_bottom(), hit.left_bottom(), hit.left_top()];
                p.extend(Shape::dashed_line(&c, wall(), 7.0, 5.0));
            }
            _ => {
                p.rect_filled(hit, 0.0, fill);
                if kind == Kind::Wall && have < s.max() {
                    let clip = p.with_clip_rect(hit.intersect(p.clip_rect()));
                    let mut x = hit.left() - hit.height();
                    while x < hit.right() {
                        clip.line_segment([pos2(x, hit.bottom()), pos2(x + hit.height(), hit.top())], Stroke::new(1.0, LINE));
                        x += 11.0;
                    }
                }
                p.rect_stroke(hit, 0.0, wall(), StrokeKind::Middle);
            }
        }
        if on {
            p.rect_stroke(hit.shrink(1.5), 1.0, Stroke::new(2.5, ACCENT), StrokeKind::Inside);
        }
        focus(ui, hit.shrink(4.0), &r, 2.0);

        let ink = if have > 0 || on { TEXT } else { MUTED };
        let tint = if have > 0 { Color32::WHITE } else { Color32::from_gray(150) };
        let wide = kind == Kind::Range || rect.width() > rect.height() * 1.7;
        let step = if wide { ((rect.width() * 0.5) / f32::from(s.max())).min(11.0) } else { 11.0 };
        let mut edge = rect.left();
        let pips = if wide {
            // Bajo y ancho: el nombre va al lado del icono.
            let icon = (rect.height() - 18.0).clamp(18.0, 44.0);
            let left = rect.left() + if kind == Kind::Range { rect.width() * 0.06 } else { 11.0 };
            paint(ui, cx.imgs, &s.image, Rect::from_center_size(pos2(left + icon / 2.0, rect.center().y), Vec2::splat(icon)), tint);
            let room = hit.right() - left - icon - 14.0;
            let g = para(ui, &s.name.en, fit_name(&p, &s.name.en, room), ink, room, 2);
            edge = left + icon + 8.0 + g.size().x;
            let y = rect.center().y - (g.size().y + 12.0) / 2.0;
            let x = left + icon + 8.0;
            let low = y + g.size().y + 7.0;
            p.galley(pos2(x, y), g, ink);
            pos2(x, low)
        } else {
            let room = rect.width() - 10.0;
            let mut job = text::LayoutJob::simple(s.name.en.clone(), fit_name(&p, &s.name.en, room), ink, room);
            (job.halign, job.wrap.max_rows) = (Align::Center, 2);
            let g = p.layout_job(job);
            let icon = (rect.height() - g.size().y - 30.0).clamp(14.0, 48.0);
            let y = rect.center().y - (icon + g.size().y + 18.0) / 2.0;
            paint(ui, cx.imgs, &s.image, Rect::from_center_size(pos2(rect.center().x, y + icon / 2.0), Vec2::splat(icon)), tint);
            let low = y + icon + 4.0 + g.size().y + 8.0;
            p.galley(pos2(rect.center().x, y + icon + 4.0), g, ink);
            pos2(rect.center().x - f32::from(s.max()) * step / 2.0, low)
        };
        for n in 0..s.max() {
            let c = pips + vec2((f32::from(n) + 0.5) * step, 0.0);
            let full = (lv - f32::from(n)).clamp(0.0, 1.0);
            if full < 1.0 {
                p.circle_stroke(c, step * 0.31, Stroke::new(1.3, EDGE));
            }
            if full > 0.0 {
                p.circle_filled(c, step * 0.36 * pop(full).max(0.1), GREEN);
            }
        }
        if kind == Kind::Range {
            for y in [0.25, 0.5, 0.75] {
                let y = rect.top() + rect.height() * y;
                let end = rect.right() - 26.0;
                p.line_segment([pos2((edge + 24.0).max(rect.left() + rect.width() * 0.45), y), pos2(end - 9.0, y)], Stroke::new(1.0, LINE));
                p.circle_stroke(pos2(end, y), 6.0, Stroke::new(1.2, EDGE));
                p.circle_filled(pos2(end, y), 2.0, EDGE);
            }
        }
        if lv < f32::from(have) {
            let t = 1.0 - (f32::from(have) - lv).min(1.0);
            p.rect_stroke(hit.expand(10.0 * t), 3.0, Stroke::new(3.0, GREEN.gamma_multiply(1.0 - t)), StrokeKind::Middle);
        }
        if can_build(cx, s) {
            arrow(&p, hit.right_top() + vec2(-14.0, 14.0));
        }
    }
}

/// Letra con la que el nombre cabe en una línea o, si queda muy pequeña, en dos sin partir palabras.
fn fit_name(p: &Painter, name: &str, room: f32) -> FontId {
    let wide = |t: &str| p.layout_no_wrap(t.to_owned(), medium(15.5), TEXT).size().x.max(1.0);
    let word = name.split(' ').map(wide).fold(1.0, f32::max);
    let size = (15.5 * (room - 1.0) / wide(name)).clamp(13.0, 15.5);
    medium(size.min(15.5 * (room - 1.0) / word).max(9.0))
}

fn wall() -> Stroke {
    Stroke::new(2.5, Color32::from_rgb(82, 101, 126))
}

/// Señal de que el módulo se puede subir ya.
fn arrow(p: &Painter, at: Pos2) {
    p.rect_filled(Rect::from_center_size(at, Vec2::splat(18.0)), 4.0, ACCENT);
    p.line(vec![at + vec2(-4.5, 1.5), at + vec2(0.0, -3.0), at + vec2(4.5, 1.5)], Stroke::new(2.2, INK));
    p.line_segment([at + vec2(0.0, -2.0), at + vec2(0.0, 5.0)], Stroke::new(2.2, INK));
}

fn need(r: &ItemReq) -> Need {
    let (fir, other) = if r.fir { (r.count, 0) } else { (0, r.count) };
    Need { key: r.item.clone(), items: vec![r.item.clone()], fir, other, sources: Vec::new() }
}

/// Con Ref's Builders y sin el coste anotado no se sabe: no se señala.
fn can_build(cx: &Ctx, s: &Station) -> bool {
    let Some(l) = s.levels.iter().find(|l| l.level == cx.p.station(s) + 1) else { return false };
    let items = cx.p.station_items(s, l);
    station_blocks(cx.cat, cx.p, l).is_empty() && (l.items.is_empty() || !items.is_empty())
        && items.iter().all(|r| need(r).missing(cx.p.stock.get(&r.item).copied().unwrap_or_default()) == (0, 0))
}

fn detail(ui: &mut Ui, cx: &mut Ctx, i: usize, s: &Station) {
    let have = cx.p.station(s);
    ui.label(head(&s.name.en, 32.0));
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("Nivel {have} de {}", s.max()));
        ui.add_space(12.0);
        ui.label(muted("Corregir nivel")).on_hover_text("No descuenta materiales del alijo");
        if let Some(n) = stepper(ui, u32::from(have), u32::from(s.max())) {
            cx.out.push(Action::Station { station: i, level: n as u8, spend: false });
        }
    });
    if have >= s.max() {
        ui.add_space(12.0);
        ui.label(RichText::new("Este módulo ya está al máximo.").color(GREEN));
    }
    for l in s.levels.iter().filter(|l| l.level > have) {
        ui.add_space(10.0);
        let next = l.level == have + 1;
        // El siguiente nivel va destacado; los demás, solo con borde.
        let frame = if next { card(DEEP, 22) } else { card(BG, 22).stroke(Stroke::new(1.0, LINE)) };
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.push_id(&l.id, |ui| level(ui, cx, i, s, l, next));
        });
    }
    ui.add_space(16.0);
}

fn level(ui: &mut Ui, cx: &mut Ctx, i: usize, s: &Station, l: &StationLevel, next: bool) {
    let soft = |t: String| RichText::new(t).size(15.0).color(MUTED);
    let blocks = station_blocks(cx.cat, cx.p, l);
    let items = cx.p.station_items(s, l);
    ui.horizontal(|ui| {
        ui.label(head(format!("Nivel {}", l.level), if next { 26.0 } else { 20.0 }));
        ui.label(soft(duration(l.seconds)));
        if next {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary(ui, &format!("Subir a nivel {}", l.level)).on_hover_text("Descuenta los materiales que tengas apuntados").clicked() {
                    cx.out.push(Action::Station { station: i, level: l.level, spend: true });
                }
            });
        }
    });
    if !blocks.is_empty() {
        ui.label(RichText::new(format!("Antes necesitas: {}", blocks.join(", "))).font(medium(15.5)).color(AMBER));
    }
    if !l.skills.is_empty() {
        let k: Vec<_> = l.skills.iter().map(|(k, n)| format!("{k} {n}")).collect();
        ui.label(soft(format!("Habilidades: {}", k.join(", "))));
    }
    if cx.p.refs_builders && !s.is_stash() && !l.items.is_empty() {
        let known = cx.p.ref_costs.get(&l.id).copied();
        let (mut gp, mut lega) = known.unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            ui.label(soft("Coste con Ref's Builders:".into()));
            ui.add(DragValue::new(&mut gp).range(0..=99_999).suffix(" monedas GP").update_while_editing(false));
            ui.add(DragValue::new(&mut lega).range(0..=9_999).suffix(" medallas Lega").update_while_editing(false));
            if known.is_none() {
                ui.label(soft("Copia aquí el coste que ves en el juego.".into()));
            }
        });
        if (gp, lega) != known.unwrap_or_default() {
            cx.out.push(Action::RefCost(l.id.clone(), (gp, lega)));
        }
    }
    if items.is_empty() {
        if !cx.p.refs_builders {
            ui.label(soft("No necesita materiales.".into()));
        }
        return;
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(8.0);
        for r in &items {
            tile(ui, cx, &need(r), &l.id);
        }
    });
}

pub fn duration(s: u64) -> String {
    match (s / 3600, s % 3600 / 60) {
        (0, 0) => "Inmediato".into(),
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}
