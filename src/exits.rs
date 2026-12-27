//! Qué salidas existen de verdad en cada mapa y qué piden.
//!
//! tarkov.dev da la posición, pero arrastra salidas retiradas o de otro mapa; la tabla
//! de la wiki dice cuáles hay, para quién son y sus requisitos.
use crate::{model::*, wiki::{plain, section}};
use regex::Regex;
use std::{collections::HashMap, sync::LazyLock};

macro_rules! re {
    ($e:expr) => {{
        static R: LazyLock<Regex> = LazyLock::new(|| Regex::new($e).expect("regex"));
        &*R
    }};
}

type Row = HashMap<String, String>;

/// Tabla de una sección, fila a fila, con las celdas sin limpiar.
fn table(text: &str, names: &[&str]) -> Vec<Row> {
    let Some(body) = names.iter().find_map(|n| section(text, n)) else { return Vec::new() };
    let (mut rows, mut row): (Vec<Vec<String>>, Vec<String>) = (Vec::new(), Vec::new());
    for line in body.lines() {
        let line = line.trim_start();
        if line.starts_with("|}") {
            break;
        } else if line.starts_with("|-") {
            rows.push(std::mem::take(&mut row));
        } else if let Some(cell) = line.strip_prefix(['!', '|']) {
            row.push(re!(r#"^\s*style="[^"]*"\s*\|"#).replace(cell, "").into_owned());
        } else if let Some(last) = row.last_mut() {
            last.push('\n');
            last.push_str(line);
        }
    }
    rows.push(row);
    let mut rows = rows.into_iter().filter(|r| r.len() > 3);
    let Some(head) = rows.next() else { return Vec::new() };
    let head: Vec<String> = head.iter().map(|h| fold(&plain(h))).collect();
    rows.map(|r| head.iter().cloned().zip(r).collect()).collect()
}

fn same(name: &str) -> String {
    fold(name).chars().filter(|c| c.is_alphanumeric()).collect()
}

fn t(en: impl Into<String>, es: impl Into<String>) -> Text {
    Text { en: en.into(), es: es.into() }
}

/// Requisitos en pocas palabras. Lo que no se reconoce se queda como en la wiki.
fn needs(row: &Row, items: &HashMap<String, String>) -> (Vec<Text>, Option<String>) {
    let get = |k: &str| row.get(k).map_or("", String::as_str);
    // Las llaves y notas suelen ser solo un icono con enlace.
    let raw = re!(r"\[\[File:[^\]]*?link=([^\]|]+)[^\]]*\]\]").replace_all(get("requirements").trim_start_matches('|'), "$1<br/>");
    let text = plain(&re!(r"<br/>\s*per player").replace_all(&raw, " per player"));
    let (low, flat) = (fold(&text), text.replace('\n', " "));
    let (mut out, mut item) = (Vec::new(), None);
    if low.contains("into the sky") {
        out.push(t("Shoot a green flare into the sky inside the flare area", "Dispara una bengala verde al cielo dentro de la zona"));
    } else if low.starts_with("green flare") {
        out.push(t("Only open while green flares burn there", "Solo está abierta si hay bengalas verdes encendidas"));
    } else if low.contains("scav + pmc") {
        out.push(t("A Scav and a PMC have to leave together", "Un Scav y un PMC tienen que salir juntos"));
    } else if low.contains("roubles") && low.contains("per player") {
        out.push(t("Paid in roubles, up to 4 players. The price depends on your Scav karma", "Se paga en rublos, hasta 4 jugadores. El precio depende de tu karma de Scav"));
    } else if let Some((_, es)) = WHOLE.iter().find(|(en, _)| low.contains(en)) {
        out.push(t(flat, *es));
    } else {
        for line in text.lines().map(|l| l.trim_end_matches('.')) {
            let name = line.trim_end_matches(" per player").trim();
            if matches!(line, "-" | "+") || line.starts_with("Only available 1 min") || line.starts_with("Used to open the door") {
                continue;
            }
            let new = if let Some(id) = items.get(&fold(name)) {
                item.get_or_insert_with(|| id.clone());
                let each = name != line;
                t(format!("You need {line}"), format!("Hace falta {name}{}", if each { " por jugador" } else { "" }))
            } else {
                let es = SPANISH.iter().fold(line.to_owned(), |s, (a, b)| s.replace(a, b));
                let es = re!(r"Only available (\d+) min after raid start\.?").replace(&es, "Solo a partir del minuto $1 de la raid").into_owned();
                let es = re!(r"Maximum of (\d+) players").replace(&es, "Máximo $1 jugadores").into_owned();
                t(line, es)
            };
            if !out.contains(&new) {
                out.push(new);
            }
        }
    }
    let notes = plain(get("notes"));
    if let Some(c) = re!(r"Arrives between (\d+) and (\d+) minutes left").captures(&notes) {
        out.push(t(format!("Arrives with {} to {} minutes left and stays 7", &c[1], &c[2]), format!("Llega cuando quedan entre {} y {} minutos y espera 7", &c[1], &c[2])));
    }
    if plain(get("always available")) == "✘" {
        out.push(t("Not open in every raid", "No está en todas las raids"));
    }
    if plain(get("single-use")) == "✔" {
        out.push(t("Works only once", "Solo sirve una vez"));
    }
    (out, item)
}

/// Requisitos de varios pasos, por una frase que los distingue.
const WHOLE: [(&str, &str); 5] = [
    ("turn on power with a lever", "Da la luz con la palanca del búnker subterráneo y pulsa el botón de la pared, junto a la puerta corredera"),
    ("flush urinal", "Da la luz en la central eléctrica, tira de la cadena del urinario del Burger Spot y pasa la tarjeta Object #11SR por el lector que aparece"),
    ("lever in warehouse #4", "Activa la palanca del almacén 4, en el patio de la grúa, y abre la puerta con la ZB-1013 key"),
    ("shack west of the white pawn", "Activa la palanca de la caseta al oeste del barracón del peón blanco. Queda abierta 4 minutos"),
    ("rfid keycard with unknown name", "Solo de 21:00 a 6:00. Cada jugador enseña en el intercomunicador del puerto una de estas cosas: RFID keycard with unknown name, Prapor's letter for the port checkpoint, la tarjeta reprogramada con los códigos de Prapor, o la de Mr. Kerman junto con el Secure container Alpha-1"),
];

const SPANISH: [(&str, &str); 9] = [
    ("No backpack equipped", "Sin mochila"),
    ("No armor vest equipped", "Sin chaleco antibalas"),
    ("Restore power in the basement, opposite of room", "Da la luz en el sótano, frente a la sala"),
    ("Restore power in the basement, room", "Da la luz en el sótano, sala"),
    ("Open the gate in cabin B24, on the second floor of the hangar", "Abre el portón desde la cabina B24, en la segunda planta del hangar"),
    ("Open the gate in room Y21 on the second floor, next to R22", "Abre el portón desde la sala Y21, en la segunda planta, junto a la R22"),
    ("Sink the water level", "Baja el nivel del agua"),
    ("If the flare doesn't", "Si la bengala no"),
    ("Has to be unlocked through the story chapter", "Se desbloquea con el capítulo de la historia"),
];

/// Deja en el mapa solo las salidas de la tabla de la wiki. Si no hay tabla, no toca nada.
pub fn check(map: &mut MapInfo, page: &str, items: &HashMap<String, String>) {
    let name = |r: &Row| plain(r.get("name").map_or("", String::as_str));
    let rows: Vec<Row> = table(page, &["Extractions", "Extraction"]).into_iter()
        .filter(|r| { let n = name(r); !n.is_empty() && !n.contains("not work") }).collect();
    let known: Vec<String> = rows.iter().map(|r| same(&name(r))).collect();
    let mut out: Vec<Exit> = Vec::new();
    for (row, key) in rows.iter().zip(&known) {
        let find = |ok: &dyn Fn(&str) -> bool| map.exits.iter().find(|e| ok(&same(&e.name.en)));
        // En la temporada de UNTAR algunas llevan "UN" delante; otras cambian la última palabra.
        let old = find(&|n| n == key).or_else(|| find(&|n| n.strip_prefix("un") == Some(key.as_str())))
            .or_else(|| find(&|n| !known.iter().any(|k| k == n) && n.len() > 8 && n.get(..8) == key.get(..8)));
        let Some(old) = old else { continue };
        let who = row.get("faction").map(|f| plain(f));
        let (pmc, scav) = match who.as_deref() {
            None => (true, false),
            Some(f) => (f.contains("All") || f.contains("PMC"), f.contains("All") || f.contains("Scav")),
        };
        let (mut needs, mut item) = needs(row, items);
        // Mientras manda UNTAR, el coche es el de al lado, "UN Dorms V-Ex", y no quiere rublos.
        let un = map.exits.iter().find(|e| {
            e.name.en.starts_with("UN ") && e.name.en.ends_with("V-Ex") && e.item.as_deref() == Some(EUROS) && (e.x - old.x).hypot(e.z - old.z) < 5.0
        });
        if let Some(un) = un && let Some(pay) = needs.iter_mut().find(|n| n.en.starts_with("Paid in roubles")) {
            *pay = t(
                format!("Paid in euros, about {}, up to 4 players. The price depends on your Scav karma", un.fee),
                format!("Se paga en euros, unos {}, hasta 4 jugadores. El precio depende de tu karma de Scav", un.fee),
            );
            item = Some(EUROS.to_owned());
        }
        out.push(Exit { name: Text::same(name(row)), pmc, scav, needs, item: item.or_else(|| old.item.clone()), ..*old });
    }
    if !out.is_empty() {
        map.exits = out;
    }
    for row in table(page, &["Transits", "Transit"]) {
        let key = same(&name(&row).replace("The ", ""));
        for p in map.places.iter_mut().filter(|p| p.kind == Kind::Transit && same(&p.name.replace("The ", "")) == key) {
            (p.needs, p.item) = needs(&row, items);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "==Extractions==\nText\n{| class=\"wikitable\"\n!Extraction\n!Name\n!Faction\n!Always available\n!Single-Use\n!Requirements\n!Notes\n|-\n\
        ![[File:A.png|240px]]\n! style=\"text-align: left;\" |Dorms V-Ex\n|PMC\n|<font color=\"red\">✘</font>\n|<font color=\"green\">✔</font>\n|[[File:5000 Roubles.png|link=Roubles]] per player\n'''Maximum of 4 players'''\n|The fee\n|-\n\
        ![[File:B.png|240px]]\n! style=\"text-align: left;\" |Cellars\n|All\n|<font color=\"green\">✔</font>\n|<font color=\"red\">✘</font>\n|[[File:Factory key icon.png|link=Factory key]]<br/>Used to open the door to the extraction\n|\n|}\n\
        ==Transits==\n{| class=\"wikitable\"\n!Transit\n!Name\n!Faction\n!Requirements\n|-\n!x\n!Transit to The Lab\n|PMC\n|Only available 1 min after raid start<br/>[[File:K.png|link=Lab card]] per player\n|}\n";

    fn exit(name: &str, x: f32) -> Exit {
        Exit { name: Text::same(name), x, z: 0.0, y: None, pmc: true, scav: false, needs: Vec::new(), item: None, fee: 0 }
    }

    #[test]
    fn only_exits_in_the_wiki_are_kept() {
        let mut m = MapInfo {
            exits: vec![exit("Scav Bunker", 1.0), exit("UN Dorms V-Ex", 2.0), exit("Dorms V-Ex", 3.0), exit("Cellars", 4.0)],
            places: vec![Place { kind: Kind::Transit, name: "Transit to The Lab".into(), ..Default::default() }],
            ..Default::default()
        };
        let items = HashMap::from([("factory key".to_owned(), "fk".to_owned()), ("lab card".to_owned(), "lc".to_owned())]);
        check(&mut m, PAGE, &items);
        assert_eq!(m.exits.iter().map(|e| (e.name.en.as_str(), e.x, e.pmc, e.scav)).collect::<Vec<_>>(), [("Dorms V-Ex", 3.0, true, false), ("Cellars", 4.0, true, true)]);
        assert!(m.exits[0].needs[0].es.starts_with("Se paga en rublos") && m.exits[0].needs.len() == 3, "{:?}", m.exits[0].needs);
        assert_eq!((m.exits[1].needs.len(), m.exits[1].needs[0].es.as_str(), m.exits[1].item.as_deref()), (1, "Hace falta Factory key", Some("fk")));
        assert_eq!((m.places[0].needs[0].es.as_str(), m.places[0].item.as_deref()), ("Hace falta Lab card por jugador", Some("lc")));
        // Con el coche de UNTAR al lado, se paga en euros.
        let mut un = MapInfo {
            exits: vec![exit("Dorms V-Ex", 3.0), Exit { item: Some(EUROS.into()), fee: 150, ..exit("UN Dorms V-Ex", 3.0) }],
            ..Default::default()
        };
        check(&mut un, PAGE, &items);
        assert_eq!((un.exits.len(), un.exits[0].item.as_deref()), (1, Some(EUROS)));
        assert!(un.exits[0].needs[0].es.starts_with("Se paga en euros, unos 150"));
        // Sin tabla no se pierde nada.
        let before = m.exits.clone();
        check(&mut m, "==Notes==\nNada", &items);
        assert_eq!(m.exits, before);
    }
}
