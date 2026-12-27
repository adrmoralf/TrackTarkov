//! Recorrido por la interfaz sin abrir ventanas, con datos reales.
//!
//! `TRACKTARKOV_DIR` debe apuntar a una carpeta de pruebas; las capturas quedan en
//! su subcarpeta `capturas`.
use super::*;
use eframe::egui::accesskit;
use egui_kittest::{Harness, kittest::Queryable};

type H<'a> = Harness<'a, App>;

/// Avanza en tiempo real hasta que se cumpla la condición.
fn until(h: &mut H, what: &str, ok: impl Fn(&App) -> bool) {
    for _ in 0..600 {
        h.step();
        if ok(h.state()) {
            h.run_steps(3);
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("no ha llegado a tiempo: {what}");
}

fn shot(h: &mut H, name: &str) {
    h.run_steps(4);
    until(h, "imágenes", |a| !a.imgs.loading());
    let dir = store::dir().join("capturas");
    std::fs::create_dir_all(&dir).unwrap();
    h.render().unwrap().save(dir.join(format!("{name}.png"))).unwrap();
}

fn click(h: &mut H, label: &str) {
    h.get_by_role_and_label(accesskit::Role::Button, label).scroll_to_me();
    h.run_steps(40);
    h.get_by_role_and_label(accesskit::Role::Button, label).click();
    h.run_steps(5);
}

fn saved() -> Progress {
    store::load(&store::dir().join("progreso.json")).unwrap()
}

fn open(h: &mut H, wiki_title: &str) -> usize {
    let i = h.state().cat.tasks.iter().position(|t| t.wiki_title == wiki_title).unwrap();
    h.state_mut().tab = Tab::Quests;
    h.state_mut().quests.open(i);
    h.run_steps(6);
    // La fila tiene que quedar a la vista en la lista.
    let name = h.state().cat.tasks[i].name.en.clone();
    let row = h.get_by_role_and_label(accesskit::Role::Button, &name).rect();
    assert!(row.top() > 200.0 && row.bottom() < 900.0, "{name} fuera de la vista: {row:?}");
    i
}

fn find(h: &H, title: &str) -> usize {
    h.state().cat.tasks.iter().position(|t| t.wiki_title == title).unwrap_or_else(|| panic!("no está {title}"))
}

/// La pantalla de la próxima raid con un personaje a media temporada.
fn raid_tour(h: &mut H) {
    let start = h.state().p.clone();
    let a = h.state_mut();
    a.p.level = 16;
    for t in &a.cat.traders {
        a.p.loyalty.insert(t.id.clone(), 2);
    }
    for t in ["Delivery From the Past", "Pharmacist", "The Extortionist", "Golden Swag", "Big Customer", "Chumming", "Bad Rep Evidence", "Shortage"] {
        let i = a.cat.tasks.iter().position(|x| x.wiki_title == t).unwrap();
        let before: Vec<String> = a.cat.tasks[i].prereqs.iter().map(|r| r.task.clone()).collect();
        for id in before {
            a.p.complete(&a.cat, &id);
        }
    }
    a.d = Derived::new(&a.cat, &a.p);
    for (name, n) in [("Customs", "a"), ("Streets of Tarkov", "b"), ("Factory", "c"), ("The Lab", "d"), ("Woods", "e"), ("Shoreline", "f")] {
        h.state_mut().apply(vec![Action::Map(name.into())], &egui::Context::default());
        shot(h, &format!("raid-{n}"));
        let plan = h.state().cat.atlas.iter().find(|m| m.name == name).unwrap().plan.clone();
        assert!(plan.is_none_or(|p| h.state().imgs.is_ready(&p.key)), "falta el plano de {name}");
    }
    h.state_mut().apply(vec![Action::Map("Customs".into())], &egui::Context::default());
    h.run_steps(4);

    // Marcar lo hecho en el mapa deja la misión lista para entregar, y se puede deshacer.
    let i = find(h, "The Extortionist");
    let a = h.state();
    let here = crate::raid::plan(&a.cat, &a.p, &a.d, "Customs");
    let stop = here.stops.iter().find(|s| s.task == i).expect("El Extorsionador se hace en Customs").clone();
    assert!(!stop.spots.is_empty() && here.missing() > 0);
    let marked = h.state().p.objectives.clone();
    h.state_mut().apply(vec![Action::Here { task: i, goals: stop.goals.clone(), map: "Customs".into() }], &egui::Context::default());
    h.run_steps(4);
    let a = h.state();
    assert!(crate::raid::to_hand_in(&a.cat, &a.p, &a.d).contains(&i));
    assert_eq!(saved().raid_map, "Customs");
    shot(h, "raid-g-entregar");
    click(h, "Deshacer");
    assert_eq!(saved().objectives, marked);

    // Sumar un objeto desde su hueco.
    let total = |p: &Progress| p.stock.values().map(|s| s.fir + s.other).sum::<u32>();
    let before = total(&saved());
    h.get_all_by_role_and_label(accesskit::Role::Button, "+").next().unwrap().click();
    h.run_steps(5);
    assert_eq!(total(&saved()), before + 1);

    for (w, hgt, name) in [(1020.0, 620.0, "raid-h-pequena"), (1920.0, 1050.0, "raid-i-grande"), (1440.0, 900.0, "raid-j-normal")] {
        h.set_size(vec2(w, hgt));
        shot(h, name);
    }
    let a = h.state_mut();
    a.p = start;
    a.undo = None;
    a.d = Derived::new(&a.cat, &a.p);
}

#[test]
#[ignore = "usa la red y la GPU"]
fn tour() {
    assert!(std::env::var_os("TRACKTARKOV_DIR").is_some(), "define TRACKTARKOV_DIR para no tocar el progreso real");
    let _ = std::fs::remove_file(store::dir().join("progreso.json"));
    let mut h = Harness::builder().with_size([1440.0, 900.0]).wgpu().build_eframe(|cc| App::new(&cc.egui_ctx));
    until(&mut h, "sincronización", |a| a.job.is_none());
    assert_eq!(h.state().error, None);

    h.get_by_label("Ref's Builders").click();
    h.get_by_label("Advanced Hideout").click();
    shot(&mut h, "1-personaje");
    click(&mut h, "Empezar");
    assert!(saved().setup_done && saved().refs_builders && saved().season > 0);
    shot(&mut h, "2-raid-inicio");
    // Los comerciantes que abre la historia se preguntan una vez.
    click(&mut h, "Prapor");
    click(&mut h, "Ninguno más");
    let prapor = h.state().cat.traders.iter().find(|t| t.name == "Prapor").unwrap().id.clone();
    assert_eq!(saved().loyalty[&prapor], 1);
    assert!(h.state().p.unasked(&h.state().cat).is_empty() && h.state().d.closed.len() == 3);
    raid_tour(&mut h);
    h.state_mut().tab = Tab::Quests;
    shot(&mut h, "2-misiones");

    let i = open(&mut h, "Shortage");
    let give = h.state().cat.tasks[i].objectives.iter().find(|o| o.consumes()).unwrap().clone();
    let salewa = give.items[0].clone();
    h.state_mut().p.stock.insert(salewa.clone(), Stock { fir: 5, other: 0 });
    shot(&mut h, "3-detalle");
    click(&mut h, "Completar misión");
    assert!(saved().done.contains(&h.state().cat.tasks[i].id));
    assert_eq!(saved().stock[&salewa].fir, 2);
    shot(&mut h, "4-completada");
    click(&mut h, "Deshacer");
    assert!(saved().done.is_empty() && saved().stock[&salewa].fir == 5);

    // Una condición que el programa no puede comprobar.
    let i = open(&mut h, "Compensation for Damage - Trust");
    assert!(matches!(h.state().d.status[i], Status::Locked(_)));
    shot(&mut h, "4-condicion");
    h.get_by_role_and_label(accesskit::Role::CheckBox, "Karma de Scav de -1 o menos").click();
    h.run_steps(5);
    assert_eq!(h.state().d.status[i], Status::Available);
    open(&mut h, "Hot Wheels");
    shot(&mut h, "4-bloqueada");

    open(&mut h, "Chemical - Part 1");
    shot(&mut h, "5-guia");
    h.get_by_label("Train car marked on map").scroll_to_me();
    h.run_steps(40);
    shot(&mut h, "5-guia-imagenes");
    assert!(h.state().imgs.is_ready(&crate::images::wiki_key("Chemical1 Traincar Map.png")));
    h.state_mut().tab = Tab::Items;
    shot(&mut h, "6-objetos");
    let total = || saved().stock.values().map(|s| s.fir + s.other).sum::<u32>();
    let before = total();
    h.get_all_by_label_contains(", faltan ").nth(20).unwrap().click();
    h.run_steps(8);
    shot(&mut h, "6-objetos-ficha");
    h.get_all_by_role_and_label(accesskit::Role::Button, "+").next().unwrap().click();
    h.run_steps(5);
    assert_eq!(total(), before + 1);
    h.set_size(vec2(1020.0, 620.0));
    shot(&mut h, "6-objetos-pequena");
    h.set_size(vec2(1440.0, 900.0));
    h.run_steps(4);
    open(&mut h, "Collector");
    click(&mut h, "Ver en el árbol");
    shot(&mut h, "7-cadena");
    click(&mut h, "Ver el árbol completo");
    shot(&mut h, "8-arbol");
    let a = h.state();
    let who = &a.cat.traders[0].id;
    for i in a.tree.shown() {
        let ok = a.cat.tasks[i].trader == *who || a.d.next[i].iter().any(|n| a.cat.tasks[*n].trader == *who);
        assert!(ok, "{} no pinta nada en este árbol", a.cat.tasks[i].name.en);
    }
    h.state_mut().tab = Tab::Hideout;
    shot(&mut h, "9-hideout");
    let known: Vec<String> = h.state().cat.stations.iter().map(|s| s.name.en.clone()).collect();
    for name in &known {
        h.get_by_role_and_label(accesskit::Role::Button, name);
    }
    h.state_mut().p.refs_builders = false;
    click(&mut h, "Generator");
    click(&mut h, "Subir a nivel 1");
    let generator = h.state().cat.stations.iter().find(|s| s.slug == "generator").unwrap().id.clone();
    assert_eq!(saved().stations[&generator], 1);
    h.state_mut().p.lang = Lang::En;
    for (w, hgt, name) in [(1020.0, 620.0, "9-hideout-pequena"), (1920.0, 1050.0, "9-hideout-grande"), (1440.0, 900.0, "9-hideout-generador")] {
        h.set_size(vec2(w, hgt));
        shot(&mut h, name);
    }
    shot(&mut h, "10-hideout-normal");
    h.state_mut().tab = Tab::News;
    shot(&mut h, "11-novedades");
    click(&mut h, "Personaje");
    shot(&mut h, "12-editar-personaje");

    // Reiniciar guarda antes una copia del progreso.
    let archive = store::dir().join("archivo");
    let copies = || std::fs::read_dir(&archive).map_or(0, |d| d.count());
    let before = copies();
    click(&mut h, "Empezar temporada nueva");
    click(&mut h, "Sí, empezar de cero");
    assert_eq!(copies(), before + 1);
    assert!(!saved().setup_done && saved().stock.is_empty());
    assert!(h.state().setup.is_some());
}
