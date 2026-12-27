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

/// Prefijo de los planos: `plano:<mapa>:<huella>`.
pub const PLAN: &str = "plano:";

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
    if let Some(rest) = key.strip_prefix(PLAN) {
        let slug = rest.split(':').next()?;
        return plan(&fs::read_to_string(tarkovdev::plans_dir().join(format!("{slug}.svg"))).ok()?);
    }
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

/// Colores propios para los planos; solo se dibuja la planta principal.
const PLAN_CSS: &str = "\
.land{fill:#1f2c3d}.trees{fill:#1a2636}.water{fill:#355272}.cement{fill:#2c3c50}.building{fill:#0d131c}\
.floor,.structure{fill:#33455b}.tarmac,.plane,.misc,.chopper{fill:#40536a}.gravel,.wood{fill:#293a4e}\
.rock{fill:#2b3b4f}.locked{fill:#141d2a}.stairs{fill:#4a5e77}.wall{fill:#0d131c}#Ground_Floor .floor{fill:#28384c}\
.map_border{fill:none;stroke:#0d131c;stroke-width:2}.fence{fill:none;stroke:#4f647d;stroke-width:1}\
.road_tarmac{fill:none;stroke:#8398b0}.road_gravel{fill:none;stroke:#4a5e77}\
.road_small{stroke-width:4}.road_medium{stroke-width:6}.road_large{stroke-width:9}\
.railroad{fill:none;stroke:#5d738d;stroke-width:2.2;stroke-dasharray:6}.powerline{fill:none;stroke:none}\
.danger,.danger_small{fill:#e6988e;fill-opacity:.16;stroke:none}\
#Underground_Level,#Second_Floor,#Third_Floor,#Fourth_Floor,#Fifth_Floor,#Basement,#Bunkers{display:none}";

fn plan(svg: &str) -> Option<ColorImage> {
    use resvg::{tiny_skia, usvg};
    let styles = regex::Regex::new(r"(?s)<style\b.*?</style>").ok()?;
    let clean = styles.replace_all(svg, "");
    let open = clean.find("<svg")?;
    let at = open + clean[open..].find('>')? + 1;
    let svg = format!("{}<style>{PLAN_CSS}</style>{}", &clean[..at], &clean[at..]);
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let size = tree.size();
    // 2048 es el lado que admite cualquier tarjeta gráfica.
    let k = 2048.0 / size.width().max(size.height());
    let (w, h) = ((size.width() * k) as u32, (size.height() * k) as u32);
    let mut out = tiny_skia::Pixmap::new(w, h)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut out.as_mut());
    Some(ColorImage::from_rgba_premultiplied([w as usize, h as usize], out.data()))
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
