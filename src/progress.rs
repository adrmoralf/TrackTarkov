//! Progreso del personaje y reglas: qué está disponible y qué falta guardar.
use crate::{model::*, store, wiki};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Stock {
    /// Encontrados en raid.
    pub fir: u32,
    pub other: u32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Progress {
    pub setup_done: bool,
    pub season: u32,
    pub season_name: String,
    pub level: u32,
    /// "BEAR" o "USEC".
    pub faction: String,
    /// Un 0 indica que todavía no se tiene acceso a ese comerciante.
    pub loyalty: BTreeMap<String, u8>,
    /// Requisitos que solo el jugador puede confirmar.
    pub confirmed: BTreeSet<String>,
    pub done: BTreeSet<String>,
    pub failed: BTreeSet<String>,
    pub objectives: BTreeMap<String, u32>,
    pub stock: BTreeMap<String, Stock>,
    /// Lo gastado del alijo por cada objetivo o nivel, para devolverlo al desmarcar.
    pub used: BTreeMap<String, BTreeMap<String, Stock>>,
    pub stations: BTreeMap<String, u8>,
    pub refs_builders: bool,
    pub advanced_hideout: bool,
    /// Coste (monedas GP, medallas Lega) anotado a mano por nivel de módulo.
    pub ref_costs: BTreeMap<String, (u32, u32)>,
    pub lang: Lang,
    /// Mapa elegido en la pantalla de la próxima raid.
    pub raid_map: String,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            setup_done: false, season: 0, season_name: String::new(), level: 1, faction: "BEAR".into(),
            loyalty: BTreeMap::new(), confirmed: BTreeSet::new(), done: BTreeSet::new(), failed: BTreeSet::new(),
            objectives: BTreeMap::new(), stock: BTreeMap::new(), used: BTreeMap::new(),
            stations: BTreeMap::new(), refs_builders: false, advanced_hideout: false,
            ref_costs: BTreeMap::new(), lang: Lang::Es, raid_map: String::new(),
        }
    }
}

fn path() -> PathBuf {
    store::dir().join("progreso.json")
}

impl Progress {
    /// Si el archivo existe pero no se puede leer, se aparta en vez de pisarlo.
    pub fn load() -> (Self, Option<String>) {
        let p = path();
        if !p.exists() {
            return (Self::default(), None);
        }
        if let Some(v) = store::load(&p) {
            return (v, None);
        }
        let bad = p.with_file_name(format!("progreso-ilegible-{}.json", now()));
        let note = match std::fs::rename(&p, &bad) {
            Ok(()) => format!("No se pudo leer tu progreso. He guardado el archivo en {}", bad.display()),
            Err(e) => format!("No se pudo leer ni apartar tu progreso: {e}"),
        };
        (Self::default(), Some(note))
    }

    pub fn save(&self) -> std::io::Result<()> {
        store::save(&path(), self, true)
    }

    /// Copia del progreso actual antes de empezar otra temporada.
    pub fn archive(&self) -> std::io::Result<PathBuf> {
        let p = store::dir().join("archivo").join(format!("temporada-{}-{}.json", self.season, now()));
        store::save(&p, self, true)?;
        Ok(p)
    }

    pub fn station(&self, s: &Station) -> u8 {
        self.stations.get(&s.id).copied().unwrap_or(u8::from(s.is_stash()))
    }
    pub fn ll(&self, trader: &str) -> u8 {
        self.loyalty.get(trader).copied().unwrap_or(1)
    }
    /// Los comerciantes que abre la historia cuentan como cerrados hasta que se diga
    /// lo contrario o haya alguna misión suya hecha.
    pub fn has_trader(&self, cat: &Catalog, id: &str) -> bool {
        cat.trader(id).is_none_or(|t| t.story.is_none())
            || self.loyalty.get(id).is_some_and(|n| *n > 0)
            || cat.tasks.iter().any(|t| t.trader == id && self.done.contains(&t.id))
    }
    /// Comerciantes por los que todavía no se ha preguntado.
    pub fn unasked<'a>(&self, cat: &'a Catalog) -> Vec<&'a Trader> {
        cat.traders.iter().filter(|t| !self.loyalty.contains_key(&t.id) && !self.has_trader(cat, &t.id)).collect()
    }
    pub fn objective(&self, o: &Objective) -> u32 {
        self.objectives.get(&o.id).copied().unwrap_or(0).min(o.count)
    }

    /// Una misión leída de la wiki puede aparecer más tarde en tarkov.dev con su
    /// propio identificador: se traspasa lo marcado.
    pub fn migrate(&mut self, cat: &Catalog) -> bool {
        let mut changed = false;
        for set in [&mut self.done, &mut self.failed] {
            let gone: Vec<String> = set.iter()
                .filter(|id| id.starts_with(wiki::ID_PREFIX) && !cat.index.contains_key(*id)).cloned().collect();
            for id in gone {
                if let Some(t) = cat.tasks.iter().find(|t| t.wiki_title == id[wiki::ID_PREFIX.len()..]) {
                    set.remove(&id);
                    set.insert(t.id.clone());
                    changed = true;
                }
            }
        }
        changed
    }

    fn spend(&mut self, source: &str, key: &str, fir_needed: bool, n: u32) {
        let s = self.stock.entry(key.to_owned()).or_default();
        let other = if fir_needed { 0 } else { n.min(s.other) };
        let fir = (n - other).min(s.fir);
        s.other -= other;
        s.fir -= fir;
        if fir + other > 0 {
            let u = self.used.entry(source.to_owned()).or_default().entry(key.to_owned()).or_default();
            u.fir += fir;
            u.other += other;
        }
    }

    fn refund(&mut self, source: &str, n: u32) {
        let Some(used) = self.used.get_mut(source) else { return };
        for (key, u) in used.iter_mut() {
            let fir = n.min(u.fir);
            let other = (n - fir).min(u.other);
            u.fir -= fir;
            u.other -= other;
            let s = self.stock.entry(key.clone()).or_default();
            s.fir += fir;
            s.other += other;
        }
        used.retain(|_, u| *u != Stock::default());
        if used.is_empty() {
            self.used.remove(source);
        }
    }

    pub fn set_objective(&mut self, o: &Objective, value: u32) {
        let (old, value) = (self.objective(o), value.min(o.count));
        if o.consumes() && value > old {
            self.spend(&o.id, stock_key(o), o.fir, value - old);
        } else if value < old {
            // Lo que se entregó sin tenerlo apuntado no se devuelve.
            let used: u32 = self.used.get(&o.id).map_or(0, |u| u.values().map(|s| s.fir + s.other).sum());
            self.refund(&o.id, used.saturating_sub(value));
        }
        if value == 0 {
            self.objectives.remove(&o.id);
        } else {
            self.objectives.insert(o.id.clone(), value);
        }
    }

    /// Completa la misión y las previas obligatorias. Devuelve cuántas previas marcó.
    pub fn complete(&mut self, cat: &Catalog, id: &str) -> usize {
        let Some(&i) = cat.index.get(id) else { return 0 };
        for o in cat.tasks[i].objectives.iter().filter(|o| !o.optional) {
            self.set_objective(o, o.count);
        }
        let mut stack = vec![i];
        let mut extra = 0;
        while let Some(i) = stack.pop() {
            let t = &cat.tasks[i];
            self.failed.remove(&t.id);
            if !self.done.insert(t.id.clone()) {
                continue;
            }
            extra += usize::from(t.id != id);
            if !t.any_prereq {
                let forced = t.prereqs.iter().filter(|r| r.status == ["complete"] && applies(cat, r, &self.faction));
                stack.extend(forced.filter_map(|r| cat.index.get(&r.task)));
            }
            for x in cat.tasks.iter().filter(|x| x.fail_if_done.contains(&t.id) && !self.done.contains(&x.id)) {
                self.failed.insert(x.id.clone());
            }
        }
        extra
    }

    pub fn reopen(&mut self, cat: &Catalog, id: &str) {
        self.done.remove(id);
        self.failed.remove(id);
        for x in cat.tasks.iter().filter(|x| x.fail_if_done.iter().any(|f| f == id)) {
            self.failed.remove(&x.id);
        }
        if let Some(&i) = cat.index.get(id) {
            for o in &cat.tasks[i].objectives {
                self.set_objective(o, 0);
            }
        }
    }

    /// `spend`: descuenta los materiales (construir) o no (corregir el nivel).
    pub fn set_station(&mut self, s: &Station, level: u8, spend: bool) {
        let old = self.station(s);
        for l in &s.levels {
            if l.level > level && l.level <= old {
                self.refund(&l.id, u32::MAX);
            } else if spend && l.level > old && l.level <= level {
                for r in self.station_items(s, l) {
                    self.spend(&l.id, &r.item, r.fir, r.count);
                }
            }
        }
        self.stations.insert(s.id.clone(), level.min(s.max()));
    }

    /// Materiales de un nivel, teniendo en cuenta Ref's Builders.
    pub fn station_items(&self, s: &Station, l: &StationLevel) -> Vec<ItemReq> {
        if !self.refs_builders || s.is_stash() {
            return l.items.clone();
        }
        let (gp, lega) = self.ref_costs.get(&l.id).copied().unwrap_or_default();
        [(GP_COIN, gp), (LEGA, lega)].into_iter().filter(|(_, n)| *n > 0)
            .map(|(i, count)| ItemReq { item: i.into(), count, fir: false }).collect()
    }
}

/// Los objetivos que admiten varios objetos llevan su propia cuenta.
pub fn stock_key(o: &Objective) -> &str {
    if o.items.len() == 1 { &o.items[0] } else { &o.id }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Block {
    Level(u32),
    Loyalty(String, u8),
    /// Faltan `have`/`need` misiones de ese comerciante y nivel.
    Pool { trader: String, ll: u8, have: u32, need: u32 },
    Task(usize, String),
    AnyTask(Vec<usize>),
    Prestige,
    /// Falta el acceso al comerciante, que da la historia.
    Trader(String),
    /// Algo que el programa no puede comprobar.
    Confirm(String),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Status {
    Done,
    Failed,
    Available,
    Locked(Vec<Block>),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Source {
    Task(usize),
    Station(usize, u8),
}

#[derive(Clone, Debug)]
pub struct Need {
    pub key: String,
    /// Más de uno: sirve cualquiera.
    pub items: Vec<String>,
    pub fir: u32,
    pub other: u32,
    pub sources: Vec<(Source, u32, bool)>,
}

/// Condiciones que tiene que confirmar el jugador.
pub fn conditions(cat: &Catalog, t: &Task) -> Vec<String> {
    let mut out = t.notes.clone();
    if !out.iter().any(|n| n.contains("karma")) {
        out.extend(t.reputation.iter().map(|r| match cat.trader_name(&r.trader) {
            "Fence" => format!("Scav karma {} {}", r.op, r.value),
            who => format!("{who} reputation {} {}", r.op, r.value),
        }));
    }
    out
}

impl Need {
    pub fn missing(&self, s: Stock) -> (u32, u32) {
        let spare = s.fir.saturating_sub(self.fir);
        (self.fir.saturating_sub(s.fir), self.other.saturating_sub(s.other.saturating_add(spare)))
    }
}

/// Todo lo que se recalcula cuando cambia el progreso o el catálogo.
#[derive(Default)]
pub struct Derived {
    pub status: Vec<Status>,
    /// Misiones de la otra facción quedan fuera.
    pub visible: Vec<bool>,
    pub next: Vec<Vec<usize>>,
    /// Misiones necesarias para Collector / para desbloquear a Lightkeeper.
    pub kappa: HashSet<usize>,
    pub lightkeeper: HashSet<usize>,
    /// Comerciantes a los que aún no se tiene acceso.
    pub closed: HashSet<String>,
}

impl Derived {
    pub fn new(cat: &Catalog, p: &Progress) -> Self {
        let n = cat.tasks.len();
        let visible: Vec<bool> = cat.tasks.iter().map(|t| t.faction.as_ref().is_none_or(|f| *f == p.faction)).collect();
        let mut pool: HashMap<(&str, u8), u32> = HashMap::new();
        for t in cat.tasks.iter().filter(|t| p.done.contains(&t.id)) {
            *pool.entry((&t.trader, t.ll)).or_default() += 1;
        }
        let mut next = vec![Vec::new(); n];
        for (i, t) in cat.tasks.iter().enumerate() {
            for r in t.prereqs.iter().filter_map(|r| cat.index.get(&r.task)) {
                next[*r].push(i);
            }
        }
        let closed: HashSet<String> = cat.traders.iter().filter(|t| !p.has_trader(cat, &t.id)).map(|t| t.id.clone()).collect();
        let mut memo = vec![None; n];
        for i in 0..n {
            resolve(cat, p, (&pool, &closed), i, &mut memo, &mut HashSet::new());
        }
        let closure = |seed: &dyn Fn(&Task) -> bool| {
            let mut set = HashSet::new();
            let mut stack: Vec<usize> = (0..n).filter(|i| visible[*i] && seed(&cat.tasks[*i])).collect();
            while let Some(i) = stack.pop() {
                if set.insert(i) {
                    stack.extend(cat.tasks[i].prereqs.iter().filter_map(|r| cat.index.get(&r.task)).filter(|j| visible[**j]));
                }
            }
            set
        };
        Self {
            status: memo.into_iter().map(|s| s.unwrap_or(Status::Available)).collect(),
            kappa: closure(&|t| t.kappa),
            lightkeeper: closure(&|t| t.wiki_title == LIGHTKEEPER_LAST),
            visible,
            next,
            closed,
        }
    }
}

/// Última misión de la cadena que da acceso a Lightkeeper.
const LIGHTKEEPER_LAST: &str = "To the Light - Getting Acquainted";

/// Una previa de la otra facción no puede bloquear.
fn applies(cat: &Catalog, r: &Prereq, faction: &str) -> bool {
    let task = cat.index.get(&r.task).and_then(|i| cat.tasks[*i].faction.as_deref());
    [r.faction.as_deref(), task].into_iter().flatten().all(|f| f == faction)
}

fn resolve(
    cat: &Catalog, p: &Progress, rules: (&HashMap<(&str, u8), u32>, &HashSet<String>), i: usize,
    memo: &mut Vec<Option<Status>>, visiting: &mut HashSet<usize>,
) -> Status {
    if let Some(s) = &memo[i] {
        return s.clone();
    }
    let t = &cat.tasks[i];
    if !visiting.insert(i) {
        return Status::Locked(Vec::new());
    }
    let s = if p.done.contains(&t.id) {
        Status::Done
    } else if p.failed.contains(&t.id) {
        Status::Failed
    } else {
        let mut b = Vec::new();
        if t.prestige {
            b.push(Block::Prestige);
        }
        if rules.1.contains(&t.trader) {
            b.push(Block::Trader(t.trader.clone()));
        }
        if p.level < t.player_level {
            b.push(Block::Level(t.player_level));
        }
        let own = (t.trader.clone(), t.ll);
        for (who, n) in std::iter::once(&own).chain(&t.trader_levels) {
            if p.ll(who) < *n {
                b.push(Block::Loyalty(who.clone(), *n));
            }
        }
        let (have, need) = (rules.0.get(&(t.trader.as_str(), t.ll)).copied().unwrap_or(0), t.quota(&p.faction));
        if have < need {
            b.push(Block::Pool { trader: t.trader.clone(), ll: t.ll, have, need });
        }
        let (mut waiting, mut any_met) = (Vec::new(), false);
        for r in t.prereqs.iter().filter(|r| applies(cat, r, &p.faction)) {
            let Some(&j) = cat.index.get(&r.task) else { continue };
            let met = match resolve(cat, p, rules, j, memo, visiting) {
                Status::Done => r.status.iter().any(|s| s == "complete" || s == "active"),
                Status::Failed => r.status.iter().any(|s| s == "failed"),
                Status::Available => r.status.iter().any(|s| s == "active"),
                Status::Locked(_) => false,
            };
            any_met |= met;
            if !met {
                waiting.push((j, r.status.first().cloned().unwrap_or_default()));
            }
        }
        if t.any_prereq && !waiting.is_empty() {
            if !any_met {
                b.push(Block::AnyTask(waiting.into_iter().map(|w| w.0).collect()));
            }
        } else {
            b.extend(waiting.into_iter().map(|(j, s)| Block::Task(j, s)));
        }
        b.extend(conditions(cat, t).into_iter().filter(|c| !p.confirmed.contains(c)).map(Block::Confirm));
        if b.is_empty() { Status::Available } else { Status::Locked(b) }
    };
    visiting.remove(&i);
    memo[i] = Some(s.clone());
    s
}

#[derive(Clone, Copy, PartialEq)]
pub struct NeedFilter {
    pub tasks: bool,
    pub hideout: bool,
    /// Solo misiones disponibles y el siguiente nivel de cada módulo.
    pub only_now: bool,
}

pub fn needs(cat: &Catalog, p: &Progress, d: &Derived, f: NeedFilter) -> Vec<Need> {
    let mut map: BTreeMap<String, Need> = BTreeMap::new();
    let mut add = |key: &str, items: &[String], n: u32, fir: bool, src: Source| {
        let e = map.entry(key.to_owned()).or_insert_with(|| Need {
            key: key.to_owned(), items: items.to_vec(), fir: 0, other: 0, sources: Vec::new(),
        });
        *(if fir { &mut e.fir } else { &mut e.other }) += n;
        e.sources.push((src, n, fir));
    };
    if f.tasks {
        for (i, t) in cat.tasks.iter().enumerate() {
            let open = match d.status[i] {
                Status::Available => true,
                Status::Locked(_) => !f.only_now && !t.prestige,
                _ => false,
            };
            if !open || !d.visible[i] {
                continue;
            }
            for o in t.objectives.iter().filter(|o| o.consumes()) {
                let left = o.count - p.objective(o);
                if left > 0 {
                    add(stock_key(o), &o.items, left, o.fir, Source::Task(i));
                }
            }
        }
    }
    if f.hideout {
        for (i, s) in cat.stations.iter().enumerate() {
            let have = p.station(s);
            for l in s.levels.iter().filter(|l| l.level > have && (!f.only_now || l.level == have + 1)) {
                for r in p.station_items(s, l) {
                    add(&r.item, std::slice::from_ref(&r.item), r.count, r.fir, Source::Station(i, l.level));
                }
            }
        }
    }
    map.into_values().collect()
}

/// Requisitos que faltan para construir un nivel, sin contar materiales.
pub fn station_blocks(cat: &Catalog, p: &Progress, l: &StationLevel) -> Vec<String> {
    let mut out = Vec::new();
    for (id, n) in &l.stations {
        if let Some(s) = cat.stations.iter().find(|s| s.id == *id) && p.station(s) < *n {
            out.push(format!("{} nivel {n}", s.name.en));
        }
    }
    for (id, n) in &l.traders {
        if p.ll(id) < *n {
            out.push(format!("{} NL{n}", cat.trader_name(id)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: &str) -> Task {
        Task { id: id.into(), name: Text::same(id), trader: "p".into(), ll: 1, ..Default::default() }
    }
    fn after(id: &str, prev: &str, status: &str) -> Task {
        Task { prereqs: vec![Prereq { task: prev.into(), status: vec![status.into()], faction: None }], ..task(id) }
    }
    fn give(id: &str, item: &str, count: u32, fir: bool) -> Objective {
        Objective { id: id.into(), kind: "giveItem".into(), items: vec![item.into()], count, fir, ..Default::default() }
    }
    fn cat(tasks: Vec<Task>) -> Catalog {
        let mut c = Catalog { tasks, ..Default::default() };
        c.reindex();
        c
    }
    fn status(c: &Catalog, p: &Progress, id: &str) -> Status {
        Derived::new(c, p).status[c.index[id]].clone()
    }
    const ALL: NeedFilter = NeedFilter { tasks: true, hideout: true, only_now: false };

    #[test]
    fn prerequisites_gate_and_cascade() {
        let c = cat(vec![task("a"), after("b", "a", "complete"), after("c", "b", "complete"), after("d", "a", "active")]);
        let mut p = Progress::default();
        assert!(matches!(status(&c, &p, "b"), Status::Locked(_)));
        assert_eq!(status(&c, &p, "d"), Status::Available);
        assert_eq!(p.complete(&c, "c"), 2);
        assert_eq!(p.done.len(), 3);
        p.reopen(&c, "c");
        assert_eq!(status(&c, &p, "c"), Status::Available);
    }

    #[test]
    fn pool_counts_same_trader_and_level() {
        let c = cat(vec![task("a"), Task { ll: 2, ..task("other") }, Task { pool: Some(1), ..task("b") }]);
        let mut p = Progress::default();
        p.done.insert("other".into());
        assert!(matches!(status(&c, &p, "b"), Status::Locked(_)));
        p.done.insert("a".into());
        assert_eq!(status(&c, &p, "b"), Status::Available);
    }

    #[test]
    fn story_traders_start_closed() {
        let tr = |id: &str, story: Option<&str>| Trader {
            id: id.into(), name: id.into(), image: String::new(), max_level: 4, opened_by: None, story: story.map(str::to_owned),
        };
        let mut c = cat(vec![task("a"), task("b"), Task { trader: "free".into(), ..task("f") }]);
        c.traders = vec![tr("p", Some("Tour")), tr("free", None)];
        let mut p = Progress { level: 7, ..Default::default() };
        assert_eq!(status(&c, &p, "a"), Status::Locked(vec![Block::Trader("p".into())]));
        assert_eq!(status(&c, &p, "f"), Status::Available);
        assert_eq!(p.unasked(&c).len(), 1);
        // Con una misión suya hecha es que ya se tiene.
        p.done.insert("a".into());
        assert_eq!(status(&c, &p, "b"), Status::Available);
        p.done.clear();
        p.loyalty.insert("p".into(), 0);
        assert!(p.unasked(&c).is_empty() && matches!(status(&c, &p, "a"), Status::Locked(_)));
        p.loyalty.insert("p".into(), 1);
        assert_eq!(status(&c, &p, "a"), Status::Available);
    }

    #[test]
    fn unverifiable_conditions_wait_for_the_player() {
        let rep = vec![RepReq { trader: "p".into(), op: ">=".into(), value: 4.0 }];
        let c = cat(vec![
            Task { notes: vec!["Scav karma of -1".into()], reputation: rep, ..task("a") },
            Task { notes: vec!["Scav karma of -1".into()], ..task("b") }, after("c", "a", "active"),
        ]);
        let mut p = Progress::default();
        assert_eq!(status(&c, &p, "a"), Status::Locked(vec![Block::Confirm("Scav karma of -1".into())]));
        assert!(matches!(status(&c, &p, "c"), Status::Locked(_)));
        p.confirmed.insert("Scav karma of -1".into());
        assert!(["a", "b", "c"].iter().all(|t| status(&c, &p, t) == Status::Available));
    }

    #[test]
    fn quota_can_depend_on_the_faction() {
        let c = cat(vec![task("a"), Task { pool_side: Some((1, 0)), ..task("b") }]);
        let mut p = Progress::default();
        assert_eq!(status(&c, &p, "b"), Status::Locked(vec![Block::Pool { trader: "p".into(), ll: 1, have: 0, need: 1 }]));
        p.faction = "USEC".into();
        assert_eq!(status(&c, &p, "b"), Status::Available);
    }

    #[test]
    fn any_prerequisite_is_enough() {
        let both = [after("x", "a", "complete"), after("x", "b", "complete")].map(|t| t.prereqs[0].clone()).to_vec();
        let c = cat(vec![task("a"), task("b"), Task { any_prereq: true, prereqs: both, ..task("c") }]);
        let mut p = Progress::default();
        assert_eq!(status(&c, &p, "c"), Status::Locked(vec![Block::AnyTask(vec![0, 1])]));
        p.done.insert("b".into());
        assert_eq!(status(&c, &p, "c"), Status::Available);
        assert_eq!(p.complete(&c, "c"), 0);
    }

    #[test]
    fn other_faction_prerequisites_are_ignored() {
        let c = cat(vec![Task { faction: Some("USEC".into()), ..task("u") }, after("c", "u", "complete")]);
        let mut p = Progress::default();
        assert_eq!(status(&c, &p, "c"), Status::Available);
        p.faction = "USEC".into();
        assert!(matches!(status(&c, &p, "c"), Status::Locked(_)));
    }

    #[test]
    fn exclusive_tasks_fail_and_come_back() {
        let c = cat(vec![task("a"), Task { fail_if_done: vec!["a".into()], ..task("b") }, after("c", "b", "failed")]);
        let mut p = Progress::default();
        p.complete(&c, "a");
        assert_eq!(status(&c, &p, "b"), Status::Failed);
        assert_eq!(status(&c, &p, "c"), Status::Available);
        p.reopen(&c, "a");
        assert_eq!(status(&c, &p, "b"), Status::Available);
    }

    #[test]
    fn cycles_do_not_hang() {
        let c = cat(vec![after("a", "b", "complete"), after("b", "a", "complete")]);
        let mut p = Progress::default();
        assert!(matches!(status(&c, &p, "a"), Status::Locked(_)));
        p.complete(&c, "a");
        assert_eq!(p.done.len(), 2);
    }

    #[test]
    fn handing_over_uses_stock_and_undoing_returns_it() {
        let o = give("o", "salewa", 3, true);
        let c = cat(vec![Task { objectives: vec![o.clone()], ..task("a") }]);
        let mut p = Progress::default();
        p.stock.insert("salewa".into(), Stock { fir: 2, other: 5 });
        p.set_objective(&o, 1);
        assert_eq!(p.stock["salewa"], Stock { fir: 1, other: 5 });
        p.complete(&c, "a");
        assert_eq!(p.stock["salewa"], Stock { fir: 0, other: 5 });
        p.set_objective(&o, 1);
        assert_eq!(p.stock["salewa"], Stock { fir: 1, other: 5 });
        p.reopen(&c, "a");
        assert_eq!(p.stock["salewa"], Stock { fir: 2, other: 5 });
        assert!(p.used.is_empty());
    }

    #[test]
    fn spare_fir_covers_normal_needs() {
        let t = Task { objectives: vec![give("1", "x", 2, true), give("2", "x", 3, false)], ..task("a") };
        let c = cat(vec![t]);
        let p = Progress::default();
        let n = needs(&c, &p, &Derived::new(&c, &p), ALL).remove(0);
        assert_eq!((n.fir, n.other), (2, 3));
        assert_eq!(n.missing(Stock { fir: 4, other: 0 }), (0, 1));
        assert_eq!(n.missing(Stock { fir: 0, other: 9 }), (2, 0));
    }

    #[test]
    fn refs_builders_swaps_materials_except_stash() {
        let level = |id: &str| StationLevel {
            id: id.into(), level: 1, seconds: 0, stations: vec![], traders: vec![], skills: vec![],
            items: vec![ItemReq { item: "bolts".into(), count: 4, fir: false }],
        };
        let st = |id: &str, slug: &str| Station {
            id: id.into(), slug: slug.into(), name: Text::same(id), image: String::new(), levels: vec![level(id)],
        };
        let mut p = Progress { refs_builders: true, ..Default::default() };
        p.ref_costs.insert("gym".into(), (10, 0));
        let (gym, stash) = (st("gym", "gym"), st("stash", "stash"));
        assert_eq!(p.station_items(&gym, &gym.levels[0]), [ItemReq { item: GP_COIN.into(), count: 10, fir: false }]);
        assert_eq!(p.station_items(&stash, &stash.levels[0])[0].item, "bolts");
        p.stock.insert(GP_COIN.into(), Stock { fir: 0, other: 12 });
        p.set_station(&gym, 1, true);
        assert_eq!(p.stock[GP_COIN].other, 2);
        p.set_station(&gym, 0, false);
        assert_eq!(p.stock[GP_COIN].other, 12);
    }
}
