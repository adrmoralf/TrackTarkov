//! Imágenes bajo demanda, con caché en disco.
use crate::{store, tarkovdev, wiki};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::{collections::HashMap, fs, sync::{Arc, Mutex, mpsc::{Receiver, Sender, channel}}};

enum State {
    Loading,
    Ready(TextureHandle),
    Failed,
}

pub struct Images {
    state: HashMap<String, State>,
    jobs: Sender<String>,
    done: Receiver<(String, Option<ColorImage>)>,
}

/// Clave de una imagen de la wiki por nombre de archivo.
pub fn wiki_key(file: &str) -> String {
    format!("wiki:{file}")
}

impl Images {
    pub fn new(ctx: &egui::Context) -> Self {
        let (jobs, rx) = channel::<String>();
        let (tx, done) = channel();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..4 {
            let (rx, tx, ctx) = (rx.clone(), tx.clone(), ctx.clone());
            std::thread::spawn(move || {
                let agent = tarkovdev::agent();
                loop {
                    let Ok(key) = rx.lock().expect("cola de imágenes").recv() else { return };
                    let img = load(&agent, &key);
                    if tx.send((key, img)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
        }
        Self { state: HashMap::new(), jobs, done }
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok((key, img)) = self.done.try_recv() {
            let s = img.map_or(State::Failed, |i| State::Ready(ctx.load_texture(&key, i, TextureOptions::LINEAR)));
            self.state.insert(key, s);
        }
    }

    /// `Ok(None)` mientras carga; `Err` si no se pudo obtener.
    pub fn get(&mut self, key: &str) -> Result<Option<TextureHandle>, ()> {
        match self.state.get(key) {
            Some(State::Ready(t)) => Ok(Some(t.clone())),
            Some(State::Loading) => Ok(None),
            Some(State::Failed) => Err(()),
            None if key.is_empty() => Err(()),
            None => {
                self.state.insert(key.to_owned(), State::Loading);
                let _ = self.jobs.send(key.to_owned());
                Ok(None)
            }
        }
    }

    /// Permite reintentar las que fallaron (por ejemplo, sin conexión).
    pub fn retry_failed(&mut self) {
        self.state.retain(|_, s| !matches!(s, State::Failed));
    }
}

fn load(agent: &ureq::Agent, key: &str) -> Option<ColorImage> {
    let path = store::cache().join("img").join(store::hash(key));
    if let Some(img) = fs::read(&path).ok().and_then(|b| decode(&b)) {
        return Some(img);
    }
    let url = match key.strip_prefix("wiki:") {
        Some(file) => wiki::image_url(agent, file).ok()?,
        None => key.to_owned(),
    };
    let mut res = agent.get(&url).call().ok()?;
    if res.status() != 200 {
        return None;
    }
    let bytes = res.body_mut().with_config().limit(20 << 20).read_to_vec().ok()?;
    let img = decode(&bytes)?;
    let _ = store::write(&path, &bytes);
    Some(img)
}

fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let img = if img.width().max(img.height()) > 1600 { img.thumbnail(1600, 1600) } else { img };
    let img = img.to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], &img))
}

impl Images {
    pub fn is_ready(&self, key: &str) -> bool {
        matches!(self.state.get(key), Some(State::Ready(_)))
    }
}

#[cfg(test)]
impl Images {
    pub fn loading(&self) -> bool {
        self.state.values().any(|s| matches!(s, State::Loading))
    }
}
