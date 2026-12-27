//! Dónde está el jugador: el juego lo escribe en el nombre de cada captura de pantalla que se
//! hace en una raid. Solo se lee el nombre; la imagen ni se abre ni se borra.
use crate::logs::registry;
use eframe::egui;
use regex::Regex;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{LazyLock, mpsc::{Receiver, RecvTimeoutError, Sender, channel}},
    time::{Duration, SystemTime},
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fix {
    pub x: f32,
    pub z: f32,
    /// Altura.
    pub y: f32,
    /// Hacia dónde se mira, en x y z. `None` si se mira recto arriba o abajo.
    pub ahead: Option<(f32, f32)>,
}

/// Mira la carpeta en segundo plano; se para al soltarlo.
pub struct Eye {
    pub inbox: Receiver<Fix>,
    _stop: Sender<()>,
}

const EVERY: Duration = Duration::from_secs(1);

pub fn watch(ctx: egui::Context, folder: String) -> Eye {
    let (tx, inbox) = channel();
    let (stop, stopped) = channel::<()>();
    std::thread::spawn(move || {
        // El juego no crea la carpeta hasta la primera captura.
        let folder = place(&folder);
        let mut last = SystemTime::now();
        // Al soltar `Eye` el canal se cierra y deja de agotarse el tiempo.
        while stopped.recv_timeout(EVERY) == Err(RecvTimeoutError::Timeout) {
            if let Some((when, fix)) = newest(&folder, last) {
                last = when;
                if tx.send(fix).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        }
    });
    Eye { inbox, _stop: stop }
}

/// Carpeta de las capturas, exista ya o no. `folder` es la que indica el jugador; vacía, la del juego.
pub fn place(folder: &str) -> PathBuf {
    let folder = folder.trim().trim_matches('"');
    if !folder.is_empty() {
        return PathBuf::from(folder);
    }
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    let documents = registry(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders", "Personal")
        .map(|p| PathBuf::from(p.replace("%USERPROFILE%", &home))).filter(|p| p.is_dir())
        .unwrap_or_else(|| Path::new(&home).join("Documents"));
    documents.join("Escape from Tarkov").join("Screenshots")
}

/// La última captura posterior a `after` que dice dónde se ha hecho.
fn newest(folder: &Path, after: SystemTime) -> Option<(SystemTime, Fix)> {
    fs::read_dir(folder).ok()?.flatten().filter_map(|e| {
        let fix = parse(e.file_name().to_str()?)?;
        let when = e.metadata().ok()?.modified().ok()?;
        (when > after).then_some((when, fix))
    }).max_by_key(|f| f.0)
}

/// "2026-12-27[21-18]_12.34, 1.50, -56.78_0.00000, 0.70711, 0.00000, 0.70711_10.53 (0).png":
/// posición (x, altura, z) y giro de la cámara.
fn parse(name: &str) -> Option<Fix> {
    static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(concat!(
        r"^\d{4}-\d\d-\d\d\[\d\d-\d\d\]_?(-?\d+\.\d\d?), (-?\d+\.\d\d?), (-?\d+\.\d\d?)",
        r"(?:_?(-?\d\.\d+), (-?\d\.\d+), (-?\d\.\d+), (-?\d\.\d+))?.*\.(?i:png|jpg)$",
    )).expect("regex"));
    let c = NAME.captures(name)?;
    let n = |i: usize| c.get(i)?.as_str().parse::<f32>().ok();
    let ahead = (|| {
        let (x, y, z, w) = (n(4)?, n(5)?, n(6)?, n(7)?);
        let (a, b) = (2.0 * (x * z + w * y), 1.0 - 2.0 * (x * x + y * y));
        let len = a.hypot(b);
        (len > 0.05).then(|| (a / len, b / len))
    })();
    Some(Fix { x: n(1)?, y: n(2)?, z: n(3)?, ahead })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_tells_place_and_direction() {
        let near = |f: Fix, x: f32, z: f32| {
            let a = f.ahead.unwrap();
            assert!((a.0 - x).abs() < 0.01 && (a.1 - z).abs() < 0.01, "{a:?}");
        };
        // Sin girar se mira hacia +z; un cuarto de vuelta a la derecha, hacia +x.
        let f = parse("2026-12-27[21-18]_-120.50, 1.62, 45.07_0.00000, 0.00000, 0.00000, 1.00000_10.53 (0).png").unwrap();
        assert_eq!((f.x, f.y, f.z), (-120.5, 1.62, 45.07));
        near(f, 0.0, 1.0);
        near(parse("2026-12-27[21-18]_1.00, 2.00, 3.00_0.00000, 0.70711, 0.00000, 0.70711_10.53 (12).png").unwrap(), 1.0, 0.0);
        // Mirar un poco hacia abajo no cambia el rumbo.
        near(parse("2026-12-27[21-18]_1.00, 2.00, 3.00_0.18301, 0.68301, -0.18301, 0.68301_1.00 (0).png").unwrap(), 1.0, 0.0);
        // Versiones del juego que lo escriben junto o sin el giro.
        assert_eq!(parse("2024-05-01[10-00]_-7.25, 0.10, 8.500.0, 0.0, 0.0, 1.0 (0).png").map(|f| (f.x, f.z)), Some((-7.25, 8.5)));
        assert_eq!(parse("2024-05-01[10-00]_1.00, 2.00, 3.00 (0).png").unwrap().ahead, None);
        // En el menú no hay posición.
        assert_eq!(parse("2026-12-27[21-18] (0).png"), None);
        assert_eq!(parse("Captura 1.00, 2.00, 3.00.png"), None);
    }

    #[test]
    fn only_new_shots_count() {
        let dir = std::env::temp_dir().join(format!("tracktarkov-capturas-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let start = SystemTime::now() - Duration::from_secs(5);
        assert_eq!(newest(&dir, start), None);
        fs::create_dir_all(&dir).unwrap();
        let add = |x: u32| fs::write(dir.join(format!("2026-12-27[21-18]_{x}.00, 0.00, 0.00_0.0, 0.0, 0.0, 1.0_1.0 (0).png")), "").unwrap();
        add(1);
        fs::write(dir.join("otra.png"), "").unwrap();
        let (when, fix) = newest(&dir, start).unwrap();
        assert_eq!(fix.x, 1.0);
        assert_eq!(newest(&dir, when), None);
        std::thread::sleep(Duration::from_millis(30));
        add(2);
        assert_eq!(newest(&dir, when).unwrap().1.x, 2.0);
        fs::remove_dir_all(&dir).unwrap();
    }
}
