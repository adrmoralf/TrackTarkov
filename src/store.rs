//! Carpeta de datos y escritura segura en disco.
use serde::{Serialize, de::DeserializeOwned};
use std::{fs, io::{self, Write}, path::{Path, PathBuf}};

pub fn dir() -> PathBuf {
    if let Some(d) = std::env::var_os("TRACKTARKOV_DIR") {
        return d.into();
    }
    let base = std::env::var_os("APPDATA").map_or_else(|| PathBuf::from("."), PathBuf::from);
    base.join("TrackTarkov")
}

pub fn cache() -> PathBuf {
    dir().join("cache")
}

/// Escribe en un temporal y renombra: un corte a mitad no deja el archivo roto.
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    put(path, bytes, false)
}

/// `flush`: espera a que el disco lo tenga antes de renombrar. Sin eso, un apagón justo
/// después puede dejar el archivo vacío.
fn put(path: &Path, bytes: &[u8], flush: bool) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(bytes)?;
    if flush {
        f.sync_all()?;
    }
    drop(f);
    fs::rename(&tmp, path)
}

pub fn save<T: Serialize>(path: &Path, value: &T, pretty: bool) -> io::Result<()> {
    let bytes = if pretty { serde_json::to_vec_pretty(value)? } else { serde_json::to_vec(value)? };
    put(path, &bytes, true)
}

pub fn load<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

/// FNV-1a: nombre de archivo estable para una URL.
pub fn hash(s: &str) -> String {
    let h = s.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{h:016x}")
}
