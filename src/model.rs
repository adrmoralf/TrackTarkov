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
    /// Precio medio en el mercado, en [`Catalog::flea_currency`]. 0: no hay ofertas o no se puede vender.
    #[serde(default)]
    pub flea: u32,
    /// Nivel que hace falta para comprarlo allí.
    #[serde(default)]
    pub flea_level: u32,
    #[serde(default)]
    pub shops: Vec<Shop>,
}

/// Lo vende un comerciante.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Shop {
    pub trader: String,
    pub price: u32,
    /// "RUB", "EUR" o "USD".
    pub currency: String,
    pub ll: u8,
    /// Misión que lo desbloquea.
    pub task: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub enum Make {
    Craft { station: String, level: u8, seconds: u64 },
    Barter { trader: String, ll: u8 },
}

/// Fabricación en el hideout o trueque con un comerciante.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Recipe {
    pub make: Make,
    pub task: Option<String>,
    /// Lo que se obtiene, y cuántos.
    pub item: String,
    pub count: u32,
    pub needs: Vec<Part>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Part {
    pub item: String,
    pub count: u32,
    /// Hace falta tenerlo, pero no se gasta.
    pub tool: bool,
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
    /// Altura, para saber en qué planta está.
    #[serde(default)]
    pub y: Option<f32>,
}

/// Lo que hace falta saber de un mapa para preparar la raid.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
pub struct MapInfo {
    pub name: String,
    /// Nombres internos del mapa y sus variantes, como "bigmap".
    #[serde(default)]
    pub ids: Vec<String>,
    pub minutes: u32,
    pub players: String,
    pub exits: Vec<Exit>,
    /// Lo demás que se puede señalar en el plano.
    #[serde(default)]
    pub places: Vec<Place>,
    pub plan: Option<Plan>,
    /// El sitio que tiene su propio plano, con más detalle.
    #[serde(default)]
    pub detail: Option<Detail>,
}

/// Una parte de un mapa con muchas habitaciones, como el Resort de Shoreline.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Detail {
    pub name: String,
    /// Dos esquinas opuestas: x, z, x, z.
    pub area: [f32; 4],
    pub plan: Plan,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Exit {
    pub name: Text,
    pub x: f32,
    pub z: f32,
    #[serde(default)]
    pub y: Option<f32>,
    #[serde(default = "yes")]
    pub pmc: bool,
    #[serde(default)]
    pub scav: bool,
    /// Lo que pide para poder salir por ella.
    #[serde(default)]
    pub needs: Vec<Text>,
    #[serde(default)]
    pub item: Option<String>,
    /// Cuántos pide de [`Exit::item`].
    #[serde(default)]
    pub fee: u32,
}

fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Paso a otro mapa.
    Transit,
    Lock,
    Switch,
    Boss,
    /// Nombre de una zona.
    #[default]
    Name,
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
pub struct Place {
    pub kind: Kind,
    pub name: String,
    pub x: f32,
    pub z: f32,
    #[serde(default)]
    pub y: Option<f32>,
    #[serde(default)]
    pub needs: Vec<Text>,
    /// La llave o el objeto que pide.
    #[serde(default)]
    pub item: Option<String>,
    /// Tamaño del nombre de una zona o probabilidad de un jefe.
    #[serde(default)]
    pub size: f32,
}

/// Qué se señala en los planos.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(default)]
pub struct MapLayers {
    pub goals: bool,
    pub pmc: bool,
    pub scav: bool,
    pub transits: bool,
    pub names: bool,
    pub locks: bool,
    pub switches: bool,
    pub bosses: bool,
}

impl MapLayers {
    pub const NONE: Self = Self { goals: false, pmc: false, scav: false, transits: false, names: false, locks: false, switches: false, bosses: false };
}

impl Default for MapLayers {
    fn default() -> Self {
        Self { goals: true, pmc: true, scav: false, transits: true, names: true, locks: false, switches: false, bosses: false }
    }
}

/// Plano dibujado y cómo se sitúan en él las coordenadas del juego.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Plan {
    /// Clave de la imagen; cambia cuando cambia el dibujo.
    pub key: String,
    pub rotation: f32,
    pub min: (f32, f32),
    pub max: (f32, f32),
    /// La planta que se ve al abrir el mapa.
    #[serde(default)]
    pub main: Floor,
    /// Las demás.
    #[serde(default, rename = "levels")]
    pub floors: Vec<Floor>,
    /// Cómo se sitúan las losas, si las hay: escala y margen de cada eje, y lado.
    #[serde(default)]
    pub grid: Option<TileGrid>,
    /// Trozo del dibujo que enseña, de 0 a 1: izquierda, arriba, derecha y abajo. Vacío, entero.
    #[serde(default)]
    pub part: String,
}

/// Una planta de un mapa.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
pub struct Floor {
    pub name: String,
    /// Capa del dibujo vectorial. Con un guion delante, la capa que se quita.
    pub layer: String,
    /// Dirección de sus losas, si no está en el dibujo.
    pub tiles: String,
    /// 1 es la baja, 2 la que está encima y -1 el sótano.
    pub rank: i32,
    /// Qué puntos del juego quedan en ella.
    pub zones: Vec<Zone>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Zone {
    pub low: f32,
    pub high: f32,
    /// Solo dentro de este recuadro: x, z, x, z.
    pub area: Option<[f32; 4]>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct TileGrid {
    pub scale: [f32; 4],
    pub side: f32,
}

impl TileGrid {
    /// Las losas de detalle `zoom` que cubren un trozo del plano girado y lo que ocupan de verdad.
    pub fn cover(&self, zoom: u32, min: (f32, f32), max: (f32, f32)) -> ([u32; 4], (f32, f32), (f32, f32)) {
        let all = 2f32.powi(zoom as i32);
        let step = self.side / all;
        let span = |lo: f32, hi: f32, k: f32, m: f32| {
            let (from, to) = (((lo * k + m) / step).floor().clamp(0.0, all), ((hi * k + m) / step).ceil().clamp(0.0, all));
            (from as u32, to as u32, (from * step - m) / k, (to * step - m) / k)
        };
        let [a, b, c, d] = self.scale;
        let (x0, x1, left, right) = span(min.0, max.0, a, b);
        let (y0, y1, top, bottom) = span(min.1, max.1, c, d);
        ([x0, y0, x1, y1], (left, top), (right, bottom))
    }
}

/// Una imagen que va encima del plano: su clave y su sitio, de 0 a 1 en cada eje.
#[derive(Clone, PartialEq, Debug)]
pub struct Patch {
    pub key: String,
    pub min: (f32, f32),
    pub max: (f32, f32),
}

/// Prefijo de los planos vectoriales: `plano:<mapa>:<huella>[:<capa>[:<x0>,<y0>,<x1>,<y1>]]`.
pub const PLAN: &str = "plano:";
/// Prefijo de los planos en losas: `losas:<x0>,<y0>,<x1>,<y1>:<url>`.
pub const TILES: &str = "losas:";
/// Prefijo de las salas dibujadas a partir de losas: `salas:<x0>,<y0>,<x1>,<y1>:<url>`.
pub const ROOMS: &str = "salas:";
/// Su detalle: 6 puntos por metro en Reserve, lo justo para que se vean las paredes.
pub const ROOMS_ZOOM: u32 = 4;
/// Detalle de las losas del plano entero: 8 por 8 lo cubren todo.
pub const TILE_ZOOM: u32 = 3;

impl Plan {
    pub fn new(key: String, rotation: f32, a: (f32, f32), b: (f32, f32)) -> Self {
        let (p, q) = (turn(rotation, a), turn(rotation, b));
        Self { key, rotation, min: (p.0.min(q.0), p.1.min(q.1)), max: (p.0.max(q.0), p.1.max(q.1)), main: Floor::default(), floors: Vec::new(), grid: None, part: String::new() }
    }
    /// Posición en el dibujo, de 0 a 1 en cada eje.
    pub fn place(&self, x: f32, z: f32) -> (f32, f32) {
        self.share(turn(self.rotation, (x, z)))
    }
    fn share(&self, p: (f32, f32)) -> (f32, f32) {
        ((p.0 - self.min.0) / (self.max.0 - self.min.0), (p.1 - self.min.1) / (self.max.1 - self.min.1))
    }
    /// Clave de la imagen de una planta; 0 es la principal.
    pub fn image(&self, floor: usize) -> String {
        let f = self.floor(floor);
        if !self.part.is_empty() {
            return format!("{}:{}:{}", self.key, f.layer, self.part);
        }
        if floor == 0 {
            return self.key.clone();
        }
        match self.key.strip_prefix(TILES).and_then(|k| k.split_once(':')) {
            Some((range, _)) => format!("{TILES}{range}:{}", f.tiles),
            None if f.layer.is_empty() => self.key.clone(),
            None => format!("{}:{}", self.key, f.layer),
        }
    }
    /// El plano de una zona, a partir del dibujo de todo el mapa.
    pub fn zoomed(&self, area: &[f32; 4], main: Floor, floors: Vec<Floor>) -> Self {
        let (a, b) = ((area[0], area[1]), (area[2], area[3]));
        let near = Self::new(self.key.clone(), self.rotation, a, b);
        let ((x0, y0), (x1, y1)) = (self.share(near.min), self.share(near.max));
        Self { main, floors, part: format!("{x0:.5},{y0:.5},{x1:.5},{y1:.5}"), ..near }
    }
    /// Si el plano enseña este punto. Los de un mapa entero también señalan lo que queda fuera.
    pub fn shows(&self, x: f32, z: f32) -> bool {
        let (u, v) = self.place(x, z);
        self.part.is_empty() || ((0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v))
    }
    pub fn floor(&self, floor: usize) -> &Floor {
        floor.checked_sub(1).and_then(|i| self.floors.get(i)).unwrap_or(&self.main)
    }
    /// Una planta que no está en el dibujo: sus salas van encima del plano apagado.
    pub fn overlay(&self, floor: usize) -> Option<Patch> {
        let f = self.floor(floor);
        if floor == 0 || !self.key.starts_with(PLAN) || f.tiles.is_empty() {
            return None;
        }
        let ([x0, y0, x1, y1], from, to) = self.grid?.cover(ROOMS_ZOOM, self.min, self.max);
        (x1 > x0 && y1 > y0).then(|| Patch { key: format!("{ROOMS}{x0},{y0},{x1},{y1}:{}", f.tiles), min: self.share(from), max: self.share(to) })
    }
    /// En qué planta está un punto. `None` si los datos no bastan para asegurarlo.
    pub fn level(&self, x: f32, z: f32, y: Option<f32>) -> Option<usize> {
        let y = y?;
        let on = |f: &Floor| f.zones.iter().any(|q| y >= q.low && y < q.high && q.area.is_none_or(|a| inside(&a, x, z)));
        match self.floors.iter().position(on) {
            Some(i) => Some(i + 1),
            None => self.floors.iter().all(|f| !f.zones.is_empty()).then_some(0),
        }
    }
    /// Las plantas, de arriba abajo.
    pub fn stack(&self) -> Vec<usize> {
        let mut all: Vec<usize> = (0..=self.floors.len()).collect();
        all.sort_by_key(|i| std::cmp::Reverse(self.floor(*i).rank));
        all
    }
    /// Ancho entre alto.
    pub fn ratio(&self) -> f32 {
        (self.max.0 - self.min.0) / (self.max.1 - self.min.1)
    }
}

/// `a`: dos esquinas opuestas, con medio metro de margen.
fn inside(a: &[f32; 4], x: f32, z: f32) -> bool {
    let within = |v: f32, p: f32, q: f32| v >= p.min(q) - 0.5 && v <= p.max(q) + 0.5;
    within(x, a[0], a[2]) && within(z, a[1], a[3])
}

pub fn turn(degrees: f32, (x, z): (f32, f32)) -> (f32, f32) {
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
    /// Objetos que da una misión que solo está en la wiki, para reconocerla en el juego.
    /// Los que no se encuentran por su nombre empiezan por [`UNREAD`].
    #[serde(default)]
    pub gift: Vec<(String, u32)>,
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
    /// Solo las de objetos que pide alguna misión o módulo.
    #[serde(default)]
    pub recipes: Vec<Recipe>,
    /// Rublos que vale cada moneda.
    #[serde(default)]
    pub rates: BTreeMap<String, f64>,
    #[serde(default)]
    pub flea_currency: String,
    #[serde(skip)]
    pub index: HashMap<String, usize>,
}

pub const ROUBLES: &str = "5449016a4bdc2d6f028b456f";
pub const DOLLARS: &str = "5696686a4bdc2da3298b456a";
pub const EUROS: &str = "569668774bdc2da2298b4568";
pub const GP_COIN: &str = "5d235b4d86f7742e017bc88a";
pub const LEGA: &str = "6656560053eaaa7a23349c86";

pub const UNREAD: char = '?';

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
