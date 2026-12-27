//! Actualización en segundo plano.
use crate::{model::*, store, tarkovdev, wiki::Wiki};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::mpsc::{Receiver, channel}};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Changed,
    Removed,
    WikiEdited,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Change {
    pub when: u64,
    pub kind: ChangeKind,
    pub task: String,
    pub name: Text,
    pub detail: String,
}

pub struct Outcome {
    pub catalog: Catalog,
    pub wiki: Wiki,
    pub changes: Vec<Change>,
    pub warnings: Vec<String>,
}

pub enum Msg {
    Status(String),
    Done(Box<Outcome>),
    Failed(String),
}

pub fn load_catalog() -> Option<Catalog> {
    let mut c: Catalog = store::load(&store::cache().join("catalog.json"))?;
    c.reindex();
    (c.version == CATALOG_VERSION && !c.tasks.is_empty()).then_some(c)
}
pub fn load_wiki() -> Wiki {
    store::load(&store::cache().join("wiki.json")).unwrap_or_default()
}
pub fn load_changes() -> Vec<Change> {
    store::load(&store::dir().join("novedades.json")).unwrap_or_default()
}

pub fn spawn(ctx: eframe::egui::Context) -> Receiver<Msg> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let send = |m| {
            let _ = tx.send(m);
            ctx.request_repaint();
        };
        send(match run(&|s| send(Msg::Status(s))) {
            Ok(o) => Msg::Done(Box::new(o)),
            Err(e) => Msg::Failed(e),
        });
    });
    rx
}

pub fn run(status: &dyn Fn(String)) -> Result<Outcome, String> {
    let agent = tarkovdev::agent();
    let old = load_catalog();
    let mut wiki = load_wiki();
    let mut warnings = Vec::new();

    if let Err(e) = tarkovdev::download(&agent, status) {
        if old.is_none() {
            return Err(e);
        }
        warnings.push(format!("{e}. Sigo con los últimos datos guardados."));
    }
    status("Descargando los planos de los mapas".into());
    if let Err(e) = tarkovdev::download_plans(&agent) {
        warnings.push(format!("{e}. Uso los últimos guardados."));
    }
    // Primera pasada solo para saber qué páginas de la wiki hacen falta.
    if let Err(e) = wiki.refresh_list(&agent) {
        warnings.push(format!("{e}. Uso la última lista de misiones guardada."));
    }
    let titles: Vec<String> = {
        let first = tarkovdev::build(&|_| None)?.catalog;
        let mut t: Vec<String> = first.tasks.into_iter()
            .map(|t| t.wiki_title).filter(|t| !t.is_empty()).chain(first.atlas.into_iter().map(|m| m.name)).chain(wiki.listed.iter().cloned()).collect();
        t.sort();
        t.dedup();
        t
    };
    let mut edited = Vec::new();
    match wiki.refresh(&agent, &titles, status) {
        Ok(e) => edited.extend(e),
        Err(e) => warnings.push(format!("{e}. Las guías pueden no estar al día.")),
    }
    status("Buscando misiones de temporada".into());
    match wiki.refresh_season(&agent) {
        Ok(e) => edited.extend(e),
        Err(e) => warnings.push(format!("{e}. Las misiones de temporada pueden no estar al día.")),
    }

    let mut built = tarkovdev::build(&|t| wiki.ll(t))?;
    wiki.merge(&mut built.catalog, &built.all_items, &built.absent);
    let catalog = built.finish();
    if let Some(old) = &old && catalog.tasks.len() * 2 < old.tasks.len() {
        return Err(format!(
            "La descarga solo trae {} misiones de {}. Conservo los datos anteriores.",
            catalog.tasks.len(), old.tasks.len()
        ));
    }
    let changes = old.as_ref().map(|o| diff(o, &catalog, &wiki, &edited)).unwrap_or_default();
    let disk = |e: std::io::Error| format!("No se pudieron guardar los datos: {e}");
    store::save(&store::cache().join("wiki.json"), &wiki, false).map_err(disk)?;
    store::save(&store::cache().join("catalog.json"), &catalog, false).map_err(disk)?;
    Ok(Outcome { catalog, wiki, changes, warnings })
}

/// Que tarkov.dev afine la posición de un punto no es una novedad.
fn same_goals(a: &[Objective], b: &[Objective]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| *a == Objective { spots: a.spots.clone(), ..b.clone() })
}
fn same_task(a: &Task, b: &Task) -> bool {
    same_goals(&a.objectives, &b.objectives) && *a == Task { objectives: a.objectives.clone(), gift: a.gift.clone(), ..b.clone() }
}

fn diff(old: &Catalog, new: &Catalog, wiki: &Wiki, edited: &[String]) -> Vec<Change> {
    let when = now();
    let mk = |kind, t: &Task, detail: &str| Change { when, kind, task: t.id.clone(), name: t.name.clone(), detail: detail.into() };
    let before: HashMap<&str, &Task> = old.tasks.iter().map(|t| (t.id.as_str(), t)).collect();
    let mut out = Vec::new();
    for t in &new.tasks {
        match before.get(t.id.as_str()) {
            None => out.push(mk(ChangeKind::Added, t, "Misión nueva")),
            Some(o) if !same_task(o, t) => {
                let mut what = Vec::new();
                if !same_goals(&o.objectives, &t.objectives) {
                    what.push("objetivos");
                }
                if o.rewards != t.rewards {
                    what.push("recompensas");
                }
                if (&o.prereqs, o.player_level, o.ll, (o.pool, o.pool_side), &o.trader_levels, &o.reputation)
                    != (&t.prereqs, t.player_level, t.ll, (t.pool, t.pool_side), &t.trader_levels, &t.reputation)
                {
                    what.push("requisitos");
                }
                if what.is_empty() {
                    what.push("datos generales");
                }
                out.push(mk(ChangeKind::Changed, t, &format!("Cambios en {}", what.join(", "))));
            }
            _ => {}
        }
        if edited.iter().any(|e| e == wiki.real(&t.wiki_title)) {
            out.push(mk(ChangeKind::WikiEdited, t, "Página de la wiki editada"));
        }
    }
    out.extend(old.tasks.iter().filter(|t| !new.index.contains_key(&t.id)).map(|t| mk(ChangeKind::Removed, t, "Misión retirada")));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prueba contra los servidores reales: `cargo test -- --ignored`.
    #[test]
    #[ignore = "usa la red"]
    fn live() {
        let dir = std::env::temp_dir().join("tracktarkov-test");
        // SAFETY: es la única prueba que toca el entorno y se lanza por separado.
        unsafe { std::env::set_var("TRACKTARKOV_DIR", &dir) };
        let o = run(&|s| println!("{s}")).unwrap();
        println!("avisos: {:?}", o.warnings);
        let c = &o.catalog;
        println!("{} misiones, {} objetos, {} mapas {:?}, temporada {:?}", c.tasks.len(), c.items.len(), c.maps.len(), c.maps, c.season);
        let count = |f: &dyn Fn(&Task) -> bool| c.tasks.iter().filter(|t| f(t)).count();
        println!("solo wiki {}, sin comerciante {}, sin objetivos {}", count(&|t| t.id.starts_with("wiki:")),
            count(&|t| t.trader.is_empty()), count(&|t| t.objectives.is_empty()));
        for t in c.tasks.iter().filter(|t| t.id.starts_with("wiki:") && (t.seasonal || !t.notes.is_empty() || t.any_prereq || t.prereqs.is_empty())) {
            println!("  notas {:?} niveles {:?} una={}", t.notes, t.trader_levels.len(), t.any_prereq);
            println!("- {} ({}) mapas {:?} previas {:?}", t.name.en, c.trader_name(&t.trader), t.maps, t.prereqs);
            for ob in &t.objectives {
                println!("    x{} {} fir={} items={:?}", ob.count, ob.text.en, ob.fir, ob.items.iter().map(|i| c.item_name(i)).collect::<Vec<_>>());
            }
        }
        assert!(o.warnings.is_empty());
        assert!(c.tasks.len() > 400 && c.stations.len() > 20 && c.season.is_some());
        assert!(c.tasks.iter().any(|t| t.seasonal));
        // Datos de temporada: sin lo que solo existe en el modo normal, y con precios.
        for gone in ["Surprise [PVP ZONE]", "Compensation for Damage - Trust", "New Beginning"] {
            assert!(!c.tasks.iter().any(|t| t.wiki_title == gone), "{gone} no está en temporada");
        }
        let cable = c.tasks.iter().find(|t| t.wiki_title == "Lay the Cable").unwrap();
        println!("mercado en {}, cambios {:?}, {} recetas, Lay the Cable da {:?}", c.flea_currency, c.rates, c.recipes.len(), cable.gift);
        println!("{} de {} objetos con precio de mercado, {} en tiendas", c.items.values().filter(|i| i.flea > 0).count(), c.items.len(), c.items.values().filter(|i| !i.shops.is_empty()).count());
        assert!(cable.gift.len() == 2 && c.recipes.len() > 100 && c.rates.contains_key("EUR"));
        let cars = c.atlas.iter().flat_map(|m| &m.exits).filter(|e| e.item.as_deref() == Some(EUROS)).count();
        println!("{cars} salidas en coche que se pagan en euros");
        assert!(cars > 0);
        assert!(c.atlas.iter().any(|m| m.ids.iter().any(|i| i == "bigmap")));
        let plans = c.atlas.iter().filter(|m| m.plan.is_some()).count();
        let spots: Vec<&Spot> = c.tasks.iter().flat_map(|t| &t.objectives).flat_map(|o| &o.spots).collect();
        let (mut inside, mut total) = (0, 0);
        for s in &spots {
            if let Some(p) = c.atlas.iter().find(|m| m.name == s.map).and_then(|m| m.plan.as_ref()) {
                let (u, v) = p.place(s.x, s.z);
                total += 1;
                inside += usize::from((0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v));
            }
        }
        println!("{} mapas, {plans} con plano, {} puntos, {inside}/{total} dentro del plano", c.atlas.len(), spots.len());
        assert!(plans >= 8 && total > 300 && inside * 100 >= total * 98);
        assert!(c.atlas.iter().all(|m| m.minutes > 0));
        for m in &c.atlas {
            println!("== {}: {} salidas, {} marcas, plano {}", m.name, m.exits.len(), m.places.len(), m.plan.is_some());
            for e in &m.exits {
                println!("  {}{} {} | {}", if e.pmc { "P" } else { "-" }, if e.scav { "S" } else { "-" }, e.name.en, e.needs.iter().map(|n| n.es.as_str()).collect::<Vec<_>>().join(" / "));
            }
            for p in m.places.iter().filter(|p| p.kind == Kind::Transit) {
                println!("  T {} | {}", p.name, p.needs.iter().map(|n| n.es.as_str()).collect::<Vec<_>>().join(" / "));
            }
        }

        // Nada de lo que sale disponible al empezar puede depender de otra cosa.
        let open = |p: &crate::progress::Progress| -> Vec<&Task> {
            let d = crate::progress::Derived::new(c, p);
            (0..c.tasks.len()).filter(|i| d.visible[*i] && d.status[*i] == crate::progress::Status::Available).map(|i| &c.tasks[i]).collect()
        };
        for side in ["BEAR", "USEC"] {
            let mut p = crate::progress::Progress { level: 7, faction: side.into(), ..Default::default() };
            for all in [false, true] {
                if all {
                    p.loyalty = c.traders.iter().filter(|t| t.story.is_some()).map(|t| (t.id.clone(), 1)).collect();
                }
                let list = open(&p);
                println!("{side} nivel 7, comerciantes {all}: {} disponibles", list.len());
                for t in &list {
                    println!("  {} | {} | previas {} cupo {}", c.trader_name(&t.trader), t.name.en, t.prereqs.len(), t.quota(side));
                    assert!(t.notes.is_empty() && t.quota(side) == 0 && t.player_level <= 7);
                }
            }
        }
        let task = |title: &str| c.tasks.iter().find(|t| t.wiki_title == title).unwrap();
        assert_eq!(c.traders.iter().filter(|t| t.story.is_some()).count(), 4);
        assert_eq!(task("The Huntsman Path - Big Game").prereqs.len(), 2);
        assert!(task("A Helping Hand").player_level >= 20);
        let again = run(&|_| {}).unwrap();
        println!("segunda pasada: {} cambios", again.changes.len());
    }
}
