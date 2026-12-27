//! Datos del juego ya normalizados: lo que usa el resto del programa.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Se incrementa al cambiar el formato para descartar catálogos antiguos en caché.
pub const CATALOG_VERSION: u32 = 2;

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
    pub fn item_name<'a>(&'a self, id: &'a str, lang: Lang) -> &'a str {
        self.items.get(id).map_or(id, |i| i.name.get(lang))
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
