//! Descarga de tarkov.dev y conversión a [`Catalog`].
use crate::{model::*, store};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::{fs, time::Duration};

pub type Res<T> = Result<T, String>;

pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(90)))
        .user_agent(concat!("TrackTarkov/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .http_status_as_error(false)
        .build()
        .into()
}

/// El personaje de temporada tiene sus propios datos: otras misiones, salidas, precios y comerciantes.
const MODE: &str = "pvp-season";
/// Misiones del modo normal, para saber cuáles no están en temporada.
const NORMAL_TASKS: &str = "tasks_normal";

const FEEDS: [&str; 18] = [
    "tasks", "tasks_en", "tasks_es", "hideout", "hideout_en", "hideout_es", "traders",
    "traders_en", "traders_es", "maps", "maps_en", "maps_es", "items", "items_en", "items_es",
    "crafts", "barters", NORMAL_TASKS,
];

/// Descarga las fuentes que hayan cambiado (ETag). Todo o nada: solo se guardan
/// cuando han llegado todas, para no mezclar versiones.
pub fn download(agent: &ureq::Agent, status: &dyn Fn(String)) -> Res<()> {
    let dir = store::cache().join("feeds");
    let mut pending = Vec::new();
    for (i, feed) in FEEDS.iter().enumerate() {
        status(format!("Descargando datos del juego ({}/{})", i + 1, FEEDS.len()));
        let (file, tag) = (dir.join(format!("{feed}.json")), dir.join(format!("{feed}.etag")));
        let etag = if file.exists() { fs::read_to_string(&tag).ok() } else { None };
        let call = |mode: &str, feed: &str| {
            let mut req = agent.get(format!("https://json.tarkov.dev/{mode}/{feed}"));
            if let Some(etag) = &etag {
                req = req.header("If-None-Match", etag);
            }
            req.call().map_err(|e| format!("tarkov.dev no responde: {e}"))
        };
        let mut res = if *feed == NORMAL_TASKS { call("regular", "tasks")? } else { call(MODE, feed)? };
        // Entre temporadas puede no haber datos propios.
        if res.status() == 404 && *feed != NORMAL_TASKS {
            res = call("regular", feed)?;
        }
        match res.status().as_u16() {
            304 => continue,
            200 => {}
            code => return Err(format!("tarkov.dev devolvió el error {code} en {feed}")),
        }
        let etag = res.headers().get("etag").and_then(|v| v.to_str().ok()).map(str::to_owned);
        let body = res.body_mut().with_config().limit(200 << 20).read_to_vec()
            .map_err(|e| format!("Descarga incompleta de {feed}: {e}"))?;
        serde_json::from_slice::<serde::de::IgnoredAny>(&body)
            .map_err(|e| format!("tarkov.dev envió datos no válidos en {feed}: {e}"))?;
        pending.push((file, tag, etag, body));
    }
    for (file, tag, etag, body) in pending {
        let _ = fs::remove_file(&tag);
        store::write(&file, &body).map_err(|e| format!("No se pudo guardar la caché: {e}"))?;
        if let Some(etag) = etag {
            let _ = store::write(&tag, etag.as_bytes());
        }
    }
    Ok(())
}

/// Planos vectoriales de los mapas (the-hideout/tarkov-dev-svg-maps) y su encaje.
const PLANS: &str = "https://raw.githubusercontent.com/the-hideout/tarkov-dev/main/src/data/maps.json";

pub fn plans_dir() -> std::path::PathBuf {
    store::cache().join("planos")
}

enum Art {
    Svg(String),
    /// Imagen partida en losas: dirección, escala y margen de cada eje y lado de la losa.
    Tiles { url: String, scale: [f32; 4], side: f32 },
}

struct PlanSource {
    slug: String,
    art: Art,
    rotation: f32,
    bounds: [(f32, f32); 2],
    floors: Vec<(String, String)>,
    names: Vec<Place>,
}

/// Nivel de detalle de las losas: 8 por 8 cubren el plano entero.
pub const TILE_ZOOM: u32 = 3;

fn floor_name(en: &str) -> String {
    let rest = |n: &str| en.strip_suffix(n).map(str::trim);
    if let Some(n) = ["nd Floor", "rd Floor", "th Floor"].iter().find_map(|e| rest(e)) {
        return format!("{n}.ª planta");
    }
    match en {
        "Underground" | "Technical" => "Sótano".into(),
        "Garage" => "Garaje".into(),
        "Tunnels" => "Túneles".into(),
        "Bunkers" => "Búnkeres".into(),
        "Second Level" => "2.ª planta".into(),
        _ => en.into(),
    }
}

fn plan_sources() -> Vec<PlanSource> {
    let Ok(bytes) = fs::read(plans_dir().join("indice.json")) else { return Vec::new() };
    let all: Value = serde_json::from_slice(&bytes).unwrap_or_default();
    let corner = |v: &Value| Some((v[0].as_f64()? as f32, v[1].as_f64()? as f32));
    all.as_array().into_iter().flatten().filter_map(|g| {
        let m = arr(g, "maps").iter().find(|m| m["projection"] == "interactive" && (m["svgPath"].is_string() || m["tilePath"].is_string()))?;
        let svg = m["svgPath"].is_string();
        let b = if svg && m["svgBounds"].is_array() { &m["svgBounds"] } else { &m["bounds"] };
        let art = if svg {
            Art::Svg(s(m, "svgPath"))
        } else {
            let k = |i: usize| m["transform"][i].as_f64().map(|n| n as f32);
            Art::Tiles { url: s(m, "tilePath"), scale: [k(0)?, k(1)?, k(2)?, k(3)?], side: m["tileSize"].as_f64().unwrap_or(256.0) as f32 }
        };
        // "First_Floor" ya se ve en la planta principal.
        let layer = if svg { "svgLayer" } else { "tilePath" };
        let floors = arr(m, "layers").iter().map(|l| (floor_name(&s(l, "name")), s(l, layer)))
            .filter(|(_, l)| !l.is_empty() && l != "First_Floor").collect();
        let names = arr(m, "labels").iter().filter_map(|l| {
            let (x, z) = corner(&l["position"])?;
            Some(Place { name: s(l, "text"), x, z, size: l["size"].as_f64().unwrap_or(100.0) as f32, ..Default::default() })
        }).collect();
        // El nombre se usa como archivo: nada que pueda salirse de la carpeta.
        let slug = Some(s(g, "normalizedName")).filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))?;
        Some(PlanSource {
            slug,
            art, floors, names,
            rotation: m["coordinateRotation"].as_f64().unwrap_or(0.0) as f32,
            bounds: [corner(&b[0])?, corner(&b[1])?],
        })
    }).collect()
}

/// Descarga `url` en `file` solo si ha cambiado.
fn mirror(agent: &ureq::Agent, url: &str, file: &std::path::Path) -> Res<()> {
    let tag = file.with_extension("etag");
    let mut req = agent.get(url);
    if file.exists() && let Ok(etag) = fs::read_to_string(&tag) {
        req = req.header("If-None-Match", etag);
    }
    let mut res = req.call().map_err(|e| e.to_string())?;
    match res.status().as_u16() {
        304 => return Ok(()),
        200 => {}
        code => return Err(format!("error {code}")),
    }
    let etag = res.headers().get("etag").and_then(|v| v.to_str().ok()).map(str::to_owned);
    let body = res.body_mut().with_config().limit(20 << 20).read_to_vec().map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&tag);
    store::write(file, &body).map_err(|e| e.to_string())?;
    if let Some(etag) = etag {
        let _ = store::write(&tag, etag.as_bytes());
    }
    Ok(())
}

pub fn download_plans(agent: &ureq::Agent) -> Res<()> {
    let dir = plans_dir();
    let fail = |e| format!("No se han podido actualizar los planos de los mapas ({e})");
    mirror(agent, PLANS, &dir.join("indice.json")).map_err(fail)?;
    let all = plan_sources();
    let results: Vec<Res<()>> = std::thread::scope(|scope| {
        let dir = &dir;
        let jobs: Vec<_> = all.iter().filter_map(|p| match &p.art {
            Art::Svg(url) => Some(scope.spawn(move || mirror(agent, url, &dir.join(format!("{}.svg", p.slug))))),
            Art::Tiles { .. } => None,
        }).collect();
        jobs.into_iter().map(|j| j.join().unwrap_or_else(|_| Err("fallo interno".into()))).collect()
    });
    results.into_iter().collect::<Res<()>>().map_err(fail)
}

#[derive(Deserialize)]
struct Feed<T> {
    data: T,
}

fn read<T: serde::de::DeserializeOwned>(feed: &str) -> Res<T> {
    let bytes = fs::read(store::cache().join("feeds").join(format!("{feed}.json")))
        .map_err(|e| format!("Falta {feed} en la caché: {e}"))?;
    serde_json::from_slice::<Feed<T>>(&bytes).map(|f| f.data).map_err(|e| format!("{feed}: {e}"))
}

struct Tr {
    en: HashMap<String, String>,
    es: HashMap<String, String>,
}

impl Tr {
    fn load(feed: &str) -> Res<Self> {
        Ok(Self { en: read(&format!("{feed}_en"))?, es: read(&format!("{feed}_es"))? })
    }
    fn get(&self, key: &str) -> Text {
        let en = self.en.get(key).map_or(key, |s| s.trim()).to_owned();
        let es = self.es.get(key).map_or_else(|| en.clone(), |s| s.trim().to_owned());
        Text { en, es }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawItem {
    name: String,
    #[serde(default)]
    icon_link: Option<String>,
    #[serde(default)]
    wiki_link: Option<String>,
    #[serde(default)]
    avg24h_price: Option<f64>,
    #[serde(default)]
    last_low_price: Option<f64>,
    #[serde(default)]
    min_level_for_flea: Option<f64>,
    #[serde(default)]
    types: Vec<String>,
    #[serde(default)]
    buy_from_trader: Option<Vec<Value>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawItems {
    items: HashMap<String, RawItem>,
    #[serde(default)]
    flea_market: Value,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMap {
    name: String,
    normalized_name: String,
    #[serde(default)]
    name_id: Option<String>,
    #[serde(default)]
    raid_duration: Option<f64>,
    #[serde(default)]
    players: Option<String>,
    #[serde(default)]
    extracts: Vec<Value>,
    #[serde(default)]
    transits: Vec<Value>,
    #[serde(default)]
    locks: Vec<Value>,
    #[serde(default)]
    switches: Vec<Value>,
    #[serde(default)]
    bosses: Vec<Value>,
}
#[derive(Deserialize)]
struct RawMaps {
    maps: HashMap<String, RawMap>,
    #[serde(default)]
    mobs: HashMap<String, Value>,
}

/// Resultado de leer tarkov.dev, más el índice de nombres para casar con la wiki.
pub struct Built {
    pub catalog: Catalog,
    pub all_items: HashMap<String, Item>,
    /// Páginas de la wiki de misiones que solo existen en el modo normal.
    pub absent: HashSet<String>,
}

impl Built {
    /// Descarta los objetos que no pide ni da ninguna misión o módulo.
    pub fn finish(mut self) -> Catalog {
        let c = &mut self.catalog;
        let mut used: HashSet<&str> = [GP_COIN, LEGA].into();
        for t in &c.tasks {
            used.extend(t.objectives.iter().flat_map(|o| o.items.iter().chain(o.keys.iter().flatten()).map(String::as_str)));
            used.extend(t.rewards.items.iter().map(|(i, _)| i.as_str()));
        }
        for l in c.stations.iter().flat_map(|s| &s.levels) {
            used.extend(l.items.iter().map(|r| r.item.as_str()));
        }
        c.recipes.retain(|r| used.contains(r.item.as_str()));
        used.extend(c.recipes.iter().flat_map(|r| &r.needs).map(|n| n.item.as_str()));
        for m in &c.atlas {
            used.extend(m.exits.iter().filter_map(|e| e.item.as_deref()).chain(m.places.iter().filter_map(|p| p.item.as_deref())));
        }
        let items: BTreeMap<_, _> =
            self.all_items.into_iter().filter(|(id, _)| used.contains(id.as_str())).collect();
        c.items = items;
        c.reindex();
        self.catalog
    }
}

fn s(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or_default().to_owned()
}
fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v[k].as_array().map_or(&[], Vec::as_slice)
}
fn strings(v: &Value, k: &str) -> Vec<String> {
    arr(v, k).iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()
}
fn num(v: &Value, k: &str) -> u32 {
    v[k].as_f64().unwrap_or(0.0).max(0.0) as u32
}

fn point(v: &Value) -> Option<(f32, f32)> {
    Some((v["x"].as_f64()? as f32, v["z"].as_f64()? as f32))
}

/// Dónde se hace un objetivo. Junta los puntos repetidos o casi iguales.
fn spots(o: &Value, maps: &HashMap<&str, String>) -> Vec<Spot> {
    let zones = arr(o, "zones").iter().map(|z| (&z["map"], &z["position"]));
    let loose = arr(o, "possibleLocations").iter().flat_map(|l| arr(l, "positions").iter().map(move |p| (&l["map"], p)));
    let mut out: Vec<Spot> = Vec::new();
    for (map, at) in zones.chain(loose) {
        let (Some(map), Some((x, z))) = (map.as_str().and_then(|m| maps.get(m)), point(at)) else { continue };
        if !out.iter().any(|s| s.map == *map && (s.x - x).hypot(s.z - z) < 15.0) {
            out.push(Spot { map: map.clone(), x, z });
        }
    }
    out
}

fn build_plan(p: &PlanSource) -> Option<Plan> {
    let mut plan = Plan::new(String::new(), p.rotation, p.bounds[0], p.bounds[1]);
    plan.floors = p.floors.clone();
    match &p.art {
        Art::Svg(_) => {
            let svg = fs::read(plans_dir().join(format!("{}.svg", p.slug))).ok()?;
            plan.key = format!("{PLAN}{}:{}", p.slug, store::hash(&String::from_utf8_lossy(&svg)));
        }
        Art::Tiles { url, scale: [a, b, c, d], side } => {
            // Solo las losas que tocan el plano, y sus límites exactos en el juego.
            let (step, all) = (side / 2f32.powi(TILE_ZOOM as i32), 2f32.powi(TILE_ZOOM as i32));
            let span = |lo: f32, hi: f32, k: f32, m: f32| {
                let (from, to) = (((lo * k + m) / step).floor().clamp(0.0, all), ((hi * k + m) / step).ceil().clamp(0.0, all));
                (from, to, (from * step - m) / k, (to * step - m) / k)
            };
            let (x0, x1, left, right) = span(plan.min.0, plan.max.0, *a, *b);
            let (y0, y1, top, bottom) = span(plan.min.1, plan.max.1, *c, *d);
            (plan.min, plan.max) = ((left, top), (right, bottom));
            plan.key = format!("{TILES}{x0},{y0},{x1},{y1}:{url}");
        }
    }
    Some(plan)
}

/// Traslados, cerraduras, palancas y jefes de un mapa.
fn places(m: &RawMap, tr: &Tr, mobs: &HashMap<String, Value>, maps: &HashMap<&str, String>) -> Vec<Place> {
    let mut out: Vec<Place> = Vec::new();
    let mut add = |kind, name: String, (x, z): (f32, f32), item, size| {
        let near = |p: &Place| p.kind == kind && p.name == name && (p.x - x).hypot(p.z - z) < 6.0;
        if !name.is_empty() && !out.iter().any(near) {
            out.push(Place { kind, name, x, z, item, size, needs: Vec::new() });
        }
    };
    for v in &m.transits {
        if let (Some(to), Some(at)) = (v["map"].as_str().and_then(|m| maps.get(m)), point(&v["position"])) {
            add(Kind::Transit, format!("Transit to {to}"), at, None, 0.0);
        }
    }
    for v in &m.locks {
        if let (Some(key), Some(at)) = (v["key"].as_str(), point(&v["position"])) {
            add(Kind::Lock, key.to_owned(), at, Some(key.to_owned()), 0.0);
        }
    }
    for v in &m.switches {
        if let Some(at) = point(&v["position"]) {
            add(Kind::Switch, tr.get(&s(v, "name")).en, at, None, 0.0);
        }
    }
    for v in &m.bosses {
        let id = s(v, "mob");
        let name = tr.get(mobs.get(&id).and_then(|b| b["name"].as_str()).unwrap_or(&id)).en;
        let name = name.strip_prefix("boss").unwrap_or(&name).to_owned();
        for l in arr(v, "spawnLocations") {
            let at: Vec<(f32, f32)> = arr(l, "positions").iter().filter_map(point).collect();
            let n = at.len().max(1) as f32;
            let mid = at.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0 / n, a.1 + p.1 / n));
            let chance = v["spawnChance"].as_f64().unwrap_or(0.0) * l["chance"].as_f64().unwrap_or(1.0);
            // El punto de aparición más centrado, no un sitio cualquiera entre ellos.
            if let Some(p) = at.into_iter().min_by(|a, b| (a.0 - mid.0).hypot(a.1 - mid.1).total_cmp(&(b.0 - mid.0).hypot(b.1 - mid.1))) {
                add(Kind::Boss, name.clone(), p, None, chance as f32);
            }
        }
    }
    out
}

/// Variantes del mismo mapa ("night-factory", "ground-zero-21") al mapa base.
fn base_map(slug: &str, all: &HashSet<&str>) -> String {
    all.iter()
        .filter(|b| **b != slug && (slug.starts_with(&format!("{b}-")) || slug == format!("night-{b}")))
        .min_by_key(|b| b.len())
        .map_or(slug, |b| b)
        .to_owned()
}

pub fn title_from_link(link: &str) -> String {
    let raw = link.split("/wiki/").nth(1).unwrap_or_default();
    let raw = raw.split('#').next().unwrap_or_default().replace('_', " ");
    let (b, mut out, mut i) = (raw.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| raw.get(i + 1..i + 3)).flatten();
        if let Some(n) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            out.push(n);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).trim().to_owned()
}

/// `wiki_ll` da el nivel de lealtad según la wiki para un título de página.
pub fn build(wiki_ll: &dyn Fn(&str) -> Option<u8>) -> Res<Built> {
    let raw: Value = read("tasks")?;
    let (tt, ht, trt) = (Tr::load("tasks")?, Tr::load("hideout")?, Tr::load("traders")?);
    let (mt, it) = (Tr::load("maps")?, Tr::load("items")?);
    let traders_raw: BTreeMap<String, Value> = read("traders")?;
    let hideout: BTreeMap<String, Value> = read("hideout")?;
    let RawMaps { maps: maps_raw, mobs } = read("maps")?;

    let slugs: HashSet<&str> = maps_raw.values().map(|m| m.normalized_name.as_str()).collect();
    let by_slug: HashMap<&str, String> =
        maps_raw.values().map(|m| (m.normalized_name.as_str(), mt.get(&m.name).en)).collect();
    let map_name: HashMap<&str, String> = maps_raw
        .iter()
        .map(|(id, m)| (id.as_str(), by_slug[base_map(&m.normalized_name, &slugs).as_str()].clone()))
        .collect();
    let maps_of = |v: &Value| -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for m in arr(v, "maps").iter().filter_map(Value::as_str).filter_map(|m| map_name.get(m)) {
            if !out.contains(m) {
                out.push(m.clone());
            }
        }
        out
    };

    let mut tasks: Vec<Task> = Vec::new();
    let mut unlocks: Vec<(String, String, String)> = Vec::new();
    for t in raw["tasks"].as_object().ok_or("El formato de misiones de tarkov.dev ha cambiado")?.values() {
        let trader = s(t, "trader");
        let wiki_title = title_from_link(t["wikiLink"].as_str().unwrap_or_default());
        let mut objectives = Vec::new();
        for o in arr(t, "objectives") {
            let kind = s(o, "type");
            let mut items = strings(o, "items");
            if kind == "mark" && items.is_empty() {
                items.extend(o["markerItem"].as_str().map(str::to_owned));
            }
            objectives.push(Objective {
                id: s(o, "id"),
                text: tt.get(o["description"].as_str().unwrap_or_default()),
                count: num(o, "count").max(1),
                optional: o["optional"].as_bool().unwrap_or(false),
                maps: maps_of(o),
                items,
                keys: arr(o, "requiredKeys").iter().filter_map(Value::as_array)
                    .map(|g| g.iter().filter_map(|k| k.as_str().map(str::to_owned)).collect::<Vec<_>>())
                    .filter(|g| !g.is_empty()).collect(),
                spots: spots(o, &map_name),
                fir: o["foundInRaid"].as_bool().unwrap_or(false),
                kind,
            });
        }
        let mut maps: Vec<String> = Vec::new();
        let own = t["map"].as_str().and_then(|m| map_name.get(m));
        for m in own.into_iter().chain(objectives.iter().flat_map(|o: &Objective| &o.maps)) {
            if !maps.contains(m) {
                maps.push(m.clone());
            }
        }
        let (mut ll, mut trader_levels, mut reputation) = (1, Vec::new(), Vec::new());
        for r in arr(t, "traderRequirements") {
            let who = s(r, "trader");
            if r["requirementType"] == "level" {
                let n = num(r, "value") as u8;
                if who == trader { ll = n } else { trader_levels.push((who, n)) }
            } else {
                let value = r["value"].as_f64().unwrap_or(0.0);
                reputation.push(RepReq { trader: who, op: s(r, "compareMethod"), value });
            }
        }
        let other = arr(t, "otherRequirements");
        let pool = other.iter().find(|o| o["type"] == "globalVariable").map(|o| num(o, "value"));
        // tarkov.dev omite el nivel en bastantes misiones; la wiki lo indica.
        if let Some(n) = wiki_ll(&wiki_title) {
            ll = ll.max(n);
        }
        let fin = &t["finishRewards"];
        unlocks.extend(strings(fin, "traderUnlock").into_iter().map(|who| (who, s(t, "id"), trader.clone())));
        tasks.push(Task {
            name: tt.get(t["name"].as_str().unwrap_or_default()),
            player_level: num(t, "minPlayerLevel"),
            faction: t["factionName"].as_str().filter(|f| *f != "Any").map(str::to_owned),
            maps,
            ll,
            trader_levels,
            reputation,
            pool,
            pool_side: None,
            prereqs: arr(t, "taskRequirements").iter()
                .map(|r| Prereq { task: s(r, "task"), status: strings(r, "status"), faction: None }).collect(),
            talk_to: other.iter().filter(|o| o["type"] == "dialogue")
                .flat_map(|o| strings(o, "traders")).collect(),
            fail_if_done: arr(t, "failConditions").iter()
                .filter(|f| f["type"] == "taskStatus" && strings(f, "status").iter().any(|x| x == "complete"))
                .map(|f| s(f, "task")).collect(),
            prestige: t.get("requiredPrestige").is_some_and(|p| !p.is_null()),
            objectives,
            rewards: Rewards {
                xp: num(t, "experience"),
                standing: arr(fin, "traderStanding").iter()
                    .map(|r| (s(r, "trader"), r["standing"].as_f64().unwrap_or(0.0))).collect(),
                items: arr(fin, "items").iter().map(|r| (s(r, "item"), num(r, "count"))).collect(),
                text: Vec::new(),
            },
            gift: Vec::new(),
            kappa: t["kappaRequired"].as_bool().unwrap_or(false),
            seasonal: false,
            any_prereq: false,
            notes: Vec::new(),
            id: s(t, "id"),
            trader,
            wiki_title,
        });
    }

    let traders = traders_raw.values().map(|t| Trader {
        id: s(t, "id"),
        name: trt.get(t["name"].as_str().unwrap_or_default()).en,
        image: s(t, "imageLink"),
        max_level: arr(t, "levels").len() as u8,
        opened_by: unlocks.iter().find(|(who, _, giver)| *who == s(t, "id") && who != giver)
            .map(|(_, by, _)| Prereq { task: by.clone(), status: vec!["complete".into()], faction: None }),
        story: None,
    }).collect();

    let pairs = |l: &Value, k: &str, who: &str| -> Vec<(String, u8)> {
        arr(l, k).iter().map(|r| {
            let n = if r["level"].is_null() { num(r, "value") } else { num(r, "level") };
            (s(r, who), n as u8)
        }).collect()
    };
    let stations = hideout.values().map(|h| Station {
        id: s(h, "id"),
        slug: s(h, "normalizedName"),
        name: ht.get(h["name"].as_str().unwrap_or_default()),
        image: s(h, "imageLink"),
        levels: arr(h, "levels").iter().map(|l| StationLevel {
            id: s(l, "id"),
            level: num(l, "level") as u8,
            seconds: l["constructionTime"].as_f64().unwrap_or(0.0) as u64,
            items: arr(l, "itemRequirements").iter().map(|r| ItemReq {
                item: s(r, "item"),
                count: num(r, "count"),
                fir: r["attributes"]["foundInRaid"].as_bool().unwrap_or(false),
            }).collect(),
            stations: pairs(l, "stationLevelRequirements", "station"),
            traders: pairs(l, "traderRequirements", "trader"),
            skills: pairs(l, "skillRequirements", "skill").into_iter()
                .map(|(k, n)| (ht.get(&k).en, n)).collect(),
        }).collect(),
    }).collect();

    let raw_items = read::<RawItems>("items")?;
    let market = &raw_items.flea_market;
    let flea_currency = arr(market, "allowedCurrencies").first().and_then(Value::as_str).unwrap_or("RUB").to_owned();
    let mut rates: BTreeMap<String, f64> = BTreeMap::new();
    let all_items: HashMap<String, Item> = raw_items.items.into_iter().map(|(id, i)| {
        let shops = i.buy_from_trader.iter().flatten().map(|o| {
            let shop = Shop {
                trader: s(o, "trader"), price: num(o, "price"), currency: s(o, "currency"),
                ll: num(o, "minTraderLevel").max(1) as u8, task: o["taskUnlock"].as_str().map(str::to_owned),
            };
            if shop.price >= 100 {
                rates.entry(shop.currency.clone()).or_insert(f64::from(num(o, "priceRUB")) / f64::from(shop.price));
            }
            shop
        }).collect();
        let price = i.avg24h_price.or(i.last_low_price).filter(|_| !i.types.iter().any(|t| t == "noFlea"));
        let item = Item {
            name: it.get(&i.name),
            icon: i.icon_link.unwrap_or_default(),
            wiki: i.wiki_link.unwrap_or_default(),
            flea: price.unwrap_or(0.0) as u32,
            flea_level: num(market, "minPlayerLevel").max(i.min_level_for_flea.unwrap_or(0.0) as u32),
            shops,
        };
        (id, item)
    }).collect();

    let plans = plan_sources();
    let mut atlas: Vec<MapInfo> = maps_raw.values().filter(|m| base_map(&m.normalized_name, &slugs) == m.normalized_name).map(|m| {
        let mut exits: Vec<Exit> = Vec::new();
        for e in &m.extracts {
            let name = mt.get(e["name"].as_str().unwrap_or_default());
            let (pmc, scav) = (e["faction"] != "scav", e["faction"] == "scav" || e["faction"] == "shared");
            let Some((x, z)) = point(&e["position"]) else { continue };
            if let Some(old) = exits.iter_mut().find(|e| e.name == name) {
                if pmc && !old.pmc {
                    (old.x, old.z) = (x, z);
                }
                (old.pmc, old.scav) = (old.pmc || pmc, old.scav || scav);
            } else {
                let item = e["transferItem"]["item"].as_str().map(str::to_owned);
                exits.push(Exit { name, x, z, pmc, scav, needs: Vec::new(), item, fee: num(&e["transferItem"], "count") });
            }
        }
        let source = plans.iter().find(|p| p.slug == m.normalized_name);
        let mut places = places(m, &mt, &mobs, &map_name);
        places.extend(source.iter().flat_map(|p| p.names.iter().cloned()));
        let plan = source.and_then(build_plan);
        let mut ids: Vec<String> = maps_raw.values().filter(|x| base_map(&x.normalized_name, &slugs) == m.normalized_name)
            .filter_map(|x| x.name_id.clone()).collect();
        ids.sort();
        MapInfo {
            name: mt.get(&m.name).en,
            ids,
            minutes: m.raid_duration.unwrap_or(0.0) as u32,
            players: m.players.clone().unwrap_or_default(),
            exits,
            places,
            plan,
        }
    }).collect();
    atlas.sort_by(|a, b| a.name.cmp(&b.name));

    let mut maps: Vec<String> = map_name.into_values().collect();
    maps.sort();
    maps.dedup();
    let here: HashSet<&str> = tasks.iter().map(|t| t.wiki_title.as_str()).collect();
    let absent = read::<Value>(NORMAL_TASKS).ok().and_then(|v| v["tasks"].as_object().map(|all| {
        all.values().map(|t| title_from_link(t["wikiLink"].as_str().unwrap_or_default()))
            .filter(|t| !t.is_empty() && !here.contains(t.as_str())).collect()
    })).unwrap_or_default();
    let mut recipes = recipes("crafts", "productItem", &|r| Make::Craft {
        station: s(r, "station"), level: num(r, "level") as u8, seconds: r["duration"].as_f64().unwrap_or(0.0) as u64,
    });
    recipes.extend(self::recipes("barters", "offeredItem", &|r| Make::Barter { trader: s(r, "trader"), ll: num(r, "minTraderLevel").max(1) as u8 }));
    let catalog = Catalog {
        version: CATALOG_VERSION, updated_at: now(), traders, maps, atlas, tasks, stations, recipes, rates, flea_currency, ..Default::default()
    };
    Ok(Built { catalog, all_items, absent })
}

/// Fabricaciones o trueques. Si faltan, la app funciona igual sin ellos.
fn recipes(feed: &str, product: &str, make: &dyn Fn(&Value) -> Make) -> Vec<Recipe> {
    let all: Vec<Value> = match read::<Value>(feed) {
        Ok(Value::Array(v)) => v,
        Ok(Value::Object(m)) => m.into_iter().map(|(_, v)| v).collect(),
        _ => Vec::new(),
    };
    let count = |v: &Value| v["count"].as_f64().unwrap_or(1.0).round().max(1.0) as u32;
    all.iter().map(|r| Recipe {
        make: make(r),
        task: r["taskUnlock"].as_str().map(str::to_owned),
        item: s(&r[product], "item"),
        count: count(&r[product]),
        needs: arr(r, "requiredItems").iter()
            .map(|n| Part { item: s(n, "item"), count: count(n), tool: n["attributes"]["tool"].as_bool().unwrap_or(false) }).collect(),
    }).filter(|r| !r.item.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wiki_titles_are_decoded() {
        let t = |x: &str| title_from_link(&format!("https://escapefromtarkov.fandom.com/wiki/{x}"));
        assert_eq!(t("Decisions%2C_Decisions"), "Decisions, Decisions");
        assert_eq!(t("What%E2%80%99s_on_the_Flash_Drive%3F"), "What’s on the Flash Drive?");
        assert_eq!(t("100%"), "100%");
    }

    #[test]
    fn tiles_cover_the_plan() {
        // Datos reales de The Lab: el portón del hangar queda en el pasillo de la derecha.
        let p = PlanSource {
            slug: "the-lab".into(), rotation: 270.0, bounds: [(-80.0, -477.0), (-287.0, -193.0)], floors: vec![("Sótano".into(), "u/tec".into())], names: vec![],
            art: Art::Tiles { url: "u/1".into(), scale: [0.575, 281.2, 0.575, 193.7], side: 175.0 },
        };
        let plan = build_plan(&p).unwrap();
        assert_eq!((plan.key.as_str(), plan.image(1).as_str()), ("losas:0,1,8,7:u/1", "losas:0,1,8,7:u/tec"));
        let (u, v) = plan.place(-170.0, -219.0);
        assert!((u - 0.887).abs() < 0.005 && (v - 0.564).abs() < 0.005, "{u} {v}");
    }

    #[test]
    fn map_variants_collapse() {
        let all = HashSet::from(["factory", "night-factory", "ground-zero", "ground-zero-21", "the-lab", "the-labyrinth"]);
        assert_eq!(base_map("night-factory", &all), "factory");
        assert_eq!(base_map("ground-zero-21", &all), "ground-zero");
        assert_eq!(base_map("the-labyrinth", &all), "the-labyrinth");
    }
}
