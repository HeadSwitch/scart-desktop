//! Der Zustand des Fensters und alles, was man darin tun kann.

use crate::lang::tr;
use crate::say;
use crate::connect::Dialog;
use crate::library::{self, Episode, Home, Kind, Media, Store, Title, is_subtitle, is_video, plain, scan};
use crate::mpv::Mpv;
use crate::pictures::{Pictures, shade};
use crate::sources::{News, Sync, workers};
use crate::system::System;
use crate::theme::{self, Icon};
use crate::tmdb::Tmdb;
use crate::xtream::Program;
use eframe::egui::{self, Key, Modifiers, TextureHandle, ViewportCommand, WindowLevel, vec2};
use souvlaki::{MediaControlEvent, SeekDirection};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    Start,
    Movies,
    Series,
    Live,
    Favorites,
    Folder(usize),
    Cloud(usize),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort {
    Added,
    Name,
    Year,
    Genre,
    Length,
}

/// Wo der laufende Film zu sehen ist.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum View {
    Big,
    /// Klein in der Ecke, waehrend man weiterstoebert.
    Corner,
    /// Das ganze Fenster schrumpft auf den Film und bleibt vor allen anderen.
    Pinned,
}

#[derive(Clone, Debug)]
pub struct Now {
    pub name: String,
    pub sub: String,
    /// Unter welchem Schluessel die Stelle gemerkt wird.
    pub key: String,
    pub title: Option<String>,
    pub live: bool,
    /// Zum erneuten Versuchen.
    pub media: Option<Media>,
}

/// Die Titel einer Ansicht, einmal gefiltert und sortiert. Bei hunderttausend Titeln waere das in jedem Bild zu teuer.
#[derive(Default)]
pub struct Shown {
    of: Option<(Place, Sort, bool, Option<String>, bool, u64)>,
    pub list: Rc<Vec<Arc<Title>>>,
    /// Kein einziges Poster: Dann sind breite Bilder schoener.
    pub wide: bool,
    /// Wonach sich hier filtern laesst: Kategorien der Quelle oder Genres.
    pub groups: Rc<Vec<String>>,
    pub categories: bool,
}

pub struct Palette {
    pub found: (String, u64, Vec<Arc<Title>>),
    pub query: String,
    pub at: usize,
    pub fresh: bool,
}

pub struct App {
    pub store: Store,
    pub titles: Vec<Arc<Title>>,
    pub pictures: Pictures,
    pub shade: TextureHandle,
    pub mpv: Option<Mpv>,
    pub system: System,
    pub place: Place,
    pub sort: Sort,
    pub reverse: bool,
    pub genre: Option<String>,
    pub unseen: bool,
    pub chosen: Vec<String>,
    /// Von hier aus waehlt Umschalt einen Bereich.
    pub anchor: Option<String>,
    pub panel: bool,
    pub season: Option<u32>,
    pub now: Option<Now>,
    pub view: View,
    pub full: bool,
    pub palette: Option<Palette>,
    pub help: bool,
    pub toast: Option<(String, f64, bool)>,
    undo: Vec<Store>,
    pub shown: Shown,
    /// Zaehlt hoch, wenn sich Titel oder Markierungen aendern.
    pub rev: u64,
    pub index: HashMap<String, usize>,
    pub columns: usize,
    pub follow: bool,
    /// Wann zuletzt gewaehlt wurde und ob im Raster selbst.
    pub picked_at: (f64, bool),
    pub rolling: bool,
    /// Rechter Rand des Rasters, dort sitzt der kleine Player.
    pub edge: f32,
    pub moved: f64,
    pub scanning: usize,
    scans: Receiver<(PathBuf, Vec<Title>)>,
    scanned: Sender<(PathBuf, Vec<Title>)>,
    picked: Receiver<Picked>,
    pick: Sender<Picked>,
    saved: f64,
    demo: Option<PathBuf>,
    pub dialog: Option<Dialog>,
    pub tmdb: Tmdb,
    pub passes: HashMap<String, String>,
    pub sync: HashMap<String, Sync>,
    pub send: Sender<News>,
    pub inbox: Receiver<News>,
    pub jobs: Sender<Box<dyn FnOnce() + Send>>,
    pub asked: HashSet<String>,
    pub programs: HashMap<String, (u64, Vec<Program>)>,
    /// Laeuft los, sobald die Folgen da sind.
    pub pending: Option<String>,
    pub checked: f64,
    /// Fragt gerade nach einer neuen Version, und ob ihr Fenster offen ist.
    pub looking: bool,
    pub update_open: bool,
    /// Wann ein abgerissener Sender noch einmal versucht wird und zum wievielten Mal.
    retry: (f64, u32),
    last: String,
    /// Warum gerade nichts laeuft.
    pub trouble: Option<String>,
    old_size: Option<egui::Vec2>,
}

enum Picked {
    Folder(PathBuf),
    Video(PathBuf),
}

#[cfg(windows)]
fn window(cc: &eframe::CreationContext) -> Option<*mut std::ffi::c_void> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match cc.window_handle().ok()?.as_raw() { RawWindowHandle::Win32(w) => Some(w.hwnd.get() as *mut _), _ => None }
}

#[cfg(not(windows))]
fn window(_: &eframe::CreationContext) -> Option<*mut std::ffi::c_void> {
    None
}

impl App {
    pub fn new(cc: &eframe::CreationContext, files: Vec<PathBuf>) -> Self {
        theme::setup(&cc.egui_ctx);
        let store = Store::load();
        let (scanned, scans) = channel();
        let (send, inbox) = channel();
        let (pick, picked) = channel();
        let mut mpv = cc.get_proc_address.as_ref().zip(cc.gl.as_ref()).and_then(|(f, gl)| Mpv::new(&cc.egui_ctx, gl, &|name| f(name)));
        if let Some(m) = &mut mpv { m.volume(store.volume) }
        let mut app = App {
            titles: vec![], pictures: Pictures::new(&cc.egui_ctx), shade: shade(&cc.egui_ctx), mpv, system: System::new(&cc.egui_ctx, window(cc)), place: Place::Start, sort: Sort::Added, reverse: false, genre: None, unseen: false,
            chosen: vec![], anchor: None, panel: false, season: None, now: None, view: View::Big, full: false, palette: None, help: false, toast: None, undo: vec![], shown: Shown::default(), rev: 0, index: HashMap::new(), columns: 1, follow: false, picked_at: (0.0, false), edge: 0.0, rolling: false,
            moved: 0.0, scanning: 0, scans, scanned, send, inbox, jobs: workers(), dialog: None, tmdb: Tmdb::new(), passes: HashMap::new(), sync: HashMap::new(), asked: HashSet::new(), programs: HashMap::new(), pending: None, checked: 0.0, looking: false, update_open: false, retry: (0.0, 0), last: String::new(), trouble: None, picked, pick, saved: 0.0, demo: None, old_size: None, store,
        };
        app.examples();
        for f in app.store.folders.clone() { app.read(&f, &cc.egui_ctx) }
        app.wake_sources(&cc.egui_ctx);
        app.look_for_update(false, &cc.egui_ctx);
        app.open(&files, &cc.egui_ctx);
        app
    }

    pub fn examples(&mut self) {
        self.titles.retain(|t| t.home != Home::Demo);
        if self.store.examples { self.titles.splice(0..0, library::examples().into_iter().map(Arc::new)); }
        self.changed();
    }

    /// Nach jeder Aenderung an den Titeln.
    pub fn changed(&mut self) {
        self.rev += 1;
        self.index = self.titles.iter().enumerate().map(|(i, t)| (t.key.clone(), i)).collect();
        // Aeltere Staende wissen noch nicht, zu welcher Serie eine Folge gehoert.
        if self.store.progress.values().any(|p| p.title.is_none()) {
            for t in self.titles.iter().filter(|t| t.series()) { for e in &t.episodes { if let Some(p) = self.store.progress.get_mut(&e.key) { p.title = Some(t.key.clone()) } } }
        }
    }

    /// Eine Quelle ist weg. Ohne eine einzige kommen die Beispiele zurueck.
    pub fn after_leaving(&mut self) {
        self.store.examples = self.store.folders.is_empty() && self.store.accounts.is_empty();
        self.examples();
        self.go(Place::Start);
        self.store.save();
    }

    /// Liest einen Ordner neben der Oberflaeche ein.
    fn read(&mut self, folder: &Path, ctx: &egui::Context) {
        let (send, folder, ctx) = (self.scanned.clone(), folder.to_owned(), ctx.clone());
        self.scanning += 1;
        std::thread::spawn(move || {
            let all = scan(&folder);
            let _ = send.send((folder, all));
            ctx.request_repaint();
        });
    }

    pub fn add_folder(&mut self, folder: PathBuf, ctx: &egui::Context) {
        if !self.store.folders.contains(&folder) {
            // Mit der eigenen Sammlung haben die Beispiele ausgedient.
            self.store.examples = false;
            self.examples();
            self.store.folders.push(folder.clone());
        }
        self.place = Place::Folder(self.store.folders.iter().position(|f| *f == folder).unwrap_or(0));
        self.chosen.clear();
        self.panel = false;
        self.read(&folder, ctx);
        self.store.save();
    }

    pub fn remove_folder(&mut self, i: usize) {
        let folder = self.store.folders.remove(i);
        self.titles.retain(|t| t.home != Home::Folder(folder.clone()));
        self.after_leaving();
        self.toast_plain(tr("Folder removed. Your files are untouched.", "Ordner entfernt. Deine Dateien sind unberührt."));
    }

    pub fn ask_folder(&self, ctx: &egui::Context) {
        self.ask(ctx, || rfd::FileDialog::new().set_title(tr("Choose a folder with videos", "Ordner mit Videos wählen")).pick_folder().map(Picked::Folder))
    }

    pub fn ask_video(&self, ctx: &egui::Context) {
        self.ask(ctx, || rfd::FileDialog::new().set_title(tr("Open video", "Video öffnen")).add_filter("Videos", &["mkv", "mp4", "m4v", "mov", "avi", "webm", "ts", "m2ts", "mpg", "mpeg"]).pick_file().map(Picked::Video))
    }

    /// Der Dialog gehoert dem System und darf warten, ohne dass hier etwas stehen bleibt.
    fn ask(&self, ctx: &egui::Context, run: impl FnOnce() -> Option<Picked> + Send + 'static) {
        let (pick, ctx) = (self.pick.clone(), ctx.clone());
        std::thread::spawn(move || {
            if let Some(p) = run() {
                let _ = pick.send(p);
                ctx.request_repaint();
            }
        });
    }

    pub fn open(&mut self, files: &[PathBuf], ctx: &egui::Context) {
        for f in files {
            if f.is_dir() { self.add_folder(f.clone(), ctx) }
            else if is_subtitle(f) && self.now.is_some() {
                if let Some(m) = &mut self.mpv { m.subtitle(f) }
                self.toast_plain(tr("Subtitles loaded", "Untertitel geladen"));
            } else if is_video(f) { return self.play_file(f.clone(), ctx) }
        }
    }

    pub fn title(&self, key: &str) -> Option<&Arc<Title>> {
        self.index.get(key).and_then(|&i| self.titles.get(i))
    }

    pub fn go(&mut self, to: Place) {
        if self.place != to {
            self.place = to;
            self.genre = None;
            self.chosen.clear();
            self.panel = false;
        }
    }

    /// Rechnet die Ansicht neu, wenn sich etwas daran geaendert hat.
    pub fn look(&mut self) {
        let of = Some((self.place, self.sort, self.reverse, self.genre.clone(), self.unseen, self.rev));
        if self.shown.of == of {
            return;
        }
        let folder = if let Place::Folder(i) = self.place { self.store.folders.get(i).cloned().map(Home::Folder) } else { None };
        let cloud = if let Place::Cloud(i) = self.place { self.store.accounts.get(i).map(|a| Home::Cloud(a.id.clone())) } else { None };
        let here: Vec<&Arc<Title>> = self.titles.iter().filter(|t| match self.place {
            Place::Start => !t.live(),
            Place::Movies => t.kind == Kind::Movie,
            Place::Series => t.series(),
            Place::Live => t.live(),
            Place::Favorites => self.store.favorites.contains(&t.key),
            Place::Folder(_) => Some(&t.home) == folder.as_ref(),
            Place::Cloud(_) => Some(&t.home) == cloud.as_ref() && !t.live(),
        }).collect();
        let categories = here.iter().any(|t| !t.category.is_empty());
        let mut groups: Vec<String> = if categories { here.iter().map(|t| t.category.as_str()).collect::<HashSet<_>>().into_iter().map(str::to_owned).collect() }
            else { here.iter().flat_map(|t| t.genre.split(", ")).collect::<HashSet<_>>().into_iter().map(str::to_owned).collect() };
        groups.retain(|g| !g.is_empty());
        groups.sort_by_cached_key(|g| plain(g));
        let fits = |t: &Title| self.genre.as_ref().is_none_or(|g| if categories { t.category == *g } else { t.genre.split(", ").any(|o| o == g) }) && (!self.unseen || !self.store.done(t));
        let mut list: Vec<Arc<Title>> = here.into_iter().filter(|t| fits(t)).cloned().collect();
        match self.sort {
            // Sender stehen in der Reihenfolge der Quelle.
            Sort::Added if self.place == Place::Live => list.sort_by_key(|t| t.added),
            Sort::Added => list.sort_by_key(|t| std::cmp::Reverse(t.added)),
            Sort::Name => list.sort_by_cached_key(|t| plain(&t.name)),
            Sort::Year => list.sort_by_key(|t| std::cmp::Reverse(t.year)),
            Sort::Genre => list.sort_by_cached_key(|t| (if categories { t.category.clone() } else { t.genre.clone() }, plain(&t.name))),
            Sort::Length => list.sort_by_key(|t| std::cmp::Reverse(t.minutes)),
        }
        if self.reverse { list.reverse() }
        self.shown = Shown { of, wide: list.iter().all(|t| t.poster.is_none() && matches!(t.home, Home::Folder(_))), list: Rc::new(list), groups: Rc::new(groups), categories };
    }

    pub fn going(&self) -> Vec<Arc<Title>> {
        let mut all: Vec<(u64, &String)> = self.store.progress.iter().filter(|(k, p)| p.position > 0.0 && !self.store.seen.contains(*k)).map(|(k, p)| (p.at, p.title.as_ref().unwrap_or(k))).collect();
        all.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        let mut seen = HashSet::new();
        all.into_iter().filter(|(_, k)| seen.insert(*k)).filter_map(|(_, k)| self.title(k)).take(24).cloned().collect()
    }

    /// Klick auf einen Titel. Strg nimmt dazu oder weg, Umschalt waehlt alles bis hier.
    pub fn choose(&mut self, key: &str, m: Modifiers) {
        if m.shift && let Some(a) = self.anchor.as_ref().and_then(|a| self.shown.list.iter().position(|t| t.key == *a)) && let Some(b) = self.shown.list.iter().position(|t| t.key == key) {
            self.chosen = self.shown.list[a.min(b)..=a.max(b)].iter().map(|t| t.key.clone()).collect();
        } else if m.command {
            if let Some(i) = self.chosen.iter().position(|k| k == key) { self.chosen.remove(i); } else { self.chosen.push(key.to_owned()) }
            self.anchor = Some(key.to_owned());
        } else {
            self.chosen = vec![key.to_owned()];
            self.anchor = Some(key.to_owned());
            self.season = None;
        }
        self.panel = !self.chosen.is_empty();
    }

    // ---- Merken und zuruecknehmen

    fn change(&mut self, message: String, ctx: &egui::Context, run: impl FnOnce(&mut Self)) {
        self.undo.push(self.store.clone());
        if self.undo.len() > 30 { self.undo.remove(0); }
        run(self);
        self.rev += 1;
        self.toast = Some((message, ctx.input(|i| i.time), true));
        self.store.save();
    }

    pub fn undo(&mut self, ctx: &egui::Context) {
        let Some(old) = self.undo.pop() else { return };
        // Nur die Markierungen, nicht Lautstaerke oder Ordner.
        self.store.seen = old.seen;
        self.store.favorites = old.favorites;
        self.store.progress = old.progress;
        self.rev += 1;
        self.toast = Some((tr("Undone", "Rückgängig gemacht").into(), ctx.input(|i| i.time), false));
        self.store.save();
    }

    pub fn toast_plain(&mut self, s: &str) {
        self.toast = Some((s.into(), -1.0, false));
    }

    fn named(&self, keys: &[String]) -> String {
        match self.title(&keys[0]) {
            Some(t) if keys.len() == 1 => say!("“{}”", "„{}“", t.name),
            _ => say!("{} titles", "{} Titel", keys.len()),
        }
    }

    pub fn mark(&mut self, keys: Vec<String>, on: bool, ctx: &egui::Context) {
        let what = self.named(&keys);
        let m = if on { say!("{} marked as watched", "{} als gesehen markiert", what) } else { say!("{} marked as unwatched", "{} als nicht gesehen markiert", what) };
        self.change(m, ctx, |a| keys.iter().for_each(|k| if let Some(t) = a.titles.iter().find(|t| t.key == *k) { a.store.mark_title(t, on) }));
    }

    pub fn like(&mut self, keys: Vec<String>, on: bool, ctx: &egui::Context) {
        let what = self.named(&keys);
        let m = if on { say!("{} added to favorites", "{} zu den Favoriten", what) } else { say!("{} removed from favorites", "{} nicht mehr in den Favoriten", what) };
        self.change(m, ctx, |a| keys.iter().for_each(|k| if on { a.store.favorites.insert(k.clone()); } else { a.store.favorites.remove(k); }));
    }

    pub fn mark_episodes(&mut self, keys: Vec<String>, on: bool, ctx: &egui::Context) {
        let what = if keys.len() == 1 { tr("Episode", "Folge").into() } else { say!("{} episodes", "{} Folgen", keys.len()) };
        let m = if on { say!("{} marked as watched", "{} als gesehen markiert", what) } else { say!("{} marked as unwatched", "{} als nicht gesehen markiert", what) };
        self.change(m, ctx, |a| keys.iter().for_each(|k| a.store.mark(k, on)));
    }

    /// Stellt die Sprache um, sofort und fuers naechste Mal.
    pub fn speak(&mut self, to: &str, ctx: &egui::Context) {
        self.store.language = Some(to.to_owned());
        crate::lang::set(Some(to));
        self.genre = None;
        self.examples();
        if let Some(m) = &self.mpv { m.speak() }
        self.tmdb.forget_asked();
        // Die Namen der Fassungen entstehen beim Einlesen.
        for f in self.store.folders.clone() { self.read(&f, ctx) }
        for a in self.store.accounts.clone() { self.refresh(&a.id, ctx) }
        self.store.save();
    }

    // ---- Abspielen

    fn demo(&mut self) -> PathBuf {
        self.demo.get_or_insert_with(|| {
            let p = library::cache().join("beispiel.mp4");
            let film = include_bytes!("../assets/demo.mp4");
            if p.metadata().map_or(0, |m| m.len()) != film.len() as u64 {
                let _ = std::fs::create_dir_all(library::cache());
                let _ = std::fs::write(&p, film);
            }
            p
        }).clone()
    }

    pub fn play(&mut self, key: &str, restart: bool, ctx: &egui::Context) {
        let Some(t) = self.title(key).cloned() else { return };
        if t.series() {
            if let Some(e) = self.store.current(&t).cloned() { return self.play_episode(&t, &e, restart, ctx) }
            // Die Folgen holt Scart erst jetzt von der Quelle.
            self.pending = Some(t.key.clone());
            self.toast_plain(tr("Loading episodes", "Folgen werden geladen"));
            return self.details_of(&t, ctx);
        }
        let media = self.store.version(&t).map(|v| v.media.clone());
        let sub = if t.live() { "Live".into() } else { t.year.map_or(String::new(), |y| y.to_string()) };
        self.start(Now { name: t.name.clone(), sub, key: t.key.clone(), title: Some(t.key.clone()), live: t.live(), media }, restart, ctx);
    }

    pub fn play_episode(&mut self, t: &Title, e: &Episode, restart: bool, ctx: &egui::Context) {
        let sub = say!("Season {}, episode {}{}", "Staffel {}, Folge {}{}", e.season, e.number, if e.name.is_empty() { String::new() } else { format!(": {}", e.name) });
        self.start(Now { name: t.name.clone(), sub, key: e.key.clone(), title: Some(t.key.clone()), live: false, media: e.media.clone() }, restart, ctx);
    }

    pub fn play_file(&mut self, file: PathBuf, ctx: &egui::Context) {
        let key = file.to_string_lossy().into_owned();
        // Gehoert die Datei schon zur Sammlung, soll sie auch so heissen.
        if self.title(&key).is_some() { return self.play(&key, false, ctx) }
        let name = library::parse(Path::new(file.file_name().unwrap_or_default())).name;
        self.start(Now { name, sub: String::new(), key, title: None, live: false, media: Some(Media::File(file)) }, false, ctx);
    }

    fn start(&mut self, now: Now, restart: bool, ctx: &egui::Context) {
        self.remember();
        let known = (!restart && !now.live).then(|| self.store.open(&now.key).cloned()).flatten();
        // Der Beispielfilm ist kuerzer als das, was dransteht, deshalb zaehlt dort der Anteil.
        let from = known.map_or(0.0, |p| if now.media.is_none() { p.fraction() as f64 * 80.0 } else { (p.position - 3.0).max(0.0) });
        let address = match &now.media { Some(m) => self.address(&now, m, from, ctx), None => { let p = self.demo(); Ok(Some(crate::mpv::place(&p))) } };
        let address = match address { Ok(a) => a, Err(e) => return self.toast_plain(&e) };
        self.retry = (0.0, 0);
        self.start_url(now, address, from, ctx);
    }

    /// Ohne Adresse wartet der Player, bis die Quelle sie nennt.
    pub fn start_url(&mut self, now: Now, address: Option<String>, from: f64, ctx: &egui::Context) {
        if self.now.as_ref().is_some_and(|n| n.key != now.key) { self.remember() }
        if let Some(m) = &mut self.mpv { if let Some(a) = &address { m.play(a, from) } else { m.stop() } }
        self.last = address.unwrap_or_default();
        if self.view == View::Corner || self.now.is_none() { self.view = View::Big }
        self.now = Some(now);
        self.trouble = None;
        self.palette = None;
        self.moved = ctx.input(|i| i.time);
        ctx.request_repaint();
    }

    /// Dasselbe noch einmal, an derselben Stelle.
    pub fn again(&mut self, ctx: &egui::Context) {
        let Some(n) = self.now.clone() else { return };
        let view = self.view;
        // Nachgeholtes steht nicht in der Sammlung, dort hilft nur die Adresse von eben.
        if n.media.is_none() && n.title.is_none() { self.start_url(n, Some(self.last.clone()), 0.0, ctx) } else { self.start(n, false, ctx) }
        // Wer nebenbei stoebert, soll nicht aus der Uebersicht gerissen werden.
        self.view = view;
    }

    /// Nimmt eine andere Fassung. Laeuft der Film schon, geht es dort an derselben Stelle weiter.
    pub fn choose_version(&mut self, t: &Title, label: &str, ctx: &egui::Context) {
        self.store.choice.insert(t.key.clone(), label.to_owned());
        self.store.save();
        if self.now.as_ref().is_some_and(|n| n.key == t.key) {
            self.remember();
            self.play(&t.key, false, ctx);
        }
    }

    pub fn remember(&mut self) {
        let (Some(n), Some(m)) = (&self.now, &self.mpv) else { return };
        let (mut at, mut long) = (m.status.position, m.status.duration);
        // Live-Sender haben keine Stelle, Nachgeholtes keinen Platz in der Sammlung.
        if long <= 0.0 || n.live || n.media.is_none() && n.title.is_none() {
            return;
        }
        let example = n.title.as_ref().and_then(|k| self.title(k)).filter(|t| t.home == Home::Demo);
        if let Some(t) = example {
            let real = if t.series() { 2400.0 } else { t.minutes as f64 * 60.0 };
            (at, long) = (at / long * real, real);
        }
        let (key, title) = (n.key.clone(), n.title.clone().filter(|t| *t != n.key));
        let before = self.store.seen.len();
        self.store.remember(&key, title.as_deref(), at, long);
        if self.store.seen.len() != before { self.rev += 1 }
    }

    pub fn next(&mut self, by: i32, ctx: &egui::Context) -> bool {
        let Some(n) = self.now.clone() else { return false };
        let Some(t) = n.title.as_ref().and_then(|k| self.title(k)).cloned() else { return false };
        if t.live() {
            let all = self.channels_beside(&t);
            let Some(i) = all.iter().position(|o| o.key == t.key) else { return false };
            let to = all[(i as i64 + by as i64).rem_euclid(all.len() as i64) as usize].key.clone();
            self.play(&to, false, ctx);
            return true;
        }
        let Some(i) = t.episodes.iter().position(|e| e.key == n.key) else { return false };
        let Some(e) = i.checked_add_signed(by as isize).and_then(|i| t.episodes.get(i)).cloned() else { return false };
        self.play_episode(&t, &e, by > 0, ctx);
        true
    }

    pub fn stop(&mut self, ctx: &egui::Context) {
        self.remember();
        if let Some(m) = &mut self.mpv { m.stop() }
        self.now = None;
        self.trouble = None;
        self.show(View::Big, ctx);
        self.fullscreen(false, ctx);
        self.store.save();
    }

    pub fn show(&mut self, view: View, ctx: &egui::Context) {
        if view == self.view {
            return;
        }
        if view == View::Pinned {
            self.fullscreen(false, ctx);
            self.old_size = Some(ctx.input(|i| i.content_rect().size()));
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(240.0, 135.0)));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(480.0, 270.0)));
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop));
        } else if self.view == View::Pinned {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(self.old_size.take().unwrap_or(vec2(1320.0, 860.0))));
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(640.0, 460.0)));
        }
        if view != View::Big { self.fullscreen(false, ctx) }
        self.view = view;
    }

    pub fn fullscreen(&mut self, on: bool, ctx: &egui::Context) {
        if self.full != on {
            self.full = on;
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(on));
        }
    }

    pub fn watching(&self) -> bool {
        self.now.is_some() && self.view != View::Corner
    }

    // ---- Was in jedem Bild zu tun ist

    pub fn tick(&mut self, ctx: &egui::Context) {
        let time = ctx.input(|i| i.time);
        self.pictures.take(ctx);
        self.rolling = ctx.input(|i| i.smooth_scroll_delta().y != 0.0);
        self.news(ctx);
        while let Ok((folder, all)) = self.scans.try_recv() {
            self.scanning -= 1;
            let home = Home::Folder(folder);
            self.titles.retain(|t| t.home != home);
            self.titles.extend(all.into_iter().map(Arc::new));
            self.changed();
        }
        while let Ok(p) = self.picked.try_recv() {
            match p { Picked::Folder(f) => self.add_folder(f, ctx), Picked::Video(f) => self.play_file(f, ctx) }
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        if !dropped.is_empty() { self.open(&dropped, ctx) }
        if let Some((_, since, _)) = &mut self.toast && *since < 0.0 { *since = time }
        if self.toast.as_ref().is_some_and(|t| time - t.1 > if t.2 { 6.0 } else { 3.0 }) { self.toast = None }
        if self.toast.is_some() { ctx.request_repaint_after_secs(0.5) }

        if self.now.is_some() && let Some(m) = &mut self.mpv {
            m.read();
            if (m.status.volume - self.store.volume).abs() > 0.5 && m.status.duration > 0.0 { self.store.volume = m.status.volume }
            // Alle paar Sekunden sichern: Ein Stromausfall soll hoechstens so viel kosten.
            if time - self.saved > 5.0 && !m.status.paused {
                self.saved = time;
                self.remember();
                self.store.save();
            }
            let (ended, failed, left) = self.mpv.as_ref().map_or((false, false, 0.0), |m| (m.status.ended, m.status.failed, m.status.duration - m.status.position));
            let live = self.now.as_ref().is_some_and(|n| n.live);
            if live && (ended || failed) {
                // Sender reissen oft kurz ab. Ein paar Mal still neu verbinden, dann Bescheid sagen.
                if self.retry.1 >= 4 { self.trouble = Some(tr("This channel is not responding.", "Der Sender antwortet nicht.").into()) } else if self.retry.0 == 0.0 { self.retry.0 = time + (self.retry.1 + 1) as f64 }
                else if time > self.retry.0 {
                    let n = self.retry.1 + 1;
                    self.again(ctx);
                    self.retry = (0.0, n);
                }
            } else if failed {
                self.trouble = Some(if matches!(self.now.as_ref().and_then(|n| n.media.as_ref()), Some(Media::File(_))) { tr("This video can't be opened.", "Dieses Video lässt sich nicht öffnen.") } else { tr("The source isn't handing out this video right now.", "Die Quelle gibt dieses Video gerade nicht heraus.") }.into())
            } else if ended && left > 15.0 {
                // Vor dem Schluss zu Ende heisst: Die Verbindung ist weg.
                self.trouble = Some(tr("The connection was lost.", "Die Verbindung ist abgerissen.").into())
            } else if ended && !self.next(1, ctx) && self.now.as_ref().is_some_and(|n| !self.store.seen.contains(&n.key)) { self.remember() }
            if live && !ended && !failed && self.mpv.as_ref().is_some_and(|m| m.status.position > 0.0) && self.retry.0 == 0.0 { self.retry.1 = 0 }
            ctx.request_repaint_after_secs(0.25);
        }
        let state = self.now.as_ref().zip(self.mpv.as_ref()).map(|(n, m)| (n.name.as_str(), if n.title.as_ref() == Some(&n.key) { "" } else { n.sub.as_str() }, m.status.position, m.status.duration, m.status.paused || m.status.ended));
        self.system.tell(state);
        while let Ok(e) = self.system.events.try_recv() { self.remote(e, ctx) }
    }

    /// Medientasten und die Steuerung im Panel.
    fn remote(&mut self, e: MediaControlEvent, ctx: &egui::Context) {
        match e {
            MediaControlEvent::Next => { self.next(1, ctx); }
            MediaControlEvent::Previous => { self.next(-1, ctx); }
            MediaControlEvent::Stop => self.stop(ctx),
            MediaControlEvent::Raise => ctx.send_viewport_cmd(ViewportCommand::Focus),
            MediaControlEvent::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
            MediaControlEvent::OpenUri(u) => if let Some(p) = u.strip_prefix("file://") { self.open(&[p.replace("%20", " ").into()], ctx) },
            e => if let (Some(_), Some(m)) = (&self.now, &mut self.mpv) {
                match e {
                    MediaControlEvent::Play => m.pause(false),
                    MediaControlEvent::Pause => m.pause(true),
                    MediaControlEvent::Toggle => m.toggle(),
                    MediaControlEvent::Seek(d) => m.skip(if d == SeekDirection::Forward { 10.0 } else { -10.0 }),
                    MediaControlEvent::SeekBy(d, by) => m.skip(by.as_secs_f64() * if d == SeekDirection::Forward { 1.0 } else { -1.0 }),
                    MediaControlEvent::SetPosition(p) => m.seek(p.0.as_secs_f64()),
                    MediaControlEvent::SetVolume(v) => m.volume(v * 100.0),
                    _ => {}
                }
            },
        }
    }

    pub fn keys(&mut self, ctx: &egui::Context) {
        let hit = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        let none = Modifiers::NONE;
        let ctrl = Modifiers::COMMAND;
        if self.palette.is_some() || self.dialog.is_some() || self.update_open || egui::Popup::is_any_open(ctx) {
            return; // Schnellsuche und Menues nehmen ihre Tasten selbst.
        }
        if hit(ctrl, Key::K) || hit(ctrl, Key::F) { return self.search("", ctx) }
        if hit(ctrl | Modifiers::SHIFT, Key::O) { self.ask_folder(ctx) }
        if hit(ctrl, Key::O) { self.ask_video(ctx) }
        if hit(ctrl, Key::Z) { self.undo(ctx) }
        if hit(ctrl, Key::Q) { ctx.send_viewport_cmd(ViewportCommand::Close) }
        if hit(none, Key::F1) || ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(t) if t == "?"))) { self.help = !self.help; return }
        if hit(ctrl, Key::P) && self.now.is_some() { self.show(if self.view == View::Pinned { View::Big } else { View::Pinned }, ctx) }
        let back = hit(none, Key::Escape) || hit(Modifiers::ALT, Key::ArrowLeft) || ctx.input(|i| i.pointer.button_clicked(egui::PointerButton::Extra1));
        if back {
            if self.help { self.help = false } else if self.full { self.fullscreen(false, ctx) } else if self.watching() { self.show(View::Corner, ctx) }
            else if self.panel { self.panel = false; self.chosen.clear() } else { self.go(Place::Start) }
            return;
        }
        if self.help {
            return;
        }
        if self.watching() { return self.player_keys(ctx) }
        // Wer mit Tab auf einem Knopf steht, meint mit Enter und den Pfeilen den Knopf.
        let free = ctx.memory(|m| m.focused().is_none());
        for (k, p) in [(Key::Num1, Place::Start), (Key::Num2, Place::Movies), (Key::Num3, Place::Series), (Key::Num4, Place::Live), (Key::Num5, Place::Favorites)] { if hit(ctrl, k) && (p != Place::Live || self.has_live()) { self.go(p) } }
        if hit(ctrl, Key::A) && !self.shown.list.is_empty() { self.chosen = self.shown.list.iter().map(|t| t.key.clone()).collect(); self.panel = true }
        if !self.chosen.is_empty() {
            let keys = self.chosen.clone();
            if hit(ctrl, Key::G) { let on = !keys.iter().all(|k| self.title(k).is_some_and(|t| self.store.done(t))); self.mark(keys.clone(), on, ctx) }
            if hit(ctrl, Key::D) { let on = !keys.iter().all(|k| self.store.favorites.contains(k)); self.like(keys.clone(), on, ctx) }
            if free && hit(none, Key::Enter) { self.play(&keys[keys.len() - 1], false, ctx) }
        }
        if free && hit(none, Key::Space) {
            if let (Some(_), Some(m)) = (&self.now, &mut self.mpv) { m.toggle() } else if let Some(k) = self.chosen.last().cloned() { self.play(&k, false, ctx) }
        }
        let zoom = ctx.input(|i| i.zoom_delta());
        if zoom != 1.0 { self.store.size = (self.store.size * zoom).clamp(110.0, 300.0) }
        if free { self.arrows(ctx) }
        // Wer einfach lostippt, sucht.
        let typed: String = ctx.input(|i| i.events.iter().filter_map(|e| if let egui::Event::Text(t) = e { Some(t.as_str()) } else { None }).collect());
        if typed.chars().any(char::is_alphanumeric) { self.search(&typed, ctx) }
    }

    fn arrows(&mut self, ctx: &egui::Context) {
        let step = [(Key::ArrowRight, 1i64), (Key::ArrowLeft, -1), (Key::ArrowDown, self.columns as i64), (Key::ArrowUp, -(self.columns as i64))].into_iter().filter(|(k, _)| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, *k))).map(|(_, s)| s).sum::<i64>();
        if step == 0 || self.shown.list.is_empty() {
            return;
        }
        let at = self.chosen.last().and_then(|c| self.shown.list.iter().position(|t| t.key == *c));
        let to = at.map_or(0, |a| (a as i64 + step).clamp(0, self.shown.list.len() as i64 - 1)) as usize;
        let key = self.shown.list[to].key.clone();
        self.choose(&key, Modifiers::NONE);
        self.follow = true;
    }

    fn player_keys(&mut self, ctx: &egui::Context) {
        let hit = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let far = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, k));
        let mut used = true;
        if hit(Key::F) || hit(Key::F11) { if self.view == View::Pinned { self.show(View::Big, ctx) } self.fullscreen(!self.full, ctx) }
        else if hit(Key::N) || hit(Key::PageDown) { self.next(1, ctx); }
        else if hit(Key::P) || hit(Key::PageUp) { self.next(-1, ctx); }
        else if let Some(m) = &mut self.mpv {
            if hit(Key::Space) || hit(Key::K) { m.toggle() }
            else if far(Key::ArrowLeft) { m.skip(-60.0) } else if far(Key::ArrowRight) { m.skip(60.0) }
            else if hit(Key::ArrowLeft) { m.skip(-10.0) } else if hit(Key::ArrowRight) { m.skip(10.0) }
            else if hit(Key::ArrowUp) { m.volume(m.status.volume + 5.0) } else if hit(Key::ArrowDown) { m.volume(m.status.volume - 5.0) }
            else if hit(Key::M) { m.mute() }
            else if hit(Key::Period) { m.step(false) } else if hit(Key::Comma) { m.step(true) }
            else if hit(Key::Plus) { m.speed(m.status.speed + 0.1) } else if hit(Key::Minus) { m.speed(m.status.speed - 0.1) }
            else if hit(Key::Home) { m.seek(0.0) }
            else { used = false }
        }
        if used { self.moved = ctx.input(|i| i.time) }
    }

    pub fn search(&mut self, with: &str, ctx: &egui::Context) {
        if self.view == View::Big && self.now.is_some() { self.show(View::Corner, ctx) }
        self.palette = Some(Palette { found: Default::default(), query: with.to_owned(), at: 0, fresh: true });
    }

    /// Findet Titel, die am besten passenden zuerst.
    pub fn find(&self, query: &str) -> Vec<Arc<Title>> {
        let q = plain(query);
        let mut all: Vec<(u32, &Arc<Title>)> = self.titles.iter().filter_map(|t| {
            let n = plain(&t.name);
            let rank = if n.starts_with(&q) { 0 } else if n.split(' ').any(|w| w.starts_with(&q)) { 1 } else if n.contains(&q) { 2 } else if plain(&t.genre).starts_with(&q) || t.year.is_some_and(|y| y.to_string() == q) { 3 } else { return None };
            Some((rank, t))
        }).collect();
        all.sort_by_key(|(r, t)| (*r, t.name.chars().count()));
        all.truncate(8);
        all.into_iter().map(|(_, t)| t.clone()).collect()
    }

    pub fn has_live(&self) -> bool {
        self.store.accounts.iter().any(|a| a.service == crate::cloud::Service::Xtream)
    }

    pub fn icon(place: Place) -> Icon {
        match place { Place::Start => Icon::Home, Place::Movies => Icon::Movies, Place::Series => Icon::Series, Place::Favorites => Icon::Heart, Place::Live => Icon::Live, Place::Folder(_) => Icon::Folder, Place::Cloud(_) => Icon::Cloud }
    }
}

fn here(at: i64) -> Option<chrono::DateTime<chrono::Local>> {
    Some(chrono::DateTime::from_timestamp(at, 0)?.with_timezone(&chrono::Local))
}

/// "20:15" oder "8:15 PM" in der Zeit dieses Rechners.
pub fn hour(at: i64) -> String {
    here(at).map_or(String::new(), |t| t.format(if crate::lang::half_day() { "%-I:%M %p" } else { "%H:%M" }).to_string())
}

/// Der Tag dazu, leer bei heute.
pub fn day(at: i64) -> String {
    let Some(t) = here(at) else { return String::new() };
    match (chrono::Local::now().date_naive() - t.date_naive()).num_days() {
        0 => String::new(),
        1 => tr("yesterday", "gestern").into(),
        -1 => tr("tomorrow", "morgen").into(),
        _ => t.format(tr("%b %-d", "%d.%m.")).to_string(),
    }
}

/// "gestern, 20:15"
pub fn day_time(at: i64) -> String {
    let d = day(at);
    if d.is_empty() { hour(at) } else { format!("{d}, {}", hour(at)) }
}

pub fn clock(s: f64) -> String {
    let s = s.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suche_uebersieht_akzente_und_grosse_buchstaben() {
        assert_eq!(plain(" Fantômas "), "fantomas");
        assert_eq!(plain("Größe Übung"), "grosse ubung");
        assert_eq!(clock(3725.9), "1:02:05");
        assert_eq!(clock(59.0), "0:59");
    }
}
