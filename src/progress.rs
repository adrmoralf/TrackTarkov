//! Progreso del personaje y reglas: qué está disponible y qué falta guardar.
use crate::{auto::Auto, model::*, store, wiki};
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
    pub map_layers: MapLayers,
    /// Sin animaciones.
    pub still: bool,
    /// Marcado automático con los registros del juego.
    pub auto: Auto,
    /// Lo que haya apuntado otra versión y esta no conozca: se conserva al guardar.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            setup_done: false, season: 0, season_name: String::new(), level: 1, faction: "BEAR".into(),
            loyalty: BTreeMap::new(), confirmed: BTreeSet::new(), done: BTreeSet::new(), failed: BTreeSet::new(),
            objectives: BTreeMap::new(), stock: BTreeMap::new(), used: BTreeMap::new(),
            stations: BTreeMap::new(), refs_builders: false, advanced_hideout: false,
            ref_costs: BTreeMap::new(), lang: Lang::Es, raid_map: String::new(), map_layers: MapLayers::default(), still: false, auto: Auto::default(), extra: Default::default(),
        }
    }
}

fn path() -> PathBuf {
    store::dir().join("progreso.json")
}

/// Lee el progreso. Si un dato suelto no se entiende, se salva el resto; devuelve cuáles fallan.
fn read(bytes: &[u8]) -> Option<(Progress, Vec<String>)> {
    use serde_json::{Map, Value};
    if let Ok(p) = serde_json::from_slice(bytes) {
        return Some((p, Vec::new()));
    }
    let Ok(Value::Object(all)) = serde_json::from_slice(bytes) else { return None };
    let (mut good, mut lost) = (Map::new(), Vec::new());
    for (k, v) in all {
        let one = Map::from_iter([(k.clone(), v.clone())]);
        if serde_json::from_value::<Progress>(Value::Object(one)).is_ok() { good.insert(k, v); } else { lost.push(k) }
    }
    Some((serde_json::from_value(Value::Object(good)).ok()?, lost))
}

const COPIES: usize = 20;

/// Guarda una copia al abrir el programa si algo ha cambiado desde la última.
fn back_up(dir: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut old: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(d) => d.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|x| x == "json")).collect(),
        Err(_) => Vec::new(),
    };
    old.sort();
    if old.last().and_then(|p| std::fs::read(p).ok()).is_some_and(|last| last == bytes) {
        return Ok(());
    }
    store::write(&dir.join(format!("progreso-{}.json", now())), bytes)?;
    for p in old.iter().take((old.len() + 1).saturating_sub(COPIES)) {
        let _ = std::fs::remove_file(p);
    }
    Ok(())
}

impl Progress {
    /// Si el archivo existe pero no se puede leer, se aparta en vez de pisarlo.
    pub fn load() -> (Self, Option<String>) {
        let p = path();
        if !p.exists() {
            return (Self::default(), None);
        }
        let bytes = std::fs::read(&p).unwrap_or_default();
        if let Some((v, lost)) = read(&bytes) {
            let copied = back_up(&store::dir().join("copias"), &bytes);
            let note = match copied {
                Err(e) => Some(format!("No se pudo guardar una copia de tu progreso: {e}")),
                Ok(()) if !lost.is_empty() => Some(format!(
                    "No he podido leer una parte de tu progreso ({}). El resto está bien, y el archivo original está en la carpeta «copias».", lost.join(", ")
                )),
                Ok(()) => None,
            };
            return (v, note);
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
            || cat.tasks.iter().any(|t| t.trader == id && (self.done.contains(&t.id) || self.auto.active.contains(&t.id)))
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
        for set in [&mut self.done, &mut self.failed, &mut self.auto.active] {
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
        let ids: HashSet<&str> = cat.tasks.iter().flat_map(|t| &t.objectives).map(|o| o.id.as_str()).collect();
        let gone: BTreeSet<String> = self.objectives.keys().chain(self.used.keys()).chain(self.stock.keys())
            .filter(|id| id.starts_with(wiki::ID_PREFIX) && !ids.contains(id.as_str())).cloned().collect();
        for id in gone {
            // "wiki:<título>#<objetivo>".
            let Some((title, goal)) = id[wiki::ID_PREFIX.len()..].split_once('#') else { continue };
            let goal = fold(goal);
            let new = cat.tasks.iter().filter(|t| t.wiki_title == title).flat_map(|t| &t.objectives)
                .find(|o| fold(&o.text.en) == goal && !self.objectives.contains_key(&o.id));
            let Some(o) = new else { continue };
            if let Some(n) = self.objectives.remove(&id) {
                self.objectives.insert(o.id.clone(), n);
            }
            if let Some(u) = self.used.remove(&id) {
                self.used.insert(o.id.clone(), u);
            }
            if let Some(s) = self.stock.remove(&id) {
                self.stock.insert(stock_key(o).to_owned(), s);
            }
            changed = true;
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

/// Qué se hace con el objeto.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use {
    /// Abre una puerta; se conserva.
    Key,
    /// Se deja en un sitio durante la raid.
    Plant,
    Give,
    Build,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Purpose {
    pub from: Source,
    pub how: Use,
    pub count: u32,
    pub fir: bool,
}

#[derive(Clone, Debug)]
pub struct Need {
    pub key: String,
    /// Más de uno: sirve cualquiera.
    pub items: Vec<String>,
    pub fir: u32,
    pub other: u32,
    pub sources: Vec<Purpose>,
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
    pub fn is_for(&self, how: Use) -> bool {
        self.sources.iter().any(|s| s.how == how)
    }
    /// Varias llaves que abren lo mismo: cada una se apunta por separado.
    fn either_key(&self) -> bool {
        self.items.len() > 1 && self.is_for(Use::Key)
    }
    /// Lo que se tiene apuntado para esto.
    pub fn stock(&self, p: &Progress) -> Stock {
        let get = |k: &String| p.stock.get(k).copied().unwrap_or_default();
        if !self.either_key() {
            return get(&self.key);
        }
        self.items.iter().map(get).fold(Stock::default(), |a, b| Stock { fir: a.fir + b.fir, other: a.other + b.other })
    }
    /// Dónde y qué guardar para que [`Need::stock`] pase a ser `next`.
    pub fn store(&self, p: &Progress, next: Stock) -> (String, Stock) {
        if !self.either_key() {
            return (self.key.clone(), next);
        }
        let get = |k: &String| p.stock.get(k).copied().unwrap_or_default();
        let count = |k: &String| get(k).fir + get(k).other;
        // La que ya se tiene; si no hay ninguna, la primera.
        let target = self.items.iter().rev().max_by_key(|k| count(k)).unwrap_or(&self.key);
        let (all, own) = (self.stock(p), get(target));
        let left = |next: u32, all: u32, own: u32| next.saturating_sub(all - own);
        (target.clone(), Stock { fir: left(next.fir, all.fir, own.fir), other: left(next.other, all.other, own.other) })
    }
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
    } else if p.auto.active.contains(&t.id) {
        // Si el juego ya la ha dado, es que se cumple todo.
        Status::Available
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
    /// Objetos que se entregan en una misión.
    pub give: bool,
    /// Objetos que se dejan en un sitio durante la raid.
    pub plant: bool,
    pub keys: bool,
    pub hideout: bool,
    /// Solo misiones disponibles y el siguiente nivel de cada módulo.
    pub only_now: bool,
}

pub fn needs(cat: &Catalog, p: &Progress, d: &Derived, f: NeedFilter) -> Vec<Need> {
    let mut map: BTreeMap<String, Need> = BTreeMap::new();
    let mut keys: BTreeMap<&[String], Vec<Purpose>> = BTreeMap::new();
    let mut add = |key: &str, items: &[String], n: u32, fir: bool, from: Source, how: Use| {
        let e = map.entry(key.to_owned()).or_insert_with(|| Need {
            key: key.to_owned(), items: items.to_vec(), fir: 0, other: 0, sources: Vec::new(),
        });
        *(if fir { &mut e.fir } else { &mut e.other }) += n;
        e.sources.push(Purpose { from, how, count: n, fir });
    };
    if f.give || f.plant || f.keys {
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
                let how = if o.kind == "giveItem" { Use::Give } else { Use::Plant };
                if left > 0 && (if how == Use::Give { f.give } else { f.plant }) {
                    add(stock_key(o), &o.items, left, o.fir, Source::Task(i), how);
                }
            }
            for o in t.objectives.iter().filter(|o| f.keys && !o.optional && p.objective(o) < o.count) {
                for group in &o.keys {
                    let who = Purpose { from: Source::Task(i), how: Use::Key, count: 1, fir: false };
                    let list = keys.entry(group).or_default();
                    if !list.contains(&who) {
                        list.push(who);
                    }
                }
            }
        }
    }
    if f.hideout {
        for (i, s) in cat.stations.iter().enumerate() {
            let have = p.station(s);
            for l in s.levels.iter().filter(|l| l.level > have && (!f.only_now || l.level == have + 1)) {
                for r in p.station_items(s, l) {
                    add(&r.item, std::slice::from_ref(&r.item), r.count, r.fir, Source::Station(i, l.level), Use::Build);
                }
            }
        }
    }
    for (group, sources) in keys {
        // Una llave vale para todas sus misiones, y también la que luego haya que entregar.
        let key = group.join("|");
        let e = map.entry(key.clone()).or_insert_with(|| Need { key, items: group.to_vec(), fir: 0, other: 0, sources: Vec::new() });
        if e.fir + e.other == 0 {
            e.other = 1;
        }
        e.sources.splice(0..0, sources);
    }
    map.into_values().collect()
}

/// Cuánto falta para poder empezar una misión.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Wait {
    /// Misiones que hay que terminar antes.
    pub tasks: u32,
    /// Nivel que hay que tener.
    pub level: u32,
    /// El comerciante al que más lealtad le falta: su sitio en la lista, la que pide y cuánta falta.
    pub loyalty: Option<(usize, u8, u8)>,
    /// Falta algo que no se puede medir, como el acceso a un comerciante o el karma.
    pub other: bool,
}

impl Wait {
    /// Para ordenar: una misión y un nivel cuentan lo mismo, y subir la lealtad, como varias.
    pub fn rank(&self, level: u32) -> u32 {
        let loyalty = self.loyalty.map_or(0, |l| u32::from(l.2) * 5);
        self.tasks.max(self.level.saturating_sub(level)).max(loyalty).max(if self.other { 3 } else { 1 })
    }

    /// Hacen falta los dos.
    fn and(self, o: Self) -> Self {
        Self {
            tasks: self.tasks.max(o.tasks), level: self.level.max(o.level), other: self.other || o.other,
            loyalty: self.loyalty.into_iter().chain(o.loyalty).max_by_key(|l| l.2),
        }
    }
}

/// Lo que falta para cada misión. Para las disponibles, nada.
pub fn waits(cat: &Catalog, p: &Progress, d: &Derived) -> Vec<Wait> {
    fn of(cat: &Catalog, p: &Progress, d: &Derived, i: usize, memo: &mut Vec<Option<Wait>>) -> Wait {
        if let Some(w) = memo[i] {
            return w;
        }
        // Un ciclo en los datos no puede colgar el programa.
        memo[i] = Some(Wait::default());
        let Status::Locked(blocks) = &d.status[i] else { return Wait::default() };
        let next = |w: Wait| Wait { tasks: w.tasks + 1, ..w };
        let mut out = Wait::default();
        for b in blocks {
            out = out.and(match b {
                Block::Level(level) => Wait { level: *level, ..Default::default() },
                Block::Task(j, _) => next(of(cat, p, d, *j, memo)),
                Block::AnyTask(list) => list.iter().map(|j| next(of(cat, p, d, *j, memo))).min_by_key(|w| w.rank(p.level)).unwrap_or_default(),
                Block::Pool { have, need, .. } => Wait { tasks: need - have, ..Default::default() },
                Block::Loyalty(who, n) => {
                    let lacks = n.saturating_sub(p.ll(who).max(1));
                    Wait { loyalty: cat.traders.iter().position(|t| t.id == *who).filter(|_| lacks > 0).map(|t| (t, *n, lacks)), ..Default::default() }
                }
                Block::Trader(_) | Block::Confirm(_) | Block::Prestige => Wait { other: true, ..Default::default() },
            });
        }
        memo[i] = Some(out);
        out
    }
    let mut memo = vec![None; cat.tasks.len()];
    (0..cat.tasks.len()).map(|i| of(cat, p, d, i, &mut memo)).collect()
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
    const ALL: NeedFilter = NeedFilter { give: true, plant: true, keys: true, hideout: true, only_now: false };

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
    fn waits_count_quests_and_levels() {
        let c = cat(vec![
            task("a"), after("b", "a", "complete"), after("c", "b", "complete"),
            Task { player_level: 30, ..task("d") }, after("e", "d", "complete"),
            Task { any_prereq: true, prereqs: [after("", "c", "complete").prereqs, after("", "a", "complete").prereqs].concat(), ..task("f") },
            Task { pool: Some(4), ..task("g") }, Task { ll: 3, ..task("h") }, after("i", "h", "complete"),
            Task { notes: vec!["karma".into()], ..task("j") },
        ]);
        let c = Catalog { traders: vec![Trader { id: "p".into(), name: "P".into(), image: String::new(), max_level: 4, opened_by: None, story: None }], ..c };
        let p = Progress { level: 10, ..Default::default() };
        let w = waits(&c, &p, &Derived::new(&c, &p));
        let of = |id: &str| (w[c.index[id]].tasks, w[c.index[id]].level);
        assert_eq!([of("a"), of("b"), of("c")], [(0, 0), (1, 0), (2, 0)]);
        assert_eq!([of("d"), of("e")], [(0, 30), (1, 30)]);
        // Con una de las dos basta: cuenta la más cercana.
        assert_eq!((of("f"), of("g")), ((1, 0), (4, 0)));
        assert_eq!(w[c.index["e"]].rank(10), 20);
        // La lealtad que falta pesa, y la heredan las siguientes.
        assert_eq!((w[c.index["i"]].loyalty, w[c.index["i"]].rank(10)), (Some((0, 3, 2)), 10));
        assert_eq!(w[c.index["j"]].rank(10), 3);
    }

    #[test]
    fn progress_survives_a_version_change() {
        // Un campo que esta versión no conoce vuelve a guardarse tal cual.
        let (p, lost) = read(br#"{"level": 10, "faction": "USEC", "futuro": {"a": [1, 2]}}"#).unwrap();
        assert!(lost.is_empty() && p.level == 10 && p.faction == "USEC");
        let again = serde_json::to_value(&p).unwrap();
        assert_eq!(again["futuro"]["a"][1], 2);
        // Uno que cambió de formato no se lleva por delante lo demás.
        let (p, lost) = read(br#"{"level": 10, "done": ["x"], "loyalty": "otra cosa"}"#).unwrap();
        assert_eq!((p.level, p.done.len(), lost), (10, 1, vec!["loyalty".to_owned()]));
        assert!(read(b"{roto").is_none());
        // Archivo tal como lo escribía la primera versión: no cambiar nunca.
        let first = br#"{"setup_done": true, "season": 2, "season_name": "UNTAR Control", "level": 10, "faction": "BEAR",
            "loyalty": {"t": 2}, "done": ["a"], "failed": ["b"], "objectives": {"o": 1}, "stock": {"i": {"fir": 1, "other": 4}},
            "used": {"o": {"i": {"fir": 0, "other": 2}}}, "stations": {"s": 1}, "refs_builders": true, "advanced_hideout": false,
            "ref_costs": {"l": [5, 6]}, "lang": "Es", "raid_map": "Customs"}"#;
        let (p, lost) = read(first).unwrap();
        assert!(lost.is_empty() && p.extra.is_empty() && p.setup_done && p.refs_builders);
        assert_eq!((p.stock["i"], p.used["o"]["i"].other, p.ref_costs["l"]), (Stock { fir: 1, other: 4 }, 2, (5, 6)));
        assert_eq!((p.loyalty["t"], p.stations["s"], p.objectives["o"], p.raid_map.as_str()), (2, 1, 1, "Customs"));
        assert!(p.done.contains("a") && p.failed.contains("b"));
        // El progreso completo se lee igual que se escribió.
        let mut p = Progress { level: 33, ..Default::default() };
        p.stock.insert("x".into(), Stock { fir: 1, other: 2 });
        p.ref_costs.insert("l".into(), (3, 4));
        p.stations.insert("s".into(), 2);
        p.confirmed.insert("c".into());
        assert_eq!(read(&serde_json::to_vec_pretty(&p).unwrap()).unwrap(), (p, vec![]));
    }

    #[test]
    fn copies_are_kept_and_rotated() {
        let dir = std::env::temp_dir().join(format!("tracktarkov-copias-{}", std::process::id()));
        for n in 0..COPIES + 5 {
            store::write(&dir.join(format!("progreso-{n:03}.json")), b"viejo").unwrap();
        }
        back_up(&dir, b"nuevo").unwrap();
        back_up(&dir, b"nuevo").unwrap();
        let count = std::fs::read_dir(&dir).unwrap().count();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(count, COPIES);
    }

    #[test]
    fn marks_follow_a_quest_from_the_wiki_to_tarkov_dev() {
        let goal = |id: &str| Objective { text: Text::same("Hand over 3 kits"), ..give(id, "kit", 3, true) };
        let c = cat(vec![Task { wiki_title: "Nueva".into(), objectives: vec![goal("abc")], ..task("t1") }]);
        let mut p = Progress::default();
        p.done.insert("wiki:Nueva".into());
        p.objectives.insert("wiki:Nueva#Hand over 3 kits".into(), 2);
        p.objectives.insert("wiki:Otra#Algo".into(), 1);
        assert!(p.migrate(&c));
        assert!(p.done.contains("t1") && p.objectives["abc"] == 2 && p.objectives.contains_key("wiki:Otra#Algo"));
        assert!(!p.migrate(&c));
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
    fn one_key_is_enough_for_every_quest() {
        let locked = |id: &str, keys: &[&str]| Objective {
            id: id.into(), kind: "visit".into(), count: 1, keys: vec![keys.iter().map(|k| k.to_string()).collect()], ..Default::default()
        };
        let plant = Objective { kind: "plantItem".into(), ..give("m", "marker", 2, false) };
        let c = cat(vec![
            Task { objectives: vec![locked("1", &["206"]), locked("2", &["206"]), plant], ..task("a") },
            Task { objectives: vec![locked("3", &["206"]), locked("4", &["220"]), give("5", "220", 1, false)], ..task("b") },
        ]);
        let mut p = Progress::default();
        let list = |p: &Progress, f| needs(&c, p, &Derived::new(&c, p), f).into_iter().map(|n| (n.key, n.fir + n.other, n.sources.len())).collect::<Vec<_>>();
        let want = |k: &str, n, s| (k.to_owned(), n, s);
        assert_eq!(list(&p, ALL), [want("206", 1, 2), want("220", 1, 2), want("marker", 2, 1)]);
        assert_eq!(list(&p, NeedFilter { keys: false, plant: false, ..ALL }), [want("220", 1, 1)]);
        p.done.insert("a".into());
        p.objectives.insert("3".into(), 1);
        assert_eq!(list(&p, ALL), [want("220", 1, 2)]);
    }

    #[test]
    fn either_key_counts_and_is_stored_once() {
        let o = Objective { id: "1".into(), kind: "visit".into(), count: 1, keys: vec![vec!["219".into(), "220".into()]], ..Default::default() };
        let c = cat(vec![Task { objectives: vec![o], ..task("a") }]);
        let mut p = Progress::default();
        let n = needs(&c, &p, &Derived::new(&c, &p), ALL).remove(0);
        let one = Stock { fir: 0, other: 1 };
        assert_eq!(n.store(&p, one), ("219".to_owned(), one));
        p.stock.insert("220".into(), one);
        assert_eq!((n.stock(&p), n.missing(n.stock(&p))), (one, (0, 0)));
        assert_eq!(n.store(&p, Stock::default()), ("220".to_owned(), Stock::default()));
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
