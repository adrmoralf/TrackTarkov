//! Árbol de misiones: qué desbloquea qué.
use super::{Action, Ctx, theme::*};
use crate::{model::*, progress::*};
use eframe::egui::*;
use std::collections::{HashMap, HashSet};

#[derive(Clone, PartialEq, Default)]
enum Scope {
    /// Un comerciante (el primero si está vacío).
    #[default]
    First,
    Trader(String),
    Kappa,
    Lightkeeper,
    Season,
    All,
}

pub struct State {
    pub focus: Option<usize>,
    pub dirty: bool,
    scope: Scope,
    /// Solo la cadena de la misión enfocada.
    chain: bool,
    layout: Layout2,
    pan: Vec2,
    zoom: f32,
    faction: String,
    center: bool,
    /// Hacia dónde se mueve la vista.
    goal: Option<(f32, Vec2)>,
    /// Cuándo se ha dibujado este árbol: aparece por columnas.
    born: f64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            focus: None, dirty: true, scope: Scope::First, chain: false, layout: Default::default(),
            pan: vec2(30.0, 30.0), zoom: 1.0, faction: String::new(), center: false, goal: None, born: 0.0,
        }
    }
}

#[derive(Default)]
struct Layout2 {
    nodes: Vec<(usize, Vec2)>,
    edges: Vec<(usize, usize)>,
    /// Misiones del ámbito sin relación con otras.
    single: usize,
}

const NODE: Vec2 = vec2(224.0, 48.0);
const STEP: Vec2 = vec2(284.0, 60.0);

impl State {
    pub fn show(&mut self, i: usize) {
        (self.focus, self.chain, self.dirty, self.center, self.zoom) = (Some(i), true, true, true, 1.0);
    }

    pub fn ui(&mut self, ui: &mut Ui, cx: &mut Ctx) {
        if self.scope == Scope::First && let Some(t) = cx.cat.traders.first() {
            (self.scope, self.dirty) = (Scope::Trader(t.id.clone()), true);
        }
        Panel::top("arbol").show_separator_line(false).frame(panel(BG, 0).inner_margin(Margin::symmetric(20, 10))).show(ui, |ui| self.controls(ui, cx));
        if self.dirty || self.faction != cx.p.faction {
            let set = self.members(cx);
            self.layout = layout(cx.cat, &set, self.chain);
            (self.dirty, self.faction) = (false, cx.p.faction.clone());
            (self.center, self.goal, self.born) = (true, None, clock(ui.ctx()));
        }
        CentralPanel::default().frame(panel(BG, 0)).show(ui, |ui| self.canvas(ui, cx));
    }

    fn controls(&mut self, ui: &mut Ui, cx: &Ctx) {
        ui.horizontal_wrapped(|ui| {
            if self.chain && let Some(i) = self.focus {
                ui.label(format!("Cadena de {}", cx.cat.tasks[i].name.en));
                if ui.button("Ver el árbol completo").clicked() {
                    (self.chain, self.dirty) = (false, true);
                }
            } else {
                let name = match &self.scope {
                    Scope::Trader(t) => cx.cat.trader_name(t).to_owned(),
                    Scope::Kappa => "Camino a Kappa".into(),
                    Scope::Lightkeeper => "Camino a Lightkeeper".into(),
                    Scope::Season => "Misiones de temporada".into(),
                    _ => "Todas las misiones".into(),
                };
                let old = self.scope.clone();
                ComboBox::from_id_salt("ambito").width(200.0).height(500.0).selected_text(name).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.scope, Scope::Kappa, "Camino a Kappa");
                    ui.selectable_value(&mut self.scope, Scope::Lightkeeper, "Camino a Lightkeeper");
                    ui.selectable_value(&mut self.scope, Scope::Season, "Misiones de temporada");
                    ui.selectable_value(&mut self.scope, Scope::All, "Todas las misiones");
                    ui.separator();
                    for t in cx.cat.traders.iter().filter(|t| cx.cat.tasks.iter().any(|q| q.trader == t.id)) {
                        ui.selectable_value(&mut self.scope, Scope::Trader(t.id.clone()), &t.name);
                    }
                });
                self.dirty |= old != self.scope;
            }
            if ui.button("Centrar").clicked() {
                self.goal = Some((1.0, vec2(30.0, 20.0)));
                self.center = self.chain;
            }
            for (n, c) in [("Completada", GREEN), ("Disponible", ACCENT), ("Bloqueada", EDGE)] {
                let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 5.0, c);
                ui.label(muted(n));
            }
            let extra = match self.layout.single {
                0 => String::new(),
                1 => "  1 misión sin relación con otras no aparece.".into(),
                n => format!("  {n} misiones sin relación con otras no aparecen."),
            };
            ui.label(muted(format!("Arrastra para moverte, rueda para acercar.{extra}")));
        });
    }

    fn members(&self, cx: &Ctx) -> HashSet<usize> {
        let up = |i: usize| cx.cat.tasks[i].prereqs.iter().filter_map(|r| cx.cat.index.get(&r.task).copied()).collect::<Vec<_>>();
        let mut set = HashSet::new();
        if self.chain && let Some(f) = self.focus {
            for down in [false, true] {
                let (mut stack, mut seen) = (vec![f], HashSet::new());
                while let Some(i) = stack.pop() {
                    if seen.insert(i) {
                        stack.extend(if down { cx.d.next[i].clone() } else { up(i) });
                    }
                }
                set.extend(seen);
            }
        } else {
            for (i, t) in cx.cat.tasks.iter().enumerate() {
                let own = match &self.scope {
                    Scope::Trader(id) => t.trader == *id,
                    Scope::Kappa => cx.d.kappa.contains(&i),
                    Scope::Lightkeeper => cx.d.lightkeeper.contains(&i),
                    Scope::Season => t.seasonal,
                    _ => true,
                };
                if own {
                    set.insert(i);
                    set.extend(up(i));
                }
            }
        }
        set.retain(|i| cx.d.visible[*i]);
        set
    }

    fn canvas(&mut self, ui: &mut Ui, cx: &mut Ctx) {
        let (rect, r) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        if self.layout.nodes.is_empty() {
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, "Estas misiones no dependen unas de otras.", medium(17.0), MUTED);
            return;
        }
        if std::mem::take(&mut self.center) {
            let at = self.focus.filter(|_| self.chain).and_then(|f| self.layout.nodes.iter().find(|n| n.0 == f)).map(|n| n.1);
            let z = self.goal.map_or(self.zoom, |g| g.0);
            let pan = at.map_or(vec2(30.0, 20.0), |p| rect.size() / 2.0 - (p + NODE / 2.0) * z);
            match &mut self.goal {
                Some(g) => g.1 = pan,
                None => self.pan = pan,
            }
        }
        if r.dragged() {
            self.goal = None;
        }
        self.pan += r.drag_delta();
        if r.contains_pointer() && let Some(m) = ui.input(|i| i.pointer.hover_pos()) {
            let k = ui.input(|i| (i.smooth_scroll_delta().y * 0.0025).exp() * i.zoom_delta());
            if k != 1.0 {
                self.goal = None;
            }
            let z = (self.zoom * k).clamp(0.25, 2.0);
            let at = m - rect.min;
            self.pan = at - (at - self.pan) * (z / self.zoom);
            self.zoom = z;
        }
        if let Some(g) = self.goal && chase(ui.ctx(), &mut self.zoom, &mut self.pan, g) {
            self.goal = None;
        }
        let (z, pan) = (self.zoom, self.pan);
        let (ctx, base, born) = (ui.ctx().clone(), ui.opacity(), self.born);
        let show = |x: f32| ease(since(&ctx, born + f64::from((x / STEP.x * 0.05).min(0.5)), 0.3));
        let column: HashMap<usize, f32> = self.layout.nodes.iter().map(|(i, p)| (*i, show(p.x))).collect();
        let place = |p: Vec2| Rect::from_min_size(rect.min + pan + p * z, NODE * z);
        let pos: HashMap<usize, Rect> = self.layout.nodes.iter().map(|(i, p)| (*i, place(*p))).collect();
        let hot = r.hover_pos().and_then(|m| pos.iter().find(|(_, r)| r.contains(m)).map(|(i, _)| *i));
        let p = ui.painter_at(rect);

        for (a, b) in &self.layout.edges {
            let (from, to) = (pos[a].right_center(), pos[b].left_center());
            if !rect.intersects(Rect::from_two_pos(from, to).expand(20.0)) {
                continue;
            }
            let lit = hot.is_some_and(|h| h == *a || h == *b);
            let color = if lit { ICE } else if cx.d.status[*a] == Status::Done { GREEN.gamma_multiply(0.6) } else { EDGE.gamma_multiply(0.7) };
            let color = color.gamma_multiply(column[a].min(column[b]));
            let dx = vec2(((to.x - from.x) * 0.5).max(20.0 * z), 0.0);
            p.add(epaint::CubicBezierShape::from_points_stroke([from, from + dx, to - dx, to], false, Color32::TRANSPARENT, Stroke::new(if lit { 2.5 } else { 1.6 }, color)));
        }
        for (i, _) in &self.layout.nodes {
            let b = pos[i];
            if !rect.intersects(b) {
                continue;
            }
            ui.set_opacity(base * column[i]);
            let p = ui.painter_at(rect);
            let t = &cx.cat.tasks[*i];
            let (line, text) = match cx.d.status[*i] {
                Status::Done => (GREEN, MUTED),
                Status::Available => (ACCENT, TEXT),
                Status::Failed => (RED, MUTED),
                Status::Locked(_) => (PANEL, MUTED),
            };
            let on = hot == Some(*i) || self.chain && self.focus == Some(*i);
            p.rect(b, 5.0 * z, if on { HOVER } else { PANEL }, Stroke::new(if on { 2.0 } else { 1.0 }, line), StrokeKind::Inside);
            if z < 0.45 {
                continue;
            }
            let face = Rect::from_min_size(b.min + vec2(7.0, 7.0) * z, Vec2::splat(34.0 * z));
            paint(ui, cx.imgs, cx.cat.trader(&t.trader).map_or("", |t| &t.image), face, if text == MUTED { Color32::from_gray(130) } else { Color32::WHITE });
            let mut job = text::LayoutJob::simple(t.name.en.replace("Part ", "Part\u{a0}"), medium(14.0 * z), text, b.width() - 50.0 * z);
            job.wrap.max_rows = 2;
            let g = p.layout_job(job);
            p.galley(pos2(face.right() + 6.0 * z, b.center().y - g.size().y / 2.0), g, text);
        }
        ui.set_opacity(base);
        if let Some(i) = hot {
            ui.set_cursor_icon(CursorIcon::PointingHand);
            if r.clicked() {
                cx.out.push(Action::Open(i));
            }
        }
    }
}

#[cfg(test)]
impl State {
    pub fn shown(&self) -> impl Iterator<Item = usize> {
        self.layout.nodes.iter().map(|n| n.0)
    }
}

/// Columnas por profundidad; cada rama ocupa filas propias, así que nada se solapa.
fn layout(cat: &Catalog, set: &HashSet<usize>, keep_single: bool) -> Layout2 {
    let mut order: Vec<usize> = set.iter().copied().collect();
    order.sort_by_key(|i| (cat.tasks[*i].ll, &cat.tasks[*i].name.en, *i));
    let prev: HashMap<usize, Vec<usize>> = order.iter().map(|&i| {
        let v = cat.tasks[i].prereqs.iter().filter_map(|r| cat.index.get(&r.task).copied()).filter(|j| set.contains(j)).collect();
        (i, v)
    }).collect();

    fn depth(i: usize, prev: &HashMap<usize, Vec<usize>>, memo: &mut HashMap<usize, usize>) -> usize {
        if let Some(d) = memo.get(&i) {
            return *d;
        }
        memo.insert(i, 0); // corta posibles ciclos
        let d = prev[&i].iter().map(|j| depth(*j, prev, memo) + 1).max().unwrap_or(0);
        memo.insert(i, d);
        d
    }
    let mut col = HashMap::new();
    for &i in &order {
        depth(i, &prev, &mut col);
    }
    let mut kids: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut roots = Vec::new();
    let mut linked = HashSet::new();
    let mut edges = Vec::new();
    for &i in &order {
        for &j in &prev[&i] {
            edges.push((j, i));
            linked.extend([i, j]);
        }
        match prev[&i].iter().filter(|j| col[*j] < col[&i]).max_by_key(|j| col[*j]) {
            Some(p) => kids.entry(*p).or_default().push(i),
            None => roots.push(i),
        }
    }
    let single = roots.iter().filter(|i| !linked.contains(i)).count();
    if !keep_single {
        roots.retain(|i| linked.contains(i));
    }

    fn place(i: usize, kids: &HashMap<usize, Vec<usize>>, col: &HashMap<usize, usize>, row: &mut f32, out: &mut Vec<(usize, Vec2)>) -> f32 {
        let ys: Vec<f32> = kids.get(&i).into_iter().flatten().map(|k| place(*k, kids, col, row, out)).collect();
        let y = match (ys.first(), ys.last()) {
            (Some(a), Some(b)) => (a + b) / 2.0,
            _ => {
                *row += 1.0;
                *row - 1.0
            }
        };
        out.push((i, vec2(col[&i] as f32 * STEP.x, y * STEP.y)));
        y
    }
    let (mut nodes, mut row) = (Vec::new(), 0.0);
    for i in roots {
        place(i, &kids, &col, &mut row, &mut nodes);
        row += 0.35;
    }
    Layout2 { nodes, edges, single: if keep_single { 0 } else { single } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nodes_do_not_overlap() {
        let t = |id: &str, prev: &[&str]| Task {
            id: id.into(), name: Text::same(id),
            prereqs: prev.iter().map(|p| Prereq { task: p.to_string(), status: vec!["complete".into()], faction: None }).collect(),
            ..Default::default()
        };
        let mut cat = Catalog {
            tasks: vec![t("a", &[]), t("b", &["a"]), t("c", &["a"]), t("d", &["b", "c"]), t("e", &["a", "d"]), t("solo", &[]), t("x", &["y"]), t("y", &["x"])],
            ..Default::default()
        };
        cat.reindex();
        let l = layout(&cat, &(0..8).collect(), false);
        assert_eq!(l.single, 1);
        assert_eq!(l.nodes.len(), 7);
        for (n, a) in l.nodes.iter().enumerate() {
            for b in &l.nodes[n + 1..] {
                let hit = Rect::from_min_size(a.1.to_pos2(), NODE).intersects(Rect::from_min_size(b.1.to_pos2(), NODE));
                assert!(!hit, "{a:?} {b:?}");
            }
        }
    }
}
