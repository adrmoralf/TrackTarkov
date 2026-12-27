//! Objetos que hay que guardar para misiones y hideout.
use super::{Action, Ctx, quests::thousands, theme::*};
use crate::{model::*, progress::*};
use eframe::egui::*;

pub struct State {
    search: String,
    filter: NeedFilter,
    hide_ready: bool,
    only_fir: bool,
    money: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            search: String::new(),
            filter: NeedFilter { tasks: true, hideout: true, only_now: false },
            hide_ready: false, only_fir: false, money: false,
        }
    }
}

const ROW: f32 = 66.0;

impl State {
    pub fn show(&mut self, ui: &mut Ui, cx: &mut Ctx) {
        CentralPanel::default().frame(panel(BG, 14)).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(TextEdit::singleline(&mut self.search).hint_text("Buscar objeto").desired_width(260.0));
                ui.checkbox(&mut self.filter.tasks, "Misiones");
                ui.checkbox(&mut self.filter.hideout, "Hideout");
                ui.separator();
                ui.checkbox(&mut self.filter.only_now, "Solo lo que puedo hacer ya")
                    .on_hover_text("Misiones disponibles y el siguiente nivel de cada módulo");
                ui.checkbox(&mut self.only_fir, "Solo encontrados en raid");
                ui.checkbox(&mut self.hide_ready, "Ocultar los que ya tengo");
                ui.checkbox(&mut self.money, "Incluir dinero");
            });
            ui.add_space(4.0);
            let (needle, lang) = (fold(self.search.trim()), cx.lang());
            let mut list: Vec<(Need, u32)> = needs(cx.cat, cx.p, cx.d, self.filter).into_iter().filter(|n| {
                (self.money || !n.items.iter().any(|i| is_money(i)))
                    && (!self.only_fir || n.fir > 0)
                    && (needle.is_empty() || n.items.iter().filter_map(|i| cx.cat.items.get(i)).any(|i| i.name.matches(&needle)))
            }).map(|n| {
                let (a, b) = n.missing(stock(cx, &n.key));
                (n, a + b)
            }).filter(|(_, m)| !self.hide_ready || *m > 0).collect();
            list.sort_by_cached_key(|(n, m)| (*m == 0, n.items.len() > 1, fold(&label(cx.cat, n, lang))));

            let ready = list.iter().filter(|(_, m)| *m == 0).count();
            ui.label(muted(format!("{} objetos distintos, {ready} ya reunidos", list.len())));
            if self.filter.hideout && cx.p.refs_builders && missing_costs(cx) > 0 {
                ui.label(RichText::new(format!(
                    "Faltan por anotar los costes de Ref's Builders de {} niveles del hideout. Puedes añadirlos en la pestaña Hideout.", missing_costs(cx)
                )).color(GOLD));
            }
            if list.is_empty() {
                ui.add_space(30.0);
                ui.vertical_centered(|ui| ui.label("No falta ningún objeto con estos filtros."));
                return;
            }
            ui.spacing_mut().item_spacing.y = 4.0;
            ScrollArea::vertical().auto_shrink(false).show_rows(ui, ROW, list.len(), |ui, range| {
                for (n, m) in &list[range] {
                    row(ui, cx, n, *m == 0);
                }
            });
        });
    }
}

fn missing_costs(cx: &Ctx) -> usize {
    cx.cat.stations.iter().filter(|s| !s.is_stash())
        .flat_map(|s| s.levels.iter().filter(|l| l.level > cx.p.station(s)))
        .filter(|l| !l.items.is_empty() && !cx.p.ref_costs.contains_key(&l.id)).count()
}

fn stock(cx: &Ctx, key: &str) -> Stock {
    cx.p.stock.get(key).copied().unwrap_or_default()
}

fn label(cat: &Catalog, n: &Need, lang: Lang) -> String {
    match n.items.as_slice() {
        [one] => cat.item_name(one, lang).to_owned(),
        many if many.len() <= 3 => many.iter().map(|i| cat.item_name(i, lang)).collect::<Vec<_>>().join(" o "),
        many => format!("Cualquiera de {} objetos ({}…)", many.len(), cat.item_name(&many[0], lang)),
    }
}

fn row(ui: &mut Ui, cx: &mut Ctx, n: &Need, ready: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    ui.painter().rect_filled(rect, 3.0, PANEL);
    if ready {
        ui.painter().rect_filled(Rect::from_min_size(rect.min, vec2(3.0, ROW)), 0.0, GREEN);
    }
    let pic = Rect::from_min_size(rect.min + vec2(12.0, 8.0), Vec2::splat(50.0));
    paint(ui, cx.imgs, cx.cat.items.get(&n.items[0]).map_or("", |i| &i.icon), pic, Color32::WHITE);

    let split = rect.right() - 420.0;
    let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(pic.right() + 12.0, rect.top() + 9.0), pos2(split - 10.0, rect.bottom()))));
    c.spacing_mut().item_spacing.y = 2.0;
    let lang = cx.lang();
    c.add(Label::new(RichText::new(label(cx.cat, n, lang)).size(15.0).color(if ready { MUTED } else { TEXT })).truncate());
    let src: Vec<String> = n.sources.iter().map(|(s, k, fir)| {
        let name = match s {
            Source::Task(i) => cx.cat.tasks[*i].name.get(lang).to_owned(),
            Source::Station(i, l) => format!("{} {l}", cx.cat.stations[*i].name.get(lang)),
        };
        format!("{name} ({}{})", thousands(*k), if *fir { " en raid" } else { "" })
    }).collect();
    c.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 20.0;
        let r = ui.add(Label::new(muted(src.join(", "))).truncate().sense(Sense::click())).on_hover_text(src.join("\n"));
        let first = n.sources.iter().find_map(|(s, ..)| if let Source::Task(i) = s { Some(*i) } else { None });
        if let Some(i) = first && r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            cx.out.push(Action::Open(i));
        }
    });

    let s = stock(cx, &n.key);
    let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(split, rect.top() + 6.0), rect.max - vec2(8.0, 4.0))).layout(Layout::left_to_right(Align::Min)));
    let mut next = s;
    c.push_id(&n.key, |ui| {
        ui.allocate_ui(vec2(200.0, ROW), |ui| if n.fir > 0 {
            counter(ui, "En raid", &mut next.fir, n.fir);
        } else {
            ui.add_space(200.0);
        });
        if n.other > 0 {
            counter(ui, "Cualquiera", &mut next.other, n.other);
        }
    });
    if next != s {
        cx.out.push(Action::Stock(n.key.clone(), next));
    }
}

fn counter(ui: &mut Ui, name: &str, have: &mut u32, need: u32) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.push_id(name, |ui| {
            let color = if *have >= need { GREEN } else { MUTED };
            ui.label(RichText::new(format!("{name}: {} de {}", thousands(*have), thousands(need))).size(12.5).color(color));
            if let Some(v) = stepper(ui, *have, 99_999_999) {
                *have = v;
            }
        });
    });
}
