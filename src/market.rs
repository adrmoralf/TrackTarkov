//! Cómo conseguir un objeto sin buscarlo en raid: comprarlo, cambiarlo o fabricarlo.
use crate::{model::*, progress::Progress};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way<'a> {
    Flea,
    Shop(&'a Shop),
    Make(&'a Recipe),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Offer<'a> {
    pub way: Way<'a>,
    /// Rublos por unidad, si se conoce el precio de todo lo que pide.
    pub each: Option<f64>,
    /// Lo que falta para poder hacerlo.
    pub lacks: Vec<String>,
}

impl Offer<'_> {
    /// Lo fabricado en el hideout cuenta como encontrado en raid; lo comprado, no.
    pub fn counts_as_found(&self) -> bool {
        matches!(self.way, Way::Make(Recipe { make: Make::Craft { .. }, .. }))
    }
}

fn roubles(cat: &Catalog, price: u32, currency: &str) -> Option<f64> {
    Some(f64::from(price) * if currency == "RUB" { 1.0 } else { *cat.rates.get(currency)? })
}

fn trader(cat: &Catalog, p: &Progress, id: &str, ll: u8) -> Option<String> {
    let open = p.has_trader(cat, id) && p.ll(id) >= ll;
    (!open).then(|| format!("{} NL{ll}", cat.trader_name(id)))
}
fn quest(cat: &Catalog, p: &Progress, task: &Option<String>) -> Option<String> {
    let id = task.as_ref().filter(|t| !p.done.contains(*t))?;
    Some(cat.index.get(id).map_or("una misión".into(), |i| cat.tasks[*i].name.en.clone()))
}

fn purchases<'a>(cat: &'a Catalog, p: &Progress, item: &str) -> Vec<Offer<'a>> {
    let Some(i) = cat.items.get(item) else { return Vec::new() };
    let mut out = Vec::new();
    if i.flea > 0 {
        let lacks = (p.level < i.flea_level).then(|| format!("nivel {}", i.flea_level)).into_iter().collect();
        out.push(Offer { way: Way::Flea, each: roubles(cat, i.flea, &cat.flea_currency), lacks });
    }
    out.extend(i.shops.iter().map(|s| Offer {
        way: Way::Shop(s),
        each: roubles(cat, s.price, &s.currency),
        lacks: trader(cat, p, &s.trader, s.ll).into_iter().chain(quest(cat, p, &s.task)).collect(),
    }));
    out
}

/// Rublos que cuesta comprar uno. Lo que ya se puede comprar va antes que lo que no.
pub fn price(cat: &Catalog, p: &Progress, item: &str) -> Option<f64> {
    match item {
        ROUBLES => return Some(1.0),
        DOLLARS => return cat.rates.get("USD").copied(),
        EUROS => return cat.rates.get("EUR").copied(),
        _ => {}
    }
    let list = purchases(cat, p, item);
    let best = |open: bool| list.iter().filter(|o| o.lacks.is_empty() == open).filter_map(|o| o.each).min_by(f64::total_cmp);
    best(true).or_else(|| best(false))
}

/// Todas las formas: primero las que ya se pueden usar, de más barata a más cara.
pub fn offers<'a>(cat: &'a Catalog, p: &Progress, item: &str) -> Vec<Offer<'a>> {
    let mut out = purchases(cat, p, item);
    for r in cat.recipes.iter().filter(|r| r.item == item) {
        let place = match &r.make {
            Make::Craft { station, level, .. } => cat.stations.iter().find(|s| s.id == *station && p.station(s) < *level).map(|s| format!("{} nivel {level}", s.name.en)),
            Make::Barter { trader: who, ll } => trader(cat, p, who, *ll),
        };
        let cost: Option<f64> = r.needs.iter().filter(|n| !n.tool).map(|n| Some(price(cat, p, &n.item)? * f64::from(n.count))).sum();
        out.push(Offer {
            way: Way::Make(r),
            each: cost.map(|c| c / f64::from(r.count.max(1))),
            lacks: place.into_iter().chain(quest(cat, p, &r.task)).collect(),
        });
    }
    out.sort_by(|a, b| rank(a).partial_cmp(&rank(b)).unwrap_or(std::cmp::Ordering::Equal));
    out
}

pub fn rank(o: &Offer) -> (bool, f64) {
    (!o.lacks.is_empty(), o.each.unwrap_or(f64::INFINITY))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(flea: u32, shops: Vec<Shop>) -> Item {
        Item { name: Text::same("x"), icon: String::new(), wiki: String::new(), flea, flea_level: 15, shops }
    }
    fn shop(price: u32, currency: &str, ll: u8, task: Option<&str>) -> Shop {
        Shop { trader: "t".into(), price, currency: currency.into(), ll, task: task.map(str::to_owned) }
    }

    #[test]
    fn the_cheapest_way_open_goes_first() {
        let craft = Recipe {
            make: Make::Craft { station: "s".into(), level: 2, seconds: 60 }, task: None, item: "a".into(), count: 2,
            needs: vec![Part { item: "b".into(), count: 3, tool: false }, Part { item: "sin precio".into(), count: 1, tool: true }],
        };
        let barter = Recipe { make: Make::Barter { trader: "t".into(), ll: 1 }, needs: vec![Part { item: "raro".into(), count: 1, tool: false }], count: 1, ..craft.clone() };
        let mut cat = Catalog {
            flea_currency: "EUR".into(), rates: [("EUR".to_owned(), 200.0)].into(), recipes: vec![craft, barter],
            items: [
                ("a".to_owned(), item(10, vec![shop(900, "RUB", 3, None), shop(1500, "RUB", 1, Some("q"))])),
                ("b".to_owned(), item(0, vec![shop(100, "RUB", 1, None)])),
            ].into(),
            stations: vec![Station {
                id: "s".into(), slug: "workbench".into(), name: Text::same("Workbench"), image: String::new(),
                levels: vec![],
            }],
            tasks: vec![Task { id: "q".into(), name: Text::same("Shortage"), ..Default::default() }],
            ..Default::default()
        };
        cat.reindex();
        let mut p = Progress { level: 20, ..Default::default() };
        let list = offers(&cat, &p, "a");
        // Mercado: 10 € son 2000 ₽. Lo demás aún no se puede.
        assert_eq!((list.len(), list[0].way, list[0].each), (5, Way::Flea, Some(2000.0)));
        assert_eq!(list[1].each, None, "un trueque sin precio conocido, pero posible");
        assert_eq!((list[2].each, list[2].lacks.as_slice()), (Some(150.0), &["Workbench nivel 2".to_owned()][..]));
        assert!(list[2].counts_as_found() && !list[1].counts_as_found() && !list[0].counts_as_found());
        assert_eq!((list[3].lacks[0].as_str(), list[4].lacks[0].as_str()), ("? NL3", "Shortage"));
        assert_eq!((price(&cat, &p, "a"), price(&cat, &p, EUROS), price(&cat, &p, "raro")), (Some(2000.0), Some(200.0), None));
        p.stations.insert("s".into(), 2);
        assert_eq!(offers(&cat, &p, "a")[0].each, Some(150.0));
        // Sin nivel para el mercado, el precio que cuenta es el más barato de los que no se pueden.
        p.level = 1;
        assert_eq!(price(&cat, &p, "a"), Some(900.0));
    }
}
