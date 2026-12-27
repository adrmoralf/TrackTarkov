//! Imágenes bajo demanda, con caché en disco.
use crate::{model::{PLAN, TILES}, store, tarkovdev, wiki};
use eframe::egui::{self, ColorImage, TextureFilter, TextureHandle, TextureOptions};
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
        let side = ctx.input(|i| i.max_texture_side);
        while let Ok((key, img)) = self.done.try_recv() {
            // Un plano se ve mucho más pequeño de lo que es: sin esto, las líneas finas parpadean.
            let mip = is_plan(&key).then_some(TextureFilter::Linear);
            let options = TextureOptions { mipmap_mode: mip, ..TextureOptions::LINEAR };
            let s = img.map_or(State::Failed, |i| State::Ready(ctx.load_texture(&key, fit(i, side), options)));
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

    /// Los planos ocupan mucho: solo se guardan los que se están viendo.
    pub fn keep_plans(&mut self, used: &[&str]) {
        self.state.retain(|k, _| !is_plan(k) || used.contains(&k.as_str()));
    }

    /// Permite reintentar las que fallaron (por ejemplo, sin conexión).
    pub fn retry_failed(&mut self) {
        self.state.retain(|_, s| !matches!(s, State::Failed));
    }
}

fn is_plan(key: &str) -> bool {
    key.starts_with(PLAN) || key.starts_with(TILES)
}

fn load(agent: &ureq::Agent, key: &str) -> Option<ColorImage> {
    if let Some(rest) = key.strip_prefix(PLAN) {
        let mut parts = rest.split(':');
        let (slug, floor) = (parts.next()?, parts.nth(1));
        return plan(&fs::read_to_string(tarkovdev::plans_dir().join(format!("{slug}.svg"))).ok()?, floor);
    }
    if key.starts_with(TILES) {
        return tiles(agent, key);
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

/// Colores propios para los planos; sin elegir planta, solo se dibuja la principal.
const PLAN_CSS: &str = "\
.land{fill:#22324a}.trees{fill:#1c2f3f}.water{fill:#234866}.cement{fill:#30445d}.building{fill:#4d6784;stroke:#0d131c;stroke-width:.6}\
.floor,.structure{fill:#50688a}.tarmac,.plane,.misc,.chopper{fill:#3c5270}.gravel,.wood{fill:#2b3e56}\
.rock{fill:#34475f}.locked{fill:#384254}.stairs{fill:#8ba3bd}.wall{fill:#0d131c}#Ground_Floor .floor{fill:#2c3f58}\
#Ground_Floor .building{stroke-width:.2}.shadow{fill:#0d131c;fill-opacity:.35;stroke:none}\
.map_border{fill:none;stroke:#0d131c;stroke-width:2}.fence{fill:none;stroke:#6d839c;stroke-width:.8}\
.road_tarmac{fill:none;stroke:#8ea2b8}.road_gravel{fill:none;stroke:#566b85}\
.road_small{stroke-width:3}.road_medium{stroke-width:5}.road_large{stroke-width:8}\
.railroad{fill:none;stroke:#6d839c;stroke-width:1.8;stroke-dasharray:5}.powerline{fill:none;stroke:none}\
.danger,.danger_small{fill:#e6988e;fill-opacity:.2;stroke:none}\
#Underground_Level,#Second_Floor,#Third_Floor,#Fourth_Floor,#Fifth_Floor,#Basement,#Bunkers{display:none}";

/// Lado mayor de un plano: aguanta el zoom y lo admite cualquier tarjeta gráfica.
const PLAN_SIDE: f32 = 4096.0;

/// Reduce a la mitad, las veces que haga falta, lo que no quepa en la tarjeta gráfica.
fn fit(mut img: ColorImage, side: usize) -> ColorImage {
    while side > 0 && img.width().max(img.height()) > side {
        let (w, h) = ((img.width() / 2).max(1), (img.height() / 2).max(1));
        let at = |x: usize, y: usize| img.pixels()[y.min(img.height() - 1) * img.width() + x.min(img.width() - 1)].to_array().map(u32::from);
        let mut out = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let (a, b, c, d) = (at(2 * x, 2 * y), at(2 * x + 1, 2 * y), at(2 * x, 2 * y + 1), at(2 * x + 1, 2 * y + 1));
                let [r, g, b, a] = std::array::from_fn(|i| ((a[i] + b[i] + c[i] + d[i] + 2) / 4) as u8);
                out.push(egui::Color32::from_rgba_premultiplied(r, g, b, a));
            }
        }
        img = ColorImage::new([w, h], out);
    }
    img
}

/// `floor`: la capa que se resalta sobre el resto apagado.
fn plan(svg: &str, floor: Option<&str>) -> Option<ColorImage> {
    use resvg::{tiny_skia, usvg};
    let styles = regex::Regex::new(r"(?s)<style\b.*?</style>").ok()?;
    let clean = styles.replace_all(svg, "");
    let open = clean.find("<svg")?;
    let at = open + clean[open..].find('>')? + 1;
    let extra = floor.map(|f| format!("svg>g{{opacity:.3}}#{f}{{display:inline;opacity:1}}")).unwrap_or_default();
    let svg = format!("{}<style>{PLAN_CSS}{extra}</style>{}", &clean[..at], &clean[at..]);
    // Un plano no puede abrir otros archivos del ordenador.
    let closed = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver { resolve_data: Box::new(|_, _, _, _| None), resolve_string: Box::new(|_, _, _| None) },
    };
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &closed).ok()?;
    let size = tree.size();
    let k = PLAN_SIDE / size.width().max(size.height());
    let (w, h) = ((size.width() * k) as u32, (size.height() * k) as u32);
    let mut out = tiny_skia::Pixmap::new(w, h)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut out.as_mut());
    Some(ColorImage::from_rgba_premultiplied([w as usize, h as usize], out.data()))
}

/// Junta las losas de un plano, lo pasa a los colores de la app y lo guarda.
fn tiles(agent: &ureq::Agent, key: &str) -> Option<ColorImage> {
    const SIDE: u32 = 256;
    let show = |i: image::RgbaImage| ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i);
    let path = tarkovdev::plans_dir().join(format!("losas-{}.png", store::hash(key)));
    if let Some(i) = fs::read(&path).ok().and_then(|b| image::load_from_memory(&b).ok()) {
        return Some(show(i.to_rgba8()));
    }
    let (range, url) = key.strip_prefix(TILES)?.split_once(':')?;
    let r: Vec<u32> = range.split(',').filter_map(|n| n.parse().ok()).collect();
    let [x0, y0, x1, y1] = r[..] else { return None };
    let all: Vec<(u32, u32)> = (x0..x1).flat_map(|x| (y0..y1).map(move |y| (x, y))).collect();
    // `Ok(None)`: esa losa está vacía. Un fallo de red no puede dejar guardado un plano a medias.
    let one = |(x, y): (u32, u32)| -> Result<Option<image::RgbaImage>, ()> {
        let url = url.replace("{z}", &tarkovdev::TILE_ZOOM.to_string()).replace("{x}", &x.to_string()).replace("{y}", &y.to_string());
        let mut res = agent.get(&url).call().map_err(drop)?;
        match res.status().as_u16() {
            200 => {}
            403 | 404 => return Ok(None),
            _ => return Err(()),
        }
        let bytes = res.body_mut().with_config().limit(5 << 20).read_to_vec().map_err(drop)?;
        Ok(Some(image::load_from_memory(&bytes).map_err(drop)?.to_rgba8()))
    };
    let mut out = image::RgbaImage::new((x1 - x0) * SIDE, (y1 - y0) * SIDE);
    let mut found = false;
    for group in all.chunks(8) {
        let got: Vec<_> = std::thread::scope(|s| {
            let jobs: Vec<_> = group.iter().map(|at| s.spawn(|| one(*at))).collect();
            jobs.into_iter().map(|j| j.join().unwrap_or(Err(()))).collect()
        });
        for ((x, y), img) in group.iter().zip(got) {
            if let Some(img) = img.ok()? {
                found = true;
                image::imageops::replace(&mut out, &img, i64::from((x - x0) * SIDE), i64::from((y - y0) * SIDE));
            }
        }
    }
    if !found {
        return None;
    }
    for p in out.pixels_mut() {
        let light = (0.3 * f32::from(p[0]) + 0.59 * f32::from(p[1]) + 0.11 * f32::from(p[2])) / 255.0;
        let k = light.powf(0.75);
        for (c, (dark, pale)) in [(18.0, 158.0), (28.0, 182.0), (42.0, 208.0)].into_iter().enumerate() {
            p[c] = (dark + (pale - dark) * k) as u8;
        }
    }
    let mut png = std::io::Cursor::new(Vec::new());
    if out.write_to(&mut png, image::ImageFormat::Png).is_ok() {
        let _ = store::write(&path, png.get_ref());
    }
    Some(show(out))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_images_shrink_until_they_fit() {
        let img = ColorImage::filled([4096, 3439], egui::Color32::from_rgb(40, 80, 120));
        let small = fit(img, 2048);
        assert_eq!((small.resolution(), small.pixels().len(), small.pixels()[0]), ([2048, 1719], 2048 * 1719, egui::Color32::from_rgb(40, 80, 120)));
        assert_eq!(fit(ColorImage::filled([300, 1], egui::Color32::RED), 100).resolution(), [75, 1]);
    }
}
