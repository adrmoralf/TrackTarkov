//! Wiki oficial (Fandom): páginas de misiones, misiones de temporada y guías.
use crate::{model::*, tarkovdev::Res};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::LazyLock;

const API: &str = "https://escapefromtarkov.fandom.com/api.php";
pub const ID_PREFIX: &str = "wiki:";

macro_rules! re {
    ($e:expr) => {{
        static R: LazyLock<Regex> = LazyLock::new(|| Regex::new($e).expect("regex"));
        &*R
    }};
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Page {
    pub rev: u64,
    pub text: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Wiki {
    pub pages: HashMap<String, Page>,
    /// Redirecciones: título enlazado -> título real.
    pub alias: HashMap<String, String>,
    /// Misiones vigentes según la página "Quests".
    #[serde(default)]
    pub listed: Vec<String>,
    /// Títulos de las misiones exclusivas de la temporada actual.
    #[serde(default)]
    pub seasonal: Vec<String>,
    #[serde(default)]
    pub season: Option<Season>,
    /// Lo que hay que hacer para tratar con cada comerciante.
    #[serde(default)]
    pub access: Vec<Access>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Access {
    pub trader: String,
    /// Misión o capítulo de la historia.
    pub title: String,
    pub story: bool,
    /// Basta con aceptar la misión.
    pub accept: bool,
}

fn query(agent: &ureq::Agent, params: &[(String, String)]) -> Res<Value> {
    let base = [("action", "query"), ("format", "json"), ("formatversion", "2")];
    let form = base.into_iter().chain(params.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let mut res = agent.post(API).send_form(form).map_err(|e| format!("La wiki no responde: {e}"))?;
    if res.status() != 200 {
        return Err(format!("La wiki devolvió el error {}", res.status().as_u16()));
    }
    let v: Value = res.body_mut().with_config().limit(50 << 20).read_json()
        .map_err(|e| format!("Respuesta no válida de la wiki: {e}"))?;
    match v["error"]["info"].as_str() {
        Some(e) => Err(format!("La wiki rechazó la consulta: {e}")),
        None => Ok(v),
    }
}

/// Repite la consulta mientras la API indique que quedan resultados.
fn query_all(agent: &ureq::Agent, params: &[(&str, &str)], mut each: impl FnMut(&Value)) -> Res<()> {
    let base: Vec<(String, String)> = params.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let mut all = base.clone();
    for _ in 0..50 {
        let v = query(agent, &all)?;
        each(&v["query"]);
        let Some(c) = v["continue"].as_object() else { return Ok(()) };
        all = base.clone();
        all.extend(c.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned()))));
    }
    Err("La wiki devolvió demasiadas páginas de resultados".into())
}

pub fn image_url(agent: &ureq::Agent, file: &str) -> Res<String> {
    let title = format!("File:{file}");
    let mut url = None;
    query_all(agent, &[("prop", "imageinfo"), ("iiprop", "url"), ("iiurlwidth", "900"), ("titles", &title)], |q| {
        let i = &q["pages"][0]["imageinfo"][0];
        url = i["thumburl"].as_str().or(i["url"].as_str()).map(str::to_owned).or(url.take());
    })?;
    url.ok_or_else(|| format!("La wiki no tiene la imagen {file}"))
}

impl Wiki {
    pub fn page(&self, title: &str) -> Option<&Page> {
        self.pages.get(self.real(title))
    }
    pub fn real<'a>(&'a self, title: &'a str) -> &'a str {
        self.alias.get(title).map_or(title, String::as_str)
    }
    pub fn ll(&self, title: &str) -> Option<u8> {
        infobox(&self.page(title)?.text, "LL requirement")?.parse().ok()
    }

    /// Descarga solo las páginas nuevas o editadas. Devuelve los títulos editados.
    pub fn refresh(&mut self, agent: &ureq::Agent, titles: &[String], status: &dyn Fn(String)) -> Res<Vec<String>> {
        let mut stale = Vec::new();
        for (i, chunk) in titles.chunks(50).enumerate() {
            status(format!("Comprobando la wiki ({}/{})", (i * 50 + chunk.len()), titles.len()));
            query_all(agent, &[("prop", "revisions"), ("rvprop", "ids"), ("redirects", "1"), ("titles", &chunk.join("|"))], |q| {
                self.learn_aliases(q);
                for p in q["pages"].as_array().into_iter().flatten() {
                    let (Some(t), Some(rev)) = (p["title"].as_str(), p["revisions"][0]["revid"].as_u64()) else { continue };
                    if self.pages.get(t).is_none_or(|old| old.rev != rev) && !stale.iter().any(|s| s == t) {
                        stale.push(t.to_owned());
                    }
                }
            })?;
        }
        let mut edited = Vec::new();
        for (i, chunk) in stale.chunks(50).enumerate() {
            status(format!("Descargando guías ({}/{})", (i * 50 + chunk.len()), stale.len()));
            for (title, page) in self.fetch(agent, chunk)? {
                if self.pages.insert(title.clone(), page).is_some() {
                    edited.push(title);
                }
            }
        }
        Ok(edited)
    }

    fn learn_aliases(&mut self, q: &Value) {
        for key in ["normalized", "redirects"] {
            for r in q[key].as_array().into_iter().flatten() {
                if let (Some(a), Some(b)) = (r["from"].as_str(), r["to"].as_str()) {
                    self.alias.insert(a.to_owned(), b.to_owned());
                }
            }
        }
    }

    fn fetch(&mut self, agent: &ureq::Agent, titles: &[String]) -> Res<Vec<(String, Page)>> {
        let mut out = Vec::new();
        if titles.is_empty() {
            return Ok(out);
        }
        query_all(agent, &[("prop", "revisions"), ("rvprop", "ids|content"), ("rvslots", "main"), ("redirects", "1"), ("titles", &titles.join("|"))], |q| {
            self.learn_aliases(q);
            for p in q["pages"].as_array().into_iter().flatten() {
                let r = &p["revisions"][0];
                if let (Some(t), Some(rev), Some(text)) =
                    (p["title"].as_str(), r["revid"].as_u64(), r["slots"]["main"]["content"].as_str())
                {
                    out.push((t.to_owned(), Page { rev, text: text.to_owned() }));
                }
            }
        })?;
        Ok(out)
    }

    /// Busca la temporada actual y sus misiones exclusivas.
    ///
    /// La lista de la página de temporada suele ir por detrás, así que también se
    /// miran las páginas que la enlazan y las cadenas "Leads to".
    pub fn refresh_season(&mut self, agent: &ureq::Agent) -> Res<Vec<String>> {
        let index = self.fetch(agent, &["Seasons".to_owned()])?;
        let title = index.first().and_then(|(_, p)| {
            links(&p.text).into_iter()
                .filter_map(|l| Some((season_number(&l)?, l))).max_by_key(|(n, _)| *n).map(|(_, l)| l)
        }).ok_or("No encuentro la temporada actual en la wiki")?;
        let page = self.fetch(agent, std::slice::from_ref(&title))?.pop().ok_or("Falta la página de la temporada")?.1;

        let mut queue: VecDeque<String> = section(&page.text, "Seasonal Quests").map(links).unwrap_or_default().into();
        query_all(agent, &[("list", "backlinks"), ("bltitle", &title), ("blnamespace", "0"), ("blfilterredir", "nonredirects"), ("bllimit", "500")], |q| {
            queue.extend(q["backlinks"].as_array().into_iter().flatten().filter_map(|b| b["title"].as_str().map(str::to_owned)));
        })?;

        let (mut seen, mut found, mut edited) = (HashSet::new(), Vec::new(), Vec::new());
        while !queue.is_empty() && seen.len() < 400 {
            let batch: Vec<String> = queue.drain(..).filter(|t| seen.insert(t.clone())).take(50).collect();
            for (t, p) in self.fetch(agent, &batch)? {
                if !is_seasonal_quest(&p.text, &title) || found.contains(&t) {
                    continue;
                }
                queue.extend(infobox(&p.text, "leads to").map(|l| links(&l)).unwrap_or_default());
                if self.pages.insert(t.clone(), p.clone()).is_some_and(|old| old.rev != p.rev) {
                    edited.push(t.clone());
                }
                found.push(t);
            }
        }
        // La wiki tiene páginas repetidas con comillas sueltas en el título.
        let all = found.clone();
        found.retain(|t| {
            let clean = t.trim_matches('"');
            clean == t || !all.iter().any(|x| x == clean)
        });
        found.sort();
        self.seasonal = found;
        self.season = Some(parse_season(&title, &page.text));
        Ok(edited)
    }

    /// Lee la lista de misiones vigentes de la página "Quests".
    pub fn refresh_list(&mut self, agent: &ureq::Agent) -> Res<()> {
        let page = self.fetch(agent, &["Quests".to_owned()])?.pop().ok_or("Falta la lista de misiones de la wiki")?.1;
        let list = parse_list(&page.text);
        if list.len() < MIN_LISTED {
            return Err("No entiendo la lista de misiones de la wiki".into());
        }
        self.listed = list;
        let access = parse_access(&page.text);
        if !access.is_empty() {
            self.access = access;
        }
        Ok(())
    }

    /// La wiki decide qué misiones están vigentes: retira las históricas y añade
    /// las que tarkov.dev no tiene, incluidas las de temporada. La lista de la wiki también
    /// trae las del modo normal que no están en temporada (`absent`): esas no se añaden.
    pub fn merge(&self, cat: &mut Catalog, items: &HashMap<String, Item>, absent: &HashSet<String>) {
        let absent: HashSet<&str> = absent.iter().map(|t| self.real(t)).collect();
        let ids: HashMap<String, String> = items.iter().map(|(id, i)| (fold(&i.name.en), id.clone())).collect();
        for m in &mut cat.atlas {
            if let Some(p) = self.page(&m.name) {
                crate::exits::check(m, &p.text, &ids);
            }
        }
        cat.season = self.season.clone();
        let listed: HashSet<&str> = self.listed.iter().map(|t| self.real(t)).collect();
        if listed.len() >= MIN_LISTED {
            cat.tasks.retain(|t| {
                let title = self.real(&t.wiki_title);
                listed.contains(title) || !self.pages.get(title).is_some_and(|p| p.text.contains("{{Historical content"))
            });
        }
        let mut known: HashMap<String, String> =
            cat.tasks.iter().map(|t| (self.real(&t.wiki_title).to_owned(), t.id.clone())).collect();
        let mut extra: Vec<&str> = Vec::new();
        for title in listed.iter().copied().chain(self.seasonal.iter().map(String::as_str)) {
            let out = absent.contains(title) && !self.seasonal.iter().any(|s| s == title);
            if known.contains_key(title) || extra.contains(&title) || !self.pages.contains_key(title) || out {
                continue;
            }
            // "Immunity (quest)" es la misión que tarkov.dev enlaza como "Immunity".
            let twin = title.strip_suffix(" (quest)").and_then(|t| known.get(t)).cloned();
            if let Some(t) = twin.and_then(|id| cat.tasks.iter_mut().find(|t| t.id == id)) {
                t.wiki_title = title.to_owned();
                known.insert(title.to_owned(), t.id.clone());
            } else {
                extra.push(title);
            }
        }
        extra.sort_unstable();
        let resolve = |l: &str| {
            let l = self.real(l);
            known.get(l).cloned().or_else(|| extra.contains(&l).then(|| format!("{ID_PREFIX}{l}")))
        };
        for a in &self.access {
            let Some(t) = cat.traders.iter_mut().find(|t| t.name == a.trader) else { continue };
            if a.story {
                t.story = Some(a.title.clone());
            } else if let Some(task) = resolve(&a.title) {
                let status = if a.accept { "active" } else { "complete" };
                t.opened_by = Some(Prereq { task, status: vec![status.into()], faction: None });
            }
        }
        let traders = cat.traders.clone();
        let mut pages: HashMap<String, u32> = HashMap::new();
        for t in &cat.tasks {
            *pages.entry(self.real(&t.wiki_title).to_owned()).or_default() += 1;
        }
        let ids: HashSet<String> = cat.tasks.iter().map(|t| t.id.clone()).collect();
        for t in &mut cat.tasks {
            t.seasonal = self.seasonal.iter().any(|s| s == self.real(&t.wiki_title));
            t.prereqs.retain(|r| ids.contains(&r.task));
            if let Some(p) = self.page(&t.wiki_title) {
                let resolve = |l: &str| resolve(l).filter(|_| pages.get(self.real(l)).is_none_or(|n| *n == 1));
                // Varias misiones con la misma página: no se sabe a cuál se refiere.
                let own = pages.get(self.real(&t.wiki_title)) == Some(&1);
                Requirements::parse(&t.wiki_title, &p.text, &traders, &resolve).apply(t, own);
            }
        }
        let by_name: HashMap<String, &String> = items.iter().map(|(id, i)| (fold(&i.name.en), id)).collect();
        let new: Vec<Task> = extra.iter().map(|title| {
            let text = &self.pages[*title].text;
            let mut t = parse_quest(title, text, cat, &by_name);
            t.seasonal = self.seasonal.iter().any(|s| s == title);
            Requirements::parse(title, text, &traders, &resolve).apply(&mut t, true);
            t
        }).collect();
        cat.tasks.extend(new);
        // Sin otra previa, lo que falta es poder hablar con el comerciante.
        for t in cat.tasks.iter_mut().filter(|t| t.prereqs.is_empty()) {
            let by = traders.iter().find(|x| x.id == t.trader).and_then(|x| x.opened_by.clone());
            t.prereqs.extend(by.filter(|r| r.task != t.id));
        }
    }
}

/// Por debajo de esto se da por hecho que la página ha cambiado de formato.
const MIN_LISTED: usize = 200;

fn parse_list(text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    section(text, "List of Quests").unwrap_or_default().lines()
        .filter_map(|l| re!(r#"^\|\s*(?:rowspan="?\d+"?\s*\|\s*)?\[\[([^\]|#]+)"#).captures(l))
        .map(|c| c[1].replace('_', " ").trim().to_owned())
        .filter(|t| !t.contains(':') || !t.starts_with("File"))
        .filter(|t| seen.insert(t.clone())).collect()
}

/// "To get access to [[Jaeger]] you need to complete the quest [[Introduction]]".
fn parse_access(text: &str) -> Vec<Access> {
    re!(r"get access to (?:the )?\[\[([^\]|#]+)[^\]]*\]\][^\[\n]*?(story chapter|complete the quest|accept the quest) \[\[([^\]|#]+)")
        .captures_iter(text)
        .map(|c| Access {
            trader: c[1].trim().to_owned(), title: c[3].trim().to_owned(),
            story: &c[2] == "story chapter", accept: c[2].starts_with("accept"),
        }).collect()
}

/// Requisitos de una misión según su ficha y su sección "Requirements".
#[derive(Default, Debug)]
struct Requirements {
    prereqs: Vec<Prereq>,
    any: bool,
    levels: Vec<(String, u8)>,
    notes: Vec<String>,
    player_level: u32,
    pool: Option<u32>,
    pool_side: Option<(u32, u32)>,
}

impl Requirements {
    fn parse(title: &str, text: &str, traders: &[Trader], resolve: &dyn Fn(&str) -> Option<String>) -> Self {
        let mut out = Self::default();
        let previous = infobox(text, "previous").unwrap_or_default();
        out.any = re!(r"(?i)(?:^|>|\s)or(?:<|\s|$)").is_match(&previous);
        for part in re!(r"(?i)<br\s*/?>").split(&previous) {
            out.tasks(part, title, resolve);
        }
        // "40", o "PvP: 30<br/>PvE: 20".
        out.player_level = infobox(text, "PMC level").and_then(|l| re!(r"\d+").find(&l)?.as_str().parse().ok()).unwrap_or(0);
        if let Some(q) = infobox(text, "LL quests") {
            let side = |f: &str| q.split(f).nth(1).and_then(|r| re!(r"^:\s*(\d+)").captures(r)?[1].parse().ok());
            out.pool_side = side("BEAR").zip(side("USEC"));
            out.pool = q.trim().parse().ok().filter(|n| *n > 0);
        }
        for line in section(text, "Requirements").unwrap_or_default().lines().filter(|l| l.starts_with('*')) {
            let line = line.trim_start_matches('*').trim();
            if let Some(c) = re!(r"(?i)loyalty level (\d) with").captures(line) {
                let n = c[1].parse().unwrap_or(1);
                out.levels.extend(links(line).iter()
                    .filter_map(|l| traders.iter().find(|t| t.name == *l)).map(|t| (t.id.clone(), n)));
            } else if !out.tasks(line, title, resolve) && !line.ends_with(':')
                && !line.contains("Seasonal mode") && !line.contains("only obtainable by") {
                out.notes.push(plain(line).trim_end_matches('.').to_owned());
            }
        }
        out
    }

    fn tasks(&mut self, text: &str, own: &str, resolve: &dyn Fn(&str) -> Option<String>) -> bool {
        let shown = plain(text);
        let status = if re!(r"(?i)\baccept").is_match(&shown) { "active" }
            else if re!(r"(?i)\bfail").is_match(&shown) { "failed" }
            else { "complete" };
        let faction = ["BEAR", "USEC"].into_iter().find(|f| shown.starts_with(&format!("{f}:"))).map(str::to_owned);
        let mut hit = false;
        for task in links(text).iter().filter(|l| *l != own).filter_map(|l| resolve(l)) {
            hit = true;
            if !self.prereqs.iter().any(|r| r.task == task) {
                self.prereqs.push(Prereq { task, status: vec![status.into()], faction: faction.clone() });
            }
        }
        hit
    }

    /// Completa lo que diga tarkov.dev. `own`: la página describe solo esta misión.
    fn apply(self, t: &mut Task, own: bool) {
        t.player_level = t.player_level.max(self.player_level);
        if t.pool.is_none() && t.pool_side.is_none() {
            (t.pool, t.pool_side) = (self.pool, self.pool_side);
        }
        // Con cupo, un "esta o esta" de la wiki son solo las misiones que lo van llenando.
        let filler = self.any && t.pool.is_some();
        let prereqs: Vec<Prereq> = self.prereqs.into_iter().filter(|r| r.task != t.id).collect();
        let news = prereqs.iter().any(|r| !t.prereqs.iter().any(|x| x.task == r.task));
        if own && news && !filler {
            t.prereqs = prereqs;
            t.any_prereq = self.any;
        }
        for (who, n) in self.levels {
            if who == t.trader {
                t.ll = t.ll.max(n);
            } else if !t.trader_levels.iter().any(|x| x.0 == who) {
                t.trader_levels.push((who, n));
            }
        }
        t.notes = self.notes;
    }
}

fn season_number(s: &str) -> Option<u32> {
    re!(r"^Season (\d+)").captures(s)?[1].parse().ok()
}

fn is_seasonal_quest(text: &str, season: &str) -> bool {
    text.contains("{{Infobox quest")
        && section(text, "Requirements").is_some_and(|r| r.contains(&format!("[[{season}")) && r.contains("mode"))
}

fn parse_season(title: &str, text: &str) -> Season {
    let mut dates = re!(r"(January|February|March|April|May|June|July|August|September|October|November|December) (\d{1,2}), (\d{4})")
        .captures_iter(text.split("\n==").next().unwrap_or_default())
        .map(|c| {
            const M: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
            let m = M.iter().position(|m| *m == &c[1]).unwrap_or(0) as i64 + 1;
            days_from_civil(c[3].parse().unwrap_or(1970), m, c[2].parse().unwrap_or(1))
        });
    Season {
        number: season_number(title).unwrap_or(0),
        name: title.split_once(':').map_or(title, |x| x.1).trim().to_owned(),
        start: dates.next(),
        end: dates.next(),
    }
}

/// Destinos de los enlaces `[[destino#sección|texto]]`, sin archivos ni categorías.
fn links(text: &str) -> Vec<String> {
    re!(r"\[\[([^\]|#]+)[^\]]*\]\]").captures_iter(text)
        .map(|c| c[1].replace('_', " ").trim().to_owned())
        .filter(|l| !l.is_empty() && !re!(r"(?i)^(file|image|category|[a-z]{2}(-[a-z]+)?):").is_match(l))
        .collect()
}

fn infobox(text: &str, key: &str) -> Option<String> {
    let mut out: Option<String> = None;
    for line in text.lines() {
        if let Some(rest) = line.trim_start().strip_prefix('|') {
            if out.is_some() {
                break;
            }
            if let Some((k, v)) = rest.split_once('=') && k.trim() == key {
                out = Some(v.trim().to_owned());
            }
        } else if line.starts_with("}}") {
            break;
        } else if let Some(o) = &mut out {
            o.push(' ');
            o.push_str(line.trim());
        }
    }
    out.filter(|s| !s.is_empty())
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let l = line.trim();
    let n = l.bytes().take_while(|b| *b == b'=').count();
    let ok = n >= 2 && l.len() > 2 * n && l.ends_with(&"=".repeat(n));
    ok.then(|| (n, l[n..l.len() - n].trim()))
}

pub fn section<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    sections(text).into_iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, b)| b)
}

/// Secciones de nivel 2 con su contenido.
fn sections(text: &str) -> Vec<(&str, &str)> {
    let (mut out, mut open, mut pos) = (Vec::new(), None::<(&str, usize)>, 0);
    for line in text.split_inclusive('\n') {
        if let Some((2, name)) = heading(line) {
            if let Some((n, start)) = open.take() {
                out.push((n, &text[start..pos]));
            }
            open = Some((name, pos + line.len()));
        }
        pos += line.len();
    }
    if let Some((n, start)) = open {
        out.push((n, &text[start..]));
    }
    out
}

/// Quita el marcado wiki y deja texto normal.
pub fn plain(s: &str) -> String {
    let s = re!(r"(?s)<!--.*?-->|<ref[^>]*>.*?</ref>").replace_all(s, "");
    let s = re!(r"(?i)\[\[(file|image|category|[a-z]{2}(?:-[a-z]{2})?):[^\[\]]*(\[\[[^\]]*\]\][^\[\]]*)*\]\]").replace_all(&s, "");
    let s = re!(r"\[\[[^\]|]*\|([^\]]*)\]\]").replace_all(&s, "$1");
    let s = re!(r"\[\[([^\]]*)\]\]").replace_all(&s, "$1");
    let s = re!(r"\[https?://\S+ ([^\]]*)\]").replace_all(&s, "$1");
    let s = re!(r"(?is)\{\{quote\|(.*?)\}\}").replace_all(&s, "$1");
    let s = re!(r"(?s)\{\{.*?\}\}").replace_all(&s, "");
    let s = re!(r"(?i)<br\s*/?>").replace_all(&s, "\n");
    let s = re!(r"<[^>]*>").replace_all(&s, "");
    let s = s.replace("'''", "").replace("''", "").replace("&nbsp;", " ").replace("&amp;", "&");
    let s = s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace('\u{a0}', " ");
    let lines: Vec<_> = s.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect();
    lines.join("\n")
}

fn parse_quest(
    title: &str, text: &str, cat: &Catalog, items: &HashMap<String, &String>,
) -> Task {
    let known_maps = |t: &str| -> Vec<String> {
        let mut v: Vec<String> = links(t).into_iter().filter(|l| cat.maps.contains(l)).collect();
        v.dedup();
        v
    };
    let mut maps = infobox(text, "location").map(|l| known_maps(&l)).unwrap_or_default();
    let mut objectives: Vec<Objective> = Vec::new();
    let mut found_in_raid: Vec<String> = Vec::new();
    for line in section(text, "Objectives").unwrap_or_default().lines() {
        let Some(body) = line.trim().strip_prefix('*') else { continue };
        let body = body.trim_start_matches('*');
        let desc = plain(body);
        if desc.is_empty() {
            continue;
        }
        let verb = |v: &[&str]| v.iter().any(|x| desc.starts_with(x));
        let kind = if verb(&["Hand over"]) { "giveItem" }
            else if verb(&["Stash", "Place", "Plant "]) && !verb(&["Plant or "]) { "plantItem" }
            else if verb(&["Eliminate"]) { "shoot" }
            else { "other" };
        let wanted = if kind == "giveItem" || kind == "plantItem" {
            links(body).iter().filter_map(|l| items.get(&fold(l)).map(|i| i.to_string())).collect()
        } else {
            Vec::new()
        };
        let count = re!(r"^(?:Eliminate|Hand over|Find|Stash|Place|Plant|Locate and [Nn]eutralize)(?: the| any)? (\d[\d,]*)\b")
            .captures(&desc).and_then(|c| c[1].replace(',', "").parse().ok()).unwrap_or(1);
        // "Find X in raid" y, en otra línea, "Hand over the item".
        let mut fir = desc.contains("in raid");
        if fir {
            found_in_raid.extend(links(body));
        } else if kind == "giveItem" {
            fir = links(body).iter().any(|l| found_in_raid.contains(l));
        }
        let mut id = format!("{ID_PREFIX}{title}#{desc}");
        let twins = objectives.iter().filter(|o| o.text.en == desc).count();
        if twins > 0 {
            id.push_str(&format!("#{}", twins + 1));
        }
        let here = known_maps(body);
        maps.extend(here.iter().filter(|m| !maps.contains(m)).cloned().collect::<Vec<_>>());
        objectives.push(Objective {
            id,
            optional: desc.to_lowercase().contains("(optional)"),
            fir,
            text: Text::same(desc),
            kind: kind.into(),
            count,
            maps: here,
            items: wanted,
            ..Default::default()
        });
    }
    let giver = infobox(text, "given by").map(|g| plain(&g)).unwrap_or_default();
    let rewards: Vec<String> = section(text, "Rewards").unwrap_or_default().lines()
        .filter(|l| l.starts_with('*')).map(|l| plain(l.trim_start_matches('*'))).filter(|l| !l.is_empty()).collect();
    // "2× Salewa first aid kit", "x2 Salewa first aid kit".
    let mut gift: BTreeMap<String, u32> = BTreeMap::new();
    for l in &rewards {
        let Some(c) = re!(r"^(?:(\d[\d,]*)\s*[x×]|[x×]\s*(\d[\d,]*))\s+(.+)$").captures(l) else { continue };
        let n = c.get(1).or(c.get(2)).and_then(|n| n.as_str().replace(',', "").parse().ok()).unwrap_or(1);
        let id = items.get(&fold(&c[3])).map_or_else(|| format!("{UNREAD}{}", &c[3]), |i| i.to_string());
        if !is_money(&id) {
            *gift.entry(id).or_default() += n;
        }
    }
    Task {
        id: format!("{ID_PREFIX}{title}"),
        name: Text::same(title),
        trader: cat.traders.iter().find(|t| t.name == giver).map(|t| t.id.clone()).unwrap_or_default(),
        wiki_title: title.to_owned(),
        maps,
        ll: infobox(text, "LL requirement").and_then(|l| l.parse().ok()).unwrap_or(1),
        prestige: title.contains("(Prestige"),
        objectives,
        rewards: Rewards { text: rewards, ..Default::default() },
        gift: gift.into_iter().collect(),
        ..Default::default()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading(String),
    Text(String),
    Bullet(usize, String),
    Image { file: String, caption: String },
    /// Fila de tabla, ya unida con separadores.
    Row { text: String, header: bool },
}

/// Convierte la página en bloques, sin lo que la app ya muestra por su cuenta.
pub fn guide(text: &str) -> Vec<Block> {
    let skip = ["dialogue", "failure dialogue", "objectives", "rewards", "see also", "trivia"];
    let mut out = Vec::new();
    for (name, body) in sections(text) {
        if skip.contains(&name.to_lowercase().as_str()) {
            continue;
        }
        let blocks = parse_blocks(body);
        if !blocks.is_empty() {
            out.push(Block::Heading(plain(name)));
            out.extend(blocks);
        }
    }
    out
}

fn images(line: &str, out: &mut Vec<Block>) {
    for c in re!(r"(?i)\[\[(?:file|image):([^\]|]+)((?:\|[^\[\]]*(?:\[\[[^\]]*\]\][^\[\]]*)*)?)\]\]").captures_iter(line) {
        let option = re!(r"(?i)^(\d*x?\d+px|thumb|right|left|center|none|frame|frameless|upright.*|link=.*|alt=.*)?$");
        let caption = c[2].rsplit('|').next().unwrap_or_default().trim();
        let caption = if option.is_match(caption) { String::new() } else { plain(caption) };
        out.push(Block::Image { file: c[1].trim().to_owned(), caption });
    }
    for c in re!(r"(?i)\{\{filepath:([^}|]+)[^}]*\}\}").captures_iter(line) {
        out.push(Block::Image { file: c[1].trim().to_owned(), caption: String::new() });
    }
}

fn parse_blocks(body: &str) -> Vec<Block> {
    let body = re!(r"(?s)<!--.*?-->").replace_all(body, "");
    let (mut out, mut gallery, mut table) = (Vec::new(), false, 0_usize);
    let mut cells: Vec<String> = Vec::new();
    let mut header = false;
    fn flush(cells: &mut Vec<String>, header: &mut bool, out: &mut Vec<Block>) {
        let (mut parts, mut pics) = (Vec::new(), Vec::new());
        for c in cells.drain(..) {
            images(&c, &mut pics);
            let t = plain(&c).replace('\n', " ");
            if !t.is_empty() {
                parts.push(t);
            }
        }
        // Los iconos de objeto repiten lo que ya dice la fila.
        out.extend(pics.into_iter().filter(|p| matches!(p, Block::Image { file, .. } if !file.to_lowercase().contains("icon"))));
        if !parts.is_empty() {
            out.push(Block::Row { text: parts.join("  ·  "), header: *header });
        }
        *header = false;
    }
    fn cell(s: &str) -> String {
        // Descarta los atributos HTML: `colspan="2" | contenido`.
        match s.split_once('|') {
            Some((a, b)) if a.contains('=') && !a.contains("[[") && !a.contains("{{") => b.trim().to_owned(),
            _ => s.trim().to_owned(),
        }
    }
    for raw in body.lines() {
        let mut line = raw.trim();
        if gallery {
            if line.contains("</gallery") {
                gallery = false;
            } else if !line.is_empty() {
                let (f, cap) = line.split_once('|').unwrap_or((line, ""));
                let f = re!(r"(?i)^(file|image):").replace(f.trim(), "").into_owned();
                out.push(Block::Image { file: f, caption: plain(cap).replace('\n', " ") });
            }
            continue;
        }
        if let Some(i) = line.find("<gallery") {
            gallery = !line.contains("</gallery");
            line = &line[..i];
        }
        if line.starts_with("{|") {
            table += 1;
            continue;
        }
        if table > 0 {
            if line.starts_with("|}") {
                flush(&mut cells, &mut header, &mut out);
                table -= 1;
            } else if line.starts_with("|-") {
                flush(&mut cells, &mut header, &mut out);
            } else if let Some(t) = line.strip_prefix("|+") {
                out.push(Block::Text(plain(t)));
            } else if let Some(t) = line.strip_prefix('!') {
                header |= cells.is_empty();
                cells.extend(t.split("!!").map(cell));
            } else if let Some(t) = line.strip_prefix('|') {
                header = false;
                cells.extend(t.split("||").map(cell));
            } else if let Some(last) = cells.last_mut() {
                last.push('\n');
                last.push_str(line);
            }
            continue;
        }
        if let Some((_, h)) = heading(line) {
            out.push(Block::Heading(plain(h)));
            continue;
        }
        images(line, &mut out);
        let depth = line.bytes().take_while(|b| matches!(b, b'*' | b'#' | b':')).count();
        let text = plain(&line[depth..]);
        if text.is_empty() || text == "TBA" {
            continue;
        }
        out.push(if depth > 0 { Block::Bullet(depth, text) } else { Block::Text(text) });
    }
    flush(&mut cells, &mut header, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUEST: &str = "{{Infobox quest\n|given by        = [[Peacekeeper]]\n|location        = \n|previous        = [[Lay the Cable]]\n|leads to        = [[Decapitate the Hydra]], \n[[UNTAR Control: In and Out]]\n|related         = \n}}\n\
        ==Requirements==\n* Must be playing in the [[Season 2: UNTAR Control|Seasonal mode]].\n\n== Objectives ==\n\
        * Hand over 2 [[Salewa first aid kit|kits]] [[Found in raid|<font color=\"red\">in raid</font>]]\n* Eliminate any 10 targets on [[Woods]]\n* Stash an [[RB-PSP1 key]] or [[RB-PSP2 key]] on [[Reserve]]\n\n==Rewards==\n* +14,000 [[EXP]]\n";

    fn parsed() -> Task {
        let cat = Catalog {
            maps: vec!["Woods".into(), "Reserve".into()],
            traders: vec![Trader { id: "pk".into(), name: "Peacekeeper".into(), image: String::new(), max_level: 4, opened_by: None, story: None }],
            ..Default::default()
        };
        let ids: Vec<(String, String)> = ["Salewa first aid kit", "RB-PSP1 key", "RB-PSP2 key"].iter().map(|n| (fold(n), format!("id-{n}"))).collect();
        let items = ids.iter().map(|(n, i)| (n.clone(), i)).collect();
        let mut t = parse_quest("Rerouting...", QUEST, &cat, &items);
        Requirements::parse("Rerouting...", QUEST, &cat.traders, &|l| l.starts_with("Lay").then(|| format!("wiki:{l}"))).apply(&mut t, true);
        t
    }

    #[test]
    fn seasonal_quest_is_parsed() {
        let t = parsed();
        assert_eq!(t.trader, "pk");
        assert_eq!(t.prereqs[0].task, "wiki:Lay the Cable");
        assert_eq!(t.maps, ["Woods", "Reserve"]);
        assert_eq!(t.objectives.len(), 3);
        let o = &t.objectives[0];
        assert_eq!((o.count, o.fir, o.items.len(), o.consumes()), (2, true, 1, true));
        assert_eq!(o.text.en, "Hand over 2 kits in raid");
        assert_eq!((t.objectives[1].count, t.objectives[1].consumes()), (10, false));
        assert_eq!(t.objectives[2].items.len(), 2);
    }

    #[test]
    fn chained_quests_are_followed() {
        assert!(is_seasonal_quest(QUEST, "Season 2: UNTAR Control"));
        assert!(!is_seasonal_quest(QUEST, "Season 3: Otra"));
        assert_eq!(links(&infobox(QUEST, "leads to").unwrap()), ["Decapitate the Hydra", "UNTAR Control: In and Out"]);
        assert_eq!(infobox(QUEST, "location"), None);
    }

    #[test]
    fn repeated_objectives_are_told_apart() {
        let q = "==Objectives==\n* Find the item in raid: [[Saw]]\n* Hand over the [[Saw|item]]\n* Hand over the [[Axe|item]]\n";
        let ids = [(fold("Saw"), "saw".to_owned()), (fold("Axe"), "axe".to_owned())];
        let items = ids.iter().map(|(n, i)| (n.clone(), i)).collect();
        let o = parse_quest("T", q, &Catalog::default(), &items).objectives;
        assert_ne!(o[1].id, o[2].id);
        assert_eq!((o[1].fir, o[2].fir), (true, false));
    }

    #[test]
    fn rewards_identify_a_quest() {
        let q = "==Rewards==\n* +8,000 EXP\n* 150 [[Euros]]\n* 3× [[M4 mag]]\n* x2 [[Vest]]\n* 1,200× [[Raro]]\n";
        let ids = [(fold("M4 mag"), "mag".to_owned()), (fold("Vest"), "vest".to_owned()), (fold("Euros"), EUROS.to_owned())];
        let items = ids.iter().map(|(n, i)| (n.clone(), i)).collect();
        let g = parse_quest("T", q, &Catalog::default(), &items).gift;
        assert_eq!(g, [("?Raro".to_owned(), 1200), ("mag".to_owned(), 3), ("vest".to_owned(), 2)]);
    }

    #[test]
    fn planted_items_are_recognised() {
        let q = "==Objectives==\n* Plant a [[Signal Jammer|Signal jammer]] at the sawmill on [[Woods]]\n* Plant or deactivate the [[Signal Jammer|device]] 3 times\n";
        let ids = [(fold("Signal Jammer"), "jam".to_owned())];
        let items = ids.iter().map(|(n, i)| (n.clone(), i)).collect();
        let o = parse_quest("T", q, &Catalog::default(), &items).objectives;
        assert_eq!((o[0].kind.as_str(), o[0].consumes()), ("plantItem", true));
        assert!(!o[1].consumes());
    }

    #[test]
    fn requirements_are_understood() {
        let tr = |n: &str| Trader { id: n.to_lowercase(), name: n.into(), image: String::new(), max_level: 4, opened_by: None, story: None };
        let get = |prev: &str, req: &str| {
            let text = format!("{{{{Infobox quest\n|previous = {prev}\n}}}}\n==Requirements==\n{req}\n==Rewards==\n");
            Requirements::parse("Me", &text, &[tr("Skier"), tr("Jaeger")], &|l| l.starts_with('Q').then(|| l.to_owned()))
        };
        let r = get("[[Q1]]<br/>or<br/>[[Q2]] (+10-30min)", "");
        assert!(r.any && r.prereqs.len() == 2);
        let r = get("BEAR: Accept [[Q1]]<br/>USEC: [[Q2]]", "");
        assert_eq!((r.prereqs[0].status[0].as_str(), r.prereqs[0].faction.as_deref()), ("active", Some("BEAR")));
        assert_eq!((r.prereqs[1].status[0].as_str(), r.any), ("complete", false));
        let r = get("[[Me#Requirements|See requirements]]", "* Reach Loyalty Level 3 with [[Skier]] and [[Jaeger]].\n* Complete the quests:\n** [[Q9]]\n* Ask [[Skier]] nicely.");
        assert_eq!(r.levels, [("skier".to_owned(), 3), ("jaeger".to_owned(), 3)]);
        assert_eq!((r.prereqs.len(), r.notes), (1, vec!["Ask Skier nicely".to_owned()]));
    }

    #[test]
    fn wiki_fills_in_what_tarkov_dev_misses() {
        let need = |id: &str| Prereq { task: id.into(), status: vec!["complete".into()], faction: None };
        let apply = |prereqs: Vec<Prereq>, pool: Option<u32>, own: bool, infobox: &str| {
            let mut t = Task { id: "me".into(), prereqs, pool, player_level: 5, ..Default::default() };
            let text = format!("{{{{Infobox quest\n{infobox}\n}}}}\n");
            Requirements::parse("Me", &text, &[], &|l| l.starts_with('Q').then(|| l.to_owned())).apply(&mut t, own);
            t
        };
        let ids = |t: &Task| t.prereqs.iter().map(|r| r.task.clone()).collect::<Vec<_>>();
        // La wiki corrige la previa.
        assert_eq!(ids(&apply(vec![need("Q1")], None, true, "|previous = [[Q2]]")), ["Q2"]);
        // Salvo que la página sea de varias misiones, haya cupo o tarkov.dev pida más.
        assert_eq!(ids(&apply(vec![need("Q1")], None, false, "|previous = [[Q2]]")), ["Q1"]);
        assert!(ids(&apply(vec![], Some(2), true, "|previous = [[Q1]]<br/>or<br/>[[Q2]]")).is_empty());
        assert_eq!(ids(&apply(vec![need("Q1"), need("Q2")], None, true, "|previous = [[Q2]]")), ["Q1", "Q2"]);
        let t = apply(vec![], None, true, "|previous = BEAR: Accept [[Q1]]<br/>USEC: Accept [[Q2]]\n|LL quests = BEAR: 2<br/>USEC: 0\n|PMC level = 20");
        assert_eq!((t.prereqs.len(), t.player_level, t.quota("BEAR"), t.quota("USEC")), (2, 20, 2, 0));
        assert_eq!(apply(vec![], None, true, "|LL quests = 3").quota("BEAR"), 3);
    }

    #[test]
    fn trader_access_is_read() {
        let a = parse_access("'''Note:''' To get access to [[Prapor]] you need to progress through the story chapter [[Tour]].\n\
            '''Note:''' To get access to [[Jaeger]] you need to complete the quest [[Introduction]] from [[Mechanic]].\n\
            '''Note:''' To get access to the [[BTR Driver]] quests you need to accept the quest [[A Helping Hand]] from [[Mechanic]].");
        let got: Vec<_> = a.iter().map(|a| (a.trader.as_str(), a.title.as_str(), a.story, a.accept)).collect();
        assert_eq!(got, [("Prapor", "Tour", true, false), ("Jaeger", "Introduction", false, false), ("BTR Driver", "A Helping Hand", false, true)]);
    }

    #[test]
    fn quest_list_ignores_daily_tasks() {
        let t = "==List of Quests==\n|-\n| [[A]]\n|\n* Kill [[X]]\n|-\n|rowspan=\"2\"|[[B_c|b]]\n==Operational Tasks==\n====List of Quests====\n|[[Diaria]]\n";
        assert_eq!(parse_list(t), ["A", "B c"]);
    }

    #[test]
    fn season_dates() {
        let s = parse_season("Season 2: UNTAR Control", "'''x''' started on December 26, 2026 and will end on June 30, 2027.\n==A==\nMay 1, 2000");
        assert_eq!((s.number, s.name.as_str()), (2, "UNTAR Control"));
        assert_eq!(s.end.unwrap() - s.start.unwrap(), 186);
    }

    #[test]
    fn guide_blocks() {
        let g = guide("==Dialogue==\nno\n==Guide==\n{|class=\"wikitable\"\n! colspan=\"6\" |Items\n|-\n|[[File:A icon.png|link=A]]\n|[[A]]\n|1\n|}\nGo to [[Customs]].\n<li><gallery widths=\"300\">\nFile:Map.png|The [[Customs|map]]\n</gallery></li>\n====Spot====\n* Under '''a''' bed\n[[File:B.png|thumb|300px]]\n{{Navbox quests}}\n[[Category:Quests]]\n[[ru:Реагент]]");
        let img = |f: &str, c: &str| Block::Image { file: f.into(), caption: c.into() };
        assert_eq!(g, [
            Block::Heading("Guide".into()),
            Block::Row { text: "Items".into(), header: true },
            Block::Row { text: "A  ·  1".into(), header: false },
            Block::Text("Go to Customs.".into()),
            img("Map.png", "The map"),
            Block::Heading("Spot".into()),
            Block::Bullet(1, "Under a bed".into()),
            img("B.png", ""),
        ]);
    }
}
