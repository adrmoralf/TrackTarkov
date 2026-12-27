//! Colores, tipografía y piezas pequeñas compartidas.
use crate::{images::Images, progress::Stock};
use eframe::egui::*;
use std::{f32::consts::PI, sync::Arc};

pub const BG: Color32 = Color32::from_rgb(18, 26, 38);
/// Barra superior, campos de texto y la franja de equipo.
pub const DEEP: Color32 = Color32::from_rgb(13, 19, 28);
pub const PANEL: Color32 = Color32::from_rgb(28, 39, 55);
pub const HOVER: Color32 = Color32::from_rgb(39, 54, 75);
/// Líneas finas entre filas.
pub const LINE: Color32 = Color32::from_rgb(41, 54, 73);
/// Bordes de casillas y controles.
pub const EDGE: Color32 = Color32::from_rgb(109, 129, 153);
pub const TEXT: Color32 = Color32::from_rgb(232, 237, 243);
pub const MUTED: Color32 = Color32::from_rgb(169, 184, 201);
/// Lo elegido y el botón principal.
pub const ACCENT: Color32 = Color32::from_rgb(197, 212, 227);
pub const INK: Color32 = Color32::from_rgb(13, 19, 28);
/// Enlaces, foco y extracciones.
pub const ICE: Color32 = Color32::from_rgb(163, 189, 214);
/// Solo para lo que falta.
pub const AMBER: Color32 = Color32::from_rgb(220, 194, 127);
pub const GREEN: Color32 = Color32::from_rgb(148, 194, 168);
pub const RED: Color32 = Color32::from_rgb(230, 152, 142);
pub const BLUE: Color32 = Color32::from_rgb(150, 192, 230);

const SERIF: &[u8] = include_bytes!("../../assets/SourceSerif4.ttf");
const SANS: &[u8] = include_bytes!("../../assets/SourceSans3.ttf");

pub fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    let named = |n: &str| FontFamily::Name(n.into());
    // Source Sans se ve más pequeña que otras a igual tamaño: se agranda un poco.
    for (family, name, file, scale, axes) in [
        (FontFamily::Proportional, "sans", SANS, 1.06, vec![(b"wght", 400.0)]),
        (named("medium"), "sans-medio", SANS, 1.06, vec![(b"wght", 600.0)]),
        (named("strong"), "sans-negrita", SANS, 1.06, vec![(b"wght", 700.0)]),
        (named("head"), "serif", SERIF, 1.0, vec![(b"wght", 600.0), (b"opsz", 20.0)]),
        (named("display"), "serif-grande", SERIF, 1.0, vec![(b"wght", 500.0), (b"opsz", 60.0)]),
    ] {
        let tweak = FontTweak { scale, coords: epaint::text::VariationCoords::new(axes), ..Default::default() };
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(file).tweak(tweak)));
        let mut list = vec![name.to_owned()];
        list.extend(fallback.iter().cloned());
        fonts.families.insert(family, list);
    }
    ctx.set_fonts(fonts);

    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.set_theme(Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (TextStyle::Heading, FontId::new(24.0, FontFamily::Name("head".into()))),
            (TextStyle::Body, FontId::proportional(15.5)),
            (TextStyle::Button, FontId::new(15.0, FontFamily::Name("medium".into()))),
            (TextStyle::Small, FontId::proportional(13.5)),
            (TextStyle::Monospace, FontId::monospace(14.0)),
        ].into();
        s.spacing.item_spacing = vec2(8.0, 7.0);
        s.spacing.button_padding = vec2(13.0, 6.0);
        s.spacing.interact_size.y = 32.0;
        s.spacing.icon_width = 22.0;
        s.spacing.icon_width_inner = 12.0;
        s.spacing.scroll = style::ScrollStyle { bar_width: 8.0, floating_width: 5.0, floating_allocated_width: 13.0, dormant_handle_opacity: 0.45, ..style::ScrollStyle::floating() };
        s.interaction.selectable_labels = false;
        s.always_scroll_the_only_direction = true;
        let v = &mut s.visuals;
        v.override_text_color = None;
        v.panel_fill = BG;
        v.window_fill = DEEP;
        v.window_stroke = Stroke::new(1.0, LINE);
        v.window_corner_radius = CornerRadius::same(8);
        v.menu_corner_radius = CornerRadius::same(6);
        v.extreme_bg_color = DEEP;
        v.faint_bg_color = PANEL;
        v.hyperlink_color = ICE;
        v.warn_fg_color = AMBER;
        v.error_fg_color = RED;
        v.selection.bg_fill = ACCENT;
        v.selection.stroke = Stroke::new(1.0, INK);
        let set = |w: &mut style::WidgetVisuals, bg, line, fg| {
            (w.bg_fill, w.weak_bg_fill) = (bg, bg);
            w.bg_stroke = Stroke::new(1.0, line);
            w.fg_stroke = Stroke::new(1.5, fg);
            w.corner_radius = CornerRadius::same(5);
            w.expansion = 0.0;
        };
        set(&mut v.widgets.noninteractive, PANEL, LINE, TEXT);
        set(&mut v.widgets.inactive, PANEL, PANEL, TEXT);
        set(&mut v.widgets.hovered, HOVER, HOVER, TEXT);
        set(&mut v.widgets.active, HOVER, ICE, TEXT);
        set(&mut v.widgets.open, HOVER, LINE, TEXT);
    });
}

/// La interfaz está pensada para 1440 × 860 puntos y crece con la ventana,
/// para que se lea igual de lejos en un monitor grande.
pub fn fit(ctx: &Context) {
    let size = ctx.content_rect().size() * ctx.zoom_factor();
    let zoom = (size.x / 1440.0).min(size.y / 860.0).clamp(0.85, 1.7);
    let zoom = (zoom * 40.0).round() / 40.0;
    if (zoom - ctx.zoom_factor()).abs() > 0.02 {
        ctx.set_zoom_factor(zoom);
    }
}

/// El jugador ha quitado las animaciones.
pub fn still(ctx: &Context) -> bool {
    ctx.global_style().animation_time == 0.0
}
pub fn clock(ctx: &Context) -> f64 {
    ctx.input(|i| i.time)
}
/// Avance de 0 a 1 de una animación que empezó en `from`. Todas acaban: en reposo, la
/// ventana no se redibuja y no le quita nada al juego.
pub fn since(ctx: &Context, from: f64, secs: f32) -> f32 {
    if still(ctx) {
        return 1.0;
    }
    let t = ((clock(ctx) - from) as f32 / secs).clamp(0.0, 1.0);
    if t < 1.0 {
        ctx.request_repaint();
    }
    t
}
/// Rápido al empezar y suave al llegar.
pub fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}
/// Se pasa un poco del final y vuelve.
pub fn pop(t: f32) -> f32 {
    1.0 + 2.7 * (t - 1.0).powi(3) + 1.7 * (t - 1.0).powi(2)
}
/// De 0 a 1 mientras `on`, y de vuelta.
pub fn flip(ctx: &Context, id: Id, on: bool, secs: f32) -> f32 {
    if still(ctx) { f32::from(u8::from(on)) } else { ctx.animate_bool_with_time(id, on, secs) }
}
/// Un valor que va hasta `to` frenando al final. La primera vez ya está allí.
pub fn glide(ctx: &Context, id: Id, to: f32, secs: f32) -> f32 {
    let now = clock(ctx);
    let (from, goal, at) = ctx.data(|d| d.get_temp::<(f32, f32, f64)>(id)).unwrap_or((to, to, now));
    let here = if from == goal { goal } else { from + (goal - from) * ease(since(ctx, at, secs)) };
    if goal != to {
        ctx.data_mut(|d| d.insert_temp(id, (here, to, now)));
        ctx.request_repaint();
        return if still(ctx) { to } else { here };
    }
    ctx.data_mut(|d| d.insert_temp(id, (from, goal, at)));
    here
}
/// Acerca la vista a `goal` un poco en cada fotograma. Devuelve si ha llegado.
pub fn chase(ctx: &Context, zoom: &mut f32, pan: &mut Vec2, goal: (f32, Vec2)) -> bool {
    let k = if still(ctx) { 1.0 } else { 1.0 - (-14.0 * ctx.input(|i| i.stable_dt).min(0.1)).exp() };
    *zoom += (goal.0 - *zoom) * k;
    *pan += (goal.1 - *pan) * k;
    let there = (goal.0 - *zoom).abs() < 0.003 && (goal.1 - *pan).length() < 0.5;
    if there {
        (*zoom, *pan) = goal;
    } else {
        ctx.request_repaint();
    }
    there
}

/// Cifras y texto destacado.
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("strong".into()))
}
/// Títulos.
pub fn serif(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("head".into()))
}
/// El nombre del mapa.
pub fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}
pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}
pub fn head(s: impl Into<String>, size: f32) -> RichText {
    RichText::new(s).font(serif(size))
}
pub fn muted(s: impl Into<String>) -> RichText {
    RichText::new(s).color(MUTED).size(15.0)
}
pub fn title(ui: &mut Ui, s: &str) {
    ui.add_space(14.0);
    ui.label(head(s, 20.0));
}

/// Texto en varias líneas con interlineado ajustado; corta con puntos suspensivos.
pub fn para(ui: &Ui, s: &str, font: FontId, color: Color32, width: f32, rows: usize) -> Arc<Galley> {
    let line = (font.size * 1.3).round();
    let mut job = text::LayoutJob::simple(s.to_owned(), font, color, width);
    job.wrap.max_rows = rows;
    for x in &mut job.sections {
        x.format.line_height = Some(line);
    }
    ui.painter().layout_job(job)
}

/// Botón principal de la pantalla.
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    ui.add(Button::new(RichText::new(text).color(INK).font(bold(15.5))).fill(ACCENT).stroke(Stroke::NONE))
}

/// Fondo de una fila en la que se puede pulsar: una línea fina, y relleno al elegirla.
pub fn row_fill(ui: &Ui, rect: Rect, r: &Response, on: bool) {
    let t = flip(ui.ctx(), r.id.with("fila"), on || r.hovered(), 0.12);
    if t < 1.0 {
        rule(ui, rect);
    }
    ui.painter().rect_filled(rect, 5.0, if on { HOVER } else { PANEL }.gamma_multiply(t));
    focus(ui, rect, r, 5.0);
}
/// Línea fina al pie de una fila.
pub fn rule(ui: &Ui, rect: Rect) {
    ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, LINE));
}
pub fn focus(ui: &Ui, rect: Rect, r: &Response, radius: f32) {
    if r.has_focus() {
        ui.painter().rect_stroke(rect, radius, Stroke::new(2.0, ICE), StrokeKind::Inside);
    }
}

pub fn tag(ui: &mut Ui, text: &str, color: Color32) -> Response {
    Frame::new().fill(Color32::from_white_alpha(18)).corner_radius(4).inner_margin(Margin::symmetric(9, 2))
        .show(ui, |ui| ui.label(RichText::new(text).font(medium(13.5)).color(color))).response
}

pub fn panel(fill: Color32, margin: i8) -> Frame {
    Frame::new().fill(fill).inner_margin(Margin::same(margin))
}
pub fn card(fill: Color32, margin: i8) -> Frame {
    panel(fill, margin).corner_radius(8)
}

/// Controles hundidos, para que se distingan dentro de una ficha.
pub fn sunk(ui: &mut Ui) {
    let w = &mut ui.visuals_mut().widgets;
    (w.inactive.weak_bg_fill, w.inactive.bg_fill, w.inactive.bg_stroke) = (DEEP, DEEP, Stroke::NONE);
    w.noninteractive.weak_bg_fill = DEEP;
}

/// Casilla con texto. El borde hace que se vea también sin marcar.
pub fn toggle(ui: &mut Ui, on: &mut bool, text: impl Into<WidgetText>) -> Response {
    let before = ui.visuals().widgets.clone();
    let w = &mut ui.visuals_mut().widgets;
    w.inactive.bg_stroke = Stroke::new(1.5, EDGE);
    w.hovered.bg_stroke = Stroke::new(1.5, TEXT);
    let r = ui.checkbox(on, text.into());
    ui.visuals_mut().widgets = before;
    r
}

/// Casilla para marcar algo como hecho.
pub fn check(ui: &mut Ui, at: Pos2, size: f32, on: bool, id: Id, name: &str) -> Response {
    let rect = Rect::from_center_size(at, Vec2::splat(size));
    let r = ui.interact(rect.expand(6.0), id, Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, name));
    let line = if on { GREEN } else if r.hovered() || r.has_focus() { TEXT } else { EDGE };
    let fill = if on { GREEN } else if r.hovered() { PANEL } else { Color32::TRANSPARENT };
    let t = flip(ui.ctx(), id.with("marca"), on, 0.22);
    if on && t < 1.0 {
        // Una onda al marcarla.
        ui.painter().rect_stroke(rect.expand(7.0 * t), 4.0 + 5.0 * t, Stroke::new(2.0, GREEN.gamma_multiply(1.0 - t)), StrokeKind::Outside);
    }
    ui.painter().rect(rect, 4.0, fill, Stroke::new(1.6, line), StrokeKind::Inside);
    if on || r.hovered() {
        tick(ui.painter(), at, size / 22.0 * if on { pop(t).max(0.3) } else { 1.0 }, if on { DEEP } else { TEXT });
    }
    r.on_hover_cursor(CursorIcon::PointingHand)
}
pub fn tick(p: &Painter, at: Pos2, k: f32, color: Color32) {
    let mark = vec![at + vec2(-4.6, 0.2) * k, at + vec2(-1.4, 3.6) * k, at + vec2(4.8, -3.6) * k];
    p.line(mark, Stroke::new(2.2 * k, color));
}

/// Para qué sirve un objeto.
#[derive(Clone, Copy, PartialEq)]
pub enum Mark {
    Quest,
    Plant,
    Key,
    Hideout,
}

/// Dibujo pequeño que dice para qué es un objeto: entregar en una misión (una hoja),
/// colocarlo en la raid (una chincheta), abrir una puerta (una llave) o el hideout (una casa).
pub fn mark(p: &Painter, at: Pos2, size: f32, what: Mark) {
    let k = size / 14.0;
    let v = |x: f32, y: f32| at + vec2(x, y) * k;
    match what {
        Mark::Quest => {
            p.rect_filled(Rect::from_min_max(v(-4.5, -6.0), v(4.5, 6.0)), 1.5 * k, BLUE);
            for (y, x) in [(-3.0, 2.6), (0.0, 2.6), (3.0, 0.4)] {
                p.line_segment([v(-2.6, y), v(x, y)], Stroke::new(1.3 * k, DEEP));
            }
        }
        Mark::Plant => {
            p.add(Shape::convex_polygon(vec![v(-4.6, -0.6), v(4.6, -0.6), v(0.0, 6.8)], BLUE, Stroke::NONE));
            p.circle_filled(v(0.0, -2.0), 4.9 * k, BLUE);
            p.circle_filled(v(0.0, -2.0), 1.9 * k, DEEP);
        }
        Mark::Key => {
            p.circle_stroke(v(-3.4, 0.0), 2.7 * k, Stroke::new(1.9 * k, BLUE));
            p.line_segment([v(-0.4, 0.0), v(6.8, 0.0)], Stroke::new(1.9 * k, BLUE));
            for (x, y) in [(3.2, 3.4), (5.9, 4.0)] {
                p.line_segment([v(x, 0.0), v(x, y)], Stroke::new(1.8 * k, BLUE));
            }
        }
        Mark::Hideout => {
            p.add(Shape::convex_polygon(vec![v(0.0, -6.4), v(7.0, 0.0), v(-7.0, 0.0)], TEXT, Stroke::NONE));
            p.rect_filled(Rect::from_min_max(v(-4.6, -0.5), v(4.6, 6.0)), 0.0, TEXT);
            p.rect_filled(Rect::from_min_max(v(-1.5, 2.0), v(1.5, 6.0)), 0.0, DEEP);
        }
    }
}

/// Iconos de la barra superior.
#[derive(Clone, Copy)]
pub enum Glyph<'a> {
    /// Dos flechas en círculo, giradas ese ángulo.
    Refresh(f32),
    /// Una flecha que baja a una bandeja.
    Version,
    /// Un bocadillo con el idioma dentro.
    Speech(&'a str),
    /// Un galón con el nivel dentro.
    Level(&'a str),
    Person,
}

/// Botón de la barra superior: solo el dibujo; `name` sale al pasar el ratón.
pub fn tool(ui: &mut Ui, what: Glyph, name: &str, lit: bool) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(44.0, 38.0), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let t = flip(ui.ctx(), r.id.with("encima"), r.hovered(), 0.12);
    ui.painter().rect_filled(rect, 5.0, if lit { ACCENT } else { PANEL.gamma_multiply(t) });
    focus(ui, rect, &r, 5.0);
    let ink = if lit { INK } else { MUTED.lerp_to_gamma(TEXT, t) };
    let k = 1.0 + 0.06 * t - if r.is_pointer_button_down_on() { 0.12 } else { 0.0 };
    glyph(ui.painter(), rect.center(), k, what, ink);
    r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(name)
}

fn glyph(p: &Painter, c: Pos2, k: f32, what: Glyph, ink: Color32) {
    let v = |x: f32, y: f32| c + vec2(x, y) * k;
    let pen = Stroke::new(2.0 * k, ink);
    match what {
        Glyph::Refresh(turn) => {
            for half in [turn, turn + PI] {
                let at = |a: f32| c + Vec2::angled(half + a) * 8.0 * k;
                p.line((0..=14).map(|i| at(0.25 + i as f32 / 14.0 * (PI - 0.95))).collect(), pen);
                let tip = half + PI - 0.7;
                let (base, out, on) = (at(PI - 0.7), Vec2::angled(tip), Vec2::angled(tip + PI / 2.0));
                p.add(Shape::convex_polygon(vec![base + on * 5.5 * k, base + out * 4.2 * k, base - out * 4.2 * k], ink, Stroke::NONE));
            }
        }
        Glyph::Version => {
            p.line_segment([v(0.0, -8.5), v(0.0, 2.5)], pen);
            p.line(vec![v(-4.8, -2.0), v(0.0, 3.0), v(4.8, -2.0)], pen);
            p.line(vec![v(-8.5, 3.0), v(-8.5, 8.0), v(8.5, 8.0), v(8.5, 3.0)], pen);
        }
        Glyph::Speech(code) => {
            p.rect_stroke(Rect::from_min_max(v(-13.5, -10.5), v(13.5, 7.0)), 4.0 * k, pen, StrokeKind::Middle);
            p.add(Shape::convex_polygon(vec![v(-8.0, 6.5), v(-0.5, 6.5), v(-8.0, 12.5)], ink, Stroke::NONE));
            p.text(v(0.0, -1.7), Align2::CENTER_CENTER, code, bold(13.0 * k), ink);
        }
        Glyph::Level(n) => {
            let edge = vec![v(-12.0, -11.5), v(12.0, -11.5), v(12.0, 4.5), v(0.0, 12.5), v(-12.0, 4.5)];
            p.add(Shape::closed_line(edge, pen));
            p.text(v(0.0, -2.2), Align2::CENTER_CENTER, n, bold(15.0 * k), ink);
        }
        Glyph::Person => {
            p.circle_stroke(v(0.0, -4.5), 4.6 * k, pen);
            p.line((0..=16).map(|i| {
                let a = PI + PI * i as f32 / 16.0;
                v(9.0 * a.cos(), 10.0 + 7.5 * a.sin())
            }).collect(), pen);
        }
    }
}

/// Botón cuadrado pequeño con un signo.
pub fn sign(ui: &mut Ui, at: Pos2, text: &str, on: bool, id: Id, fill: Color32) -> Response {
    let rect = Rect::from_center_size(at, Vec2::splat(24.0));
    let r = ui.interact(rect.expand(4.0), id, if on { Sense::click() } else { Sense::hover() });
    r.widget_info(|| WidgetInfo::labeled(Role::Button, on, text));
    if on {
        let t = flip(ui.ctx(), id.with("encima"), r.hovered(), 0.1);
        let press = if r.is_pointer_button_down_on() { 1.5 } else { 0.0 };
        ui.painter().rect_filled(rect.shrink(press), 4.0, fill.lerp_to_gamma(HOVER, t));
    }
    ui.painter().text(at, Align2::CENTER_CENTER, text, bold(17.0), if on { TEXT } else { EDGE.gamma_multiply(0.6) });
    focus(ui, rect.expand(2.0), &r, 5.0);
    if on { r.on_hover_cursor(CursorIcon::PointingHand) } else { r }
}

pub struct Slot<'a> {
    pub icon: &'a str,
    pub name: &'a str,
    pub have: u32,
    pub need: u32,
    pub fir: bool,
}

pub const SLOT_H: f32 = 102.0;

/// Un objeto con lo que tienes y lo que hace falta. Devuelve cuánto cambia la cantidad guardada.
pub fn slot(ui: &mut Ui, imgs: &mut Images, rect: Rect, s: Slot) -> i32 {
    let ok = s.have >= s.need;
    let pic = Rect::from_min_size(rect.min, Vec2::splat(54.0));
    ui.painter().rect_filled(pic, 4.0, PANEL);
    paint(ui, imgs, s.icon, pic.shrink(2.0), if ok { Color32::from_white_alpha(130) } else { Color32::WHITE });
    done(ui, pic.right_bottom() - vec2(9.0, 9.0), ok, ui.scope_id().with((s.name, "listo")));

    let mut change = 0;
    let left = pic.right() + 10.0;
    for (dx, text, on) in [(12.0, "−", s.have > 0), (44.0, "+", true)] {
        let id = ui.scope_id().with((s.name, text));
        if sign(ui, pos2(left + dx, pic.bottom() - 12.0), text, on, id, PANEL).clicked() {
            change = if text == "+" { 1 } else { -1 };
        }
    }
    let count = Rect::from_min_max(pos2(left, rect.top() - 4.0), pos2(rect.right(), rect.top() + 26.0));
    amount(ui, count, &s, if ok { MUTED } else { AMBER }, &mut change);

    let name = if s.fir { format!("{}, encontrado en raid", s.name) } else { s.name.to_owned() };
    let color = if ok { MUTED } else { TEXT };
    let g = para(ui, &name, FontId::proportional(14.5), color, rect.width(), 2);
    let at = pos2(rect.left(), pic.bottom() + 8.0);
    if g.elided {
        ui.interact(Rect::from_min_size(at, g.size()), ui.scope_id().with((s.name, "nombre")), Sense::hover()).on_hover_text(name);
    }
    ui.painter().galley(at, g, color);
    change
}

/// Marca verde en la esquina de un icono, que salta al completarse.
pub fn done(ui: &Ui, at: Pos2, ok: bool, id: Id) {
    let t = flip(ui.ctx(), id, ok, 0.25);
    if ok {
        let k = pop(t).max(0.1);
        ui.painter().rect_filled(Rect::from_center_size(at, Vec2::splat(18.0 * k)), 4.0, GREEN);
        tick(ui.painter(), at, 0.8 * k, DEEP);
    }
}

/// Cantidad del hueco; se puede arrastrar o pulsar para escribirla.
fn amount(ui: &mut Ui, at: Rect, s: &Slot, ink: Color32, change: &mut i32) {
    let n = |v: u32| crate::ui::quests::thousands(v);
    let (text, tail) = (n(s.have), format!("/{}", n(s.need)));
    let wide = |t: &str, size| ui.painter().layout_no_wrap(t.to_owned(), bold(size), ink).size().x;
    let size = (23.0 * at.width() / wide(&format!("{text}{tail}"), 23.0)).min(23.0);
    let a = wide(&text, size);
    let mut c = ui.new_child(UiBuilder::new().max_rect(at).layout(Layout::left_to_right(Align::Center)).id_salt((s.name, "cantidad")));
    c.style_mut().text_styles.insert(TextStyle::Button, bold(size));
    c.spacing_mut().button_padding = Vec2::ZERO;
    c.spacing_mut().item_spacing.x = 0.0;
    c.spacing_mut().interact_size = vec2(a, 0.0);
    let w = &mut c.visuals_mut().widgets;
    for (v, fg) in [(&mut w.inactive, ink), (&mut w.hovered, ink), (&mut w.active, ink)] {
        (v.weak_bg_fill, v.bg_fill, v.bg_stroke, v.fg_stroke.color) = (Color32::TRANSPARENT, Color32::TRANSPARENT, Stroke::NONE, fg);
    }
    c.visuals_mut().text_edit_bg_color = Some(DEEP);
    c.visuals_mut().override_text_color = Some(ink);
    let mut v = s.have;
    let drag = DragValue::new(&mut v).range(0..=99_999_999).speed((s.need as f64 / 200.0).max(0.05)).update_while_editing(false)
        .custom_formatter(|v, _| crate::ui::quests::thousands(v as u32))
        .custom_parser(|t| t.replace(['.', ' '], "").parse().ok());
    let r = c.add(drag);
    if r.hovered() {
        c.painter().hline(r.rect.x_range(), r.rect.bottom() - 1.0, Stroke::new(2.0, ink));
    }
    r.on_hover_text("Haz clic para escribir cuántos tienes");
    c.label(RichText::new(tail).font(bold(size)).color(ink));
    if v != s.have {
        *change = v as i32 - s.have as i32;
    }
}

/// Suma o quita del alijo; al quitar se empieza por lo no encontrado en raid.
pub fn restock(mut s: Stock, fir: bool, change: i32) -> Stock {
    let n = change.unsigned_abs();
    if change > 0 {
        *(if fir { &mut s.fir } else { &mut s.other }) += n;
    } else {
        let other = if fir { 0 } else { n.min(s.other) };
        s.other -= other;
        s.fir = s.fir.saturating_sub(n - other);
    }
    s
}

/// Dibuja la imagen dentro de `rect` sin deformarla.
pub fn paint(ui: &Ui, imgs: &mut Images, key: &str, rect: Rect, tint: Color32) {
    match imgs.get(key) {
        Ok(Some(t)) => {
            let s = t.resolution_vec2();
            let k = (rect.width() / s.x).min(rect.height() / s.y);
            let r = Rect::from_center_size(rect.center(), s * k);
            ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
        }
        _ => {
            ui.painter().rect_filled(rect, 4.0, DEEP);
        }
    }
}

pub fn icon(ui: &mut Ui, imgs: &mut Images, key: &str, size: f32) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if ui.is_rect_visible(rect) {
        paint(ui, imgs, key, rect, Color32::WHITE);
    }
    r
}

pub fn bar(ui: &mut Ui, width: f32, done: usize, total: usize) {
    let (rect, r) = ui.allocate_exact_size(vec2(width, 5.0), Sense::hover());
    ui.painter().rect_filled(rect, 2.5, PANEL);
    let f = glide(ui.ctx(), r.id.with("barra"), if total == 0 { 0.0 } else { done as f32 / total as f32 }, 0.45);
    ui.painter().rect_filled(Rect::from_min_size(rect.min, vec2(width * f, 5.0)), 2.5, GREEN);
}

/// Contador con botones. Devuelve el valor nuevo si cambia.
pub fn stepper(ui: &mut Ui, value: u32, max: u32) -> Option<u32> {
    let mut v = value;
    ui.horizontal(|ui| {
        sunk(ui);
        ui.spacing_mut().item_spacing.x = 3.0;
        ui.spacing_mut().interact_size.y = 30.0;
        ui.spacing_mut().button_padding.y = 0.0;
        if ui.add_enabled(v > 0, Button::new("−").min_size(vec2(36.0, 30.0))).clicked() {
            v -= 1;
        }
        ui.add_sized([46.0, 30.0], DragValue::new(&mut v).range(0..=max).speed(0.05).update_while_editing(false));
        if ui.add_enabled(v < max, Button::new("+").min_size(vec2(36.0, 30.0))).clicked() {
            v += 1;
        }
    });
    (v != value).then_some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animations_start_and_end_in_place() {
        for f in [ease, pop] {
            assert!(f(0.0).abs() < 1e-5 && (f(1.0) - 1.0).abs() < 1e-5);
        }
        // Al ir a otro valor sale de donde estaba y llega justo.
        let (ctx, id) = (Context::default(), Id::unique("prueba"));
        let at = |time: f64, to: f32| {
            let mut out = 0.0;
            let mut end = ctx.run_ui(RawInput { time: Some(time), ..Default::default() }, |ui| out = glide(ui.ctx(), id, to, 0.5));
            end.textures_delta.clear();
            out
        };
        assert_eq!([at(1.0, 10.0), at(1.1, 10.0), at(1.2, 20.0)], [10.0, 10.0, 10.0]);
        let half = at(1.4, 20.0);
        assert!(half > 10.0 && half < 20.0, "{half}");
        assert_eq!([at(1.8, 20.0), at(5.0, 20.0)], [20.0, 20.0]);
    }

    #[test]
    fn restock_keeps_found_in_raid_for_last() {
        let s = Stock { fir: 2, other: 3 };
        assert_eq!(restock(s, false, 4), Stock { fir: 2, other: 7 });
        assert_eq!(restock(s, true, 1), Stock { fir: 3, other: 3 });
        assert_eq!(restock(s, false, -4), Stock { fir: 1, other: 0 });
        assert_eq!(restock(s, true, -1), Stock { fir: 1, other: 3 });
        assert_eq!(restock(s, true, -9), Stock { fir: 0, other: 3 });
    }
}
