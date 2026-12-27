//! La guía de The Labyrinth: los pasos de cada cámara junto a las fotos de la wiki, y sus rutas.
use super::{Ctx, theme::*, wiki_url};
use crate::{images::wiki_key, labyrinth::{CHAMBERS, Chamber, Spot}};
use eframe::egui::*;

/// Color de la ruta a cada salida. La de Ariadne pide algo, y eso va siempre en oro.
const WAY_UP: Color32 = BLUE;
const ARIADNE: Color32 = AMBER;

/// Elige la cámara y cuenta cómo salir de ella.
pub fn guide(ui: &mut Ui, cx: &mut Ctx, chosen: &mut Option<usize>) {
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.horizontal(|ui| {
        ui.label(head("Cómo salir", 19.0));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.hyperlink_to("Abrir la wiki", wiki_url(crate::labyrinth::MAP));
        });
    });
    ui.add_space(4.0);
    if chosen.is_none() {
        ui.label(muted("¿Dónde has aparecido? Elige la cámara aquí o en el plano."));
        ui.add_space(6.0);
    }
    for (i, c) in CHAMBERS.iter().enumerate() {
        let on = *chosen == Some(i);
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
        r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, c.name));
        row_fill(ui, rect, &r, on);
        disc(ui.painter(), rect.left_center() + vec2(18.0, 0.0), i + 1, 10.0, on);
        ui.painter().text(rect.left_center() + vec2(38.0, 0.0), Align2::LEFT_CENTER, c.name, medium(15.5), TEXT);
        if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            *chosen = if on { None } else { Some(i) };
        }
        // La de encima puede haberse cerrado: se sube hasta la que se acaba de abrir.
        let seen = Id::unique("cámara abierta");
        if on && ui.data_mut(|d| d.get_temp_mut_or_default::<Option<usize>>(seen).replace(i)) != Some(i) {
            ui.scroll_to_rect(rect, Some(Align::TOP));
        }
        if on {
            steps(ui, cx, c);
        }
    }
    if chosen.is_some() {
        exits(ui, cx);
    } else {
        ui.data_mut(|d| d.remove::<Option<usize>>(Id::unique("cámara abierta")));
    }
    ui.add_space(16.0);
}

fn steps(ui: &mut Ui, cx: &mut Ctx, c: &Chamber) {
    ui.add_space(10.0);
    photos(ui, cx, &[(c.photo, c.name)]);
    for (n, s) in c.steps.iter().enumerate() {
        ui.horizontal_top(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(28.0, 20.0), Sense::hover());
            disc(ui.painter(), rect.left_center() + vec2(10.0, 1.0), n + 1, 9.0, false);
            ui.vertical(|ui| {
                ui.add(Label::new(s.text).wrap());
                if s.spots.len() > 1 {
                    for q in s.spots {
                        ui.add(Label::new(muted(format!("• {}", q.note))).wrap());
                    }
                }
                ui.add_space(5.0);
                let list: Vec<(&str, &str)> = s.spots.iter().map(|q| (q.photo, q.note)).collect();
                photos(ui, cx, &list);
            });
        });
        ui.add_space(4.0);
    }
}

fn exits(ui: &mut Ui, cx: &mut Ctx) {
    ui.add_space(10.0);
    ui.label(head("Y ahora, a la salida", 17.0));
    ui.add_space(4.0);
    for (name, photo, dashed, text) in [
        ("The Way Up", "The Way Up.png", false, "Abre a partir del minuto 15 de la raid y no pide nada. Al abrirse se oye una puerta."),
        ("Ariadne's Path", "Ariadne's Path.png", true, "Siempre abierta, pero pide la Ariadne symbol key. La llevan Shadow of Tagilla, Vengeful Killa y algunos Scavs."),
    ] {
        ui.horizontal_top(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(28.0, 20.0), Sense::hover());
            road(ui.painter(), &[rect.left_center(), rect.left_center() + vec2(20.0, 0.0)], dashed);
            ui.vertical(|ui| {
                ui.label(RichText::new(name).font(medium(15.5)).color(if dashed { ARIADNE } else { WAY_UP }));
                ui.add(Label::new(text).wrap());
                ui.add_space(5.0);
                photos(ui, cx, &[(photo, name)]);
            });
        });
    }
    ui.add_space(6.0);
    ui.label(head("Por el camino", 17.0));
    ui.add_space(4.0);
    for text in [
        "Cerca del centro salta la alarma. Se apaga con los botones de las paredes: enciende «Palancas y botones» en Filtros.",
        "Los fosos de pinchos se abren o se cierran al azar en cada raid. Las rutas los rodean, y también los cables y el alambre.",
        "El alambre envenena: se cura con xTG-12 o Perfotoran.",
        "Los cables trampa los pone Shadow of Tagilla y se desactivan solos a los 20 minutos.",
        "El seguro no devuelve nada de lo que pierdas aquí.",
    ] {
        ui.horizontal_top(|ui| {
            ui.label("•");
            ui.add_space(6.0);
            ui.add(Label::new(text).wrap());
        });
        ui.add_space(2.0);
    }
    ui.add_space(6.0);
    ui.label(muted("Pasos y fotos de la Escape from Tarkov Wiki, y trampas del mapa de re3mr (CC BY-NC-SA). La ruta es orientativa."));
}

/// Miniaturas de la wiki, de tres en tres. Al pasar el ratón se ven en grande.
fn photos(ui: &mut Ui, cx: &mut Ctx, list: &[(&str, &str)]) {
    let list: Vec<&(&str, &str)> = list.iter().filter(|(file, _)| !file.is_empty()).collect();
    if list.is_empty() {
        return;
    }
    let w = ((ui.available_width() - 14.0) / 3.0).floor().max(60.0);
    for row in list.chunks(3) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (file, note) in row {
                let (rect, r) = ui.allocate_exact_size(vec2(w, w * 9.0 / 16.0), Sense::hover());
                r.widget_info(|| WidgetInfo::labeled(Role::Image, true, *note));
                if ui.is_rect_visible(rect) {
                    paint(ui, cx.imgs, &wiki_key(file), rect, Color32::WHITE);
                    ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0, if r.hovered() { ACCENT } else { LINE }), StrokeKind::Inside);
                }
                r.on_hover_ui(|ui| large(ui, cx, file, note));
            }
        });
        ui.add_space(6.0);
    }
    ui.add_space(4.0);
}

fn large(ui: &mut Ui, cx: &mut Ctx, file: &str, note: &str) {
    let w = (ui.ctx().content_rect().width() * 0.45).clamp(320.0, 640.0);
    ui.set_max_width(w);
    let (rect, _) = ui.allocate_exact_size(vec2(w, w * 9.0 / 16.0), Sense::hover());
    paint(ui, cx.imgs, &wiki_key(file), rect, Color32::WHITE);
    ui.label(note);
}

/// Lo que se cuenta de un paso al señalarlo en el plano.
pub fn tip(ui: &mut Ui, cx: &mut Ctx, c: &Chamber, step: usize, spot: &Spot) {
    let s = &c.steps[step];
    ui.set_max_width(360.0);
    ui.label(head(s.text, 16.0));
    if s.spots.len() > 1 {
        ui.label(spot.note);
    }
    if !spot.photo.is_empty() {
        let (rect, _) = ui.allocate_exact_size(vec2(360.0, 202.5), Sense::hover());
        paint(ui, cx.imgs, &wiki_key(spot.photo), rect, Color32::WHITE);
    }
}

/// Una ruta. La que pide algo va a trazos.
pub fn road(p: &Painter, line: &[Pos2], dashed: bool) {
    if dashed {
        p.extend(Shape::dashed_line(line, Stroke::new(3.0, ARIADNE), 9.0, 6.0));
    } else {
        p.line(line.to_vec(), Stroke::new(7.0, DEEP.gamma_multiply(0.8)));
        p.line(line.to_vec(), Stroke::new(3.5, WAY_UP));
    }
}

/// Número redondo: los cuadrados son de las misiones.
pub fn disc(p: &Painter, c: Pos2, n: usize, r: f32, on: bool) {
    if r < 1.0 {
        return;
    }
    let (fill, line, ink) = if on { (ACCENT, DEEP, INK) } else { (DEEP, BLUE, TEXT) };
    p.circle(c, r, fill, Stroke::new(1.6, line));
    p.text(c, Align2::CENTER_CENTER, n.to_string(), bold(r * 1.3), ink);
}
