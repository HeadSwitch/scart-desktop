//! Verbundene Quellen: einlesen, zwischenspeichern und nachladen, alles neben der Oberflaeche.

use crate::lang::tr;
use crate::say;
use crate::app::{App, Now, Place};
use crate::cloud::{self, Account, Service};
use crate::library::{Home, Kind, Media, Pic, Title, cache, now};
use crate::{secret, tmdb, xtream};
use crate::xtream::{Info, Program};
use eframe::egui;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

/// Wie es um das Einlesen einer Quelle steht.
#[derive(Clone, Default)]
pub struct Sync {
    pub running: bool,
    pub failed: bool,
    pub text: String,
    stop: Arc<AtomicBool>,
}

pub enum News {
    Pass(String, Option<String>),
    Count(String, usize),
    /// Mit true frisch von der Quelle, sonst aus dem Zwischenspeicher.
    Titles(String, Vec<Title>, bool),
    Failed(String, String),
    /// Zugang, Passwort und ob es im Schluesselbund liegt.
    Joined(Result<(Account, String, bool), String>),
    Info(String, Result<Info, String>),
    Programs(String, Vec<Program>),
    Tmdb(Result<Option<String>, String>),
    /// Die neueste Version und ob jemand von Hand danach gefragt hat.
    Update(Result<Option<crate::update::Release>, String>, bool),
    /// Hier liegt das Video wirklich, und ab dieser Stelle geht es los.
    Ready(String, Result<String, String>, f64),
}

type Job = Box<dyn FnOnce() + Send>;

/// Kleine Anfragen, hoechstens drei auf einmal: Manche Anbieter sperren sonst.
pub fn workers() -> Sender<Job> {
    let (send, get) = channel::<Job>();
    let get = Arc::new(Mutex::new(get));
    for _ in 0..3 {
        let get = get.clone();
        std::thread::spawn(move || {
            loop {
                let next = get.lock().unwrap().recv();
                let Ok(job) = next else { return };
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
            }
        });
    }
    send
}

fn stored(id: &str) -> PathBuf {
    let mut h = DefaultHasher::new();
    id.hash(&mut h);
    cache().join("quellen").join(format!("{:016x}.json", h.finish()))
}

const TMDB: &str = "tmdb";

impl App {
    /// Beim Start: erst der Zwischenspeicher, dann die Passwoerter, dann das Neue.
    pub fn wake_sources(&mut self, ctx: &egui::Context) {
        let ids: Vec<String> = self.store.accounts.iter().map(|a| a.id.clone()).collect();
        for id in &ids { self.sync.insert(id.clone(), Sync { running: true, text: tr("Opening", "Wird geöffnet").into(), ..Default::default() }); }
        let (send, ctx, pictures) = (self.send.clone(), ctx.clone(), self.store.tmdb);
        std::thread::spawn(move || {
            for id in &ids {
                if let Some(all) = std::fs::File::open(stored(id)).ok().and_then(|f| serde_json::from_reader(std::io::BufReader::new(f)).ok()) { let _ = send.send(News::Titles(id.clone(), all, false)); }
                ctx.request_repaint();
            }
            for id in ids {
                let pass = secret::load(&id);
                let _ = send.send(News::Pass(id, pass));
                ctx.request_repaint();
            }
            if pictures && let Some(key) = secret::load(TMDB) { let _ = send.send(News::Tmdb(Ok(Some(key)))); }
            ctx.request_repaint();
        });
    }

    pub fn account(&self, id: &str) -> Option<&Account> {
        self.store.accounts.iter().find(|a| a.id == id)
    }

    fn access(&self, id: &str) -> Option<(Account, String)> {
        Some((self.account(id)?.clone(), self.passes.get(id)?.clone()))
    }

    /// Prueft die Angaben und verbindet nur bei Erfolg.
    pub fn join(&mut self, service: Service, server: &str, user: &str, pass: &str, ctx: &egui::Context) -> Result<(), String> {
        let (account, pass) = Account::new(service, server, user, pass)?;
        let (send, ctx) = (self.send.clone(), ctx.clone());
        std::thread::spawn(move || {
            let done = cloud::check(&account, &pass).map(|()| {
                let ring = secret::save(&account.id, &pass);
                (account, pass, ring)
            });
            let _ = send.send(News::Joined(done));
            ctx.request_repaint();
        });
        Ok(())
    }

    /// Prueft den Schluessel fuer TMDB. Leer schaltet die Bilder ab.
    pub fn join_tmdb(&mut self, key: &str, ctx: &egui::Context) {
        let (send, ctx, key) = (self.send.clone(), ctx.clone(), key.trim().to_owned());
        std::thread::spawn(move || {
            let done = if key.is_empty() { secret::forget(TMDB); Ok(None) } else { tmdb::check(&key).map(|()| { secret::save(TMDB, &key); Some(key) }) };
            let _ = send.send(News::Tmdb(done));
            ctx.request_repaint();
        });
    }

    pub fn leave(&mut self, id: &str) {
        if let Some(s) = self.sync.remove(id) { s.stop.store(true, Ordering::Relaxed) }
        self.store.accounts.retain(|a| a.id != id);
        self.passes.remove(id);
        self.titles.retain(|t| t.home != Home::Cloud(id.into()));
        self.after_leaving();
        let id = id.to_owned();
        std::thread::spawn(move || {
            secret::forget(&id);
            let _ = std::fs::remove_file(stored(&id));
        });
        self.toast_plain(tr("Access removed. Your history stays in case you connect it again.", "Zugang entfernt. Dein Verlauf bleibt, falls du ihn wieder verbindest."));
    }

    pub fn refresh(&mut self, id: &str, ctx: &egui::Context) {
        if self.sync.get(id).is_some_and(|s| s.running) {
            return;
        }
        let Some((account, pass)) = self.access(id) else { return };
        let stop = Arc::new(AtomicBool::new(false));
        self.sync.insert(id.into(), Sync { running: true, failed: false, text: tr("Reading", "Wird gelesen").into(), stop: stop.clone() });
        let (send, ctx, id) = (self.send.clone(), ctx.clone(), id.to_owned());
        std::thread::spawn(move || {
            let count = |n: usize| {
                let _ = send.send(News::Count(id.clone(), n));
                ctx.request_repaint();
            };
            let read = if account.service == Service::Xtream { xtream::titles(&account, &pass, &stop, count) } else { cloud::videos(&account, &pass, &stop, count).map(|f| crate::library::arrange(f, &Home::Cloud(id.clone()))) };
            if stop.load(Ordering::Relaxed) {
                return;
            }
            let _ = send.send(match read {
                Ok(all) => {
                    if let Ok(text) = serde_json::to_string(&all) { secret::write_private(&stored(&id), &text); }
                    News::Titles(id, all, true)
                }
                Err(e) => News::Failed(id, e),
            });
            ctx.request_repaint();
        });
    }

    fn refresh_old(&mut self, ctx: &egui::Context) {
        let old: Vec<String> = self.store.accounts.iter().filter(|a| now().saturating_sub(a.read) > if a.service == Service::Xtream { 12 * 3600 } else { 1800 }).map(|a| a.id.clone()).collect();
        for id in old { if self.sync.get(&id).is_some_and(|s| !s.running && !s.failed) { self.refresh(&id, ctx) } }
    }

    pub fn news(&mut self, ctx: &egui::Context) {
        while let Ok(n) = self.inbox.try_recv() {
            match n {
                News::Pass(id, pass) => {
                    let ok = pass.is_some();
                    if let Some(p) = pass { self.passes.insert(id.clone(), p); }
                    self.sync.insert(id, if ok { Sync::default() } else { Sync { failed: true, text: tr("The saved password is missing. Please connect the source again.", "Das gespeicherte Passwort fehlt. Bitte verbinde die Quelle noch einmal.").into(), ..Default::default() } });
                    self.refresh_old(ctx);
                }
                News::Count(id, n) => if let Some(s) = self.sync.get_mut(&id).filter(|s| s.running) { s.text = say!("{n} read", "{n} gelesen") },
                News::Failed(id, text) => { self.sync.insert(id, Sync { failed: true, text, ..Default::default() }); }
                News::Titles(id, mut all, fresh) => {
                    if self.account(&id).is_none() { continue }
                    let home = Home::Cloud(id.clone());
                    // Schon geladene Folgen behalten, die Quelle nennt sie in der Liste nicht.
                    for t in all.iter_mut().filter(|t| t.series() && t.episodes.is_empty()) { if let Some(old) = self.title(&t.key) { t.episodes = old.episodes.clone() } }
                    self.titles.retain(|t| t.home != home);
                    self.titles.extend(all.into_iter().map(Arc::new));
                    self.changed();
                    // Beim Einlesen grosser Listen faellt viel an, was danach niemand mehr braucht.
                    crate::pictures::trim();
                    if fresh {
                        self.sync.insert(id.clone(), Sync::default());
                        if let Some(a) = self.store.accounts.iter_mut().find(|a| a.id == id) { a.read = now() }
                        self.store.save();
                    }
                }
                News::Joined(Err(e)) => if let Some(d) = &mut self.dialog { d.busy = false; d.error = Some(e) },
                News::Joined(Ok((mut a, pass, ring))) => {
                    let id = a.id.clone();
                    self.dialog = None;
                    self.toast_plain(&if ring { say!("{} is connected", "{} ist verbunden", a.name()) } else { say!("{} is connected. Without a keyring, the password is kept in a file only you can read.", "{} ist verbunden. Ohne Schlüsselbund liegt das Passwort in einer Datei, die nur du lesen darfst.", a.name()) });
                    if let Some(s) = self.sync.remove(&id) { s.stop.store(true, Ordering::Relaxed) }
                    a.read = 0;
                    self.passes.insert(id.clone(), pass);
                    let at = self.store.accounts.iter().position(|o| o.id == id).unwrap_or_else(|| { self.store.accounts.push(a); self.store.accounts.len() - 1 });
                    self.store.examples = false;
                    self.examples();
                    self.go(Place::Cloud(at));
                    self.refresh(&id, ctx);
                    self.store.save();
                }
                News::Info(key, Err(e)) => {
                    self.asked.remove(&key);
                    if self.pending.take_if(|p| *p == key).is_some() { self.toast_plain(&e) }
                }
                News::Info(key, Ok(i)) => {
                    if let Some(t) = self.index.get(&key).and_then(|&n| self.titles.get_mut(n)) {
                        let t = Arc::make_mut(t);
                        if !i.plot.is_empty() { t.plot = i.plot }
                        if !i.genre.is_empty() { t.genre = i.genre }
                        if i.minutes > 0 { t.minutes = i.minutes }
                        if let Some(w) = i.wide { t.wide = w }
                        if !i.episodes.is_empty() { t.episodes = i.episodes }
                    }
                    self.rev += 1;
                    if self.pending.take_if(|p| *p == key).is_some() {
                        if self.title(&key).is_some_and(|t| t.episodes.is_empty()) { self.toast_plain(tr("The source has no episodes for this series.", "Zu dieser Serie gibt es bei der Quelle keine Folgen.")) } else { self.play(&key, false, ctx) }
                    }
                }
                News::Programs(key, p) => { self.programs.insert(key.clone(), (now() + if p.is_empty() { 60 } else { 300 }, p)); self.asked.remove(&key); }
                News::Ready(key, got, from) => if self.now.as_ref().is_some_and(|n| n.key == key) {
                    match (got, &mut self.mpv) { (Ok(url), Some(m)) => m.play(&url, from), (Err(e), _) => self.trouble = Some(e), _ => {} }
                },
                News::Update(got, by_hand) => self.updated(got, by_hand),
                News::Tmdb(Err(e)) => if let Some(d) = &mut self.dialog { d.busy = false; d.error = Some(e) },
                News::Tmdb(Ok(key)) => {
                    self.store.tmdb = key.is_some();
                    if self.dialog.take_if(|d| d.busy).is_some() { self.toast_plain(if key.is_some() { tr("Pictures now come from TMDB", "Bilder kommen jetzt von TMDB") } else { tr("Pictures from TMDB are off", "Bilder von TMDB sind aus") }) }
                    self.tmdb.key(key, ctx);
                    self.store.save();
                }
            }
        }
        self.tmdb.take();
        let time = ctx.input(|i| i.time);
        if time - self.checked > 60.0 {
            self.checked = time;
            self.look_for_update(false, ctx);
            self.refresh_old(ctx);
            self.tmdb.save();
        }
    }

    /// Holt Folgen und Beschreibung, sobald ein Titel gebraucht wird.
    pub fn details_of(&mut self, t: &Title, ctx: &egui::Context) {
        let Home::Cloud(id) = &t.home else { return };
        if t.id == 0 || t.live() || self.asked.contains(&t.key) || !self.account(id).is_some_and(|a| a.service == Service::Xtream) {
            return;
        }
        let Some((a, pass)) = self.access(id) else { return };
        self.asked.insert(t.key.clone());
        let (send, ctx, t) = (self.send.clone(), ctx.clone(), t.clone());
        let _ = self.jobs.send(Box::new(move || {
            let _ = send.send(News::Info(t.key.clone(), xtream::info(&a, &pass, &t)));
            ctx.request_repaint();
        }));
    }

    /// Das Programm eines Senders. Leer, solange es laedt oder die Quelle keins hat.
    pub fn programs_of(&mut self, t: &Title, ctx: &egui::Context) -> &[Program] {
        let old = self.programs.get(&t.key).is_none_or(|(until, _)| now() > *until);
        if old && !self.asked.contains(&t.key) && let Home::Cloud(id) = &t.home && let Some((a, pass)) = self.access(id) {
            self.asked.insert(t.key.clone());
            let (send, ctx, t) = (self.send.clone(), ctx.clone(), t.clone());
            let _ = self.jobs.send(Box::new(move || {
                let _ = send.send(News::Programs(t.key.clone(), xtream::programs(&a, &pass, &t, now() as i64).unwrap_or_default()));
                ctx.request_repaint();
            }));
        }
        self.programs.get(&t.key).map_or(&[], |p| &p.1)
    }

    /// Die Adresse fuer mpv. Erst hier kommen die Zugangsdaten dazu. None, wenn sie erst erfragt wird, dann folgt [News::Ready].
    pub fn address(&self, now: &Now, m: &Media, from: f64, ctx: &egui::Context) -> Result<Option<String>, String> {
        let access = |id: &str| self.access(id).ok_or(tr("This source is not connected right now.", "Diese Quelle ist gerade nicht verbunden."));
        match m {
            Media::File(p) if p.exists() => Ok(Some(crate::mpv::place(p))),
            Media::File(_) => Err(tr("The file is gone. Is the drive connected?", "Die Datei ist nicht mehr da. Ist das Laufwerk angeschlossen?").into()),
            Media::Stream { account, kind, id, ext } => {
                let (a, pass) = access(account)?;
                Ok(xtream::stream(&a, &pass, *kind, *id, ext))
            }
            Media::Web { account, url } => {
                let (a, pass) = access(account)?;
                let (send, ctx, url, key) = (self.send.clone(), ctx.clone(), url.clone(), now.key.clone());
                std::thread::spawn(move || {
                    let _ = send.send(News::Ready(key, cloud::resolve(&a, &pass, &url), from));
                    ctx.request_repaint();
                });
                Ok(None)
            }
        }
    }

    /// Eine Sendung von vorhin.
    pub fn play_again(&mut self, t: &Title, p: &Program, ctx: &egui::Context) {
        let Home::Cloud(id) = &t.home else { return };
        let Some(url) = self.access(id).and_then(|(a, pass)| xtream::again(&a, &pass, t.id, p)) else { return };
        self.start_url(Now { name: p.title.clone(), sub: format!("{}, {}", t.name, crate::app::day_time(p.start)), key: format!("{}@{}", t.key, p.start), title: None, live: false, media: None }, Some(url), 0.0, ctx);
    }

    /// Sender derselben Quelle in ihrer Reihenfolge, zum Umschalten.
    pub fn channels_beside(&self, t: &Title) -> Vec<Arc<Title>> {
        let mut all: Vec<Arc<Title>> = self.titles.iter().filter(|o| o.kind == Kind::Live && o.home == t.home && (self.genre.is_none() || o.category == t.category)).cloned().collect();
        all.sort_by_key(|t| t.added);
        all
    }

    /// Womit ein Titel zu sehen ist: Poster und breites Bild, notfalls das jeweils andere.
    pub fn face(&mut self, t: &Title, wide: bool) -> Pic {
        // Beim Rollen nicht fragen, sonst erfaehrt TMDB jeden Titel, der nur vorbeirauscht.
        if !self.rolling && t.home != Home::Demo && !t.live() { self.tmdb.want(t) }
        let known = if matches!(t.poster, Some(Pic::File(_))) && !wide || t.live() { None } else { self.tmdb.picture(t, wide) };
        known.unwrap_or_else(|| if wide { t.wide() } else { t.poster() }.clone())
    }
}
