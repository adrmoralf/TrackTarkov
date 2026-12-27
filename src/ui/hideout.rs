//! Módulos del hideout, niveles y materiales.
use super::{Action, Ctx, quests::thousands, theme::*};
use crate::{model::*, progress::*};
use eframe::egui::*;

#[derive(Default)]
pub struct State {
    selected: usize,
}

impl State {
    pub fn show(&mut self, ui: &mut Ui, cx: &mut Ctx) {
        Panel::left("modulos").exact_size(290.0).resizable(false).frame(panel(PANEL, 8)).show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let mut order: Vec<usize> = (0..cx.cat.stations.len()).collect();
                order.sort_by_cached_key(|i| fold(cx.cat.stations[*i].name.get(cx.p.lang)));
                for i in order {
                    self.entry(ui, cx, i);
                }
            });
        });
        CentralPanel::default().frame(panel(BG, 18)).show(ui, |ui| {
            let Some(s) = cx.cat.stations.get(self.selected) else { return };
            ScrollArea::vertical().id_salt(&s.id).auto_shrink(false).show(ui, |ui| detail(ui, cx, self.selected, s));
        });
    }

    fn entry(&mut self, ui: &mut Ui, cx: &mut Ctx, i: usize) {
        let s = &cx.cat.stations[i];
        let (have, on) = (cx.p.station(s), self.selected == i);
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
        r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, s.name.get(cx.p.lang)));
        let fill = if on { Color32::from_rgb(58, 52, 37) } else if r.hovered() { HOVER } else { PANEL };
        ui.painter().rect_filled(rect, 3.0, fill);
        paint(ui, cx.imgs, &s.image, Rect::from_min_size(rect.min + vec2(4.0, 4.0), Vec2::splat(36.0)), Color32::WHITE);
        let color = if have >= s.max() { MUTED } else { TEXT };
        ui.painter().text(rect.left_center() + vec2(50.0, 0.0), Align2::LEFT_CENTER, s.name.get(cx.p.lang), FontId::proportional(14.5), color);
        for n in 0..s.max() {
            let c = pos2(rect.right() - 12.0 - f32::from(s.max() - 1 - n) * 13.0, rect.center().y);
            ui.painter().rect_filled(Rect::from_center_size(c, vec2(9.0, 9.0)), 1.0, if n < have { GREEN } else { Color32::from_rgb(84, 86, 80) });
        }
        if r.clicked() {
            self.selected = i;
        }
    }
}

fn detail(ui: &mut Ui, cx: &mut Ctx, i: usize, s: &Station) {
    let have = cx.p.station(s);
    ui.label(head(s.name.get(cx.lang()), 27.0));
    ui.horizontal(|ui| {
        ui.label(format!("Nivel {have} de {}", s.max()));
        ui.add_space(12.0);
        ui.label(muted("Corregir nivel"));
        if let Some(n) = stepper(ui, u32::from(have), u32::from(s.max())) {
            cx.out.push(Action::Station { station: i, level: n as u8, spend: false });
        }
        ui.label(muted("No descuenta materiales del alijo."));
    });
    if have >= s.max() {
        ui.add_space(12.0);
        ui.label(RichText::new("Este módulo ya está al máximo.").color(GREEN));
    }
    for l in s.levels.iter().filter(|l| l.level > have) {
        ui.add_space(10.0);
        Frame::new().fill(PANEL).corner_radius(4).inner_margin(14).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.push_id(&l.id, |ui| level(ui, cx, i, s, l, l.level == have + 1));
        });
    }
}

fn level(ui: &mut Ui, cx: &mut Ctx, i: usize, s: &Station, l: &StationLevel, next: bool) {
    let blocks = station_blocks(cx.cat, cx.p, l);
    let items = cx.p.station_items(s, l);
    ui.horizontal(|ui| {
        ui.label(head(format!("Nivel {}", l.level), 19.0).color(if next { GOLD } else { MUTED }));
        ui.label(muted(duration(l.seconds)));
        if next {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary(ui, "Marcar como construido").on_hover_text("Descuenta los materiales que tengas apuntados").clicked() {
                    cx.out.push(Action::Station { station: i, level: l.level, spend: true });
                }
            });
        }
    });
    if !blocks.is_empty() {
        ui.label(RichText::new(format!("Antes necesitas: {}", blocks.join(", "))).color(RED));
    }
    if !l.skills.is_empty() {
        let k: Vec<_> = l.skills.iter().map(|(k, n)| format!("{k} {n}")).collect();
        ui.label(muted(format!("Habilidades: {}", k.join(", "))));
    }
    if cx.p.refs_builders && !s.is_stash() && !l.items.is_empty() {
        let known = cx.p.ref_costs.get(&l.id).copied();
        let (mut gp, mut lega) = known.unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            ui.label(muted("Coste con Ref's Builders:"));
            ui.add(DragValue::new(&mut gp).range(0..=99_999).suffix(" monedas GP").update_while_editing(false));
            ui.add(DragValue::new(&mut lega).range(0..=9_999).suffix(" medallas Lega").update_while_editing(false));
            if known.is_none() {
                ui.label(RichText::new("Copia aquí el coste que ves en el juego.").color(GOLD));
            }
        });
        if (gp, lega) != known.unwrap_or_default() {
            cx.out.push(Action::RefCost(l.id.clone(), (gp, lega)));
        }
    }
    for r in &items {
        let stock = cx.p.stock.get(&r.item).copied().unwrap_or_default();
        let have = if r.fir { stock.fir } else { stock.fir + stock.other };
        ui.horizontal(|ui| {
            icon(ui, cx.imgs, cx.cat.items.get(&r.item).map_or("", |i| &i.icon), 36.0);
            let ok = have >= r.count;
            ui.add_sized([110.0, 28.0], Label::new(RichText::new(format!("{} / {}", thousands(have), thousands(r.count))).color(if ok { GREEN } else { TEXT })));
            ui.label(cx.cat.item_name(&r.item, cx.p.lang));
            if r.fir {
                tag(ui, "Encontrado en raid", GOLD);
            }
        });
    }
    if items.is_empty() && !cx.p.refs_builders {
        ui.label(muted("No necesita materiales."));
    }
}

fn duration(s: u64) -> String {
    match (s / 3600, s % 3600 / 60) {
        (0, 0) => "Inmediato".into(),
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}
