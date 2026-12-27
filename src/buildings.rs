//! Edificios que se pueden abrir en el plano para ver cada planta por dentro.
//!
//! Los datos de tarkov.dev no los traen como tales: los recuadros están puestos a mano
//! sobre sus imágenes, en metros del juego.

pub struct Building {
    pub name: &'static str,
    /// Dos esquinas opuestas: x, z, x, z.
    pub area: [f32; 4],
    /// Plantas que tiene, además de la que se ve al abrir el mapa ([`crate::model::Floor::rank`]).
    pub floors: &'static [i32],
}

impl Building {
    pub fn holds(&self, x: f32, z: f32) -> bool {
        inside(&self.area, x, z, 3.0)
    }
}

/// `slack`: metros de margen alrededor.
pub fn inside(a: &[f32; 4], x: f32, z: f32, slack: f32) -> bool {
    let within = |v: f32, p: f32, q: f32| v >= p.min(q) - slack && v <= p.max(q) + slack;
    within(x, a[0], a[2]) && within(z, a[1], a[3])
}

const fn b(name: &'static str, area: [f32; 4], floors: &'static [i32]) -> Building {
    Building { name, area, floors }
}

pub fn of(map: &str) -> &'static [Building] {
    match map {
        "Customs" => CUSTOMS,
        "Reserve" => RESERVE,
        "Ground Zero" => GROUND_ZERO,
        "Interchange" => INTERCHANGE,
        "Factory" => FACTORY,
        "Shoreline" => SHORELINE,
        "Streets of Tarkov" => STREETS,
        _ => &[],
    }
}

/// Todas las edificaciones, para comprobarlas.
#[cfg(test)]
pub const MAPS: [&str; 7] = ["Customs", "Reserve", "Ground Zero", "Interchange", "Factory", "Shoreline", "Streets of Tarkov"];

const CUSTOMS: &[Building] = &[
    b("Dorms", [245.0, 123.0, 163.0, 192.0], &[2, 3]),
    b("Fortress", [221.0, -162.0, 180.0, -93.0], &[2, -1]),
    b("Skeleton", [236.0, -62.0, 168.0, 4.0], &[2]),
    b("Crackhouse", [97.0, -172.0, 70.0, -138.0], &[2]),
    b("Warehouse 17", [75.0, -75.0, 20.0, -36.0], &[2, 3]),
    b("Boilers", [128.0, -66.0, 86.0, -33.0], &[2, 3, -1]),
    b("Old Construction", [95.0, -24.0, 63.0, 2.0], &[2]),
    b("Oil Rig", [281.0, -81.0, 244.0, 1.0], &[2, 3, 4]),
    b("Warehouse 4", [350.0, -97.0, 315.0, -22.0], &[2, -1]),
    b("Warehouse 7", [582.0, -136.0, 530.0, -102.0], &[2]),
    b("Streamer House", [586.0, -94.0, 554.0, -44.0], &[2]),
    b("Big Red", [-196.0, -152.0, -230.0, -85.0], &[2]),
    b("New Gas", [426.0, 14.0, 391.0, 47.0], &[]),
    b("Old Gas", [357.0, -195.0, 300.0, -157.0], &[]),
];

const RESERVE: &[Building] = &[
    b("White Pawn", [-75.0, 77.0, -132.0, 108.0], &[2, 3, 4, 5, -1]),
    b("Black Pawn", [-147.0, 26.0, -179.0, 83.0], &[2, 3, 4, 5, -1]),
    b("White Bishop", [-45.0, -49.0, -87.0, -16.0], &[2, 3, -1]),
    b("Black Bishop", [-102.0, -39.0, -179.0, 7.0], &[2, 3, -1]),
    b("White King", [-18.0, -15.0, -80.0, 41.0], &[2, 3, 4, -1]),
    b("White Knight", [101.0, -52.0, 56.0, -10.0], &[2, 3, 4, -1]),
    b("Black Knight", [38.0, -34.0, -4.0, 9.0], &[2, 3]),
    b("Dome", [3.0, 162.0, -19.0, 201.0], &[2, 3, 4]),
    b("Train Station", [193.0, -177.0, 135.0, -118.0], &[2]),
    b("Barracks", [215.0, -248.0, 148.0, -196.0], &[]),
];

const GROUND_ZERO: &[Building] = &[
    b("Skyside", [187.0, -42.0, 100.0, 43.0], &[2, -1]),
    b("TerraGroup", [5.0, -25.0, -66.0, 95.0], &[2]),
    b("Fusion", [172.0, 85.0, 97.0, 205.0], &[2]),
    b("Tarbank", [68.0, 116.0, 3.0, 180.0], &[2, -1]),
    b("Capital Insight", [144.0, 261.0, 84.0, 317.0], &[2, 3]),
];

const INTERCHANGE: &[Building] = &[b("ULTRA Mall", [122.0, -329.0, -224.0, 220.0], &[1, 3])];

const FACTORY: &[Building] = &[b("Office Building", [40.0, 24.0, 4.0, 46.0], &[2, 3, -1])];

const SHORELINE: &[Building] = &[
    b("West Wing", [-133.0, -114.0, -242.0, -62.0], &[2, 3, -1]),
    b("East Wing", [-265.0, -114.0, -374.0, -62.0], &[2, 3]),
    b("Admin", [-222.0, -178.0, -286.0, -108.0], &[2, -1]),
    b("Power Station", [-208.0, 163.0, -252.0, 208.0], &[]),
];

const STREETS: &[Building] = &[
    b("Concordia", [284.0, 341.0, 129.0, 415.0], &[2, 3, -1]),
    b("Cardinal Apartments", [159.0, -90.0, 38.0, -11.0], &[2]),
    b("Klimov Mall", [-72.0, -80.0, -184.0, 6.0], &[2, 3]),
    b("Pinewood Hotel", [-8.0, 37.0, -134.0, 82.0], &[2, 3]),
    b("Beluga", [-11.0, -87.0, -69.0, -28.0], &[2, 3]),
    b("Primorsky 46-48", [58.0, 60.0, 31.0, 200.0], &[2, 3, 4]),
    b("Chekannaya 15", [159.0, 205.0, 91.0, 241.0], &[2, 3]),
    b("Tarbank", [86.0, 198.0, 31.0, 242.0], &[2, 3, 4]),
    b("LexOs", [73.0, 267.0, 45.0, 328.0], &[2]),
    b("Sparja", [173.0, 283.0, 85.0, 325.0], &[2]),
    b("Zmeisky 3-5", [140.0, 110.0, 94.0, 162.0], &[2, 3, 5]),
    b("School", [223.0, 98.0, 199.0, 163.0], &[2]),
    b("Abandoned Factory", [-84.0, 240.0, -162.0, 308.0], &[2, 3, 4]),
    b("Financial Institution", [-158.0, 216.0, -220.0, 240.0], &[2]),
    b("Cinema", [-120.0, 370.0, -199.0, 428.0], &[2, 3]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buildings_do_not_share_names_or_overlap_much() {
        for map in MAPS {
            let all = of(map);
            assert!(!all.is_empty(), "{map}");
            for (i, a) in all.iter().enumerate() {
                let mid = |b: &Building| ((b.area[0] + b.area[2]) / 2.0, (b.area[1] + b.area[3]) / 2.0);
                for b in &all[i + 1..] {
                    assert!(a.name != b.name, "{map}: {}", a.name);
                    let ((x, z), (u, v)) = (mid(a), mid(b));
                    assert!(!inside(&a.area, u, v, 0.0) && !inside(&b.area, x, z, 0.0), "{map}: {} y {}", a.name, b.name);
                }
            }
        }
    }

    #[test]
    fn a_point_near_the_wall_is_inside() {
        let dorms = &of("Customs")[0];
        assert!(dorms.holds(200.0, 150.0) && dorms.holds(247.0, 150.0));
        assert!(!dorms.holds(260.0, 150.0) && of("Woods").is_empty());
    }
}
