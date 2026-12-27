//! Marca en el progreso lo que cuentan los registros del juego.
use crate::{logs::{Event, Kind}, model::*, progress::Progress, wiki::ID_PREFIX};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Auto {
    pub on: bool,
    /// Carpeta del juego; vacía, se busca sola.
    pub folder: String,
    /// No se hace caso de nada anterior (segundos desde 1970).
    pub from: i64,
    /// Misiones aceptadas en el juego y sin terminar.
    pub active: BTreeSet<String>,
    /// Mensajes ya aplicados: lo que el jugador corrija después no se vuelve a marcar.
    seen: BTreeSet<String>,
    /// Misiones que en el juego tienen otro identificador; vacío, no es ninguna.
    names: BTreeMap<String, String>,
    /// Terminadas que no se sabe cuáles son.
    pub unknown: BTreeMap<String, Unknown>,
    /// Señalar en el plano dónde se ha hecho la última captura de pantalla.
    pub shots: bool,
    /// Carpeta de las capturas; vacía, se busca sola.
    pub shots_folder: String,
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Unknown {
    pub trader: String,
    pub gift: Vec<(String, u32)>,
}

impl Auto {
    /// Para un progreso que empieza de cero.
    pub fn fresh(&self, from: i64) -> Self {
        Self { on: self.on, folder: self.folder.clone(), from, shots: self.shots, shots_folder: self.shots_folder.clone(), ..Default::default() }
    }

    /// Al apagarlo, lo que estaba en curso deja de saberse.
    pub fn stop(&mut self) {
        self.on = false;
        self.active.clear();
        self.seen.retain(|k| !k.starts_with(tag(Kind::Started)));
    }
}

fn tag(k: Kind) -> &'static str {
    match k {
        Kind::Started => "empezada:",
        Kind::Failed => "fallida:",
        Kind::Finished => "terminada:",
    }
}

/// Lo que se ha marcado.
#[derive(Default, PartialEq, Debug)]
pub struct Heard {
    pub done: Vec<String>,
    pub failed: Vec<String>,
    /// Previas que se han marcado con ellas.
    pub before: usize,
}

impl Heard {
    pub fn text(&self, cat: &Catalog) -> Option<String> {
        let name = |id: &String| cat.index.get(id).map_or_else(|| id.clone(), |i| cat.tasks[*i].name.en.clone());
        match (self.done.as_slice(), self.failed.as_slice(), self.before) {
            ([], [], _) => None,
            ([one], [], 0) => Some(format!("{}: completada en el juego", name(one))),
            ([one], [], 1) => Some(format!("{}: completada en el juego, junto con 1 misión previa", name(one))),
            ([one], [], n) => Some(format!("{}: completada en el juego, junto con {n} misiones previas", name(one))),
            ([], [one], _) => Some(format!("{}: fallida en el juego", name(one))),
            (a, b, n) => Some(format!("{} misiones marcadas según el juego", a.len() + b.len() + n)),
        }
    }
}

/// Lo que da la wiki por la misión es justo lo que ha dado el comerciante. El dinero no
/// se compara: depende del hideout.
fn same_gift(t: &Task, gift: &[(String, u32)]) -> bool {
    let got: Vec<_> = gift.iter().filter(|(i, _)| !is_money(i)).collect();
    let mut known = t.gift.iter().filter(|(i, _)| !i.starts_with(UNREAD)).peekable();
    got.len() == t.gift.len() && known.peek().is_some() && known.all(|g| got.contains(&g))
}

impl Progress {
    /// Aplica los mensajes nuevos, por orden.
    pub fn hear(&mut self, cat: &Catalog, events: &[Event]) -> Heard {
        let mut out = Heard::default();
        let mut list: Vec<&Event> = events.iter().filter(|e| e.when >= self.auto.from).collect();
        list.sort_by_key(|e| e.when);
        for e in list {
            let key = format!("{}{}:{}", tag(e.kind), e.task, e.when);
            if self.auto.seen.contains(&key) {
                continue;
            }
            let Some(id) = self.identify(cat, &e.task, &e.trader, &e.gift) else {
                if e.kind == Kind::Finished && !self.auto.names.contains_key(&e.task) {
                    self.auto.unknown.insert(e.task.clone(), Unknown { trader: e.trader.clone(), gift: e.gift.clone() });
                    self.auto.seen.insert(key);
                }
                continue;
            };
            self.auto.seen.insert(key);
            match e.kind {
                Kind::Finished => self.finish(cat, id, &mut out),
                _ if self.done.contains(&id) => {}
                Kind::Started => {
                    self.failed.remove(&id);
                    out.failed.retain(|x| *x != id);
                    self.auto.active.insert(id);
                }
                Kind::Failed => {
                    self.auto.active.remove(&id);
                    if self.failed.insert(id.clone()) {
                        out.failed.push(id);
                    }
                }
            }
        }
        out
    }

    fn finish(&mut self, cat: &Catalog, id: String, out: &mut Heard) {
        self.auto.active.remove(&id);
        out.failed.retain(|x| *x != id);
        if !self.done.contains(&id) {
            out.before += self.complete(cat, &id);
            out.done.push(id);
        }
    }

    /// Misión del catálogo a la que se refiere el juego.
    fn identify(&mut self, cat: &Catalog, task: &str, trader: &str, gift: &[(String, u32)]) -> Option<String> {
        if cat.index.contains_key(task) {
            return Some(task.to_owned());
        }
        if let Some(name) = self.auto.names.get(task) {
            return cat.index.contains_key(name).then(|| name.clone());
        }
        // Las que solo están en la wiki no tienen identificador: se conocen por lo que dan.
        let mut same = cat.tasks.iter().filter(|t| t.trader == trader && same_gift(t, gift) && !self.auto.names.values().any(|n| *n == t.id));
        let (one, None) = (same.next()?, same.next()) else { return None };
        self.auto.names.insert(task.to_owned(), one.id.clone());
        Some(one.id.clone())
    }

    /// Vuelve a mirar las que no se reconocían, con un catálogo nuevo o una respuesta.
    pub fn settle(&mut self, cat: &Catalog) -> Heard {
        let mut out = Heard::default();
        for (task, u) in self.auto.unknown.clone() {
            if let Some(id) = self.identify(cat, &task, &u.trader, &u.gift) {
                self.auto.unknown.remove(&task);
                self.finish(cat, id, &mut out);
            }
        }
        out
    }

    /// El jugador dice cuál es, o que no es ninguna.
    pub fn answer(&mut self, cat: &Catalog, task: &str, which: Option<&str>) -> Heard {
        self.auto.names.insert(task.to_owned(), which.unwrap_or_default().to_owned());
        if which.is_none() {
            self.auto.unknown.remove(task);
        }
        self.settle(cat)
    }

    /// Una terminada sin reconocer, y cuáles puede ser.
    pub fn doubt(&self, cat: &Catalog) -> Option<(&str, &Unknown, Vec<usize>)> {
        self.auto.unknown.iter().filter(|_| self.auto.on).find_map(|(task, u)| {
            let may = |t: &Task| t.id.starts_with(ID_PREFIX) && t.trader == u.trader && !t.prestige && !self.done.contains(&t.id);
            let list: Vec<usize> = (0..cat.tasks.len()).filter(|i| may(&cat.tasks[*i])).collect();
            (!list.is_empty()).then_some((task.as_str(), u, list))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::{Derived, Status};

    fn task(id: &str) -> Task {
        Task { id: id.into(), name: Text::same(id), trader: "p".into(), ll: 1, ..Default::default() }
    }
    fn after(id: &str, prev: &str) -> Task {
        Task { prereqs: vec![Prereq { task: prev.into(), status: vec!["complete".into()], faction: None }], ..task(id) }
    }
    fn cat(tasks: Vec<Task>) -> Catalog {
        let mut c = Catalog { tasks, ..Default::default() };
        c.reindex();
        c
    }
    fn event(kind: Kind, task: &str, when: i64, gift: &[(&str, u32)]) -> Event {
        Event { kind, task: task.into(), trader: "p".into(), when, gift: gift.iter().map(|(i, n)| ((*i).to_owned(), *n)).collect() }
    }
    fn on() -> Progress {
        Progress { auto: Auto { on: true, ..Default::default() }, ..Default::default() }
    }
    fn status(c: &Catalog, p: &Progress, id: &str) -> Status {
        Derived::new(c, p).status[c.index[id]].clone()
    }

    #[test]
    fn quests_follow_the_game() {
        let c = cat(vec![task("a"), after("b", "a"), Task { player_level: 40, ..task("c") }]);
        let mut p = on();
        // Si el juego la ha dado, está disponible aunque aquí falte algo.
        assert!(matches!(status(&c, &p, "c"), Status::Locked(_)));
        p.hear(&c, &[event(Kind::Started, "c", 1, &[])]);
        assert_eq!(status(&c, &p, "c"), Status::Available);
        // Llegan desordenadas, y terminar una marca sus previas.
        let h = p.hear(&c, &[event(Kind::Finished, "c", 5, &[]), event(Kind::Failed, "c", 2, &[]), event(Kind::Started, "c", 3, &[]), event(Kind::Finished, "b", 6, &[])]);
        assert_eq!((h.done, h.failed.len(), h.before), (vec!["c".to_owned(), "b".to_owned()], 0, 1));
        assert!(p.failed.is_empty() && p.auto.active.is_empty() && p.done.len() == 3);
    }

    #[test]
    fn corrections_by_hand_are_kept() {
        let c = cat(vec![task("a"), task("b")]);
        let all = [event(Kind::Finished, "a", 10, &[]), event(Kind::Failed, "b", 11, &[])];
        let mut p = on();
        p.hear(&c, &all);
        p.reopen(&c, "a");
        p.reopen(&c, "b");
        assert_eq!(p.hear(&c, &all), Heard::default());
        assert!(p.done.is_empty() && p.failed.is_empty());
        // Tampoco cuenta lo de antes de empezar de cero.
        let mut p = on();
        p.auto.from = 11;
        assert_eq!(p.hear(&c, &all).done.len(), 0);
        assert!(p.failed.contains("b"));
    }

    #[test]
    fn wiki_quests_are_known_by_their_rewards() {
        let gift = |v: &[(&str, u32)]| v.iter().map(|(i, n)| ((*i).to_owned(), *n)).collect::<Vec<_>>();
        let wiki = |name: &str, g: &[(&str, u32)]| Task { gift: gift(g), ..task(&format!("wiki:{name}")) };
        let c = cat(vec![wiki("Cable", &[("whiskey", 2), ("salewa", 2)]), wiki("Paz", &[("m4", 1), ("?Algo raro", 1)]), wiki("Otra", &[])]);
        let mut p = on();
        let h = p.hear(&c, &[
            event(Kind::Finished, "x1", 1, &[(EUROS, 750), ("salewa", 2), ("whiskey", 2)]),
            event(Kind::Finished, "x2", 2, &[("m4", 1), ("raro", 1)]),
            event(Kind::Finished, "x3", 3, &[("salewa", 2)]),
        ]);
        assert_eq!(h.done, ["wiki:Cable", "wiki:Paz"]);
        // La que no se reconoce se pregunta.
        let (id, _, list) = p.doubt(&c).unwrap();
        assert_eq!((id, list), ("x3", vec![2]));
        assert_eq!(p.answer(&c, "x3", Some("wiki:Otra")).done, ["wiki:Otra"]);
        assert!(p.doubt(&c).is_none() && p.done.len() == 3);
        // Y si tarkov.dev la publica después, se marca sola.
        let mut p = on();
        p.hear(&c, &[event(Kind::Finished, "x4", 1, &[])]);
        assert_eq!(p.settle(&cat(vec![task("x4")])).done, ["x4"]);
        // "Ninguna de estas" no se vuelve a preguntar.
        let mut p = on();
        p.hear(&c, &[event(Kind::Finished, "x5", 1, &[])]);
        p.answer(&c, "x5", None);
        p.hear(&c, &[event(Kind::Finished, "x5", 9, &[])]);
        assert!(p.doubt(&c).is_none() && p.done.is_empty());
    }

    /// Contra los registros del juego de este ordenador, sin guardar nada.
    #[test]
    #[ignore = "lee los registros del juego y los datos ya descargados"]
    fn game_logs() {
        let c = crate::sync::load_catalog().expect("faltan los datos: lanza antes `tour`");
        let since = c.season.as_ref().and_then(|s| s.start).unwrap() * 86_400;
        let ear = crate::logs::listen(Default::default(), String::new(), since);
        let Ok(crate::logs::Msg::Quests(events)) = ear.inbox.recv_timeout(std::time::Duration::from_secs(20)) else { panic!("no hay registros de esta temporada") };
        let mut p = on();
        let h = p.hear(&c, &events);
        let name = |id: &String| c.index.get(id).map_or("?", |i| c.tasks[*i].name.en.as_str());
        println!("{} mensajes; {} terminadas, {} previas, {} fallidas, {} en curso, {} sin reconocer", events.len(), h.done.len(), h.before, h.failed.len(), p.auto.active.len(), p.auto.unknown.len());
        println!("terminadas: {:?}\nen curso: {:?}\nnombres: {:?}", h.done.iter().map(name).collect::<Vec<_>>(), p.auto.active.iter().map(name).collect::<Vec<_>>(), p.auto.names);
        assert_eq!(p.hear(&c, &events), Heard::default());
        assert!(!h.done.is_empty());
    }
}
