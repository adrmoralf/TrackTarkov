//! Objetos y llaves que faltan para misiones y hideout, solo con su icono y la cantidad.
use super::{Action, Ctx, quests::thousands, theme::*};
use crate::{model::*, progress::*};
use eframe::egui::*;

pub struct State {
    search: String,
    filter: NeedFilter,
    show_ready: bool,
    only_fir: bool,
    money: bool,
    /// Objeto con la ficha abierta: no desaparece al completarlo.
    open: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            search: String::new(),
            filter: NeedFilter { give: true, plant: true, keys: true, hideout: true, only_now: false },
            show_ready: false, only_fir: false, money: false, open: None,
        }
    }
}

const TILE: f32 = 70.0;
const GAP: f32 = 8.0;

impl State {
    pub fn show(&mut self, ui: &mut Ui, cx: &mut Ctx) {
        CentralPanel::default().frame(panel(BG, 0).inner_margin(Margin { left: 20, right: 12, top: 16, bottom: 0 })).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(TextEdit::singleline(&mut self.search).hint_text("Buscar objeto").desired_width(240.0));
                ui.add_space(6.0);
                for (on, what, name) in [
                    (&mut self.filter.give, Mark::Quest, "Entregar"), (&mut self.filter.plant, Mark::Plant, "Colocar"),
                    (&mut self.filter.keys, Mark::Key, "Llaves"), (&mut self.filter.hideout, Mark::Hideout, "Hideout"),
                ] {
                    toggle(ui, on, name).on_hover_text(match what {
                        Mark::Quest => "Objetos que se entregan en una misión",
                        Mark::Plant => "Objetos que hay que dejar en un sitio durante la raid",
                        Mark::Key => "Llaves que hacen falta para una misión",
                        Mark::Hideout => "Materiales para los módulos",
                    });
                    symbol(ui, what);
                    ui.add_space(8.0);
                }
                ui.separator();
                toggle(ui, &mut self.filter.only_now, "Solo lo que puedo hacer ya")
                    .on_hover_text("Misiones disponibles y el siguiente nivel de cada módulo");
                toggle(ui, &mut self.only_fir, "Solo encontrados en raid");
                toggle(ui, &mut self.show_ready, "Ver también los reunidos");
                toggle(ui, &mut self.money, "Incluir dinero");
            });
            ui.add_space(4.0);
            let needle = fold(self.search.trim());
            let mut list: Vec<(Need, bool)> = needs(cx.cat, cx.p, cx.d, self.filter).into_iter().filter(|n| {
                (self.money || !n.items.iter().any(|i| is_money(i)))
                    && (!self.only_fir || n.fir > 0)
                    && (needle.is_empty() || n.items.iter().filter_map(|i| cx.cat.items.get(i)).any(|i| i.name.matches(&needle)))
            }).map(|n| {
                let ready = left(cx, &n) == 0;
                (n, ready)
            }).filter(|(n, ready)| !ready || self.show_ready || self.open.as_ref() == Some(&n.key)).collect();
            list.sort_by_cached_key(|(n, ready)| (self.show_ready && *ready, !n.is_for(Use::Key), n.items.len() > 1, fold(&label(cx.cat, n))));

            let count = list.iter().filter(|(_, ready)| !ready).count();
            ui.horizontal(|ui| {
                ui.label(muted(if count == 1 { "Falta 1 objeto.".into() } else { format!("Faltan {count} objetos distintos.") }));
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                tick(ui.painter(), rect.center(), 0.9, ICE);
                ui.label(muted("Encontrado en raid"));
            });
            if self.filter.hideout && cx.p.refs_builders && missing_costs(cx) > 0 {
                ui.label(RichText::new(format!(
                    "Faltan por anotar los costes de Ref's Builders de {} niveles del hideout. Puedes añadirlos en la pestaña Hideout.", missing_costs(cx)
                )).color(AMBER));
            }
            if list.is_empty() {
                ui.add_space(30.0);
                ui.vertical_centered(|ui| ui.label("No falta ningún objeto con estos filtros."));
                return;
            }
            ui.add_space(4.0);
            ui.spacing_mut().item_spacing = Vec2::splat(GAP);
            let per = ((ui.available_width() - 14.0 + GAP) / (TILE + GAP)).floor().max(1.0) as usize;
            // El hueco sobrante se reparte entre los iconos.
            let gap = (ui.available_width() - 14.0 - TILE * per as f32) / (per as f32 - 1.0).max(1.0);
            ui.spacing_mut().item_spacing.x = gap.clamp(GAP, 2.0 * GAP);
            let mut open = None;
            ScrollArea::vertical().id_salt("objetos").auto_shrink(false).show_rows(ui, TILE, list.len().div_ceil(per), |ui, range| {
                for line in list.chunks(per).skip(range.start).take(range.len()) {
                    ui.horizontal(|ui| {
                        for (n, _) in line {
                            if tile(ui, cx, n, "lista") {
                                open = Some(n.key.clone());
                            }
                        }
                    });
                }
            });
            self.open = open;
        });
    }
}

fn missing_costs(cx: &Ctx) -> usize {
    cx.cat.stations.iter().filter(|s| !s.is_stash())
        .flat_map(|s| s.levels.iter().filter(|l| l.level > cx.p.station(s)))
        .filter(|l| !l.items.is_empty() && !cx.p.ref_costs.contains_key(&l.id)).count()
}

/// Unidades que faltan por conseguir.
fn left(cx: &Ctx, n: &Need) -> u32 {
    let (fir, other) = n.missing(n.stock(cx.p));
    fir + other
}

fn label(cat: &Catalog, n: &Need) -> String {
    match n.items.as_slice() {
        [one] => cat.item_name(one).to_owned(),
        many if many.len() <= 3 => many.iter().map(|i| cat.item_name(i)).collect::<Vec<_>>().join(" o "),
        many => format!("Cualquiera de {} objetos", many.len()),
    }
}

fn mark_of(how: Use) -> Mark {
    match how {
        Use::Key => Mark::Key,
        Use::Plant => Mark::Plant,
        Use::Give => Mark::Quest,
        Use::Build => Mark::Hideout,
    }
}

fn symbol(ui: &mut Ui, what: Mark) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
    mark(ui.painter(), rect.center(), 14.0, what);
}

/// Icono con lo que falta; al pulsarlo se abre su ficha. Devuelve si está abierta.
pub fn tile(ui: &mut Ui, cx: &mut Ctx, n: &Need, place: &str) -> bool {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(TILE), Sense::hover());
    let r = ui.interact(rect, Id::unique(("objeto", place, &n.key)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let (name, left) = (label(cx.cat, n), left(cx, n));
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{name}, faltan {left}")));
    // Muchas llaves tienen casi el mismo dibujo.
    let r = r.on_hover_text(&name);
    let popup = Popup::from_toggle_button_response(&r).close_behavior(PopupCloseBehavior::CloseOnClickOutside);
    let open = popup.is_open();

    let p = ui.painter().clone();
    let over = flip(ui.ctx(), r.id.with("encima"), open || r.hovered(), 0.12);
    let fill = PANEL.lerp_to_gamma(HOVER, over);
    if n.items.len() > 1 {
        // Una segunda ficha detrás: sirve más de un objeto.
        p.rect_filled(rect.translate(vec2(3.0, -3.0)), 5.0, LINE);
        p.rect_stroke(rect, 5.0, Stroke::new(1.5, BG), StrokeKind::Outside);
    }
    p.rect_filled(rect, 5.0, fill);
    paint(ui, cx.imgs, cx.cat.item_icon(&n.items[0]), rect.shrink(6.0 - 3.0 * over), if left == 0 { Color32::from_white_alpha(110) } else { Color32::WHITE });
    if open {
        p.rect_stroke(rect, 5.0, Stroke::new(2.0, ACCENT), StrokeKind::Inside);
    }
    focus(ui, rect, &r, 5.0);

    // Para qué es, arriba a la izquierda.
    let marks: Vec<Mark> = [Use::Key, Use::Plant, Use::Give, Use::Build].into_iter().filter(|u| n.is_for(*u)).map(mark_of).collect();
    if !marks.is_empty() {
        let back = Rect::from_min_size(rect.min, vec2(4.0 + 17.0 * marks.len() as f32, 19.0));
        p.rect_filled(back, CornerRadius { nw: 5, ne: 0, sw: 0, se: 5 }, DEEP);
        for (k, m) in marks.into_iter().enumerate() {
            mark(&p, back.min + vec2(10.5 + 17.0 * k as f32, 9.5), 12.0, m);
        }
    }

    // Lo que falta, abajo a la derecha.
    done(ui, rect.right_bottom() - vec2(11.0, 11.0), left == 0, r.id.with("listo"));
    if left > 0 {
        let g = p.layout_no_wrap(short(left), bold(16.0), TEXT);
        let fir = if n.fir > 0 { 15.0 } else { 0.0 };
        let back = Rect::from_min_max(rect.max - vec2(g.size().x + fir + 11.0, 23.0), rect.max);
        p.rect_filled(back, CornerRadius { nw: 5, ne: 0, sw: 0, se: 5 }, DEEP);
        if n.fir > 0 {
            tick(&p, back.left_center() + vec2(11.0, 0.0), 0.75, ICE);
        }
        p.galley(pos2(back.right() - 6.0 - g.size().x, back.center().y - g.size().y / 2.0), g, TEXT);
    }

    let frame = Frame::popup(ui.style()).fill(PANEL).stroke(Stroke::new(1.0, EDGE)).inner_margin(Margin::same(14));
    popup.width(310.0).frame(frame).show(|ui| details(ui, cx, n, &name)).is_some()
}

fn details(ui: &mut Ui, cx: &mut Ctx, n: &Need, name: &str) {
    ui.set_width(310.0);
    ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
    ui.add(Label::new(head(name, 19.0)).wrap());
    if n.items.len() > 3 {
        let mut names: Vec<&str> = n.items.iter().take(8).map(|i| cx.cat.item_name(i)).collect();
        let more = format!("y {} más", n.items.len().saturating_sub(8));
        if n.items.len() > 8 {
            names.push(&more);
        }
        ui.add(Label::new(muted(names.join(", "))).wrap());
    }
    let s = n.stock(cx.p);
    let mut next = s;
    ui.horizontal(|ui| {
        if n.fir > 0 {
            counter(ui, "En raid", &mut next.fir, n.fir);
        }
        if n.other > 0 {
            counter(ui, if n.sources.iter().all(|s| s.how == Use::Key) && !n.sources.is_empty() { "Tengo" } else { "Cualquiera" }, &mut next.other, n.other);
        }
    });
    if next != s {
        let (key, next) = n.store(cx.p, next);
        cx.out.push(Action::Stock(key, next));
    }
    if !n.sources.is_empty() {
        ui.add_space(2.0);
        ScrollArea::vertical().max_height(230.0).show(ui, |ui| {
            ui.spacing_mut().interact_size.y = 22.0;
            for s in &n.sources {
                ui.horizontal(|ui| {
                    let (text, go) = match &s.from {
                        Source::Task(i) => (cx.cat.tasks[*i].name.en.clone(), Action::Open(*i)),
                        Source::Station(i, l) => (format!("{} {l}", cx.cat.stations[*i].name.en), Action::Module(*i)),
                    };
                    symbol(ui, mark_of(s.how));
                    if s.how != Use::Key {
                        ui.label(RichText::new(thousands(s.count)).font(bold(15.0)));
                    }
                    if s.fir {
                        let (rect, r) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                        tick(ui.painter(), rect.center(), 0.75, ICE);
                        r.on_hover_text("Encontrado en raid");
                    }
                    if ui.add(Link::new(text)).clicked() {
                        cx.out.push(go);
                        ui.close();
                    }
                    match s.how {
                        Use::Key => { ui.label(muted("abre la zona")); }
                        Use::Plant => { ui.label(muted("para colocar")); }
                        Use::Give | Use::Build => {}
                    }
                });
            }
        });
    }
}

/// 1.500.000 no cabe en un icono: 1,5M.
fn short(n: u32) -> String {
    let cut = |n: f64, unit: &str| format!("{}{unit}", ((n * 10.0).round() / 10.0).to_string().replace('.', ","));
    match n {
        0..10_000 => thousands(n),
        10_000..1_000_000 => cut((f64::from(n) / 1e3).floor(), "k"),
        _ => cut(f64::from(n) / 1e6, "M"),
    }
}

fn counter(ui: &mut Ui, name: &str, have: &mut u32, need: u32) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.push_id(name, |ui| {
            let color = if *have >= need { GREEN } else { AMBER };
            ui.label(RichText::new(format!("{name}: {} de {}", thousands(*have), thousands(need))).font(medium(14.0)).color(color));
            if let Some(v) = stepper(ui, *have, 99_999_999) {
                *have = v;
            }
        });
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn big_amounts_fit_in_an_icon() {
        let s = [7, 1_500, 25_900, 1_500_000, 2_000_000].map(super::short);
        assert_eq!(s, ["7", "1.500", "25k", "1,5M", "2M"]);
    }
}
