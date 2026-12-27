//! Qué se puede hacer en un mapa en la próxima raid y qué hay que llevar.
use crate::{model::*, progress::*};
use std::collections::BTreeMap;

/// Una misión con algo pendiente en el mapa.
#[derive(Clone, PartialEq, Debug)]
pub struct Stop {
    pub task: usize,
    /// Índices de los objetivos que se hacen aquí.
    pub goals: Vec<usize>,
    /// Posición (x, z) y altura.
    pub spots: Vec<(f32, f32, Option<f32>)>,
    /// Se tiene todo lo que hay que llevar.
    pub ready: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Kit {
    /// Clave en el alijo.
    pub key: String,
    /// Más de uno: sirve cualquiera.
    pub items: Vec<String>,
    pub need: u32,
    pub have: u32,
    pub fir: bool,
}

impl Kit {
    pub fn missing(&self) -> u32 {
        self.need.saturating_sub(self.have)
    }
}

#[derive(Default, Debug)]
pub struct Raid {
    pub stops: Vec<Stop>,
    /// Misiones que valen en cualquier mapa.
    pub anywhere: Vec<Stop>,
    pub kit: Vec<Kit>,
}

impl Raid {
    pub fn missing(&self) -> usize {
        self.kit.iter().filter(|k| k.missing() > 0).count()
    }
}

#[derive(PartialEq)]
enum Place {
    Here,
    Anywhere,
    No,
}

fn place(t: &Task, o: &Objective, map: &str) -> Place {
    let done_outside = matches!(o.kind.as_str(),
        "giveItem" | "giveQuestItem" | "findItem" | "sellItem" | "buildWeapon" | "skill" | "taskStatus"
        | "traderLevel" | "traderStanding" | "dialogue" | "globalVariable");
    if done_outside || o.optional {
        return Place::No;
    }
    if !o.maps.is_empty() {
        return if o.maps.iter().any(|m| m == map) { Place::Here } else { Place::No };
    }
    // "Encontrado en raid" sin mapa: lo cubre la pestaña de objetos.
    if o.kind == "other" && o.text.en.starts_with("Find ") {
        return Place::No;
    }
    let active = matches!(o.kind.as_str(), "shoot" | "useItem" | "experience" | "other");
    match (active, t.maps.is_empty()) {
        (true, true) if o.kind != "other" => Place::Anywhere,
        (true, false) if t.maps.iter().any(|m| m == map) => Place::Here,
        _ => Place::No,
    }
}

fn stock(p: &Progress, key: &str) -> Stock {
    p.stock.get(key).copied().unwrap_or_default()
}

/// Lo que un objetivo obliga a llevar encima.
fn wants(p: &Progress, o: &Objective) -> Vec<Kit> {
    let mut out: Vec<Kit> = o.keys.iter().map(|group| Kit {
        key: group[0].clone(),
        items: group.clone(),
        need: 1,
        have: group.iter().map(|k| stock(p, k)).map(|s| s.fir + s.other).sum(),
        fir: false,
    }).collect();
    if o.consumes() && o.kind != "giveItem" {
        let s = stock(p, stock_key(o));
        out.push(Kit {
            key: stock_key(o).to_owned(),
            items: o.items.clone(),
            need: o.count - p.objective(o),
            have: if o.fir { s.fir } else { s.fir + s.other },
            fir: o.fir,
        });
    }
    out
}

pub fn plan(cat: &Catalog, p: &Progress, d: &Derived, map: &str) -> Raid {
    let mut raid = Raid::default();
    let mut kit: BTreeMap<String, (Kit, bool)> = BTreeMap::new();
    for (i, t) in cat.tasks.iter().enumerate().filter(|(i, _)| d.visible[*i] && d.status[*i] == Status::Available) {
        let pending = |want: Place| -> Vec<usize> {
            t.objectives.iter().enumerate()
                .filter(|(_, o)| p.objective(o) < o.count && place(t, o, map) == want).map(|(k, _)| k).collect()
        };
        let (here, free) = (pending(Place::Here), pending(Place::Anywhere));
        for (goals, list) in [(here, &mut raid.stops), (free, &mut raid.anywhere)] {
            if goals.is_empty() {
                continue;
            }
            let mut stop = Stop { task: i, goals, spots: Vec::new(), ready: true };
            for o in stop.goals.iter().map(|k| &t.objectives[*k]) {
                for s in o.spots.iter().filter(|s| s.map == map) {
                    if !stop.spots.contains(&(s.x, s.z, s.y)) {
                        stop.spots.push((s.x, s.z, s.y));
                    }
                }
                for w in wants(p, o) {
                    stop.ready &= w.missing() == 0;
                    let is_key = o.keys.contains(&w.items);
                    let e = kit.entry(w.key.clone()).or_insert_with(|| (Kit { need: 0, ..w.clone() }, is_key));
                    // Una llave sirve para todas; lo que se coloca se gasta.
                    e.0.need = if is_key { e.0.need.max(1) } else { e.0.need + w.need };
                }
            }
            list.push(stop);
        }
    }
    let trader = |t: &str| cat.traders.iter().position(|x| x.id == t).unwrap_or(99);
    let order = |s: &Stop| {
        let t = &cat.tasks[s.task];
        (s.spots.is_empty(), trader(&t.trader), t.ll, t.name.en.clone())
    };
    raid.stops.sort_by_cached_key(order);
    raid.anywhere.sort_by_cached_key(order);
    let mut kit: Vec<_> = kit.into_values().collect();
    kit.sort_by_cached_key(|(k, is_key)| (k.missing() == 0, *is_key, fold(cat.item_name(&k.items[0]))));
    raid.kit = kit.into_iter().map(|k| k.0).collect();
    raid
}

/// Misiones a las que solo les queda hablar con el comerciante.
pub fn to_hand_in(cat: &Catalog, p: &Progress, d: &Derived) -> Vec<usize> {
    let ready = |t: &Task| {
        let mut any = false;
        t.objectives.iter().filter(|o| !o.optional && p.objective(o) < o.count).all(|o| {
            any = true;
            match o.kind.as_str() {
                "findItem" | "giveQuestItem" => true,
                "giveItem" => {
                    let s = stock(p, stock_key(o));
                    (if o.fir { s.fir } else { s.fir + s.other }) >= o.count - p.objective(o)
                }
                _ => false,
            }
        }) && !t.objectives.is_empty() && (any || t.objectives.iter().any(|o| p.objective(o) > 0))
    };
    (0..cat.tasks.len()).filter(|&i| d.visible[i] && d.status[i] == Status::Available && ready(&cat.tasks[i])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn goal(id: &str, kind: &str, maps: &[&str]) -> Objective {
        Objective {
            id: id.into(), kind: kind.into(), count: 1, maps: maps.iter().map(|m| m.to_string()).collect(),
            ..Default::default()
        }
    }
    fn task(id: &str, objectives: Vec<Objective>) -> Task {
        let mut maps: Vec<String> = objectives.iter().flat_map(|o| o.maps.clone()).collect();
        maps.dedup();
        Task { id: id.into(), name: Text::same(id), trader: "p".into(), ll: 1, maps, objectives, ..Default::default() }
    }
    fn setup(tasks: Vec<Task>) -> (Catalog, Progress) {
        let mut c = Catalog { tasks, ..Default::default() };
        c.reindex();
        (c, Progress { level: 20, ..Default::default() })
    }
    fn run(c: &Catalog, p: &Progress, map: &str) -> Raid {
        plan(c, p, &Derived::new(c, p), map)
    }

    #[test]
    fn only_what_is_done_on_the_map() {
        let (c, mut p) = setup(vec![
            task("a", vec![goal("a1", "visit", &["Customs"]), goal("a2", "visit", &["Woods"]), goal("a3", "giveItem", &[])]),
            task("b", vec![goal("b1", "shoot", &[])]),
            task("c", vec![goal("c1", "giveItem", &["Customs"])]),
        ]);
        let r = run(&c, &p, "Customs");
        assert_eq!(r.stops.iter().map(|s| (s.task, s.goals.clone())).collect::<Vec<_>>(), [(0, vec![0])]);
        assert_eq!(r.anywhere.len(), 1);
        p.set_objective(&c.tasks[0].objectives[0], 1);
        assert!(run(&c, &p, "Customs").stops.is_empty());
        assert_eq!(run(&c, &p, "Woods").stops.len(), 1);
    }

    #[test]
    fn kit_adds_what_is_placed_but_not_keys() {
        let plant = |id: &str, n| Objective { items: vec!["ms".into()], count: n, ..goal(id, "plantItem", &["Customs"]) };
        let locked = |id: &str| Objective { keys: vec![vec!["llave".into(), "copia".into()]], ..goal(id, "visit", &["Customs"]) };
        let (c, mut p) = setup(vec![
            task("a", vec![plant("a1", 1), locked("a2")]),
            task("b", vec![plant("b1", 2), locked("b2")]),
        ]);
        let need = |r: &Raid| r.kit.iter().map(|k| (k.key.clone(), k.have, k.need)).collect::<Vec<_>>();
        let r = run(&c, &p, "Customs");
        assert_eq!(need(&r), [("ms".into(), 0, 3), ("llave".into(), 0, 1)]);
        assert!(r.missing() == 2 && !r.stops[0].ready);
        p.stock.insert("ms".into(), Stock { fir: 1, other: 0 });
        p.stock.insert("copia".into(), Stock { fir: 0, other: 1 });
        let r = run(&c, &p, "Customs");
        assert_eq!(need(&r), [("ms".into(), 1, 3), ("llave".into(), 1, 1)]);
        assert!(r.stops[0].ready && !r.stops[1].ready);
    }

    #[test]
    fn hand_in_when_only_the_trader_is_left() {
        let give = Objective { items: vec!["x".into()], count: 2, fir: true, ..goal("b1", "giveItem", &[]) };
        let (c, mut p) = setup(vec![
            task("a", vec![goal("a1", "findQuestItem", &["Customs"]), goal("a2", "giveQuestItem", &[])]),
            task("b", vec![give]),
        ]);
        let list = |p: &Progress| to_hand_in(&c, p, &Derived::new(&c, p));
        assert!(list(&p).is_empty());
        p.set_objective(&c.tasks[0].objectives[0], 1);
        p.stock.insert("x".into(), Stock { fir: 1, other: 5 });
        assert_eq!(list(&p), [0]);
        p.stock.insert("x".into(), Stock { fir: 2, other: 0 });
        assert_eq!(list(&p), [0, 1]);
    }
}
