//! Cómo salir de The Labyrinth desde cada cámara. Los pasos, los sitios y las fotos son de la wiki.
//! Las rutas están calculadas sobre el plano: siguen los pasillos y rodean los fosos, los cables y
//! el alambre que señala el mapa de re3mr. Las posiciones son del juego: x, z.

pub const MAP: &str = "The Labyrinth";

pub type Point = (f32, f32);

pub struct Chamber {
    pub name: &'static str,
    /// Foto de la trampa que cierra el paso.
    pub photo: &'static str,
    pub steps: &'static [Step],
    /// Desde donde se aparece hasta cada salida.
    pub way_up: &'static [Point],
    pub ariadne: &'static [Point],
}

pub struct Step {
    pub text: &'static str,
    /// Dónde es o, si hay varios, dónde puede estar.
    pub spots: &'static [Spot],
}

pub struct Spot {
    pub note: &'static str,
    /// Archivo de la wiki; vacío si no tiene foto.
    pub photo: &'static str,
    /// Nada si está en otro piso, fuera del plano.
    pub at: Option<Point>,
}

const fn spot(note: &'static str, photo: &'static str, x: f32, z: f32) -> Spot {
    Spot { note, photo, at: Some((x, z)) }
}

pub static CHAMBERS: [Chamber; 5] = [
    Chamber {
        name: "Piscina tóxica",
        photo: "The Labyrinth Chamber 1 - Toxic pool.png",
        steps: &[
            Step { text: "Busca la Key 01.", spots: &[
                spot("En la segunda sala de la derecha, en la pala del suelo", "Key 01 spawn 1.png", -42.4, 65.5),
                spot("En la tercera sala de la derecha, en la escalera", "Key 01 spawn 2.png", -44.7, 60.7),
                spot("En la sala grande de la izquierda, detrás de la caldera", "Key 01 spawn 3.png", -33.3, 70.7),
                spot("En la sala grande de la izquierda, en las tuberías", "Key 01 spawn 4.png", -34.0, 60.5),
                spot("En la salita derecha de la sala grande, en las tuberías", "Key 01 spawn 5.png", -23.8, 64.1),
                spot("En la salita izquierda de la sala grande, en una bombona azul", "Key 01 spawn 6.png", -23.1, 65.2),
            ] },
            Step { text: "Abre con ella la puerta de la sala grande de la izquierda.", spots: &[
                spot("La puerta", "Key 01 door.png", -31.0, 58.9),
            ] },
            Step { text: "Pulsa el botón de la pared: la piscina se vacía y ya puedes cruzar.", spots: &[
                spot("Detrás de la puerta", "Key 01 room.png", -31.7, 58.2),
            ] },
        ],
        way_up: &[(-37.4, 74.5), (-37.4, 64.8), (-37.4, 58.7), (-39.4, 49.0), (-39.4, 42.4), (-35.7, 41.9), (-26.0, 41.7), (-22.6, 43.0), (-18.6, 49.8), (-17.4, 49.0), (-7.7, 47.9), (-3.4, 45.6), (-5.6, 38.8), (-7.4, 37.8)],
        ariadne: &[(-37.4, 74.5), (-37.4, 64.8), (-37.4, 58.7), (-39.4, 49.0), (-39.4, 42.4), (-35.7, 41.9), (-26.0, 41.7), (-22.6, 43.0), (-18.6, 49.8), (-17.4, 49.0), (-7.7, 47.9), (-3.4, 45.6), (0.0, 35.9), (2.6, 26.2), (11.5, 23.8), (11.6, 22.0), (11.0, 12.3), (16.3, 8.0), (17.1, 2.2), (18.2, 1.4)],
    },
    Chamber {
        name: "Vapor",
        photo: "The Labyrinth Chamber 2 - Steam hazard.png",
        steps: &[
            Step { text: "Busca la Key 02.", spots: &[
                spot("En una barra de metal, entre los escombros", "Key 02 spawn 1.png", 7.1, -31.6),
                spot("En la caja roja de madera", "Key 02 spawn 2.png", 3.5, -36.0),
                spot("En el cubo", "Key 02 spawn 3.png", -0.2, -31.5),
                spot("En el paquete", "Key 02 spawn 4.png", -1.7, -35.8),
            ] },
            Step { text: "Abre con ella la puerta roja.", spots: &[
                spot("La puerta", "Key 02 door.png", -2.5, -34.2),
            ] },
            Step { text: "Sube al piso de arriba y busca la Valve handwheel.", spots: &[
                spot("En la esquina junto a la escalera", "Valve handwheel spawn 1.png", -8.1, -35.8),
                Spot { note: "Metida en el conducto de ventilación cercano", photo: "Valve handwheel spawn 2.png", at: None },
                Spot { note: "En la estantería de metal", photo: "Valve handwheel spawn 3.png", at: None },
                Spot { note: "Junto a las estanterías apiladas", photo: "Valve handwheel spawn 4.png", at: None },
                Spot { note: "En el conducto de ventilación del fondo", photo: "Valve handwheel spawn 5.png", at: None },
            ] },
            Step { text: "Baja y ponla en la tubería que hay junto a la puerta amarilla: el vapor se corta.", spots: &[
                spot("Dónde se pone", "Valve handwheel attach.png", 2.2, -31.3),
            ] },
        ],
        way_up: &[(7.7, -33.6), (-1.8, -31.9), (-10.2, -31.4), (-10.2, -24.0), (-0.5, -20.6), (2.6, -12.8), (2.4, -10.1), (5.6, -2.5), (2.7, 7.2), (-1.1, 13.6), (-4.0, 17.5), (-4.0, 22.0), (0.0, 28.6), (-1.6, 38.3), (-7.4, 37.8)],
        ariadne: &[(7.7, -33.6), (-1.8, -31.9), (-10.2, -31.4), (-10.2, -24.0), (-0.5, -20.6), (2.6, -12.8), (2.4, -10.1), (7.1, -3.6), (8.2, -4.0), (12.4, -4.0), (17.9, 1.7), (18.2, 1.4)],
    },
    Chamber {
        name: "Fuego",
        photo: "The Labyrinth Chamber 3 - Fire hazard.png",
        steps: &[
            Step { text: "Busca la Key 03.", spots: &[
                spot("En la mano del Scav muerto", "Key 03 spawn 1.png", -50.9, -13.7),
                spot("Junto a las velas de la viga de madera", "Key 03 spawn 2.png", -44.1, -14.8),
                spot("En la botella rota del suelo, delante de la puerta del fondo", "Key 03 spawn 3.png", -30.6, -15.5),
                spot("En la bolsa de basura azul, junto a la puerta del fondo", "Key 03 spawn 4.png", -30.7, -14.7),
            ] },
            Step { text: "Abre con ella la puerta del fondo.", spots: &[
                spot("La puerta", "Key 03 door.png", -30.1, -15.5),
            ] },
            Step { text: "Busca el BBQ-S43 gas torch.", spots: &[
                spot("En el cubo de pintura, junto a la puerta", "Gas torch chamber 3 spawn 1.png", -28.0, -15.3),
                spot("Detrás de la reja de la escalera", "Gas torch chamber 3 spawn 2.png", -29.3, -20.1),
                spot("Entre las cajas de madera", "Gas torch chamber 3 spawn 3.png", -35.3, -18.2),
                spot("Junto a la viga de madera con velas", "Gas torch chamber 3 spawn 4.png", -36.8, -17.0),
                spot("Detrás de la báscula", "Gas torch chamber 3 spawn 5.png", -41.2, -18.2),
            ] },
            Step { text: "Vuelve al principio y quema con él el candado de la puerta.", spots: &[
                spot("La puerta", "Gas torch apply chamber 3.png", -49.3, -11.8),
            ] },
            Step { text: "Pulsa el botón del cuadro eléctrico: el fuego se apaga.", spots: &[
                spot("El botón", "", -43.6, -10.9),
            ] },
        ],
        way_up: &[(-50.4, -15.4), (-46.5, -13.6), (-33.5, -13.3), (-30.3, -13.2), (-22.8, -4.9), (-14.8, -1.5), (-7.9, -0.9), (-7.4, 8.8), (-7.6, 18.5), (0.0, 28.2), (-1.1, 37.8), (-7.4, 37.8)],
        ariadne: &[(-50.4, -15.4), (-46.5, -13.6), (-33.5, -13.3), (-30.3, -13.2), (-22.8, -4.9), (-14.8, -1.5), (-7.3, -0.9), (2.4, 5.1), (4.2, 9.9), (13.9, 10.2), (16.3, 8.0), (17.1, 2.2), (18.2, 1.4)],
    },
    Chamber {
        name: "Trampa de escopeta",
        photo: "The Labyrinth Chamber 4 - Shotgun trap.png",
        steps: &[
            Step { text: "Busca la Key 04.", spots: &[
                spot("En la botella de pie del suelo", "Key 04 spawn 1.png", 22.4, 58.2),
                spot("En la botella volcada del suelo", "Key 04 spawn 2.png", 22.8, 58.5),
                spot("En la báscula", "Key 04 spawn 3.png", 23.8, 59.0),
                spot("En los palés", "Key 04 spawn 4.png", 22.9, 62.7),
                spot("En el suelo, junto al marco de la puerta", "Key 04 spawn 5.png", 19.1, 60.6),
                spot("En el barril junto al marco de la puerta", "Key 04 spawn 6.png", 18.2, 62.5),
            ] },
            Step { text: "Abre con ella la segunda puerta y pasa agachado a la sala de al lado.", spots: &[
                spot("La puerta", "Key 04 door.png", 17.1, 62.9),
            ] },
            Step { text: "Baja la palanca que hay a la izquierda de la puerta: la escopeta se desactiva.", spots: &[
                spot("El camino a la palanca", "Key 04 room.png", 25.9, 59.6),
            ] },
            Step { text: "Echa la puerta abajo y sal al pasillo.", spots: &[] },
        ],
        way_up: &[(22.9, 50.9), (22.1, 60.6), (12.4, 61.2), (2.7, 61.2), (1.3, 61.2), (-8.1, 58.8), (-10.7, 51.9), (-3.4, 45.1), (-5.6, 38.8), (-7.4, 37.8)],
        ariadne: &[(22.9, 50.9), (22.1, 60.6), (12.4, 61.2), (2.7, 61.2), (1.3, 61.2), (-8.1, 58.8), (-10.7, 51.9), (-3.4, 45.1), (0.0, 35.4), (3.1, 25.7), (11.5, 23.8), (11.6, 22.0), (11.0, 12.3), (16.3, 8.0), (17.1, 2.2), (18.2, 1.4)],
    },
    Chamber {
        name: "Charco tóxico",
        photo: "The Labyrinth Chamber 5 - Toxic puddle.png",
        steps: &[
            Step { text: "Busca el BBQ-S43 gas torch.", spots: &[
                spot("En el suelo a la derecha, al salir del túnel", "Gas torch chamber 5 spawn 1.png", 37.4, 45.0),
                spot("En el suelo a la derecha, junto a la viga de madera", "Gas torch chamber 5 spawn 2.png", 38.3, 47.6),
                spot("Entre los barriles de los palés", "Gas torch chamber 5 spawn 3.png", 31.8, 46.8),
                spot("En el suelo, junto a los barriles de los palés", "Gas torch chamber 5 spawn 4.png", 29.9, 47.9),
                spot("En un cubo de pintura, en la esquina izquierda del fondo", "Gas torch chamber 5 spawn 5.png", 33.3, 56.9),
            ] },
            Step { text: "Ve a la sala lateral de la izquierda y quema con él el candado de la puerta redonda.", spots: &[
                spot("La puerta redonda", "Gas torch apply chamber 5.png", 40.2, 19.2),
            ] },
            Step { text: "Baja la palanca de la pared: cae un puente sobre el charco.", spots: &[
                spot("La palanca", "", 46.2, 11.3),
            ] },
        ],
        way_up: &[(44.2, 29.9), (34.9, 38.7), (27.9, 40.6), (20.2, 40.8), (14.4, 48.0), (4.7, 52.7), (-0.3, 50.0), (-3.2, 44.1), (-5.8, 38.8), (-7.4, 37.8)],
        ariadne: &[(44.2, 29.9), (34.9, 38.7), (27.9, 40.6), (20.2, 40.8), (14.7, 47.7), (13.1, 47.2), (11.6, 42.2), (12.1, 37.4), (6.9, 29.0), (8.2, 28.3), (11.6, 23.6), (11.6, 22.0), (11.0, 12.3), (16.3, 8.0), (17.1, 2.2), (18.2, 1.4)],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_route_goes_from_its_chamber_to_an_exit() {
        let far = |a: Point, b: Point| (a.0 - b.0).hypot(a.1 - b.1);
        for c in &CHAMBERS {
            assert_eq!(c.way_up[0], c.ariadne[0], "{}", c.name);
            assert!(far(*c.way_up.last().unwrap(), (-7.3, 40.1)) < 3.0, "{}", c.name);
            assert!(far(*c.ariadne.last().unwrap(), (19.4, 0.5)) < 3.0, "{}", c.name);
            // Todo lo de una cámara está cerca de donde se aparece.
            for s in c.steps.iter().flat_map(|s| s.spots) {
                assert!(s.at.is_none_or(|p| far(p, c.way_up[0]) < 30.0), "{}: {}", c.name, s.note);
            }
        }
    }
}
