//! Registros que el juego deja en su carpeta `Logs`: misiones empezadas, terminadas o
//! fallidas, y el mapa al que se entra. Solo se leen; el juego no se toca.
use crate::model::days_from_civil;
use eframe::egui;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    time::Duration,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Started,
    Failed,
    Finished,
}

/// Lo que un comerciante dice de una misión del personaje de temporada.
#[derive(Clone, PartialEq, Debug)]
pub struct Event {
    pub kind: Kind,
    pub task: String,
    pub trader: String,
    /// Segundos desde 1970, según el servidor.
    pub when: i64,
    /// Objetos que ha dado al terminarla.
    pub gift: Vec<(String, u32)>,
}

pub enum Msg {
    Quests(Vec<Event>),
    /// Nombre interno del mapa que se está cargando.
    Map(String),
    /// No se encuentra la carpeta del juego.
    Missing,
}

/// Escucha en segundo plano; se para al soltarlo.
pub struct Ear {
    pub inbox: Receiver<Msg>,
    _stop: Sender<()>,
}

const EVERY: Duration = Duration::from_secs(3);
const LOOK_AGAIN: Duration = Duration::from_secs(60);

/// `since`: no se mira nada anterior.
pub fn listen(ctx: egui::Context, folder: String, since: i64) -> Ear {
    let (tx, inbox) = channel();
    let (stop, stopped) = channel::<()>();
    std::thread::spawn(move || {
        let send = |m| {
            let _ = tx.send(m);
            ctx.request_repaint();
        };
        // Al soltar `Ear` el canal se cierra y deja de agotarse el tiempo.
        let go_on = |wait| stopped.recv_timeout(wait) == Err(RecvTimeoutError::Timeout);
        let mut warned = false;
        let root = loop {
            if let Some(root) = find(&folder) {
                break root;
            }
            if !std::mem::replace(&mut warned, true) {
                send(Msg::Missing);
            }
            if !go_on(LOOK_AGAIN) {
                return;
            }
        };
        let mut reader = Reader::new(root, since);
        loop {
            let (events, map) = reader.read();
            if !events.is_empty() {
                send(Msg::Quests(events));
            }
            if let Some(m) = map {
                send(Msg::Map(m));
            }
            if !go_on(EVERY) {
                return;
            }
        }
    });
    Ear { inbox, _stop: stop }
}

/// Carpeta de los registros. `folder` es la del juego; vacía, se busca sola.
pub fn find(folder: &str) -> Option<PathBuf> {
    let inside = |base: &Path| ["Logs", "build/Logs"].iter().map(|s| base.join(s)).find(|p| p.is_dir());
    let folder = folder.trim().trim_matches('"');
    if !folder.is_empty() {
        let p = Path::new(folder);
        return if p.ends_with("Logs") && p.is_dir() { Some(p.to_owned()) } else { inside(p) };
    }
    installed().and_then(|p| inside(&p)).or_else(|| inside(Path::new("C:/Battlestate Games/Escape from Tarkov")))
}

/// Dónde dice Windows que está instalado el juego.
#[cfg(windows)]
fn installed() -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    const KEY: &str = r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\EscapeFromTarkov";
    let reg = PathBuf::from(std::env::var_os("SystemRoot")?).join(r"System32\reg.exe");
    let out = std::process::Command::new(reg).args(["query", KEY, "/v", "InstallLocation"]).creation_flags(NO_WINDOW).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let (_, path) = text.lines().find_map(|l| l.split_once("REG_SZ"))?;
    Some(PathBuf::from(path.trim()))
}
#[cfg(not(windows))]
fn installed() -> Option<PathBuf> {
    None
}

/// Un archivo que el juego sigue escribiendo: se lee solo lo nuevo.
#[derive(Default)]
struct Tail {
    at: u64,
    rest: Vec<u8>,
    /// Mensaje a medio leer: su hora y lo que se lleva de él.
    open: Option<(String, String)>,
}

impl Tail {
    /// Líneas completas añadidas desde la última vez.
    fn lines(&mut self, path: &Path) -> Vec<String> {
        let Ok(mut f) = File::open(path) else { return Vec::new() };
        let len = f.metadata().map_or(0, |m| m.len());
        if len < self.at {
            *self = Self::default();
        }
        if len == self.at || f.seek(SeekFrom::Start(self.at)).is_err() {
            return Vec::new();
        }
        self.at += f.take(64 << 20).read_to_end(&mut self.rest).unwrap_or(0) as u64;
        let Some(end) = self.rest.iter().rposition(|b| *b == b'\n') else { return Vec::new() };
        let full: Vec<u8> = self.rest.drain(..=end).collect();
        String::from_utf8_lossy(&full).lines().map(str::to_owned).collect()
    }
}

/// Una vez que se ha abierto el juego.
#[derive(Default)]
struct Session {
    files: BTreeMap<PathBuf, Tail>,
    /// Desde cuándo se juega con el personaje de temporada (o con otro).
    modes: Vec<(String, bool)>,
}

struct Reader {
    root: PathBuf,
    since: i64,
    sessions: BTreeMap<String, Session>,
    first: bool,
}

impl Reader {
    fn new(root: PathBuf, since: i64) -> Self {
        Self { root, since, sessions: BTreeMap::new(), first: true }
    }

    /// Lo nuevo desde la última vez. El mapa solo cuenta si se está entrando ahora.
    fn read(&mut self) -> (Vec<Event>, Option<String>) {
        let first_day = self.since.div_euclid(86_400) - 1;
        let mut names: Vec<String> = fs::read_dir(&self.root).into_iter().flatten().flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| day(n).is_some_and(|d| d >= first_day)).collect();
        names.sort();
        if !self.first {
            // Las sesiones cerradas ya no cambian.
            names.drain(..names.len().saturating_sub(2));
        }
        let (mut events, mut map) = (Vec::new(), None);
        for name in names {
            let mut files: Vec<PathBuf> = fs::read_dir(self.root.join(&name)).into_iter().flatten().flatten().map(|e| e.path()).collect();
            files.sort();
            let of = |what: &str| -> Vec<PathBuf> {
                files.iter().filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.contains(what) && n.ends_with(".log"))).cloned().collect()
            };
            let s = self.sessions.entry(name).or_default();
            for path in of(" application_") {
                for line in s.files.entry(path.clone()).or_default().lines(&path) {
                    if let Some((_, mode)) = line.split_once("Session mode: ") {
                        s.modes.push((stamp(&line), mode.trim() == "PvpSeason"));
                    } else if line.contains("TRACE-NetworkGameCreate") && let Some((_, to)) = line.split_once("Location: ") {
                        map = to.split([',', '\'']).next().map(|m| m.trim().to_owned()).filter(|m| !m.is_empty());
                    }
                }
            }
            for path in of(" push-notifications_") {
                let tail = s.files.entry(path.clone()).or_default();
                for line in tail.lines(&path) {
                    if line.contains("|push-notifications|") {
                        tail.open = line.contains("Got notification | ChatMessageReceived").then(|| (stamp(&line), String::new()));
                    } else if let Some((at, text)) = &mut tail.open {
                        text.push_str(&line);
                        if line == "}" {
                            let season = s.modes.iter().rev().find(|m| m.0 <= *at).is_some_and(|m| m.1);
                            events.extend(parse(text).filter(|e| season && e.when >= self.since));
                            tail.open = None;
                        }
                    }
                }
            }
        }
        if std::mem::take(&mut self.first) {
            map = None;
        }
        (events, map)
    }
}

/// "2026-12-27 20:51:21.957|1.4.0…": la hora, que se puede comparar como texto.
fn stamp(line: &str) -> String {
    line.split('|').next().unwrap_or_default().trim_start_matches('\u{feff}').to_owned()
}

/// Día de una carpeta "log_2026.12.27_20-21-18_1.4.0.0.49581".
fn day(name: &str) -> Option<i64> {
    let mut n = name.strip_prefix("log_")?.split('_').next()?.split('.').map(|x| x.parse::<i64>().ok());
    Some(days_from_civil(n.next()??, n.next()??, n.next()??))
}

fn parse(text: &str) -> Option<Event> {
    let v: Value = serde_json::from_str(text).ok()?;
    let m = &v["message"];
    let kind = match m["type"].as_u64()? {
        10 => Kind::Started,
        11 => Kind::Failed,
        12 => Kind::Finished,
        _ => return None,
    };
    // "<misión> successMessageText". Las diarias llevan detrás el comerciante y un número.
    let mut words = m["templateId"].as_str()?.split_whitespace();
    let task = words.next()?.to_owned();
    if words.count() > 1 {
        return None;
    }
    let mut gift: BTreeMap<String, u32> = BTreeMap::new();
    // Las piezas de un arma cuelgan de ella: solo cuenta lo que se da suelto.
    for i in m["items"]["data"].as_array().into_iter().flatten().filter(|i| i["slotId"] == "main") {
        if let Some(id) = i["_tpl"].as_str() {
            *gift.entry(id.to_owned()).or_default() += i["upd"]["StackObjectsCount"].as_u64().unwrap_or(1) as u32;
        }
    }
    Some(Event { kind, task, trader: v["dialogId"].as_str()?.to_owned(), when: m["dt"].as_i64()?, gift: gift.into_iter().collect() })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Write;

    /// Un mensaje tal como lo escribe el juego.
    pub fn message(at: &str, kind: u8, template: &str, trader: &str, when: i64, items: &[(&str, u32)]) -> String {
        let data: Vec<Value> = items.iter().map(|(id, n)| serde_json::json!({"_id": "x", "_tpl": id, "upd": {"StackObjectsCount": n}, "slotId": "main"})).collect();
        let body = serde_json::json!({"type": "new_message", "dialogId": trader, "message": {"type": kind, "dt": when, "templateId": template, "items": {"data": data}}});
        format!("{at}|1.4|Info|push-notifications|Got notification | ChatMessageReceived\r\n{}\r\n{at}|1.4|Info|push-notifications|Otra cosa\r\n",
            serde_json::to_string_pretty(&body).unwrap().replace('\n', "\r\n"))
    }

    pub fn append(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::OpenOptions::new().create(true).append(true).open(path).unwrap().write_all(text.as_bytes()).unwrap();
    }

    #[test]
    fn only_new_messages_of_the_season_are_read() {
        let root = std::env::temp_dir().join(format!("tracktarkov-registros-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dir = root.join("log_2026.12.27_20-00-00_1.4");
        let (app, push) = (dir.join("x application_000.log"), dir.join("x push-notifications_000.log"));
        let mode = |at: &str, m: &str| format!("{at}|1.4|Info|application|Session mode: {m}\r\n");
        let raid = |to: &str| format!("2026-12-27 21:00:00.000|1.4|Debug|application|TRACE-NetworkGameCreate profileStatus: 'Status: Busy, Location: {to}, Sid: 1'\r\n");
        append(&app, &(mode("2026-12-27 20:00:00.000", "PvpSeason") + &mode("2026-12-27 20:30:00.000", "Regular") + &raid("Woods")));
        append(&push, &message("2026-12-27 20:10:00.000", 12, "a successMessageText", "p", 100, &[("gun", 1), ("ammo", 80), ("ammo", 40)]));
        append(&push, &message("2026-12-27 20:11:00.000", 12, "diaria successMessageText p 0", "p", 101, &[]));
        append(&push, &message("2026-12-27 20:12:00.000", 10, "vieja description", "p", 5, &[]));
        append(&push, &message("2026-12-27 20:40:00.000", 12, "normal successMessageText", "p", 102, &[]));
        // Otra temporada, en una carpeta más antigua.
        append(&root.join("log_1969.12.01_20-00-00_1.4").join("x push-notifications_000.log"), &message("1969-12-01 20:10:00.000", 12, "b successMessageText", "p", 200, &[]));

        let mut r = Reader::new(root.clone(), 50);
        let (events, map) = r.read();
        assert_eq!(events, [Event { kind: Kind::Finished, task: "a".into(), trader: "p".into(), when: 100, gift: vec![("ammo".into(), 120), ("gun".into(), 1)] }]);
        assert_eq!(map, None, "una raid que ya había pasado no abre el mapa");
        assert_eq!(r.read(), (vec![], None));

        // El juego puede dejar un mensaje a medio escribir.
        append(&app, &(mode("2026-12-27 21:00:00.000", "PvpSeason") + &raid("bigmap")));
        let text = message("2026-12-27 21:10:00.000", 11, "c failMessageText", "p", 103, &[]);
        let (a, b) = text.split_at(text.len() / 2);
        append(&push, a);
        assert_eq!(r.read(), (vec![], Some("bigmap".into())));
        append(&push, b);
        let (events, map) = r.read();
        assert_eq!((events.len(), events[0].kind, events[0].task.as_str(), map), (1, Kind::Failed, "c", None));
        assert_eq!(find(root.to_str().unwrap()), None);
        fs::remove_dir_all(&root).unwrap();
    }
}
