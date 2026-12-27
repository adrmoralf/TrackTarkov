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
    let name = h.state().cat.tasks[i].name.get(h.state().p.lang).to_owned();
    let row = h.get_by_role_and_label(accesskit::Role::Button, &name).rect();
    assert!(row.top() > 200.0 && row.bottom() < 840.0, "{name} fuera de la vista: {row:?}");
    i
}

#[test]
#[ignore = "usa la red y la GPU"]
fn tour() {
    assert!(std::env::var_os("TRACKTARKOV_DIR").is_some(), "define TRACKTARKOV_DIR para no tocar el progreso real");
    let _ = std::fs::remove_file(store::dir().join("progreso.json"));
    let mut h = Harness::builder().with_size([1360.0, 840.0]).wgpu().build_eframe(|cc| App::new(&cc.egui_ctx));
    until(&mut h, "sincronización", |a| a.job.is_none());
    assert_eq!(h.state().error, None);

    h.get_by_label("Ref's Builders").click();
    h.get_by_label("Advanced Hideout").click();
    shot(&mut h, "1-personaje");
    click(&mut h, "Empezar");
    assert!(saved().setup_done && saved().refs_builders && saved().season > 0);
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

    open(&mut h, "Chemical - Part 1");
    shot(&mut h, "5-guia");
    h.get_by_label("Train car marked on map").scroll_to_me();
    h.run_steps(40);
    shot(&mut h, "5-guia-imagenes");
    assert!(h.state().imgs.is_ready(&crate::images::wiki_key("Chemical1 Traincar Map.png")));
    h.state_mut().tab = Tab::Items;
    shot(&mut h, "6-objetos");
    let first = |h: &H, l: &str| h.get_all_by_label(l).next().unwrap().rect();
    assert!((first(&h, "−").center().y - first(&h, "+").center().y).abs() < 2.0, "los contadores van en una sola fila");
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
    h.state_mut().p.refs_builders = false;
    h.state_mut().p.lang = Lang::En;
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
