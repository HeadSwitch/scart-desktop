//! mpv, eingebunden ueber libmpv. Das Bild entsteht auf der Grafikkarte und landet in einer Textur, die sich gross, klein oder
//! in einem eigenen Fenster zeigen laesst. Fehlt mpv auf dem Rechner, startet Scart trotzdem und sagt es beim Abspielen.

use crate::lang::tr;
use crate::say;
use eframe::{egui, glow, glow::HasContext};
use libloading::Library;
use std::ffi::{CStr, CString, c_char, c_double, c_int, c_void};
use std::path::Path;
use std::ptr::null_mut;
use std::time::{Duration, Instant};

type Handle = *mut c_void;

#[repr(C)]
struct Param {
    kind: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct GlInit {
    get_proc_address: extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    context: *mut c_void,
}

#[repr(C)]
struct Fbo {
    fbo: c_int,
    w: c_int,
    h: c_int,
    format: c_int,
}

#[repr(C)]
struct Event {
    id: c_int,
    error: c_int,
    reply: u64,
    data: *mut c_void,
}

/// Die Funktionen aus libmpv, die Scart braucht.
struct Api {
    _lib: Library,
    create: unsafe extern "C" fn() -> Handle,
    initialize: unsafe extern "C" fn(Handle) -> c_int,
    destroy: unsafe extern "C" fn(Handle),
    option: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    set: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    get: unsafe extern "C" fn(Handle, *const c_char, c_int, *mut c_void) -> c_int,
    get_text: unsafe extern "C" fn(Handle, *const c_char) -> *mut c_char,
    free: unsafe extern "C" fn(*mut c_void),
    command: unsafe extern "C" fn(Handle, u64, *const *const c_char) -> c_int,
    wait: unsafe extern "C" fn(Handle, c_double) -> *const Event,
    render_create: unsafe extern "C" fn(*mut Handle, Handle, *mut Param) -> c_int,
    render_callback: unsafe extern "C" fn(Handle, Option<extern "C" fn(*mut c_void)>, *mut c_void),
    render_update: unsafe extern "C" fn(Handle) -> u64,
    render: unsafe extern "C" fn(Handle, *mut Param) -> c_int,
    render_free: unsafe extern "C" fn(Handle),
}

/// Die Bibliothek von mpv verlangt vulkan-1.dll schon beim Laden. Die bringt der Grafiktreiber mit, und auf manchen Rechnern fehlt sie.
/// Scart zeichnet ueber OpenGL und braucht sie nicht, deshalb liegt fuer diesen Fall ein leerer Ersatz bei.
#[cfg(windows)]
fn without_vulkan() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    // SAFETY: Beide Dateien tun beim Laden nichts. Sie bleiben geladen, solange Scart laeuft.
    ONCE.call_once(|| unsafe {
        let real = Library::new("vulkan-1.dll");
        let lib = real.or_else(|_| Library::new(std::env::current_exe().unwrap_or_default().with_file_name("novulkan").join("vulkan-1.dll")));
        std::mem::forget(lib);
    });
}

impl Api {
    fn load() -> Option<Self> {
        // SAFETY: Die Namen und Formen stammen aus client.h und render.h von libmpv, beide Fassungen (1 und 2) sind darin gleich.
        unsafe {
            #[cfg(windows)]
            without_vulkan();
            let lib = ["libmpv.so.2", "libmpv.so.1", "libmpv.so", "libmpv-2.dll", "libmpv.dylib"].iter().find_map(|n| Library::new(n).ok())?;
            macro_rules! f { ($n:literal) => { *lib.get(concat!($n, "\0").as_bytes()).ok()? }; }
            Some(Api {
                create: f!("mpv_create"), initialize: f!("mpv_initialize"), destroy: f!("mpv_terminate_destroy"), option: f!("mpv_set_option_string"), set: f!("mpv_set_property_string"),
                get: f!("mpv_get_property"), get_text: f!("mpv_get_property_string"), free: f!("mpv_free"), command: f!("mpv_command_async"), wait: f!("mpv_wait_event"),
                render_create: f!("mpv_render_context_create"), render_callback: f!("mpv_render_context_set_update_callback"), render_update: f!("mpv_render_context_update"),
                render: f!("mpv_render_context_render"), render_free: f!("mpv_render_context_free"), _lib: lib,
            })
        }
    }

    fn start(&self, options: &[(&str, &str)]) -> Option<Handle> {
        // SAFETY: Alle Texte leben bis nach dem Aufruf, mpv kopiert sie.
        unsafe {
            let h = (self.create)();
            if h.is_null() {
                return None;
            }
            for (k, v) in options {
                (self.option)(h, text(k).as_ptr(), text(v).as_ptr());
            }
            if (self.initialize)(h) < 0 {
                (self.destroy)(h);
                return None;
            }
            Some(h)
        }
    }

    fn command(&self, h: Handle, args: &[&str]) {
        let all: Vec<CString> = args.iter().map(|a| text(a)).collect();
        let mut list: Vec<*const c_char> = all.iter().map(|a| a.as_ptr()).collect();
        list.push(null_mut());
        // SAFETY: Die Liste endet mit null, mpv kopiert sie.
        unsafe { (self.command)(h, 0, list.as_ptr()) };
    }
}

fn text(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap()
}

/// Fuer mpv zaehlt ein Pfad, der mit "-" beginnt oder "://" enthaelt, sonst als etwas anderes.
pub fn place(p: &Path) -> String {
    std::path::absolute(p).unwrap_or_else(|_| p.into()).to_string_lossy().into_owned()
}

#[derive(Clone, PartialEq, Debug)]
pub struct Track {
    pub id: i64,
    pub name: String,
    pub on: bool,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Status {
    pub position: f64,
    pub duration: f64,
    pub paused: bool,
    pub volume: f64,
    pub muted: bool,
    pub ended: bool,
    /// Liess sich nicht oeffnen, oder die Verbindung ist weg.
    pub failed: bool,
    /// Das Bild gehoert schon zum neuen Video und nicht mehr zum vorigen.
    pub shown: bool,
    pub speed: f64,
    pub loading: bool,
    pub audio: Vec<Track>,
    pub texts: Vec<Track>,
}

struct Screen {
    texture: glow::Texture,
    fbo: glow::Framebuffer,
    size: [i32; 2],
    id: egui::TextureId,
}

pub struct Mpv {
    api: Api,
    h: Handle,
    render: Handle,
    screen: Option<Screen>,
    pub status: Status,
    /// Nach einem Sprung meldet mpv kurz noch die alte Stelle.
    aimed: Option<(f64, Instant)>,
    tracks_at: Option<Instant>,
    lifted: bool,
    broken: bool,
    started: bool,
    _wake: Box<egui::Context>,
}

type Loader<'a> = &'a dyn Fn(&CStr) -> *const c_void;

extern "C" fn find(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: ctx zeigt auf den Lader aus [Mpv::new], der bis zum Ende von render_create lebt. Nur so lange fragt mpv.
    unsafe { (*(ctx as *const Loader))(CStr::from_ptr(name)) as *mut c_void }
}

extern "C" fn wake(ctx: *mut c_void) {
    // SAFETY: Zeigt auf _wake, das erst nach render_free verschwindet.
    unsafe { (*(ctx as *const egui::Context)).request_repaint() }
}

impl Mpv {
    pub fn new(ctx: &egui::Context, gl: &glow::Context, loader: Loader) -> Option<Self> {
        let api = Api::load()?;
        let audio = std::env::var("SCART_AO").unwrap_or_default();
        let mut options = vec![("vo", "libmpv"), ("hwdec", "auto-copy-safe"), ("ytdl", "no"), ("load-scripts", "no"), ("user-agent", "Scart"), ("alang", own_language()),
            // Puffer fuers Netz, klein genug, um den Speicher nicht zu fuellen.
            ("demuxer-max-bytes", "96MiB"), ("demuxer-max-back-bytes", "24MiB"), ("network-timeout", "20"), ("stream-lavf-o", "reconnect=1,reconnect_streamed=1,reconnect_delay_max=5"),
            // mpv prueft Zertifikate sonst nicht, und hier gehen Zugangsdaten durch.
            ("tls-verify", "yes"), ("keep-open", "yes"), ("osc", "no"), ("input-default-bindings", "no"), ("terminal", "no"), ("sub-auto", "fuzzy"), ("sub-font-size", "44"), ("audio-client-name", "Scart")];
        if let Some(ca) = ["/etc/ssl/certs/ca-certificates.crt", "/etc/pki/tls/certs/ca-bundle.crt", "/etc/ssl/ca-bundle.pem", "/etc/ssl/cert.pem"].iter().find(|p| Path::new(p).exists()) { options.push(("tls-ca-file", ca)) }
        if !audio.is_empty() { options.push(("ao", &audio)) }
        // SAFETY: Fragt nur einen Namen ab.
        let card = unsafe { gl.get_parameter_string(glow::RENDERER) }.to_lowercase();
        // Ohne Grafikkarte rechnet der Prozessor das Bild. Das schnelle Profil entlastet ihn, und mit dem ueblichen bleibt das Bild
        // unter Mesa 25 manchmal schwarz, auch in mpv selbst.
        if ["llvmpipe", "softpipe", "swrast"].iter().any(|n| card.contains(n)) { options.push(("profile", "fast")) }
        let h = api.start(&options)?;
        let wake_ctx = Box::new(ctx.clone());
        let mut render = null_mut();
        // SAFETY: Der GL-Kontext ist beim Start aktiv, alle Angaben leben bis nach dem Aufruf.
        let done = unsafe {
            let mut init = GlInit { get_proc_address: find, context: &loader as *const Loader as *mut c_void };
            let mut params = [
                Param { kind: 1, data: c"opengl".as_ptr() as *mut c_void },
                Param { kind: 2, data: &mut init as *mut GlInit as *mut c_void },
                Param { kind: 0, data: null_mut() },
            ];
            let done = (api.render_create)(&mut render, h, params.as_mut_ptr());
            if done >= 0 { (api.render_callback)(render, Some(wake), &*wake_ctx as *const egui::Context as *mut c_void) }
            done
        };
        if done < 0 {
            // SAFETY: h kommt von create und wird danach nicht mehr benutzt.
            unsafe { (api.destroy)(h) };
            return None;
        }
        Some(Mpv { api, h, render, screen: None, status: Status { volume: 100.0, speed: 1.0, ..Default::default() }, aimed: None, tracks_at: None, lifted: false, broken: false, started: false, _wake: wake_ctx })
    }

    /// Malt das aktuelle Bild in der gewuenschten Groesse und gibt die Textur dazu.
    pub fn picture(&mut self, frame: &mut eframe::Frame, w: i32, h: i32) -> Option<egui::TextureId> {
        let gl = frame.gl()?.clone();
        let (w, h) = (w.clamp(16, 7680), h.clamp(16, 4320));
        // SAFETY: Laeuft im Zeichenfaden mit aktivem GL-Kontext.
        unsafe {
            if self.screen.is_none() {
                let (texture, fbo) = (gl.create_texture().ok()?, gl.create_framebuffer().ok()?);
                self.screen = Some(Screen { texture, fbo, size: [0, 0], id: frame.register_native_glow_texture(texture) });
            }
            let s = self.screen.as_mut()?;
            let resized = s.size != [w, h];
            if resized {
                s.size = [w, h];
                gl.bind_texture(glow::TEXTURE_2D, Some(s.texture));
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w, h, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
                for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
                }
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(s.fbo));
                gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(s.texture), 0);
            }
            if (self.api.render_update)(self.render) & 1 != 0 || resized {
                clean(&gl);
                let mut fbo = Fbo { fbo: s.fbo.0.get() as c_int, w, h, format: 0 };
                let (mut flip, mut block): (c_int, c_int) = (0, 0);
                let mut params = [
                    Param { kind: 3, data: &mut fbo as *mut Fbo as *mut c_void },
                    Param { kind: 4, data: &mut flip as *mut c_int as *mut c_void },
                    Param { kind: 12, data: &mut block as *mut c_int as *mut c_void },
                    Param { kind: 0, data: null_mut() },
                ];
                (self.api.render)(self.render, params.as_mut_ptr());
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            Some(s.id)
        }
    }

    fn number(&self, name: &str) -> Option<f64> {
        let mut v = 0.0f64;
        // SAFETY: Format 5 ist eine Kommazahl, v bietet dafuer Platz.
        (unsafe { (self.api.get)(self.h, text(name).as_ptr(), 5, &mut v as *mut f64 as *mut c_void) } >= 0).then_some(v)
    }

    fn string(&self, name: &str) -> Option<String> {
        // SAFETY: mpv gibt einen eigenen Text zurueck, der mit mpv_free wieder freikommt.
        unsafe {
            let p = (self.api.get_text)(self.h, text(name).as_ptr());
            if p.is_null() {
                return None;
            }
            let s = CStr::from_ptr(p).to_string_lossy().into_owned();
            (self.api.free)(p as *mut c_void);
            Some(s)
        }
    }

    /// Holt den Stand, einmal je Bild der Oberflaeche.
    pub fn read(&mut self) {
        // SAFETY: Ereignisse nur abholen, sonst laeuft ihre Schlange voll.
        unsafe {
            loop {
                let e = &*(self.api.wait)(self.h, 0.0);
                match e.id {
                    0 => break,
                    // Ende der Datei, der Grund steht als erste Zahl in den Daten. 4 heisst Fehler.
                    7 if !e.data.is_null() && *(e.data as *const c_int) == 4 => self.broken = true,
                    8 => self.broken = false,
                    21 => self.started = true,
                    _ => {}
                }
            }
        }
        let at = self.number("time-pos").unwrap_or(0.0);
        if self.aimed.is_some_and(|(to, since)| (at - to).abs() < 1.5 || since.elapsed() > Duration::from_secs(2)) { self.aimed = None }
        let tracks = self.tracks_at.is_none_or(|t| t.elapsed() > Duration::from_millis(700));
        let yes = |n: &str| self.string(n).as_deref() == Some("yes");
        let (audio, texts) = if tracks { (self.tracks("audio"), self.tracks("sub")) } else { (self.status.audio.clone(), self.status.texts.clone()) };
        self.status = Status {
            position: self.aimed.map_or(at, |a| a.0), duration: self.number("duration").unwrap_or(0.0), paused: yes("pause"), volume: self.number("volume").unwrap_or(100.0), muted: yes("mute"),
            ended: yes("eof-reached"), failed: self.broken, shown: self.started, speed: self.number("speed").unwrap_or(1.0), loading: yes("paused-for-cache") || yes("seeking"),
            audio, texts,
        };
        if tracks { self.tracks_at = Some(Instant::now()) }
    }

    fn tracks(&self, kind: &str) -> Vec<Track> {
        (0..self.number("track-list/count").unwrap_or(0.0) as i64).filter(|i| self.string(&format!("track-list/{i}/type")).as_deref() == Some(kind)).map(|i| {
            let at = |n: &str| self.string(&format!("track-list/{i}/{n}")).filter(|s| !s.is_empty());
            let id = at("id").and_then(|s| s.parse().ok()).unwrap_or(0);
            let parts: Vec<String> = [at("lang").map(|l| language(&l)), at("title"), at("demux-channel-count").and_then(|c| match c.as_str() { "6" => Some("5.1".into()), "8" => Some("7.1".into()), _ => None })].into_iter().flatten().collect();
            Track { id, name: if parts.is_empty() { say!("Track {id}", "Spur {id}") } else { parts.join(", ") }, on: at("selected").as_deref() == Some("yes") }
        }).collect()
    }

    fn set(&self, name: &str, value: &str) {
        // SAFETY: Beide Texte leben bis nach dem Aufruf.
        unsafe { (self.api.set)(self.h, text(name).as_ptr(), text(value).as_ptr()) };
    }

    pub fn play(&mut self, address: &str, from: f64) {
        self.broken = false;
        self.started = false;
        self.set("start", &format!("{from:.1}"));
        self.set("pause", "no");
        self.set("speed", "1");
        self.api.command(self.h, &["loadfile", address]);
        self.aimed = None;
        self.tracks_at = None;
        self.status = Status { volume: self.status.volume, speed: 1.0, ..Default::default() };
    }

    pub fn pause(&mut self, on: bool) {
        if !on && self.status.ended { self.seek(0.0) }
        self.set("pause", if on { "yes" } else { "no" });
    }

    pub fn toggle(&mut self) {
        self.pause(!self.status.paused && !self.status.ended)
    }

    pub fn seek(&mut self, to: f64) {
        let to = to.clamp(0.0, (self.status.duration - 0.5).max(0.0));
        self.aimed = Some((to, Instant::now()));
        self.status.position = to;
        self.api.command(self.h, &["seek", &format!("{to:.3}"), "absolute"]);
    }

    pub fn skip(&mut self, by: f64) {
        self.seek(self.status.position + by)
    }

    pub fn volume(&mut self, v: f64) {
        self.set("mute", "no");
        self.set("volume", &format!("{:.0}", v.clamp(0.0, 100.0)));
    }

    pub fn mute(&self) {
        self.set("mute", if self.status.muted { "no" } else { "yes" })
    }

    pub fn speed(&self, v: f64) {
        self.set("speed", &format!("{:.2}", v.clamp(0.25, 3.0)))
    }

    pub fn audio(&mut self, id: i64) {
        self.set("aid", &id.to_string());
        self.tracks_at = None;
    }

    pub fn text(&mut self, id: Option<i64>) {
        self.set("sid", &id.map_or("no".into(), |i| i.to_string()));
        self.tracks_at = None;
    }

    pub fn subtitle(&mut self, path: &Path) {
        self.api.command(self.h, &["sub-add", &place(path), "select"]);
        self.tracks_at = None;
    }

    /// Hebt die Untertitel ueber die Bedienung, solange sie zu sehen ist.
    pub fn lift(&mut self, on: bool) {
        if self.lifted != on {
            self.lifted = on;
            self.set("sub-pos", if on { "86" } else { "100" });
        }
    }

    /// Nimmt ab dem naechsten Video die Tonspur in der Sprache der App.
    pub fn speak(&self) {
        self.set("alang", own_language());
    }

    pub fn step(&self, back: bool) {
        self.api.command(self.h, &[if back { "frame-back-step" } else { "frame-step" }])
    }

    pub fn stop(&mut self) {
        self.started = false;
        self.api.command(self.h, &["stop"]);
        self.status = Status { volume: self.status.volume, speed: 1.0, ..Default::default() };
    }
}

/// mpv verlaesst sich darauf, dass GL im Grundzustand ist (render_gl.h). Die Oberflaeche laesst aber ihre Einstellungen stehen.
unsafe fn clean(gl: &glow::Context) {
    // SAFETY: Reine Zustandswechsel im aktiven Kontext.
    unsafe {
        for what in [glow::BLEND, glow::SCISSOR_TEST, glow::DEPTH_TEST, glow::STENCIL_TEST, glow::CULL_FACE, glow::FRAMEBUFFER_SRGB] { gl.disable(what) }
        gl.color_mask(true, true, true, true);
        gl.use_program(None);
        gl.bind_vertex_array(None);
        gl.bind_buffer(glow::ARRAY_BUFFER, None);
        gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, None);
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, None);
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        // SAFETY: Erst die Ausgabe, dann mpv selbst, so verlangt es render.h.
        unsafe {
            (self.api.render_callback)(self.render, None, null_mut());
            (self.api.render_free)(self.render);
            (self.api.destroy)(self.h);
        }
    }
}

/// Holt ein Standbild aus einem Video, ein Stueck nach dem Anfang. Laeuft neben der Oberflaeche.
pub fn still(video: &Path, to: &Path) -> bool {
    let Some(api) = Api::load() else { return false };
    let dir = to.with_extension("tmp");
    let _ = std::fs::create_dir_all(&dir);
    let out = dir.to_string_lossy().into_owned();
    let Some(h) = api.start(&[
        ("vo", "image"), ("vo-image-format", "jpg"), ("vo-image-outdir", &out), ("frames", "1"), ("start", "12%"), ("ao", "null"), ("aid", "no"), ("sid", "no"), ("vf", "scale=640:-2"), ("hwdec", "no"), ("terminal", "no"), ("ytdl", "no"),
    ]) else { return false };
    api.command(h, &["loadfile", &place(video)]);
    let since = Instant::now();
    // SAFETY: h lebt bis zum Ende dieser Schleife. Ereignis 7 ist das Ende der Datei.
    unsafe {
        while since.elapsed() < Duration::from_secs(20) && (*(api.wait)(h, 1.0)).id != 7 {}
        (api.destroy)(h);
    }
    let made = std::fs::read_dir(&dir).ok().and_then(|mut d| d.next()?.ok()).is_some_and(|f| std::fs::rename(f.path(), to).is_ok());
    let _ = std::fs::remove_dir_all(dir);
    made
}

fn own_language() -> &'static str {
    tr("en,eng", "de,deu,ger")
}

fn language(code: &str) -> String {
    let c = code.split('-').next().unwrap_or(code).to_lowercase();
    match c.as_str() {
        "de" | "deu" | "ger" => tr("German", "Deutsch"), "en" | "eng" => tr("English", "Englisch"), "fr" | "fra" | "fre" => tr("French", "Französisch"), "es" | "spa" => tr("Spanish", "Spanisch"), "it" | "ita" => tr("Italian", "Italienisch"), "ja" | "jpn" => tr("Japanese", "Japanisch"),
        "tr" | "tur" => tr("Turkish", "Türkisch"), "ru" | "rus" => tr("Russian", "Russisch"), "pl" | "pol" => tr("Polish", "Polnisch"), "nl" | "nld" | "dut" => tr("Dutch", "Niederländisch"), "pt" | "por" => tr("Portuguese", "Portugiesisch"), "ko" | "kor" => tr("Korean", "Koreanisch"),
        "zh" | "zho" | "chi" => tr("Chinese", "Chinesisch"), "ar" | "ara" => tr("Arabic", "Arabisch"), "sv" | "swe" => tr("Swedish", "Schwedisch"), "da" | "dan" => tr("Danish", "Dänisch"), "cs" | "ces" | "cze" => tr("Czech", "Tschechisch"), "und" => tr("Unknown", "Unbekannt"),
        _ => return code.to_owned(),
    }.into()
}
