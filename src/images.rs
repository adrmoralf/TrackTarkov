//! Imágenes bajo demanda, con caché en disco.
use crate::{model::{PLAN, ROOMS, ROOMS_ZOOM, TILE_ZOOM, TILES}, store, tarkovdev, wiki};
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
    pub fn keep_plans(&mut self, used: &[String]) {
        self.state.retain(|k, _| !is_plan(k) || used.contains(k));
    }

    /// Permite reintentar las que fallaron (por ejemplo, sin conexión).
    pub fn retry_failed(&mut self) {
        self.state.retain(|_, s| !matches!(s, State::Failed));
    }
}

fn is_plan(key: &str) -> bool {
    [PLAN, TILES, ROOMS].iter().any(|p| key.starts_with(p))
}

fn load(agent: &ureq::Agent, key: &str) -> Option<ColorImage> {
    if let Some(rest) = key.strip_prefix(PLAN) {
        let mut parts = rest.split(':');
        let (slug, layer) = (parts.next()?, parts.nth(1).unwrap_or_default());
        let part = parts.next().and_then(|p| p.split(',').filter_map(|n| n.parse().ok()).collect::<Vec<f32>>().try_into().ok());
        return plan(slug, &fs::read_to_string(tarkovdev::plans_dir().join(format!("{slug}.svg"))).ok()?, layer, part);
    }
    if key.starts_with(TILES) {
        return tiles(agent, key);
    }
    if key.starts_with(ROOMS) {
        return rooms(agent, key);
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

/// Colores de los planos, parecidos a los de los mapas de la wiki. Sin elegir planta, solo se
/// dibuja la principal.
const PLAN_CSS: &str = "\
.shadow{fill:#1e2620;fill-opacity:.35;stroke:none}.map_border{fill:none;stroke:#2a3328;stroke-width:2}.powerline{fill:none;stroke:none}\
.land{fill:#6f936e}.trees{fill:#557456}.water{fill:#5a9cc6}.cement{fill:#b3b7aa}.building{fill:#d99f5e;stroke:#3a352c;stroke-width:.6}\
.floor,.structure{fill:#d8cdb4}.tarmac,.plane,.misc,.chopper{fill:#969a91}.gravel,.wood{fill:#c6b48c}.rock{fill:#4d5250}.locked{fill:#6f7268}\
.stairs{fill:#f3ead2}.wall{fill:#2f2d28}.fence{fill:none;stroke:#4a5847;stroke-width:.8}.road_tarmac{fill:none;stroke:#d9d8cb}\
.road_gravel{fill:none;stroke:#cdbd94}.road_small{stroke-width:3}.road_medium{stroke-width:5}.road_large{stroke-width:8}\
.railroad{fill:none;stroke:#4d5250;stroke-width:1.8;stroke-dasharray:5}.danger,.danger_small{fill:#c8453c;fill-opacity:.4;stroke:none}\
#Underground_Level,#Second_Floor,#Third_Floor,#Fourth_Floor,#Fifth_Floor,#Basement,#Bunkers{display:none}";

/// Lo que cambia en los mapas con un tono propio.
fn tones(slug: &str) -> &'static str {
    match slug {
        "reserve" => "\
.building{fill:#cdbd6c;stroke:#38352a}.tarmac{fill:#565c57}.cement{fill:#9b9a86}.gravel{fill:#b9ae83}.misc,.chopper{fill:#4a4f4b}.rock{fill:#434846}\
.floor{fill:#a08a70}",
        "lighthouse" => "\
.tarmac{fill:#a08263}.gravel,.wood{fill:#cbbd93}.danger{fill-opacity:.55}",
        "interchange" => "\
.land{fill:#2f4d3c}.water{fill:#3f7391}.structure{fill:#5a6d74}.building{fill:#7f939b;stroke:#16211c}.floor{fill:#6b7f88}.cement{fill:#52625c}\
.rock{fill:#1f2f28}.road_tarmac{stroke:#8c9a92}.road_gravel{stroke:#7d8263}.railroad{stroke:#8c9a92}.fence{stroke:#6d8375}",
        "factory" => "\
.floor{fill:#8d8f8a}#Ground_Floor .floor{fill:#9a9c97}.building{fill:#5a5d59;stroke:#232422;stroke-width:.2}.cement{fill:#7d8b63}.stairs{fill:#d6d8d0}\
.wall{fill:#1b1c1b}",
        "terminal" => "\
.water{fill:#34465a}.land{fill:#4b6354}.trees{fill:#3b5044}.cement{fill:#85888a}.building{fill:#c2c5c4;stroke:#2a2e33}.locked{fill:#4a4e53}\
.road_tarmac{stroke:#a4a7a8}.railroad{stroke:#3c4046}.rock{fill:#3a4046}",
        "ground-zero" => "\
.land{fill:#4a8a62}.water{fill:#4f9fc4}.cement{fill:#4a4d4e}.tarmac{fill:#35383b}.building{fill:#232629;stroke:#cfc79d;stroke-width:1.1}\
.floor{fill:#7b7a6b}.map_border{stroke:#cfc79d;stroke-width:1.4}.shadow{fill:#000;fill-opacity:.25}",
        "streets-of-tarkov" => "\
.land{fill:#5f8a63}.cement{fill:#6b6d6b}.tarmac{fill:#4a4c4c}.gravel{fill:#8d8468}.building{stroke:#232624}\
.floor{fill:#efe9d8;fill-opacity:.22}",
        _ => "",
    }
}

/// Un color por barrio de Streets, como en la wiki: izquierda, arriba, derecha y abajo, de 0 a 1.
/// Se pinta cada uno aparte: con un patrón, resvg tarda el triple.
const DISTRICTS: [([f32; 4], &str); 4] = [
    ([0.0, 0.0, 0.52, 0.655], ".building{fill:#66b98d}"),
    ([0.52, 0.0, 1.0, 0.601], ".building{fill:#6da9d2}"),
    ([0.52, 0.601, 1.0, 1.0], ".building{fill:#d99658}"),
    ([0.0, 0.655, 0.52, 1.0], ".building{fill:#c8698c}"),
];

/// Lado mayor de un plano: aguanta el zoom y lo admite cualquier tarjeta gráfica.
const PLAN_SIDE: f32 = 4096.0;
/// Lado mayor del plano de un solo sitio.
const PART_SIDE: f32 = 3072.0;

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

/// `layer`: la capa que se resalta sobre el resto apagado o, con un guion delante, la que se quita.
/// `part`: el trozo que se dibuja, de 0 a 1: izquierda, arriba, derecha y abajo.
fn plan(slug: &str, svg: &str, layer: &str, part: Option<[f32; 4]>) -> Option<ColorImage> {
    use resvg::{tiny_skia, usvg};
    let styles = regex::Regex::new(r"(?s)<style\b.*?</style>").ok()?;
    let clean = styles.replace_all(svg, "");
    let open = clean.find("<svg")?;
    let at = open + clean[open..].find('>')? + 1;
    let extra = match layer.strip_prefix('-') {
        Some(gone) => format!("#{gone}{{display:none}}"),
        None if layer.is_empty() => String::new(),
        None => format!("svg>g{{opacity:.3}}#{layer}{{display:inline;opacity:1;fill-opacity:1}}"),
    };
    // Un plano no puede abrir otros archivos del ordenador.
    let closed = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver { resolve_data: Box::new(|_, _, _, _| None), resolve_string: Box::new(|_, _, _| None) },
    };
    let (head, body) = clean.split_at(at);
    let tree = |css: &str| {
        let svg = format!("{head}<style>{PLAN_CSS}{}{css}{extra}</style>{body}", tones(slug));
        usvg::Tree::from_str(&svg, &usvg::Options::default(), &closed).ok()
    };
    let all = tree("")?.size();
    let [a, b, c, d] = part.unwrap_or([0.0, 0.0, 1.0, 1.0]);
    let (w, h) = (all.width() * (c - a), all.height() * (d - b));
    let k = if part.is_some() { PART_SIDE } else { PLAN_SIDE } / w.max(h);
    let mut out = tiny_skia::Pixmap::new((w * k).round() as u32, (h * k).round() as u32)?;
    let look = tiny_skia::Transform::from_scale(k, k).post_translate(-a * all.width() * k, -b * all.height() * k);
    if slug == "streets-of-tarkov" {
        for ([a, b, c, d], css) in DISTRICTS {
            let on = |share: f32, side: u32| (share * side as f32).round() as u32;
            let (x, y) = (on(a, out.width()), on(b, out.height()));
            let mut piece = tiny_skia::Pixmap::new(on(c, out.width()) - x, on(d, out.height()) - y)?;
            resvg::render(&tree(css)?, look.post_translate(-(x as f32), -(y as f32)), &mut piece.as_mut());
            out.draw_pixmap(x as i32, y as i32, piece.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        }
    } else {
        resvg::render(&tree("")?, look, &mut out.as_mut());
    }
    Some(ColorImage::from_rgba_premultiplied([out.width() as usize, out.height() as usize], out.data()))
}

fn show(i: &image::RgbaImage) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i)
}

/// Un plano en losas, en grises como los de la wiki; el rompehielos, en azul.
fn tiles(agent: &ureq::Agent, key: &str) -> Option<ColorImage> {
    let (range, url) = key.strip_prefix(TILES)?.split_once(':')?;
    let mut out = cached(&format!("losas2-{}", store::hash(key)), || mosaic(agent, url, TILE_ZOOM, range))?;
    let ramp = if url.contains("icebreaker") { [(24.0, 170.0), (30.0, 186.0), (40.0, 210.0)] } else { [(20.0, 196.0), (21.0, 197.0), (23.0, 194.0)] };
    for p in out.pixels_mut() {
        let light = (0.3 * f32::from(p[0]) + 0.59 * f32::from(p[1]) + 0.11 * f32::from(p[2])) / 255.0;
        let k = light.powf(0.75);
        for (c, (dark, pale)) in ramp.into_iter().enumerate() {
            p[c] = (dark + (pale - dark) * k) as u8;
        }
    }
    Some(show(&out))
}

/// Las salas de una planta, dibujadas como el resto del plano.
fn rooms(agent: &ureq::Agent, key: &str) -> Option<ColorImage> {
    let (range, url) = key.strip_prefix(ROOMS)?.split_once(':')?;
    cached(&format!("salas-{}", store::hash(key)), || Some(draw(&mosaic(agent, url, ROOMS_ZOOM, range)?))).map(|i| show(&i))
}

/// Pasa una foto vista desde arriba a suelo y paredes. En las fotos, lo que no es sala es
/// transparente o negro.
fn draw(photo: &image::RgbaImage) -> image::RgbaImage {
    const SPECK: usize = 40;
    let (w, h) = (photo.width() as usize, photo.height() as usize);
    let mut floor: Vec<bool> = photo.pixels()
        .map(|p| p[3] > 128 && 0.3 * f32::from(p[0]) + 0.59 * f32::from(p[1]) + 0.11 * f32::from(p[2]) > 14.0).collect();
    // Las manchas pequeñas son objetos y sombras: toman lo que tienen alrededor.
    let mut seen = vec![false; w * h];
    let (mut todo, mut blob) = (Vec::new(), Vec::new());
    for start in 0..w * h {
        if seen[start] {
            continue;
        }
        let kind = floor[start];
        blob.clear();
        todo.push(start);
        seen[start] = true;
        while let Some(i) = todo.pop() {
            if blob.len() < SPECK {
                blob.push(i);
            }
            let (x, y) = (i % w, i / w);
            for (ok, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < w, i + 1), (y > 0, i.wrapping_sub(w)), (y + 1 < h, i + w)] {
                if ok && !seen[j] && floor[j] == kind {
                    seen[j] = true;
                    todo.push(j);
                }
            }
        }
        if blob.len() < SPECK {
            blob.iter().for_each(|i| floor[*i] = !kind);
        }
    }
    // La pared rodea cada sala con dos puntos: entre dos salas, la llena entera.
    image::RgbaImage::from_fn(w as u32, h as u32, |x, y| {
        let (x, y) = (x as usize, y as usize);
        if floor[y * w + x] {
            return image::Rgba([222, 206, 128, 255]);
        }
        let near = (y.saturating_sub(2)..(y + 3).min(h)).any(|v| (x.saturating_sub(2)..(x + 3).min(w)).any(|u| floor[v * w + u]));
        image::Rgba(if near { [44, 41, 33, 255] } else { [0; 4] })
    })
}

/// La imagen guardada con ese nombre o, si no está, la que salga de `make`.
fn cached(name: &str, make: impl FnOnce() -> Option<image::RgbaImage>) -> Option<image::RgbaImage> {
    let path = tarkovdev::plans_dir().join(format!("{name}.png"));
    if let Some(i) = fs::read(&path).ok().and_then(|b| image::load_from_memory(&b).ok()) {
        return Some(i.to_rgba8());
    }
    let out = make()?;
    let mut png = std::io::Cursor::new(Vec::new());
    if out.write_to(&mut png, image::ImageFormat::Png).is_ok() {
        let _ = store::write(&path, png.get_ref());
    }
    Some(out)
}

/// Junta las losas de un trozo del mapa.
fn mosaic(agent: &ureq::Agent, url: &str, zoom: u32, range: &str) -> Option<image::RgbaImage> {
    const SIDE: u32 = 256;
    let range: Vec<u32> = range.split(',').filter_map(|n| n.parse().ok()).collect();
    let [x0, y0, x1, y1] = range[..] else { return None };
    if x1 <= x0 || y1 <= y0 || (x1 - x0).max(y1 - y0) > 16 {
        return None;
    }
    let all: Vec<(u32, u32)> = (x0..x1).flat_map(|x| (y0..y1).map(move |y| (x, y))).collect();
    // `Ok(None)`: esa losa está vacía. Un fallo de red no puede dejar guardado un plano a medias.
    let one = |(x, y): (u32, u32)| -> Result<Option<image::RgbaImage>, ()> {
        let url = url.replace("{z}", &zoom.to_string()).replace("{x}", &x.to_string()).replace("{y}", &y.to_string());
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
    found.then_some(out)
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

    /// Un dibujo de 100 por 100: suelo a la izquierda, un edificio a la derecha y otra planta encima.
    const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><style>.land{fill:red}</style>
        <g id="Ground_Level"><rect class="land" width="50" height="100"/></g><g id="First_Floor"><rect class="floor" x="50" width="50" height="100"/></g>
        <g id="Second_Floor"><rect class="water" width="100" height="100"/></g></svg>"#;

    fn dot(img: &ColorImage, x: f32, y: f32) -> egui::Color32 {
        let [w, h] = img.resolution();
        img.pixels()[(y * h as f32) as usize * w + (x * w as f32) as usize]
    }

    #[test]
    fn plans_have_their_own_colours_and_floors() {
        let rgb = egui::Color32::from_rgb;
        let main = plan("customs", SVG, "", None).unwrap();
        assert_eq!((dot(&main, 0.2, 0.5), dot(&main, 0.8, 0.5)), (rgb(0x6f, 0x93, 0x6e), rgb(0xd8, 0xcd, 0xb4)));
        assert_eq!(dot(&plan("interchange", SVG, "", None).unwrap(), 0.2, 0.5), rgb(0x2f, 0x4d, 0x3c));
        let wide = SVG.replace("land", "building");
        assert_eq!(dot(&plan("streets-of-tarkov", &wide, "", None).unwrap(), 0.2, 0.9), rgb(0xc8, 0x69, 0x8c));
        assert_eq!(dot(&plan("streets-of-tarkov", &wide, "", None).unwrap(), 0.2, 0.1), rgb(0x66, 0xb9, 0x8d));
        assert_eq!(dot(&plan("customs", SVG, "-First_Floor", None).unwrap(), 0.8, 0.5).a(), 0);
        assert_eq!(dot(&plan("customs", SVG, "Second_Floor", None).unwrap(), 0.8, 0.5), rgb(0x5a, 0x9c, 0xc6));
    }

    #[test]
    fn a_part_of_a_plan_is_cut_out() {
        let part = plan("customs", SVG, "", Some([0.4, 0.0, 0.6, 0.1])).unwrap();
        assert_eq!(part.resolution(), [3072, 1536]);
        assert_ne!(dot(&part, 0.45, 0.5), dot(&part, 0.55, 0.5));
        assert_eq!(dot(&part, 0.1, 0.5), dot(&part, 0.45, 0.5));
    }

    #[test]
    fn photos_become_floors_and_walls() {
        // Dos salas con una pared negra entre medias, una mancha en el suelo y nada alrededor.
        let photo = image::RgbaImage::from_fn(60, 40, |x, y| {
            let room = (10..50).contains(&x) && (10..30).contains(&y) && !(29..32).contains(&x);
            let speck = (15..18).contains(&x) && (15..18).contains(&y);
            image::Rgba(if room && !speck { [120, 100, 80, 255] } else { [0, 0, 0, if speck { 255 } else { 0 }] })
        });
        let out = draw(&photo);
        let (floor, wall) = ([222, 206, 128, 255], [44, 41, 33, 255]);
        assert_eq!((out[(16, 16)].0, out[(40, 20)].0), (floor, floor));
        assert_eq!((out[(30, 20)].0, out[(9, 20)].0, out[(5, 20)].0), (wall, wall, [0; 4]));
    }

    #[test]
    fn big_images_shrink_until_they_fit() {
        let img = ColorImage::filled([4096, 3439], egui::Color32::from_rgb(40, 80, 120));
        let small = fit(img, 2048);
        assert_eq!((small.resolution(), small.pixels().len(), small.pixels()[0]), ([2048, 1719], 2048 * 1719, egui::Color32::from_rgb(40, 80, 120)));
        assert_eq!(fit(ColorImage::filled([300, 1], egui::Color32::RED), 100).resolution(), [75, 1]);
    }
}
