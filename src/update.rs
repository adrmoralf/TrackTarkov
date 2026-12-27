//! Versiones nuevas del programa, publicadas en GitHub.
//!
//! Solo se instala un archivo bajado por HTTPS de las versiones de este repositorio, más
//! nuevo que el programa y cuya huella SHA-256 es la que publica GitHub.
use sha2::{Digest, Sha256};
use std::{fs, io::{self, Read, Write}, path::{Path, PathBuf}, sync::{OnceLock, mpsc::{Receiver, channel}}, time::Duration};

const LATEST: &str = "https://api.github.com/repos/adrmoralf/TrackTarkov/releases/latest";
const FILES: &str = "https://github.com/adrmoralf/TrackTarkov/releases/download/";
/// Donde bajarla a mano si algo falla.
pub const PAGE: &str = "https://github.com/adrmoralf/TrackTarkov/releases/latest";
const ASSET: &str = "tracktarkov.exe";
const LIMIT: u64 = 100 << 20;

pub type Version = [u32; 3];

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    /// Lo que cambia, en texto sin formato.
    pub notes: String,
    url: String,
    size: u64,
    sha256: String,
}

pub enum Msg {
    /// `None` si ya se tiene la última.
    Checked(Option<Release>),
    Progress(f32),
    /// Instalada: falta cerrar y abrir el programa que hay en esa ruta.
    Ready(PathBuf),
    Failed(String),
}

pub fn current() -> Version {
    version(env!("CARGO_PKG_VERSION")).unwrap_or_default()
}

pub fn show(v: Version) -> String {
    format!("{}.{}.{}", v[0], v[1], v[2])
}

fn version(s: &str) -> Option<Version> {
    let mut n = s.strip_prefix('v').unwrap_or(s).split('.').map(|p| p.parse().ok());
    let v = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some(v)
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_global(Some(Duration::from_secs(15 * 60)))
        .user_agent(concat!("TrackTarkov/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .http_status_as_error(false)
        .build()
        .into()
}

/// Busca en segundo plano si hay una versión nueva.
pub fn check(ctx: eframe::egui::Context) -> Receiver<Msg> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        if let Ok(exe) = std::env::current_exe() {
            std::thread::spawn(move || tidy(&exe, Duration::from_millis(500)));
        }
        let _ = tx.send(look(current()).map_or_else(Msg::Failed, Msg::Checked));
        ctx.request_repaint();
    });
    rx
}

/// Baja la versión, la comprueba y la pone en el sitio del programa.
pub fn install(ctx: eframe::egui::Context, r: Release) -> Receiver<Msg> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let send = |m| {
            let _ = tx.send(m);
            ctx.request_repaint();
        };
        let done = (|| -> Result<PathBuf, String> {
            let exe = std::env::current_exe().map_err(|e| format!("No sé dónde está el programa: {e}"))?;
            let bytes = fetch(&r, &|f| send(Msg::Progress(f)))?;
            swap(&exe, &bytes).map_err(|e| format!("No se ha podido cambiar el programa: {e}"))?;
            Ok(exe)
        })();
        send(done.map_or_else(Msg::Failed, Msg::Ready));
    });
    rx
}

fn look(now: Version) -> Result<Option<Release>, String> {
    let mut res = agent().get(LATEST).header("accept", "application/vnd.github+json").call()
        .map_err(|e| format!("GitHub no responde: {e}"))?;
    match res.status().as_u16() {
        200 => {}
        404 => return Ok(None),
        403 | 429 => return Err("GitHub pide esperar un rato antes de volver a buscar".into()),
        n => return Err(format!("GitHub ha respondido con el error {n}")),
    }
    let body = res.body_mut().with_config().limit(2 << 20).read_to_vec().map_err(|e| format!("Respuesta de GitHub incompleta: {e}"))?;
    read(&body, now)
}

/// Saca la versión de la respuesta de GitHub. Nunca ofrece una igual o anterior.
fn read(body: &[u8], now: Version) -> Result<Option<Release>, String> {
    let v: serde_json::Value = serde_json::from_slice(body).map_err(|_| "No entiendo la respuesta de GitHub")?;
    let new = v["tag_name"].as_str().and_then(version).ok_or("La última versión no tiene un número válido")?;
    if new <= now {
        return Ok(None);
    }
    let file = v["assets"].as_array().into_iter().flatten().find(|a| a["name"] == ASSET)
        .ok_or_else(|| format!("La versión {} todavía no trae el programa", show(new)))?;
    let url = file["browser_download_url"].as_str().filter(|u| u.starts_with(FILES)).ok_or("El archivo de la versión nueva no está donde debería")?;
    let size = file["size"].as_u64().filter(|n| (1..=LIMIT).contains(n)).ok_or("El archivo de la versión nueva tiene un tamaño raro")?;
    let sha256 = file["digest"].as_str().and_then(|d| d.strip_prefix("sha256:"))
        .filter(|d| d.len() == 64 && d.bytes().all(|b| b.is_ascii_hexdigit())).ok_or("La versión nueva no trae huella para comprobarla")?;
    let notes = v["body"].as_str().unwrap_or_default().chars().filter(|c| *c == '\n' || !c.is_control()).take(1500).collect();
    Ok(Some(Release { version: new, notes, url: url.into(), size, sha256: sha256.to_ascii_lowercase() }))
}

fn fetch(r: &Release, step: &dyn Fn(f32)) -> Result<Vec<u8>, String> {
    let cut = |e: String| format!("La descarga se ha cortado: {e}");
    let mut res = agent().get(&r.url).call().map_err(|e| cut(e.to_string()))?;
    if res.status().as_u16() != 200 {
        return Err(cut(format!("error {}", res.status().as_u16())));
    }
    let mut body = res.body_mut().with_config().limit(r.size + 1).reader();
    let (mut out, mut buf) = (Vec::with_capacity(r.size as usize), vec![0; 128 << 10]);
    loop {
        match body.read(&mut buf).map_err(|e| cut(e.to_string()))? {
            0 => break,
            n => out.extend_from_slice(&buf[..n]),
        }
        step(out.len() as f32 / r.size as f32);
    }
    verify(r, &out)?;
    Ok(out)
}

fn verify(r: &Release, bytes: &[u8]) -> Result<(), String> {
    let same = bytes.len() as u64 == r.size && bytes.starts_with(b"MZ") && format!("{:x}", Sha256::digest(bytes)) == r.sha256;
    same.then_some(()).ok_or_else(|| "El archivo descargado no coincide con el publicado. No he instalado nada.".into())
}

/// Windows deja renombrar un programa abierto, pero no borrarlo: el viejo se aparta y se
/// borra la próxima vez. Si algo falla, vuelve a su sitio.
fn swap(exe: &Path, bytes: &[u8]) -> io::Result<()> {
    let (fresh, old) = (exe.with_extension("nuevo"), exe.with_extension("anterior"));
    let mut f = fs::File::create(&fresh)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    if old.exists() {
        fs::remove_file(&old)?;
    }
    fs::rename(exe, &old)?;
    fs::rename(&fresh, exe).inspect_err(|_| {
        let _ = fs::rename(&old, exe);
    })
}

/// Borra lo que queda de la actualización. El programa viejo puede tardar en cerrarse, y hasta
/// entonces Windows no lo suelta: se insiste un rato.
fn tidy(exe: &Path, wait: Duration) {
    for ext in ["nuevo", "anterior"] {
        let old = exe.with_extension(ext);
        for _ in 0..20 {
            match fs::remove_file(&old) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => std::thread::sleep(wait),
                _ => break,
            }
        }
    }
}

static NEXT: OnceLock<PathBuf> = OnceLock::new();

/// Al cerrar la ventana se abrirá este programa.
pub fn reopen(exe: PathBuf) {
    let _ = NEXT.set(exe);
}

/// Abre la versión recién instalada, si la hay. Se llama con el progreso ya soltado.
pub fn finish() {
    if let Some(exe) = NEXT.get() {
        let _ = std::process::Command::new(exe).spawn();
    }
}

#[cfg(test)]
impl Release {
    pub fn sample() -> Self {
        Self { version: [9, 1, 0], notes: "Mapas nuevos\nArreglos en Objetos".into(), url: String::new(), size: 1, sha256: String::new() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(tag: &str, url: &str, digest: &str) -> Vec<u8> {
        serde_json::json!({ "tag_name": tag, "body": "Cambios\u{7}", "assets": [
            { "name": "otro.zip", "browser_download_url": "x", "size": 1 },
            { "name": ASSET, "browser_download_url": url, "size": 5, "digest": digest },
        ] }).to_string().into_bytes()
    }

    #[test]
    fn only_a_newer_and_checkable_version_is_offered() {
        let (url, sum) = (format!("{FILES}v0.10.0/{ASSET}"), format!("sha256:{}", "A".repeat(64)));
        let (url, sum) = (url.as_str(), sum.as_str());
        let r = read(&answer("v0.10.0", url, sum), [0, 9, 9]).unwrap().unwrap();
        assert_eq!((r.version, r.notes.as_str(), r.size, r.sha256), ([0, 10, 0], "Cambios", 5, "a".repeat(64)));
        for now in [[0, 10, 0], [0, 10, 1], [1, 0, 0]] {
            assert_eq!(read(&answer("v0.10.0", url, sum), now), Ok(None));
        }
        for (tag, url, sum) in [
            ("v0.10", url, sum), ("v0.10.0-beta", url, sum), ("v0.10.0.1", url, sum),
            ("v0.10.0", "https://example.com/tracktarkov.exe", sum),
            ("v0.10.0", "http://github.com/adrmoralf/TrackTarkov/releases/download/v0.10.0/tracktarkov.exe", sum),
            ("v0.10.0", url, ""), ("v0.10.0", url, "sha256:abc"),
        ] {
            assert!(read(&answer(tag, url, sum), [0, 1, 0]).is_err(), "{tag} {url} {sum}");
        }
        assert!(read(b"<html>", [0, 1, 0]).is_err());
    }

    /// Con la versión publicada de verdad: buscarla, bajarla, comprobarla y ponerla.
    #[test]
    #[ignore = "usa la red"]
    fn published_version_installs() {
        let r = look([0, 0, 0]).unwrap().expect("no hay ninguna versión publicada");
        assert_eq!(look(r.version), Ok(None));
        let bytes = fetch(&r, &|_| {}).unwrap();
        let dir = std::env::temp_dir().join(format!("tracktarkov-publicada-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join(ASSET);
        fs::write(&exe, "vieja").unwrap();
        swap(&exe, &bytes).unwrap();
        assert!(fs::read(&exe).unwrap() == bytes);
        println!("versión {} instalada, {} bytes", show(r.version), bytes.len());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_changed_file_is_rejected() {
        let good = b"MZ programa".to_vec();
        let r = Release { size: good.len() as u64, sha256: format!("{:x}", Sha256::digest(&good)), ..Release::sample() };
        assert!(verify(&r, &good).is_ok());
        assert!(verify(&r, b"MZ programA").is_err() && verify(&r, &good[..5]).is_err());
        let text = Release { size: 4, sha256: format!("{:x}", Sha256::digest(b"hola")), ..r };
        assert!(verify(&text, b"hola").is_err());
    }

    #[test]
    fn the_program_is_swapped_and_the_old_one_removed_later() {
        let dir = std::env::temp_dir().join(format!("tracktarkov-version-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join(ASSET);
        fs::write(&exe, "vieja").unwrap();
        for new in ["nueva", "otra"] {
            swap(&exe, new.as_bytes()).unwrap();
            assert_eq!(fs::read_to_string(&exe).unwrap(), new);
            assert!(exe.with_extension("anterior").exists());
        }
        tidy(&exe, Duration::ZERO);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(&dir).unwrap();
    }
}
