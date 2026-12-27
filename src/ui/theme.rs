//! Colores, tipografía y piezas pequeñas compartidas.
use crate::images::Images;
use eframe::egui::*;
use std::sync::Arc;

pub const BG: Color32 = Color32::from_rgb(17, 18, 18);
pub const PANEL: Color32 = Color32::from_rgb(24, 25, 25);
pub const RAISED: Color32 = Color32::from_rgb(34, 36, 35);
pub const HOVER: Color32 = Color32::from_rgb(44, 46, 44);
pub const LINE: Color32 = Color32::from_rgb(52, 54, 51);
pub const TEXT: Color32 = Color32::from_rgb(214, 211, 195);
pub const MUTED: Color32 = Color32::from_rgb(150, 149, 138);
pub const GOLD: Color32 = Color32::from_rgb(201, 176, 122);
pub const GREEN: Color32 = Color32::from_rgb(133, 171, 112);
pub const RED: Color32 = Color32::from_rgb(211, 110, 92);
pub const BLUE: Color32 = Color32::from_rgb(120, 168, 190);

pub fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let mut head = Vec::new();
    for (name, file) in [("bahnschrift", "bahnschrift.ttf"), ("segoe", "segoeui.ttf")] {
        let root = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        if let Ok(bytes) = std::fs::read(format!("{root}\\Fonts\\{file}")) {
            fonts.font_data.insert(name.into(), Arc::new(FontData::from_owned(bytes)));
            head.push(name.to_owned());
        }
    }
    let body = fonts.families.entry(FontFamily::Proportional).or_default();
    if head.iter().any(|f| f == "segoe") {
        body.insert(0, "segoe".into());
    }
    head.extend(body.iter().cloned());
    fonts.families.insert(FontFamily::Name("head".into()), head);
    ctx.set_fonts(fonts);

    ctx.set_theme(Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (TextStyle::Heading, FontId::new(22.0, FontFamily::Name("head".into()))),
            (TextStyle::Body, FontId::proportional(14.5)),
            (TextStyle::Button, FontId::proportional(14.0)),
            (TextStyle::Small, FontId::proportional(12.5)),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ].into();
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(10.0, 5.0);
        s.spacing.interact_size.y = 28.0;
        s.interaction.selectable_labels = false;
        let v = &mut s.visuals;
        v.override_text_color = None;
        v.panel_fill = BG;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0, LINE);
        v.extreme_bg_color = Color32::from_rgb(12, 13, 13);
        v.faint_bg_color = PANEL;
        v.hyperlink_color = GOLD;
        v.selection.bg_fill = Color32::from_rgb(82, 72, 48);
        v.selection.stroke = Stroke::new(1.0, GOLD);
        let r = CornerRadius::same(3);
        let set = |w: &mut style::WidgetVisuals, bg, line, fg| {
            (w.bg_fill, w.weak_bg_fill) = (bg, bg);
            w.bg_stroke = Stroke::new(1.0, line);
            w.fg_stroke = Stroke::new(1.0, fg);
            w.corner_radius = r;
            w.expansion = 0.0;
        };
        set(&mut v.widgets.noninteractive, PANEL, LINE, TEXT);
        set(&mut v.widgets.inactive, RAISED, LINE, TEXT);
        set(&mut v.widgets.hovered, HOVER, MUTED, TEXT);
        set(&mut v.widgets.active, HOVER, GOLD, GOLD);
        set(&mut v.widgets.open, HOVER, MUTED, TEXT);
    });
}

pub fn head(s: impl Into<String>, size: f32) -> RichText {
    RichText::new(s).font(FontId::new(size, FontFamily::Name("head".into())))
}
pub fn muted(s: impl Into<String>) -> RichText {
    RichText::new(s).color(MUTED).size(13.0)
}

/// Botón principal de la pantalla.
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    ui.add(Button::new(RichText::new(text).color(BG).strong()).fill(GOLD).stroke(Stroke::NONE))
}

pub fn tag(ui: &mut Ui, text: &str, color: Color32) -> Response {
    Frame::new().stroke(Stroke::new(1.0, color.gamma_multiply(0.55))).corner_radius(3).inner_margin(Margin::symmetric(6, 1))
        .show(ui, |ui| ui.label(RichText::new(text).size(12.0).color(color))).response
}

pub fn panel(fill: Color32, margin: i8) -> Frame {
    Frame::new().fill(fill).inner_margin(Margin::same(margin))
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
            ui.painter().rect_filled(rect, 3.0, RAISED);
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
    let (rect, _) = ui.allocate_exact_size(vec2(width, 4.0), Sense::hover());
    ui.painter().rect_filled(rect, 2.0, LINE);
    let f = if total == 0 { 0.0 } else { done as f32 / total as f32 };
    ui.painter().rect_filled(Rect::from_min_size(rect.min, vec2(width * f, 4.0)), 2.0, GREEN);
}

/// Contador con botones. Devuelve el valor nuevo si cambia.
pub fn stepper(ui: &mut Ui, value: u32, max: u32) -> Option<u32> {
    let mut v = value;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if ui.add_enabled(v > 0, Button::new("−").min_size(vec2(28.0, 28.0))).clicked() {
            v -= 1;
        }
        ui.add_sized([46.0, 28.0], DragValue::new(&mut v).range(0..=max).speed(0.05).update_while_editing(false));
        if ui.add_enabled(v < max, Button::new("+").min_size(vec2(28.0, 28.0))).clicked() {
            v += 1;
        }
    });
    (v != value).then_some(v)
}
