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

/// Fotogramas sueltos de una animación, a 60 por segundo.
#[test]
#[ignore = "usa la GPU y los datos ya descargados"]
fn motion() {
    assert!(std::env::var_os("TRACKTARKOV_DIR").is_some(), "define TRACKTARKOV_DIR para no tocar el progreso real");
    let mut h = Harness::builder().with_size([1440.0, 900.0]).with_step_dt(1.0 / 60.0).wgpu().build_eframe(|cc| App::new(&cc.egui_ctx));
    h.input_mut().max_texture_side = Some(8192);
    until(&mut h, "sincronización", |a| a.job.is_none());
    h.state_mut().p = Progress { setup_done: true, season: 1, level: 16, raid_map: "Customs".into(), ..Default::default() };
    h.state_mut().setup = None;
    h.state_mut().d = Derived::new(&h.state().cat, &h.state().p);
    h.run_steps(90);
    until(&mut h, "imágenes", |a| !a.imgs.loading());
    let dir = store::dir().join("animaciones");
    std::fs::create_dir_all(&dir).unwrap();
    let film = |h: &mut H, name: &str| {
        for k in 0..6 {
            h.run_steps(4);
            h.render().unwrap().save(dir.join(format!("{name}-{k}.png"))).unwrap();
        }
        h.run_steps(60);
    };
    h.state_mut().tab = Tab::Hideout;
    film(&mut h, "pestaña");
    h.state_mut().tab = Tab::Raid;
    h.run_steps(60);
    h.state_mut().apply(vec![Action::Map("Interchange".into())], &egui::Context::default());
    h.run_steps(1);
    until(&mut h, "plano", |a| !a.imgs.loading());
    film(&mut h, "mapa");
    // En reposo no se redibuja: no le quita nada al juego.
    h.run_steps(120);
    assert!(!h.ctx.requested_repaint_last_pass(), "algo sigue animándose: {:?}", h.ctx.repaint_causes());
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
    // Las salidas son las de la wiki y todas caben en el plano sin acercarlo.
    let atlas = h.state().cat.atlas.clone();
    let of = |name: &str| atlas.iter().find(|m| m.name == name).unwrap();
    let has = |map: &str, exit: &str| of(map).exits.iter().any(|e| e.name.en == exit);
    assert!(!has("Ground Zero", "Scav Bunker") && !has("Ground Zero", "Pinewood Basement (Co-Op)") && !has("Customs", "UN Dorms V-Ex"));
    assert!(has("Customs", "Dorms V-Ex") && has("Lighthouse", "Southern Road") && has("Woods", "RUAF Gate"));
    for m in &atlas {
        let Some(plan) = &m.plan else { continue };
        for e in &m.exits {
            let (u, v) = plan.place(e.x, e.z);
            assert!((-0.12..1.12).contains(&u) && (-0.12..1.12).contains(&v), "{} queda fuera de {}: {u} {v}", e.name.en, m.name);
        }
    }

    // Con todo a la vista, en los mapas con más marcas y en los que van en losas.
    let all = MapLayers { goals: true, pmc: true, scav: true, transits: true, names: true, locks: true, switches: true, bosses: true, buildings: true };
    h.state_mut().apply(vec![Action::Layers(all)], &egui::Context::default());
    assert_eq!(saved().map_layers, all);
    for (name, n) in [("Reserve", "k"), ("Interchange", "l"), ("The Lab", "m"), ("The Labyrinth", "n"), ("Icebreaker", "o"), ("Ground Zero", "p"), ("Lighthouse", "q"), ("Terminal", "r"), ("End of the Line", "s")] {
        h.state_mut().apply(vec![Action::Map(name.into())], &egui::Context::default());
        shot(h, &format!("raid-{n}"));
        let plan = of(name).plan.clone();
        assert!(plan.is_none_or(|p| h.state().imgs.is_ready(&p.key)), "falta el plano de {name}");
    }
    h.state_mut().apply(vec![Action::Layers(MapLayers::default()), Action::Map("Customs".into())], &egui::Context::default());
    h.run_steps(4);
    click(h, "Filtros");
    shot(h, "raid-t-filtros");
    h.get_by_role_and_label(accesskit::Role::CheckBox, "Salidas de Scav").click();
    h.run_steps(5);
    assert!(saved().map_layers.scav);
    h.get_by_role_and_label(accesskit::Role::CheckBox, "Salidas de Scav").click();
    h.run_steps(5);
    click(h, "Filtros");
    h.get_by_role_and_label(accesskit::Role::Button, "Sótano").click();
    shot(h, "raid-u-sotano");
    click(h, "Acercar");
    click(h, "Acercar");
    shot(h, "raid-v-cerca");
    h.state_mut().raid = Default::default();
    h.run_steps(4);
    until(h, "plano", |a| !a.imgs.loading());
    enter(h, "Dorms");
    h.get_by_role_and_label(accesskit::Role::Button, "3.ª planta").click();
    h.hover_at(pos2(1420.0, 880.0));
    shot(h, "raid-w-dorms");
    h.state_mut().raid = Default::default();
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
    a.undo.clear();
    a.d = Derived::new(&a.cat, &a.p);
}

fn enter(h: &mut H, building: &str) {
    h.get_by_role(accesskit::Role::ComboBox).click();
    h.run_steps(5);
    h.get_all_by_label_contains(building).last().unwrap().click();
    h.run_steps(60);
    assert!(h.query_by_label("Volver al mapa").is_some(), "no se ha abierto {building}");
}

fn ready<'a>() -> H<'a> {
    assert!(std::env::var_os("TRACKTARKOV_DIR").is_some(), "define TRACKTARKOV_DIR para no tocar el progreso real");
    let mut h = Harness::builder().with_size([1440.0, 900.0]).wgpu().build_eframe(|cc| App::new(&cc.egui_ctx));
    h.input_mut().max_texture_side = Some(8192);
    until(&mut h, "sincronización", |a| a.job.is_none());
    h.state_mut().p = Progress { setup_done: true, season: h.state().cat.season.as_ref().map_or(1, |s| s.number), level: 40, raid_map: "Reserve".into(), ..Default::default() };
    h.state_mut().setup = None;
    let cat = &h.state().cat;
    h.state_mut().d = Derived::new(cat, &h.state().p);
    h.run_steps(10);
    h
}

/// La tabla de edificios y los datos cuadran, y todas las plantas tienen imagen.
#[test]
#[ignore = "usa la red y la GPU"]
fn interiors() {
    let h = &mut ready();
    let atlas = h.state().cat.atlas.clone();
    let mut keys = Vec::new();
    for name in crate::buildings::MAPS {
        let plan = atlas.iter().find(|m| m.name == name).and_then(|m| m.plan.as_ref()).unwrap_or_else(|| panic!("falta {name}"));
        for b in crate::buildings::of(name) {
            for f in plan.stack().into_iter().filter(|f| *f == 0 || b.floors.contains(&plan.floor(*f).rank)) {
                keys.push((format!("{name}, {}, {}", b.name, plan.floor(f).name), plan.close_up(f, &b.area).unwrap().key));
            }
            for rank in b.floors {
                assert!(plan.floors.iter().any(|f| f.rank == *rank), "{name}: {} no tiene la planta {rank}", b.name);
            }
        }
    }
    for some in keys.chunks(24) {
        for (_, k) in some {
            let _ = h.state_mut().imgs.get(k);
        }
        for _ in 0..1200 {
            let a = h.state_mut();
            let ctx = egui::Context::default();
            a.imgs.poll(&ctx);
            if !a.imgs.loading() {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        for (what, k) in some {
            assert!(h.state().imgs.is_ready(k), "sin imagen: {what} ({k})");
        }
        h.state_mut().imgs.keep_plans(&[]);
    }
    println!("{} plantas de edificios con imagen", keys.len());
}

#[test]
#[ignore = "usa la red y la GPU"]
fn raid() {
    raid_tour(&mut ready());
}

/// Plantas de los mapas y edificios por dentro.
#[test]
#[ignore = "usa la red y la GPU"]
fn floors() {
    let h = &mut ready();
    let go = |h: &mut H, map: &str| {
        h.state_mut().apply(vec![Action::Map(map.into())], &egui::Context::default());
        h.run_steps(10);
    };
    go(h, "Reserve");
    shot(h, "p-reserve");
    for (floor, n) in [("3.ª planta", "3"), ("Búnkeres", "b")] {
        h.get_by_role_and_label(accesskit::Role::Button, floor).click();
        shot(h, &format!("p-reserve-{n}"));
    }
    enter(h, "White Knight");
    shot(h, "p-reserve-caballo-b");
    h.get_by_role_and_label(accesskit::Role::Button, "2.ª planta").click();
    shot(h, "p-reserve-caballo-2");
    // Al salir, el mapa vuelve a la planta en la que estaba.
    h.key_press(egui::Key::Escape);
    h.run_steps(60);
    assert!(h.query_by_label("Volver al mapa").is_none());
    shot(h, "p-reserve-salir");
    for (map, building, floor, n) in [
        ("Customs", "Dorms", "3.ª planta", "dorms"), ("Interchange", "ULTRA Mall", "1.ª (garaje)", "mall"), ("Factory", "Office", "2.ª planta", "oficinas"),
        ("Shoreline", "West Wing", "2.ª planta", "oeste"), ("Streets of Tarkov", "Pinewood", "2.ª planta", "pinewood"), ("Ground Zero", "TerraGroup", "2.ª planta", "terra"),
    ] {
        go(h, map);
        shot(h, &format!("p-{n}-mapa"));
        enter(h, building);
        shot(h, &format!("p-{n}-1"));
        h.get_by_role_and_label(accesskit::Role::Button, floor).click();
        shot(h, &format!("p-{n}-2"));
        click(h, "Volver al mapa");
        h.run_steps(40);
    }
    // Un clic en el plano abre el edificio y otro fuera de él lo cierra.
    go(h, "Factory");
    until(h, "plano", |a| !a.imgs.loading());
    h.run_steps(5);
    let tap = |h: &mut H, x: f32, y: f32| {
        h.hover_at(pos2(x, y));
        h.run_steps(2);
        h.drag_at(pos2(x, y));
        h.step();
        h.drop_at(pos2(x, y));
        h.run_steps(30);
    };
    tap(h, 538.0, 419.0);
    assert!(h.query_by_label("Volver al mapa").is_some(), "pulsar Office Building tiene que abrirlo");
    tap(h, 690.0, 500.0);
    assert!(h.query_by_label("Volver al mapa").is_some(), "pulsar dentro no lo cierra");
    tap(h, 980.0, 600.0);
    assert!(h.query_by_label("Volver al mapa").is_none(), "pulsar fuera lo cierra");
    // Alejarse también.
    go(h, "Customs");
    shot(h, "p-customs");
    enter(h, "Dorms");
    for _ in 0..3 {
        if h.query_by_label("Volver al mapa").is_some() {
            click(h, "Alejar");
            h.run_steps(40);
        }
    }
    assert!(h.query_by_label("Volver al mapa").is_none(), "alejarse tiene que salir del edificio");
}

/// El juego apunta en sus registros una misión empezada, otra terminada y una raid.
fn auto_tour(h: &mut H) {
    use crate::logs::tests::{append, message};
    let start = h.state().p.clone();
    let game = store::dir().join("juego");
    let _ = std::fs::remove_dir_all(&game);
    let dir = game.join("Logs").join("log_2099.01.01_10-00-00_1.4");
    let (app, push) = (dir.join("x application_000.log"), dir.join("x push-notifications_000.log"));
    append(&app, "2099-01-01 10:00:00.000|1.4|Info|application|Session mode: PvpSeason\r\n");
    append(&push, &message("2099-01-01 10:00:01.000", 1, "nada", "x", now() as i64, &[]));
    let (first, active) = (find(h, "Shortage"), find(h, "Hot Wheels"));
    let ids: Vec<(String, String)> = [first, active].iter().map(|i| &h.state().cat.tasks[*i]).map(|t| (t.id.clone(), t.trader.clone())).collect();
    assert!(!h.state().p.done.contains(&ids[0].0) && h.state().d.status[active] != Status::Available);

    // Se activa en Personaje y encuentra la carpeta.
    click(h, "Personaje");
    let auto = "Marcar las misiones leyendo los registros del juego";
    h.get_by_role_and_label(accesskit::Role::CheckBox, auto).scroll_to_me();
    h.run_steps(40);
    h.get_by_role_and_label(accesskit::Role::CheckBox, auto).click();
    h.run_steps(5);
    h.state_mut().setup.as_mut().unwrap().set_folder(game.to_str().unwrap());
    h.run_steps(5);
    h.get_by_label_contains("Registros encontrados en").scroll_to_me();
    shot(h, "16-marcado-automatico");
    click(h, "Guardar");
    assert!(saved().auto.on);
    until(h, "lectura de los registros", |a| a.ear.is_some());
    std::thread::sleep(Duration::from_secs(4));
    append(&push, &message("2099-01-01 10:01:00.000", 12, &format!("{} successMessageText", ids[0].0), &ids[0].1, now() as i64, &[]));
    append(&push, &message("2099-01-01 10:01:01.000", 10, &format!("{} description", ids[1].0), &ids[1].1, now() as i64, &[]));
    until(h, "misión marcada por el juego", |a| a.p.done.contains(&ids[0].0) && a.p.auto.active.contains(&ids[1].0));
    assert!(saved().done.contains(&ids[0].0));
    assert_eq!(h.state().d.status[active], Status::Available);
    h.state_mut().tab = Tab::Quests;
    h.run_steps(5);
    h.state_mut().quests.open(active);
    shot(h, "16-en-curso");

    // Deshacer no hace que se vuelva a marcar.
    h.state_mut().undo();
    assert!(!saved().done.contains(&ids[0].0) && saved().auto.active.contains(&ids[1].0));
    append(&app, "2099-01-01 10:02:00.000|1.4|Debug|application|TRACE-NetworkGameCreate profileStatus: 'Status: Busy, Location: bigmap, Sid: 1'\r\n");
    h.state_mut().p.raid_map = "Woods".into();
    until(h, "mapa de la raid", |a| a.p.raid_map == "Customs" && a.tab == Tab::Raid);
    assert!(!saved().done.contains(&ids[0].0));
    shot(h, "16-raid");

    // Una que no se reconoce se pregunta.
    let peace = h.state().cat.traders.iter().find(|t| t.name == "Peacekeeper").unwrap().id.clone();
    append(&push, &message("2099-01-01 10:03:00.000", 12, "ffffffffffffffffffffffff successMessageText", &peace, now() as i64, &[]));
    until(h, "pregunta", |a| a.p.doubt(&a.cat).is_some());
    shot(h, "16-pregunta");
    click(h, "Ninguna de estas");
    assert!(h.state().p.doubt(&h.state().cat).is_none());

    let a = h.state_mut();
    a.p = start;
    a.undo.clear();
    a.d = Derived::new(&a.cat, &a.p);
    h.run_steps(5);
    assert!(h.state().ear.is_none());
    std::fs::remove_dir_all(&game).unwrap();
}

/// Cada paso se deshace por separado, y los toques seguidos sobre un número cuentan como uno.
fn undo_tour(h: &mut H) {
    let start = h.state().p.clone();
    let none = egui::Context::default();
    let key = "prueba".to_owned();
    h.state_mut().undo.clear();
    let i = find(h, "Shortage");
    h.state_mut().apply(vec![Action::Toggle(i)], &none);
    for n in 1..=3 {
        h.state_mut().apply(vec![Action::Stock(key.clone(), Stock { fir: 0, other: n })], &none);
    }
    // El aviso habla de la misión: su botón no puede deshacer el objeto.
    h.run_steps(5);
    assert!(h.query_by_label("Deshacer").is_none());
    assert_eq!(h.state().undo.len(), 2);
    h.state_mut().undo();
    assert!(!saved().stock.contains_key(&key) && saved().done.contains(&h.state().cat.tasks[i].id));
    h.state_mut().undo();
    assert!(!saved().done.contains(&h.state().cat.tasks[i].id));
    // Lo que falla al guardar no lo borra una descarga que sale bien, y se ve también en Personaje.
    h.state_mut().error = Some("Error de prueba".into());
    click(h, "Personaje");
    assert!(h.query_by_label("Error de prueba").is_some());
    click(h, "Cerrar");
    assert_eq!(h.state().error, None);
    click(h, "Cancelar");
    let a = h.state_mut();
    a.p = start;
    a.undo.clear();
    a.toast = None;
    a.d = Derived::new(&a.cat, &a.p);
    h.run_steps(3);
}

#[test]
#[ignore = "usa la red y la GPU"]
fn tour() {
    assert!(std::env::var_os("TRACKTARKOV_DIR").is_some(), "define TRACKTARKOV_DIR para no tocar el progreso real");
    let _ = std::fs::remove_file(store::dir().join("progreso.json"));
    let mut h = Harness::builder().with_size([1440.0, 900.0]).wgpu().build_eframe(|cc| App::new(&cc.egui_ctx));
    h.input_mut().max_texture_side = Some(8192);
    until(&mut h, "sincronización", |a| a.job.is_none());
    assert_eq!((&h.state().error, &h.state().sync_error), (&None, &None));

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
    let i = open(&mut h, "Compensation for Damage - Wergild");
    assert!(matches!(h.state().d.status[i], Status::Locked(_)));
    shot(&mut h, "4-condicion");
    h.get_by_role_and_label(accesskit::Role::CheckBox, "Karma de Scav de -3 o menos").click();
    h.run_steps(5);
    assert!(!matches!(&h.state().d.status[i], Status::Locked(b) if b.iter().any(|b| matches!(b, Block::Confirm(_)))));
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
    assert!(h.query_by_label("Cómo conseguirlo").is_some());
    h.get_all_by_role_and_label(accesskit::Role::Button, "+").next().unwrap().click();
    h.run_steps(5);
    assert_eq!(total(), before + 1);
    // Uno que se compra, se cambia y se fabrica.
    let a = h.state();
    let all = NeedFilter { give: true, plant: true, keys: true, hideout: true, only_now: false };
    let many = needs(&a.cat, &a.p, &a.d, all).into_iter().filter(|n| n.items.len() == 1 && n.other > 0 && n.stock(&a.p) == Stock::default())
        .max_by_key(|n| {
            let list = crate::market::offers(&a.cat, &a.p, &n.items[0]);
            (list.iter().any(|o| o.counts_as_found()), list.len())
        }).unwrap();
    let name = a.cat.item_name(&many.items[0]).to_owned();
    h.state_mut().tab = Tab::Raid;
    h.run_steps(3);
    h.state_mut().items = Default::default();
    h.state_mut().tab = Tab::Items;
    h.run_steps(40);
    h.get_by_role(accesskit::Role::TextInput).focus();
    h.run_steps(2);
    h.get_by_role(accesskit::Role::TextInput).type_text(&name);
    h.run_steps(5);
    h.get_by_label_contains(&format!("{name}, faltan ")).click();
    h.run_steps(8);
    shot(&mut h, "6-objetos-formas");
    assert!(h.query_all_by_label_contains("Fabricar en ").next().is_some());
    h.state_mut().items = Default::default();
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

    // Los iconos de arriba: nivel, idioma y versión.
    let level = h.state().p.level;
    let name = format!("Nivel {level}. Pulsa para cambiarlo");
    click(&mut h, &name);
    shot(&mut h, "13-nivel");
    h.get_by_role_and_label(accesskit::Role::Button, "+").click();
    h.run_steps(5);
    assert_eq!(saved().level, level + 1);
    click(&mut h, &format!("Nivel {}. Pulsa para cambiarlo", level + 1));
    let was = h.state().p.lang;
    let name = if was == Lang::Es { "Explicaciones en español. Pulsa para verlas en inglés" } else { "Explicaciones en inglés. Pulsa para verlas en español" };
    click(&mut h, name);
    assert!(saved().lang != was);
    h.state_mut().version.found(crate::update::Release::sample());
    shot(&mut h, "14-version");
    click(&mut h, "Hay una versión nueva del programa");
    shot(&mut h, "14-version-menu");
    click(&mut h, "Hay una versión nueva del programa");
    click(&mut h, "Ahora no");
    assert!(h.query_by_label("Ahora no").is_none());

    // Sin animaciones todo se ve igual, pero de golpe.
    h.state_mut().p.still = true;
    h.state_mut().tab = Tab::Raid;
    h.run_steps(2);
    assert!(still(&h.ctx));
    shot(&mut h, "15-sin-animaciones");
    h.state_mut().p.still = false;
    h.run_steps(2);
    undo_tour(&mut h);
    auto_tour(&mut h);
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
