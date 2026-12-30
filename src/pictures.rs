//! Laedt Bilder neben der Oberflaeche, damit beim Rollen nichts stockt.

use crate::cloud::HTTP;
use crate::library::{Pic, cache};
use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};
use image::imageops::FilterType;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};

macro_rules! art { ($($n:literal),*) => { [$(($n, include_bytes!(concat!("../assets/art/", $n)) as &[u8])),*] }; }

static ART: [(&str, &[u8]); 36] = art![
    "b-1.jpg", "b-2.jpg", "b-3.jpg", "b-4.jpg", "b-5.jpg", "b-6.jpg", "b-7.jpg", "b-8.jpg", "b-9.jpg", "b-10.jpg", "b-11.jpg", "b-12.jpg", "b-20.jpg", "b-21.jpg", "b-22.jpg", "p-1.jpg", "p-2.jpg", "p-3-de.jpg", "p-3-en.jpg", "p-4-de.jpg", "p-4-en.jpg", "p-5-de.jpg", "p-5-en.jpg", "p-6.jpg", "p-7.jpg", "p-8-de.jpg", "p-8-en.jpg", "p-9-de.jpg", "p-9-en.jpg", "p-10.jpg", "p-11-de.jpg", "p-11-en.jpg", "p-12.jpg", "p-20.jpg", "p-21.jpg", "p-22.jpg"
];

pub struct Picture {
    pub main: TextureHandle,
    /// Winzig gerechnet. Gross gezogen wird daraus ein weicher Schein.
    pub glow: TextureHandle,
    pub born: f64,
    used: f64,
    bytes: usize,
}

enum Slot {
    Wanted,
    Ready(Picture),
    Missing,
}

enum Made {
    Done(Box<(ColorImage, ColorImage)>),
    Broken,
    /// Schon wieder aus dem Bild, bevor es an die Reihe kam.
    Skipped,
}

/// Was noch zu laden ist. Das Neueste zuerst, denn das ist gerade zu sehen.
type Queue = Arc<(Mutex<Vec<Pic>>, Condvar)>;

pub struct Pictures {
    slots: HashMap<Pic, Slot>,
    ask: Queue,
    done: Receiver<(Pic, Made)>,
}

fn convert(img: &image::RgbImage) -> ColorImage {
    ColorImage::from_rgb([img.width() as usize, img.height() as usize], img)
}

/// Holt ein Bild aus dem Netz und hebt es auf.
fn download(url: &str) -> Option<Vec<u8>> {
    let mut h = DefaultHasher::new();
    url.hash(&mut h);
    let file = cache().join("bilder").join(format!("{:016x}.bild", h.finish()));
    if let Ok(b) = std::fs::read(&file) {
        return Some(b);
    }
    let r = HTTP.get(url).config().max_redirects(5).timeout_global(Some(std::time::Duration::from_secs(20))).build().call().ok()?;
    let bytes = r.status().is_success().then(|| r.into_body().into_with_config().limit(12 << 20).read_to_vec().ok()).flatten()?;
    std::fs::create_dir_all(file.parent()?).ok()?;
    let _ = std::fs::write(file, &bytes);
    Some(bytes)
}

/// Haelt den Zwischenspeicher auf der Platte unter 400 MB, das Aelteste geht zuerst.
fn prune() {
    let Ok(dir) = std::fs::read_dir(cache().join("bilder")) else { return };
    let mut all: Vec<_> = dir.flatten().filter_map(|e| e.metadata().ok().map(|m| (m.modified().ok(), m.len(), e.path()))).collect();
    let mut size: u64 = all.iter().map(|f| f.1).sum();
    all.sort();
    for (_, len, path) in all {
        if size < 400 << 20 { break }
        size -= len;
        let _ = std::fs::remove_file(path);
    }
}

/// Wo das Standbild eines Videos liegt. Aendert sich die Datei, gibt es ein neues.
fn still(video: &Path) -> PathBuf {
    let mut h = DefaultHasher::new();
    video.hash(&mut h);
    video.metadata().and_then(|m| m.modified()).ok().hash(&mut h);
    cache().join("bilder").join(format!("{:016x}.jpg", h.finish()))
}

fn load(pic: &Pic) -> Option<(ColorImage, ColorImage)> {
    let img = match pic {
        Pic::None => return None,
        Pic::Web(u) => image::load_from_memory(&download(u)?).ok()?,
        Pic::Demo(n) => image::load_from_memory(ART.iter().find(|(name, _)| name == n)?.1).ok()?,
        Pic::File(p) => image::load_from_memory(&std::fs::read(p).ok()?).ok()?,
        Pic::Still(video) => {
            let file = still(video);
            if !file.is_file() {
                std::fs::create_dir_all(file.parent()?).ok()?;
                if !crate::mpv::still(video, &file) {
                    return None;
                }
            }
            image::load_from_memory(&std::fs::read(file).ok()?).ok()?
        }
    };
    // Nicht groesser, als es je zu sehen ist: Das spart den meisten Speicher.
    let (w, h) = if img.width() > img.height() { (1280, 720) } else { (400, 600) };
    let img = if img.width() > w || img.height() > h { img.resize(w, h, FilterType::Triangle) } else { img };
    // Logos von Sendern sind oft durchsichtig.
    let img = if img.color().has_alpha() { over_dark(&img.to_rgba8()) } else { img.to_rgb8() };
    let glow = image::imageops::resize(&image::imageops::thumbnail(&img, 64, 36), 16, 9, FilterType::Gaussian);
    Some((convert(&img), convert(&glow)))
}

fn over_dark(img: &image::RgbaImage) -> image::RgbImage {
    image::RgbImage::from_fn(img.width(), img.height(), |x, y| {
        let [r, g, b, a] = img.get_pixel(x, y).0;
        let mix = |c: u8, d: u8| ((c as u32 * a as u32 + d as u32 * (255 - a as u32)) / 255) as u8;
        image::Rgb([mix(r, 0x1A), mix(g, 0x1A), mix(b, 0x1D)])
    })
}

impl Pictures {
    pub fn new(ctx: &egui::Context) -> Self {
        let (send, done): (Sender<(Pic, Made)>, _) = channel();
        let ask: Queue = Default::default();
        std::thread::spawn(prune);
        for _ in 0..3 {
            let (ask, send, ctx) = (ask.clone(), send.clone(), ctx.clone());
            std::thread::spawn(move || {
                loop {
                    let (pic, old) = {
                        let mut q = ask.1.wait_while(ask.0.lock().unwrap(), |q| q.is_empty()).unwrap();
                        let pic = q.pop().unwrap();
                        // Mehr passt auf keinen Bildschirm. Was laenger wartet, ist laengst vorbeigerollt.
                        let far = q.len().saturating_sub(60);
                        (pic, q.drain(..far).collect::<Vec<_>>())
                    };
                    for p in old { let _ = send.send((p, Made::Skipped)); }
                    // Ein kaputtes Bild darf hoechstens fehlen.
                    let made = std::panic::catch_unwind(|| load(&pic)).ok().flatten().map_or(Made::Broken, |m| Made::Done(Box::new(m)));
                    if send.send((pic, made)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
        }
        Pictures { slots: HashMap::new(), ask, done }
    }

    /// Uebernimmt, was fertig ist.
    pub fn take(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        while let Ok((pic, made)) = self.done.try_recv() {
            let soft = TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR };
            let (main, glow) = match made {
                Made::Done(m) => *m,
                Made::Broken => { self.slots.insert(pic, Slot::Missing); continue }
                Made::Skipped => { self.slots.remove(&pic); continue }
            };
            let slot = Slot::Ready(Picture { bytes: main.pixels().len() * 4, main: ctx.load_texture("bild", main, soft), glow: ctx.load_texture("schein", glow, TextureOptions::LINEAR), born: now, used: now });
            self.slots.insert(pic, slot);
        }
        // Grosse Sammlungen sollen den Speicher nicht fuellen: Was laenger nicht zu sehen war, geht.
        let bytes: usize = self.slots.values().map(|s| if let Slot::Ready(p) = s { p.bytes } else { 0 }).sum();
        if bytes > 90 << 20 {
            let before = self.slots.len();
            self.slots.retain(|_, s| !matches!(s, Slot::Ready(p) if now - p.used > 4.0));
            if self.slots.len() < before { trim() }
        }
    }

    pub fn get(&mut self, pic: &Pic, now: f64) -> Option<&Picture> {
        if !self.slots.contains_key(pic) {
            self.slots.insert(pic.clone(), Slot::Wanted);
            self.ask.0.lock().unwrap().push(pic.clone());
            self.ask.1.notify_one();
        }
        match self.slots.get_mut(pic) {
            Some(Slot::Ready(p)) => {
                p.used = now;
                Some(p)
            }
            _ => None,
        }
    }

    pub fn missing(&self, pic: &Pic) -> bool {
        matches!(self.slots.get(pic), Some(Slot::Missing))
    }
}

/// Senkrechter Verlauf von durchsichtig nach Schwarz, als Textur, damit er sich an runde Ecken haelt.
pub fn shade(ctx: &egui::Context) -> TextureHandle {
    let rows = (0..64).map(|i| (i as f32 / 63.0).powf(1.4)).map(|a| Color32::from_black_alpha((a * 225.0) as u8)).collect();
    ctx.load_texture("verlauf", ColorImage::new([1, 64], rows), TextureOptions::LINEAR)
}

/// Gibt frei gewordenen Speicher wirklich ans System zurueck, glibc behielte ihn sonst.
pub fn trim() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: Ruft nur glibc, ohne Zeiger.
    unsafe {
        libc::malloc_trim(0);
    }
}
