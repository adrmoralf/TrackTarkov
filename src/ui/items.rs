//! Objetos y llaves que faltan para misiones y hideout, solo con su icono y la cantidad; y los
//! que hay que guardar para más adelante.
use super::{Action, Ctx, hideout::duration, quests::thousands, theme::*};
use crate::{market::{self, Offer, Way}, model::*, progress::*};
use eframe::egui::*;

pub struct State {
    /// Se ven los que no hay que vender.
    keep: bool,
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
            keep: false,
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
                ui.selectable_value(&mut self.keep, false, "Me faltan");
                ui.selectable_value(&mut self.keep, true, "No vender").on_hover_text("Lo que te van a pedir las misiones, de lo más próximo a lo más lejano");
                ui.add_space(6.0);
                ui.add(TextEdit::singleline(&mut self.search).id_salt("buscar").hint_text("Buscar objeto").desired_width(240.0));
                ui.add_space(6.0);
                if self.keep {
                    toggle(ui, &mut self.only_fir, "Solo encontrados en raid");
                    return;
                }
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
            if self.keep {
                self.later(ui, cx, &needle);
                return;
            }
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
                let (sum, known, all) = bill(cx, &list);
                if known > 0 {
                    ui.add_space(10.0);
                    ui.label(muted(format!("Comprar {known} de los {all} que no tienen que ser de raid: unos {} ₽", short(sum))))
                        .on_hover_text("Solo cuenta los que tienen precio en el mercado o en un comerciante. Precios de temporada, de tarkov.dev");
                }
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
            let (per, gap) = fill(ui);
            ui.spacing_mut().item_spacing.x = gap;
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

/// Hasta qué distancia llega cada grupo y cómo se llama.
const GROUPS: [(u32, &str, &str); 4] = [
    (0, "Ahora", "Los piden misiones que ya puedes hacer"),
    (2, "Muy pronto", "A 1 o 2 misiones o niveles"),
    (8, "Más adelante", "A entre 3 y 8 misiones o niveles, o a un nivel de lealtad"),
    (u32::MAX, "Para el final", "Más lejos todavía"),
];

impl State {
    /// Lo que piden las misiones, por lo cerca que están.
    fn later(&mut self, ui: &mut Ui, cx: &mut Ctx, needle: &str) {
        let waits = waits(cx.cat, cx.p, cx.d);
        let far = |n: &Need| n.sources.iter().filter_map(|s| match s.from {
            Source::Task(i) if cx.d.status[i] == Status::Available => Some(0),
            Source::Task(i) => Some(waits[i].rank(cx.p.level)),
            Source::Station(..) => None,
        }).min().unwrap_or(u32::MAX);
        let mut list: Vec<(u32, Need)> = needs(cx.cat, cx.p, cx.d, NeedFilter { give: true, plant: true, keys: false, hideout: false, only_now: false }).into_iter()
            .filter(|n| !n.items.iter().any(|i| is_money(i)) && (!self.only_fir || n.fir > 0))
            .filter(|n| needle.is_empty() || n.items.iter().filter_map(|i| cx.cat.items.get(i)).any(|i| i.name.matches(needle)))
            .map(|n| (far(&n), n)).collect();
        list.sort_by_cached_key(|(far, n)| (*far, n.fir == 0, fold(&label(cx.cat, n))));
        ui.horizontal(|ui| {
            ui.label(muted("El número es lo que te falta; atenuados, los que ya has reunido: tampoco los vendas."));
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            tick(ui.painter(), rect.center(), 0.9, ICE);
            ui.label(muted("Encontrado en raid. El hideout no cuenta aquí."));
        });
        if list.is_empty() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| ui.label("Ninguna misión pide nada con estos filtros."));
            return;
        }
        ScrollArea::vertical().id_salt("no vender").auto_shrink(false).show(ui, |ui| {
            let (per, gap) = fill(ui);
            let mut from = 0;
            for (top, name, about) in GROUPS {
                let n = list[from..].iter().take_while(|(far, _)| *far <= top).count();
                let group = &list[from..from + n];
                from += n;
                if group.is_empty() {
                    continue;
                }
                ui.spacing_mut().item_spacing = vec2(8.0, GAP);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(head(name, 19.0));
                    ui.label(muted(format!("{about}. {n} objeto{}", if n == 1 { "" } else { "s" })));
                });
                ui.spacing_mut().item_spacing.x = gap;
                for line in group.chunks(per) {
                    // Las filas que no se ven solo ocupan su sitio.
                    let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), TILE));
                    if !ui.is_rect_visible(row) {
                        ui.allocate_exact_size(row.size(), Sense::hover());
                        continue;
                    }
                    ui.horizontal(|ui| {
                        for (_, n) in line {
                            tile(ui, cx, n, "no vender");
                        }
                    });
                }
            }
            ui.add_space(14.0);
        });
    }
}

/// Cuántos iconos caben en una fila y con cuánto hueco: el que sobra se reparte.
fn fill(ui: &Ui) -> (usize, f32) {
    let w = ui.available_width() - 14.0;
    let per = ((w + GAP) / (TILE + GAP)).floor().max(1.0);
    (per as usize, ((w - TILE * per) / (per - 1.0).max(1.0)).clamp(GAP, 2.0 * GAP))
}

/// "tras 2 misiones, nivel 20", para una misión que aún no se puede empezar.
fn when(cat: &Catalog, w: Wait, level: u32) -> String {
    let mut out = Vec::new();
    match w.tasks {
        0 => {}
        1 => out.push("tras 1 misión".to_owned()),
        n => out.push(format!("tras {n} misiones")),
    }
    if w.level > level {
        out.push(format!("nivel {}", w.level));
    }
    if let Some((t, n, _)) = w.loyalty {
        out.push(format!("{} NL{n}", cat.traders[t].name));
    }
    if out.is_empty() { "aún bloqueada".to_owned() } else { out.join(", ") }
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

/// Rublos para comprar lo que falta, cuántos objetos tienen precio y cuántos se podrían comprar.
fn bill(cx: &Ctx, list: &[(Need, bool)]) -> (u32, usize, usize) {
    let (mut sum, mut known, mut all) = (0.0, 0, 0);
    for (n, _) in list.iter().filter(|(n, ready)| !ready && !n.items.iter().any(|i| is_money(i))) {
        let (_, other) = n.missing(n.stock(cx.p));
        if other == 0 {
            continue;
        }
        all += 1;
        if let Some(each) = n.items.iter().filter_map(|i| market::price(cx.cat, cx.p, i)).min_by(f64::total_cmp) {
            sum += each * f64::from(other);
            known += 1;
        }
    }
    (sum as u32, known, all)
}

/// Formas que se enseñan; el resto casi nunca interesa.
const WAYS: usize = 5;

/// Dónde comprar, cambiar o fabricar lo que falta.
fn ways(ui: &mut Ui, cx: &mut Ctx, n: &Need) {
    let (fir, other) = n.missing(n.stock(cx.p));
    if fir + other == 0 || n.items.iter().any(|i| is_money(i)) {
        return;
    }
    let (cat, p) = (cx.cat, cx.p);
    let mut list: Vec<(&String, Offer)> = n.items.iter().flat_map(|i| market::offers(cat, p, i).into_iter().map(move |o| (i, o)))
        .filter(|(_, o)| other > 0 || o.counts_as_found()).collect();
    list.sort_by(|a, b| market::rank(&a.1).partial_cmp(&market::rank(&b.1)).unwrap_or(std::cmp::Ordering::Equal));
    ui.add_space(4.0);
    ui.label(RichText::new("Cómo conseguirlo").font(medium(15.5)));
    if fir > 0 {
        let text = if other > 0 { "Para los que piden encontrado en raid solo vale buscarlos o fabricarlos." } else { "Pide encontrado en raid: hay que buscarlo o fabricarlo." };
        ui.add(Label::new(muted(text)).wrap());
    }
    if list.is_empty() {
        if other > 0 {
            ui.label(muted("Sin ofertas conocidas: búscalo en raid."));
        } else {
            ui.label(muted("No se puede fabricar."));
        }
        return;
    }
    let more = list.len().saturating_sub(WAYS);
    for (k, (item, o)) in list.into_iter().take(WAYS).enumerate() {
        let open = o.lacks.is_empty();
        let mut name = match o.way {
            Way::Flea => "Mercado".to_owned(),
            Way::Shop(s) => format!("{} NL{}", cat.trader_name(&s.trader), s.ll),
            Way::Make(r) => match &r.make {
                Make::Craft { station, level, seconds } => {
                    let place = cat.stations.iter().find(|s| s.id == *station).map_or("Hideout", |s| s.name.en.as_str());
                    format!("Fabricar en {place} {level}, {}", duration(*seconds))
                }
                Make::Barter { trader, ll } => format!("Cambiar con {} NL{ll}", cat.trader_name(trader)),
            },
        };
        if n.items.len() > 1 {
            name = format!("{}: {name}", cat.item_name(item));
        }
        let price = match o.way {
            Way::Flea => Some(coins(cat.items.get(item).map_or(0, |i| i.flea), &cat.flea_currency)),
            Way::Shop(s) => Some(coins(s.price, &s.currency)),
            Way::Make(_) => o.each.map(|e| format!("≈ {}", coins(e.round() as u32, "RUB"))),
        };
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(price) = price {
                    // El primero que ya se puede usar es el más barato.
                    let color = if k == 0 && open { GREEN } else if open { TEXT } else { MUTED };
                    let r = ui.label(RichText::new(price).font(medium(14.5)).color(color));
                    if let Some(each) = o.each {
                        let all = fir + other;
                        r.on_hover_text(format!("{all} × {} = {} ₽", coins(each.round() as u32, "RUB"), thousands((each * f64::from(all)).round() as u32)));
                    }
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(Label::new(RichText::new(&name).size(15.0).color(if open { TEXT } else { MUTED })).truncate());
                });
            });
        });
        if let Way::Make(r) = o.way {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                for part in &r.needs {
                    let hint = format!("{} × {}{}", part.count, cat.item_name(&part.item), if part.tool { " (no se gasta)" } else { "" });
                    icon(ui, cx.imgs, cat.item_icon(&part.item), 26.0).on_hover_text(&hint);
                    ui.label(muted(if part.tool { "no se gasta".to_owned() } else { format!("×{}", thousands(part.count)) })).on_hover_text(hint);
                    ui.add_space(4.0);
                }
                if r.count > 1 {
                    ui.label(muted(format!("da {}", thousands(r.count))));
                }
            });
        }
        if !open {
            ui.add(Label::new(muted(format!("Falta {}", o.lacks.join(" y ")))).wrap());
        }
    }
    if more > 0 {
        ui.label(muted(if more == 1 { "y otra forma más".into() } else { format!("y {more} formas más") }));
    }
}

fn coins(n: u32, currency: &str) -> String {
    let sign = match currency {
        "EUR" => "€",
        "USD" => "$",
        _ => "₽",
    };
    format!("{} {sign}", thousands(n))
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
        let waits = waits(cx.cat, cx.p, cx.d);
        // Sin el mínimo, se queda con la altura del primer fotograma y sobra una barra.
        ScrollArea::vertical().max_height(340.0).min_scrolled_height(340.0).auto_shrink([false, true]).show(ui, |ui| {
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
                        Use::Give => if let Source::Task(i) = s.from && matches!(cx.d.status[i], Status::Locked(_)) {
                            ui.add(Label::new(muted(when(cx.cat, waits[i], cx.p.level))).truncate());
                        },
                        Use::Build => {}
                    }
                });
            }
            ways(ui, cx, n);
        });
    } else {
        ways(ui, cx, n);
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
    use super::*;

    #[test]
    fn the_wait_for_a_quest_is_told() {
        let cat = Catalog { traders: vec![Trader { id: "s".into(), name: "Skier".into(), image: String::new(), max_level: 4, opened_by: None, story: None }], ..Default::default() };
        let of = |tasks, level, loyalty| super::when(&cat, Wait { tasks, level, loyalty, other: false }, 10);
        assert_eq!([of(1, 0, None), of(3, 20, Some((0, 3, 1))), of(0, 12, None), of(0, 10, None)], ["tras 1 misión", "tras 3 misiones, nivel 20, Skier NL3", "nivel 12", "aún bloqueada"]);
    }

    #[test]
    fn big_amounts_fit_in_an_icon() {
        let s = [7, 1_500, 25_900, 1_500_000, 2_000_000].map(super::short);
        assert_eq!(s, ["7", "1.500", "25k", "1,5M", "2M"]);
    }
}
