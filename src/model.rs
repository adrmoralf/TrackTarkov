//! Datos del juego ya normalizados: lo que usa el resto del programa.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Se incrementa al cambiar el formato para descartar catálogos antiguos en caché.
pub const CATALOG_VERSION: u32 = 4;

#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Lang {
    #[default]
    Es,
    En,
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
pub struct Text {
    pub en: String,
    pub es: String,
}

impl Text {
    pub fn same(s: impl Into<String>) -> Self {
        let en = s.into();
        Self { es: en.clone(), en }
    }
    pub fn get(&self, lang: Lang) -> &str {
        match lang {
            Lang::Es if !self.es.is_empty() => &self.es,
            _ => &self.en,
        }
    }
    /// `needle` ya debe venir pasado por [`fold`].
    pub fn matches(&self, needle: &str) -> bool {
        fold(&self.en).contains(needle) || fold(&self.es).contains(needle)
    }
}

/// Minúsculas y sin tildes, para buscar.
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            '’' => '\'',
            c => c,
        })
        .collect()
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Trader {
    pub id: String,
    pub name: String,
    pub image: String,
    pub max_level: u8,
    /// Misión que da acceso a este comerciante.
    pub opened_by: Option<Prereq>,
    /// Capítulo de la historia que da acceso; el programa no puede comprobarlo.
    pub story: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Item {
    pub name: Text,
    pub icon: String,
    pub wiki: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Prereq {
    pub task: String,
    /// "complete", "active" o "failed"; basta con cumplir uno.
    pub status: Vec<String>,
    /// Solo cuenta para esta facción.
    pub faction: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct RepReq {
    pub trader: String,
    pub op: String,
    pub value: f64,
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
pub struct Objective {
    pub id: String,
    pub text: Text,
    pub kind: String,
    pub count: u32,
    pub optional: bool,
    pub maps: Vec<String>,
    pub items: Vec<String>,
    pub fir: bool,
    /// Llaves necesarias; de cada grupo sirve cualquiera.
    pub keys: Vec<Vec<String>>,
    pub spots: Vec<Spot>,
}

/// Punto del mapa, en metros del juego.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Spot {
    pub map: String,
    pub x: f32,
    pub z: f32,
}

/// Lo que hace falta saber de un mapa para preparar la raid.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
pub struct MapInfo {
    pub name: String,
    pub minutes: u32,
    pub players: String,
    /// Extracciones de PMC y compartidas.
    pub exits: Vec<Exit>,
    pub plan: Option<Plan>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Exit {
    pub name: Text,
    pub x: f32,
    pub z: f32,
}

/// Plano dibujado y cómo se sitúan en él las coordenadas del juego.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Plan {
    /// Clave de la imagen; cambia cuando cambia el dibujo.
    pub key: String,
    pub rotation: f32,
    pub min: (f32, f32),
    pub max: (f32, f32),
}

impl Plan {
    pub fn new(key: String, rotation: f32, a: (f32, f32), b: (f32, f32)) -> Self {
        let (p, q) = (turn(rotation, a), turn(rotation, b));
        Self { key, rotation, min: (p.0.min(q.0), p.1.min(q.1)), max: (p.0.max(q.0), p.1.max(q.1)) }
    }
    /// Posición en el dibujo, de 0 a 1 en cada eje.
    pub fn place(&self, x: f32, z: f32) -> (f32, f32) {
        let p = turn(self.rotation, (x, z));
        ((p.0 - self.min.0) / (self.max.0 - self.min.0), (p.1 - self.min.1) / (self.max.1 - self.min.1))
    }
    /// Ancho entre alto.
    pub fn ratio(&self) -> f32 {
        (self.max.0 - self.min.0) / (self.max.1 - self.min.1)
    }
}

fn turn(degrees: f32, (x, z): (f32, f32)) -> (f32, f32) {
    let (s, c) = degrees.to_radians().sin_cos();
    (x * c - z * s, -(x * s + z * c))
}

impl Objective {
    /// El objetivo gasta objetos que hay que tener guardados.
    pub fn consumes(&self) -> bool {
        !self.optional
            && !self.items.is_empty()
            && matches!(self.kind.as_str(), "giveItem" | "plantItem" | "mark")
    }
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
pub struct Rewards {
    pub xp: u32,
    pub standing: Vec<(String, f64)>,
    pub items: Vec<(String, u32)>,
    /// Recompensas en texto libre (misiones que solo están en la wiki).
    pub text: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
pub struct Task {
    pub id: String,
    pub name: Text,
    pub trader: String,
    pub wiki_title: String,
    pub player_level: u32,
    /// "BEAR" o "USEC" si es exclusiva de una facción.
    pub faction: Option<String>,
    pub maps: Vec<String>,
    /// Nivel de lealtad al que pertenece la misión.
    pub ll: u8,
    /// Otros comerciantes que deben tener cierto nivel.
    pub trader_levels: Vec<(String, u8)>,
    pub reputation: Vec<RepReq>,
    /// Misiones del mismo comerciante y nivel que hay que completar antes.
    pub pool: Option<u32>,
    /// Lo mismo cuando la cantidad depende de la facción: BEAR y USEC.
    pub pool_side: Option<(u32, u32)>,
    pub prereqs: Vec<Prereq>,
    /// Basta con una de las previas.
    pub any_prereq: bool,
    /// Requisitos en texto libre que el programa no puede comprobar.
    pub notes: Vec<String>,
    /// Comerciantes con los que hay que hablar antes.
    pub talk_to: Vec<String>,
    /// Se falla al completar cualquiera de estas.
    pub fail_if_done: Vec<String>,
    pub prestige: bool,
    pub objectives: Vec<Objective>,
    pub rewards: Rewards,
    pub kappa: bool,
    pub seasonal: bool,
}

impl Task {
    /// Misiones de su comerciante y nivel que hay que completar antes.
    pub fn quota(&self, faction: &str) -> u32 {
        match self.pool_side {
            Some((bear, usec)) => if faction == "USEC" { usec } else { bear },
            None => self.pool.unwrap_or(0),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ItemReq {
    pub item: String,
    pub count: u32,
    pub fir: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct StationLevel {
    pub id: String,
    pub level: u8,
    pub seconds: u64,
    pub items: Vec<ItemReq>,
    pub stations: Vec<(String, u8)>,
    pub traders: Vec<(String, u8)>,
    pub skills: Vec<(String, u8)>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Station {
    pub id: String,
    pub slug: String,
    pub name: Text,
    pub image: String,
    pub levels: Vec<StationLevel>,
}

impl Station {
    pub fn is_stash(&self) -> bool {
        self.slug == "stash"
    }
    pub fn max(&self) -> u8 {
        self.levels.iter().map(|l| l.level).max().unwrap_or(0)
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Season {
    pub number: u32,
    pub name: String,
    /// Días desde 1970-01-01.
    pub start: Option<i64>,
    pub end: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Catalog {
    pub version: u32,
    pub updated_at: u64,
    pub traders: Vec<Trader>,
    pub maps: Vec<String>,
    pub atlas: Vec<MapInfo>,
    pub tasks: Vec<Task>,
    pub items: BTreeMap<String, Item>,
    pub stations: Vec<Station>,
    pub season: Option<Season>,
    #[serde(skip)]
    pub index: HashMap<String, usize>,
}

pub const ROUBLES: &str = "5449016a4bdc2d6f028b456f";
pub const DOLLARS: &str = "5696686a4bdc2da3298b456a";
pub const EUROS: &str = "569668774bdc2da2298b4568";
pub const GP_COIN: &str = "5d235b4d86f7742e017bc88a";
pub const LEGA: &str = "6656560053eaaa7a23349c86";

pub fn is_money(id: &str) -> bool {
    matches!(id, ROUBLES | DOLLARS | EUROS)
}

impl Catalog {
    pub fn reindex(&mut self) {
        self.index = self.tasks.iter().enumerate().map(|(i, t)| (t.id.clone(), i)).collect();
    }
    pub fn trader(&self, id: &str) -> Option<&Trader> {
        self.traders.iter().find(|t| t.id == id)
    }
    pub fn trader_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.trader(id).map_or("?", |t| &t.name)
    }
    /// Los nombres se muestran siempre como en el juego en inglés.
    pub fn item_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.items.get(id).map_or(id, |i| &i.name.en)
    }
    pub fn item_icon(&self, id: &str) -> &str {
        self.items.get(id).map_or("", |i| &i.icon)
    }
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub fn today() -> i64 {
    (now() / 86_400) as i64
}

/// Fecha civil a días desde 1970 (algoritmo de Howard Hinnant).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_places_game_coordinates() {
        // Límites reales de Customs y Factory en tarkov.dev.
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01;
        let customs = Plan::new(String::new(), 180.0, (698.0, -307.0), (-372.0, 237.0));
        assert!(near(customs.place(698.0, -307.0), (0.0, 0.0)));
        assert!(near(customs.place(-372.0, 237.0), (1.0, 1.0)));
        assert!(near(customs.place(181.0, 150.0), (0.483, 0.840)), "los dormitorios quedan abajo en el centro");
        let factory = Plan::new(String::new(), 90.0, (77.0, -64.5), (-65.5, 67.4));
        assert!(near(factory.place(77.0, 67.4), (0.0, 0.0)));
        assert!((factory.ratio() - 0.926).abs() < 0.001);
    }
}
