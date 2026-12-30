//! Was es zu sehen gibt und was man davon schon gesehen hat.

use crate::lang::{german, number, tr};
use crate::say;
use crate::cloud::{Account, Found};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

/// Woher ein Bild kommt.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Pic {
    /// Es gibt keins, dann steht der Name da.
    None,
    /// Gemaltes Beispielbild, steckt im Programm.
    Demo(String),
    /// Bilddatei neben dem Video.
    File(PathBuf),
    /// Standbild aus dem Video selbst.
    Still(PathBuf),
    Web(String),
}

/// Was sich abspielen laesst. Zugangsdaten stehen hier nie, sie kommen erst beim Abspielen dazu.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Media {
    File(PathBuf),
    /// Datei in einem Speicher mit WebDAV.
    Web { account: String, url: String },
    /// Film, Folge oder Sender einer Xtream-Quelle.
    Stream { account: String, kind: Kind, id: u64, ext: String },
}

impl Media {
    pub fn file(&self) -> Option<&Path> {
        if let Media::File(p) = self { Some(p) } else { None }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Kind {
    Movie,
    Series,
    Live,
}

/// Wo ein Titel zu Hause ist.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Home {
    Demo,
    Folder(PathBuf),
    /// Kennung des Zugangs, siehe [Account].
    Cloud(String),
}

/// Derselbe Film in einer bestimmten Fassung, etwa "4K, Deutsch".
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Version {
    pub label: String,
    pub rank: u8,
    pub media: Media,
    pub size: u64,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Episode {
    pub key: String,
    pub season: u32,
    pub number: u32,
    pub name: String,
    /// null beim Beispiel, dort laeuft immer derselbe kleine Film.
    pub media: Option<Media>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Title {
    pub key: String,
    pub kind: Kind,
    pub name: String,
    pub year: Option<i32>,
    pub genre: String,
    /// So sortiert die Quelle selbst, zum Beispiel "Horror" oder "Sport".
    pub category: String,
    pub minutes: u32,
    pub plot: String,
    pub wide: Pic,
    pub poster: Option<Pic>,
    pub episodes: Vec<Episode>,
    /// Leer bei Serien und Beispielen, sonst die beste zuerst.
    pub versions: Vec<Version>,
    pub home: Home,
    pub added: i64,
    /// Nummer bei der Quelle.
    pub id: u64,
    /// Sender: so viele Tage zurueck laesst sich nachholen.
    pub archive: u32,
}

impl Title {
    pub fn new(key: String, kind: Kind, name: String, home: Home) -> Self {
        Title { key, kind, name, year: None, genre: String::new(), category: String::new(), minutes: 0, plot: String::new(), wide: Pic::None, poster: None, episodes: vec![], versions: vec![], home, added: 0, id: 0, archive: 0 }
    }

    pub fn series(&self) -> bool {
        self.kind == Kind::Series
    }

    pub fn live(&self) -> bool {
        self.kind == Kind::Live
    }

    /// Das breite Bild, zur Not das Poster.
    pub fn wide(&self) -> &Pic {
        if self.wide == Pic::None { self.poster.as_ref().unwrap_or(&Pic::None) } else { &self.wide }
    }

    pub fn poster(&self) -> &Pic {
        self.poster.as_ref().unwrap_or(&self.wide)
    }

    pub fn seasons(&self) -> Vec<u32> {
        let mut all: Vec<u32> = self.episodes.iter().map(|e| e.season).collect();
        all.dedup();
        all
    }

    pub fn length(&self) -> String {
        if self.series() {
            return match self.seasons().len() { 0 => String::new(), 1 => tr("1 season", "1 Staffel").into(), n => say!("{n} seasons", "{n} Staffeln") };
        }
        if self.minutes == 0 { String::new() } else { minutes(self.minutes) }
    }

    /// Datei auf diesem Rechner, falls es eine ist.
    pub fn file(&self) -> Option<&Path> {
        self.versions.first().map(|v| &v.media).or(self.episodes.first().and_then(|e| e.media.as_ref())).and_then(Media::file)
    }
}

pub fn minutes(m: u32) -> String {
    if m >= 60 { say!("{} h {} min", "{} Std. {} Min.", m / 60, m % 60) } else { say!("{m} min", "{m} Min.") }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Progress {
    pub position: f64,
    pub duration: f64,
    pub at: u64,
    /// Bei einer Folge die Serie, zu der sie gehoert.
    #[serde(default)]
    pub title: Option<String>,
}

impl Progress {
    pub fn fraction(&self) -> f32 {
        if self.duration > 0.0 { (self.position / self.duration).clamp(0.0, 1.0) as f32 } else { 0.0 }
    }
}

/// Alles, was zwischen zwei Starts erhalten bleibt.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    pub folders: Vec<PathBuf>,
    pub accounts: Vec<Account>,
    /// Gewaehlte Fassung je Film.
    pub choice: HashMap<String, String>,
    pub progress: HashMap<String, Progress>,
    pub seen: HashSet<String>,
    pub favorites: HashSet<String>,
    pub volume: f64,
    pub size: f32,
    pub list: bool,
    pub window: [f32; 2],
    pub examples: bool,
    /// Ob Bilder von TMDB kommen. Der Schluessel liegt im Schluesselbund.
    pub tmdb: bool,
    /// "en" oder "de", leer gilt die Sprache des Systems.
    pub language: Option<String>,
    /// Ob Scart von sich aus nach neuen Versionen fragt, wann zuletzt, und was dabei herauskam.
    pub updates: bool,
    pub asked: u64,
    pub release: Option<crate::update::Release>,
}

impl Default for Store {
    fn default() -> Self {
        let now = now();
        let some = |f: f64, minutes: f64, ago: u64| Progress { position: f * minutes * 60.0, duration: minutes * 60.0, at: now - ago, title: None };
        let part = Progress { title: Some("s1".into()), ..some(0.62, 40.0, 60) };
        Store {
            folders: vec![],
            accounts: vec![],
            choice: HashMap::new(),
            progress: [("m1", some(0.35, 153.0, 0)), ("s1-1-3", part), ("m2", some(0.23, 94.0, 120)), ("m8", some(0.51, 165.0, 180))].map(|(k, p)| (k.to_owned(), p)).into(),
            seen: ["s1-1-1", "s1-1-2", "m5"].map(String::from).into(),
            favorites: ["m6", "s2"].map(String::from).into(),
            volume: 100.0,
            size: 164.0,
            list: false,
            window: [1320.0, 860.0],
            examples: true,
            tmdb: false,
            language: None,
            updates: true,
            asked: 0,
            release: None,
        }
    }
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(not(windows))]
fn base(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(fallback)).join("scart")
}

pub fn config() -> PathBuf {
    #[cfg(windows)]
    return PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Scart");
    #[cfg(not(windows))]
    base("XDG_CONFIG_HOME", ".config")
}

pub fn cache() -> PathBuf {
    #[cfg(windows)]
    return PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Scart");
    #[cfg(not(windows))]
    base("XDG_CACHE_HOME", ".cache")
}

impl Store {
    fn file() -> PathBuf {
        config().join("stand.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    /// Ein Absturz mittendrin soll den Verlauf nicht kosten, deshalb erst daneben schreiben.
    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string_pretty(self) { crate::secret::write_private(&Self::file(), &text); }
    }

    /// Welche Fassung laeuft: die zuletzt gewaehlte, sonst die beste.
    pub fn version<'a>(&self, t: &'a Title) -> Option<&'a Version> {
        self.choice.get(&t.key).and_then(|c| t.versions.iter().find(|v| v.label == *c)).or(t.versions.first())
    }

    /// Angefangen und noch nicht zu Ende.
    pub fn open(&self, key: &str) -> Option<&Progress> {
        self.progress.get(key).filter(|p| !self.seen.contains(key) && p.position > 0.0)
    }

    /// Womit es bei einer Serie weitergeht: die zuletzt angefangene Folge, sonst die erste ungesehene.
    pub fn current<'a>(&self, t: &'a Title) -> Option<&'a Episode> {
        let last = t.episodes.iter().filter_map(|e| self.open(&e.key).map(|p| (p.at, e))).max_by_key(|(at, _)| *at);
        last.map(|(_, e)| e).or_else(|| t.episodes.iter().find(|e| !self.seen.contains(&e.key))).or(t.episodes.first())
    }

    /// Angefangene Stelle eines Films oder der laufenden Folge.
    pub fn going(&self, t: &Title) -> Option<&Progress> {
        if t.series() { self.current(t).and_then(|e| self.open(&e.key)) } else { self.open(&t.key) }
    }

    pub fn done(&self, t: &Title) -> bool {
        if t.series() { !t.episodes.is_empty() && t.episodes.iter().all(|e| self.seen.contains(&e.key)) } else { self.seen.contains(&t.key) }
    }

    pub fn mark(&mut self, key: &str, on: bool) {
        if on { self.seen.insert(key.to_owned()); } else { self.seen.remove(key); }
        self.progress.remove(key);
    }

    pub fn mark_title(&mut self, t: &Title, on: bool) {
        if t.series() { t.episodes.iter().for_each(|e| self.mark(&e.key, on)) } else { self.mark(&t.key, on) }
    }

    pub fn note(&self, t: &Title) -> String {
        if t.series() {
            return self.current(t).map_or(t.year.map_or(String::new(), |y| y.to_string()), |e| say!("Season {}, episode {}", "Staffel {}, Folge {}", e.season, e.number));
        }
        match self.open(&t.key) {
            Some(p) => say!("{} left", "Noch {}", minutes((((p.duration - p.position) / 60.0) as u32).max(1))),
            None => t.year.map_or(String::new(), |y| y.to_string()),
        }
    }

    pub fn remember(&mut self, key: &str, title: Option<&str>, position: f64, duration: f64) {
        if duration <= 0.0 {
            return;
        }
        // Hoechstens die letzten drei Minuten gelten als Abspann, wie am Fernseher.
        if duration - position <= (duration / 20.0).min(180.0) {
            self.mark(key, true);
        } else if position > 5.0 {
            self.seen.remove(key);
            self.progress.insert(key.to_owned(), Progress { position, duration, at: now(), title: title.map(str::to_owned) });
        }
    }
}

#[derive(Deserialize)]
struct Demo {
    titles: Vec<DemoTitle>,
    episodes: Vec<(String, String, u32)>,
}

#[derive(Deserialize)]
struct DemoTitle {
    key: String,
    name: [String; 2],
    year: i32,
    genre: [String; 2],
    minutes: u32,
    plot: [String; 2],
    wide: String,
    poster: [String; 2],
    seasons: u32,
}

/// Beispiele aus der Stummfilmzeit, solange noch kein eigener Ordner da ist.
pub fn examples() -> Vec<Title> {
    let demo: Demo = serde_json::from_str(include_str!("../assets/demo.json")).expect("Beispiele");
    let count = demo.titles.len();
    // Jeweils erst Englisch, dann Deutsch.
    let own = |[en, de]: [String; 2]| if german() { de } else { en };
    demo.titles.into_iter().enumerate().map(|(i, t)| Title {
        episodes: (1..=t.seasons).flat_map(|s| demo.episodes.iter().enumerate().map(move |(n, e)| (s, n as u32 + 1, e))).map(|(season, number, (en, de, _))| Episode {
            key: format!("{}-{season}-{number}", t.key), season, number, name: if season == 1 { if german() { de.clone() } else { en.clone() } } else { String::new() }, media: None,
        }).collect(),
        year: Some(t.year), genre: own(t.genre), minutes: t.minutes, plot: own(t.plot), wide: Pic::Demo(t.wide), poster: Some(Pic::Demo(own(t.poster))), added: (count - i) as i64,
        ..Title::new(t.key, if t.seasons > 0 { Kind::Series } else { Kind::Movie }, own(t.name), Home::Demo)
    }).collect()
}

const VIDEOS: [&str; 10] = ["mkv", "mp4", "m4v", "mov", "avi", "webm", "ts", "m2ts", "mpg", "mpeg"];

fn extension(p: &Path) -> String {
    p.extension().map_or(String::new(), |e| e.to_string_lossy().to_lowercase())
}

pub fn is_video(p: &Path) -> bool {
    VIDEOS.contains(&extension(p).as_str())
}

pub fn is_subtitle(p: &Path) -> bool {
    ["srt", "ass", "ssa", "vtt", "sub"].contains(&extension(p).as_str())
}

/// Was ein Dateipfad verraet, nach denselben Regeln wie in der App fuer Fire TV (OwnNames.kt).
#[derive(Debug, PartialEq)]
pub struct Name {
    pub name: String,
    pub year: Option<i32>,
    pub part: Option<(u32, u32)>,
    pub episode: String,
}

static CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:^|[ \[(])(?:s(\d{1,2}) ?e(\d{1,4})|(\d{1,2})x(\d{2,3}))(?:\D|$)").unwrap());
static SEASON: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:season|staffel|s) ?(\d{1,2})$").unwrap());
static SEASON_IN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i) (?:season|staffel|s) ?\d{1,2}(?: .*)?$").unwrap());
static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:(?:episode|folge|ep?) ?)?(\d{1,3})(?: |$)").unwrap());
static TECH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:(?:480|576|720|1080|2160)[pi]|uhd|bluray|blu-ray|bdrip|brrip|bdremux|remux|web-?dl|web-?rip|hdtv|hdrip|dvd(?:rip|r|5|9)?|[xh]26[45]|hevc|avc|av1|xvid|divx|aac\d*|e?ac3d?|ddp?\d*|dts(?:hd)?|truehd|atmos|hdr(?:10)?\+?|10bit|proper|repack|hdcam)$").unwrap()
});
const SOFT: [&str; 18] = ["german", "english", "multi", "dl", "dual", "web", "4k", "dubbed", "subbed", "complete", "extended", "uncut", "unrated", "internal", "h", "nf", "amzn", "dsnp"];
/// Beiwerk wie Trailer und Proben.
pub fn is_extra(p: &Path) -> bool {
    p.file_stem().is_some_and(|s| EXTRA.is_match(&s.to_string_lossy()))
}

static EXTRA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:^|[ ._-])(?:sample|trailer|featurettes?|extras?|bonus|behind the scenes)(?:$|[ ._-])").unwrap());

fn spaced(s: &str) -> String {
    let t = s.replace('_', " ");
    // Punkte trennen nur, wenn es sonst keine Leerzeichen gibt: "Dr. Seltsam" bleibt, wie es ist.
    let t = if t.contains(' ') { t } else { t.replace('.', " ") };
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Ab welchem Wort die technischen Angaben beginnen.
fn cut(words: &[&str], from: usize) -> usize {
    let bare = |w: &str| w.trim_matches(['(', ')', '[', ']']).to_owned();
    let hard = |w: &str| TECH.is_match(&bare(w)) || bare(w).split_once('-').is_some_and(|(a, _)| TECH.is_match(a));
    let soft = |w: &str| SOFT.contains(&bare(w).to_lowercase().as_str());
    (from..words.len()).find(|&i| hard(words[i]) || soft(words[i]) && words.get(i + 1).is_some_and(|n| hard(n) || soft(n))).unwrap_or(words.len())
}

fn title(text: &str) -> (String, Option<i32>) {
    let words: Vec<&str> = text.split(' ').filter(|w| !w.is_empty()).collect();
    let head = &words[..cut(&words, 1)];
    let year = |w: &str| {
        let n = w.trim_matches(['(', ')', '[', ']']);
        (n.len() == 4).then(|| n.parse::<i32>().ok()).flatten().filter(|y| (1900..2040).contains(y))
    };
    // "Urlaub 2019 Kroatien" ist kein Film "Urlaub" von 2019: Die Zahl zaehlt nur am Ende oder in Klammern.
    let at = (1..head.len()).rev().find(|&i| year(head[i]).is_some() && (i == head.len() - 1 || !head[i].starts_with(|c: char| c.is_ascii_digit())));
    let name = head[..at.unwrap_or(head.len())].join(" ").trim_matches([' ', '-', '(', '[']).to_owned();
    let nice = if name.chars().any(char::is_uppercase) { name } else {
        name.split(' ').map(|w| w.chars().next().map_or(String::new(), |c| c.to_uppercase().collect::<String>() + &w[c.len_utf8()..])).collect::<Vec<_>>().join(" ")
    };
    (if nice.is_empty() { text.to_owned() } else { nice }, at.and_then(|i| year(head[i])))
}

pub fn parse(path: &Path) -> Name {
    let file = spaced(&path.file_stem().unwrap_or_default().to_string_lossy());
    let folders: Vec<String> = path.parent().into_iter().flat_map(|p| p.components()).map(|c| spaced(&c.as_os_str().to_string_lossy())).collect();
    let season = folders.iter().rev().find_map(|f| SEASON.captures(f).and_then(|c| c[1].parse::<u32>().ok()));
    let (part, before, after) = if let Some(c) = CODE.captures(&file) {
        let n = |i: usize, j: usize| c.get(i).or(c.get(j)).and_then(|m| m.as_str().parse().ok()).unwrap_or(1);
        let end = c.get(2).or(c.get(4)).map_or(0, |m| m.end());
        ((n(1, 3), n(2, 4)), file[..c.get(0).unwrap().start()].to_owned(), file[end..].to_owned())
    } else if let (Some(s), Some(c)) = (season, NUMBER.captures(&file)) {
        ((s, c[1].parse().unwrap_or(1)), String::new(), file[c.get(1).unwrap().end()..].to_owned())
    } else {
        let own = title(&file);
        // Der Ordner weiss es oft besser: "Dune (2021)/film.mkv".
        let (name, year) = if own.1.is_none() { folders.last().map(|f| title(f)).filter(|f| f.1.is_some()).unwrap_or(own) } else { own };
        return Name { name, year, part: None, episode: String::new() };
    };
    let above = folders.iter().rev().find(|f| !SEASON.is_match(f)).map(|f| SEASON_IN.replace(f, "").into_owned());
    let before = before.trim_matches([' ', '-', '[', '(']).to_owned();
    let (name, year) = title(&if before.is_empty() { above.unwrap_or(file.clone()) } else { before });
    let after = after.trim_matches([' ', '-', ']', ')']).to_owned();
    let words: Vec<&str> = after.split(' ').collect();
    Name { name, year, part: Some(part), episode: words[..cut(&words, 0)].join(" ").trim_matches([' ', '-']).to_owned() }
}

fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(all) = std::fs::read_dir(dir) else { return };
    for e in all.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || is_extra(&p) {
            continue;
        }
        if p.is_dir() {
            if depth < 8 { walk(&p, depth + 1, out) }
        } else if is_video(&p) {
            out.push(p);
        }
    }
}

/// Ein Poster, wie es Kodi, Jellyfin und andere neben das Video legen.
fn poster(video: &Path) -> Option<Pic> {
    let dir = video.parent()?;
    let own = video.file_stem()?.to_string_lossy().into_owned();
    [format!("{own}-poster"), own, "poster".into(), "folder".into(), "cover".into()].iter().flat_map(|n| ["jpg", "jpeg", "png"].map(|e| dir.join(format!("{n}.{e}")))).find(|p| p.is_file()).map(Pic::File)
}

/// Fassung aus dem Dateinamen: "4K, HDR, Deutsch" samt Rang, kleiner ist besser. Der Titel selbst zaehlt nicht mit.
fn version(path: &str, size: u64) -> (String, u8) {
    let of = |text: &str| {
        let t = spaced(text);
        let w: Vec<&str> = t.split(' ').collect();
        w[cut(&w, 1)..].iter().flat_map(|w| w.split('-')).map(|w| w.trim_matches(['(', ')', '[', ']']).to_lowercase()).collect::<Vec<_>>()
    };
    let mut parts = path.rsplit('/');
    let file = parts.next().unwrap_or(path);
    let mut words = of(file.rsplit_once('.').map_or(file, |f| f.0));
    if words.is_empty() { words = parts.next().map(of).unwrap_or_default() }
    marks(&words, size)
}

/// Dasselbe aus einzelnen Woertern in Kleinbuchstaben.
pub fn marks(words: &[String], size: u64) -> (String, u8) {
    let has = |all: &[&str]| words.iter().any(|w| all.contains(&w.as_str()));
    let (quality, rank) = if has(&["cam", "hdcam", "hdts"]) { (tr("Cam", "Kinomitschnitt"), 6) } else if has(&["2160p", "4k", "uhd", "8k"]) { ("4K", 0) } else if has(&["1080p", "1080i", "fhd"]) { ("1080p", 1) }
        else if has(&["720p", "hd"]) { ("720p", 3) } else if has(&["480p", "576p", "sd", "dvdrip"]) { ("SD", 4) } else { ("", 2) };
    let hdr = if has(&["hdr", "hdr10", "hdr10+", "dv"]) { "HDR" } else { "" };
    // Die eigene Sprache zuerst, dann mehrsprachige.
    let (mine, foreign) = if german() { (0, 1) } else { (1, 0) };
    let (language, other) = if has(&["german", "deutsch", "de", "ger", "at", "ch"]) { (tr("German", "Deutsch"), mine) } else if has(&["multi", "dual", "dl"]) { (tr("Multi-language", "Mehrsprachig"), 0) }
        else if has(&["english", "en", "eng", "us", "uk"]) { (tr("English", "Englisch"), foreign) } else if has(&["fr"]) { (tr("French", "Französisch"), 1) } else if has(&["it"]) { (tr("Italian", "Italienisch"), 1) } else if has(&["es"]) { (tr("Spanish", "Spanisch"), 1) }
        else if has(&["tr"]) { (tr("Turkish", "Türkisch"), 1) } else if has(&["pl"]) { (tr("Polish", "Polnisch"), 1) } else if has(&["ru"]) { (tr("Russian", "Russisch"), 1) } else { ("", 0) };
    let label = [quality, hdr, language].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    (if label.is_empty() { if size > 0 { bytes(size) } else { "Original".into() } } else { label }, rank + other * 10)
}

pub fn bytes(n: u64) -> String {
    if n >= 1_000_000_000 { number(format!("{:.1} GB", n as f64 / 1e9)) } else { format!("{} MB", (n / 1_000_000).max(1)) }
}

/// Sortiert die Fassungen und macht gleiche Beschriftungen unterscheidbar.
pub fn tidy(versions: &mut [Version]) {
    versions.sort_by_key(|v| (v.rank, std::cmp::Reverse(v.size)));
    let all: Vec<String> = versions.iter().map(|v| v.label.clone()).collect();
    for (i, v) in versions.iter_mut().enumerate() {
        if all.iter().filter(|l| **l == v.label).count() > 1 {
            let nth = all[..=i].iter().filter(|l| **l == v.label).count();
            v.label = if v.size > 0 { format!("{}, {}", v.label, bytes(v.size)) } else { format!("{} ({nth})", v.label) };
        }
    }
}

/// Liest einen Ordner mit Videos und macht daraus Filme und Serien.
pub fn scan(folder: &Path) -> Vec<Title> {
    let mut files = vec![];
    walk(folder, 0, &mut files);
    files.sort();
    let above = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let found = files.into_iter().map(|path| {
        let meta = path.metadata().ok();
        let modified = meta.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        // Mit dem Namen des Ordners davor: Wer direkt "Dark" waehlt, hat den Namen der Serie nur dort.
        Found { path: format!("{above}/{}", path.strip_prefix(folder).unwrap_or(&path).to_string_lossy()).replace(std::path::MAIN_SEPARATOR, "/"), size: meta.map_or(0, |m| m.len()), modified, media: Media::File(path) }
    }).collect();
    arrange(found, &Home::Folder(folder.into()))
}

/// Teilt Dateien in Filme und Serien. Der Schluessel haengt nur an Pfad oder Name, damit der Verlauf ein Auffrischen uebersteht.
pub fn arrange(files: Vec<Found>, home: &Home) -> Vec<Title> {
    let mut films: Vec<Title> = vec![];
    let mut twins: HashMap<(String, i32), usize> = HashMap::new();
    let mut shows: BTreeMap<String, Title> = BTreeMap::new();
    let mut sizes: HashMap<String, u64> = HashMap::new();
    for f in files {
        let n = parse(Path::new(&f.path));
        let folded = fold(&n.name);
        let local = f.media.file().map(Path::to_owned);
        let still = local.clone().map_or(Pic::None, Pic::Still);
        let picture = local.as_deref().and_then(poster);
        let Some((season, number)) = n.part else {
            let (label, rank) = version(&f.path, f.size);
            let v = Version { label, rank, media: f.media, size: f.size };
            // Kopien nur mit Jahr zusammenlegen: "clip.mp4" gibt es oft.
            if let Some(&i) = n.year.and_then(|y| twins.get(&(folded.clone(), y))) {
                films[i].versions.push(v);
                films[i].added = films[i].added.max(f.modified as i64);
                if films[i].poster.is_none() { films[i].poster = picture }
                continue;
            }
            let key = match (&local, home) {
                (Some(p), _) => p.to_string_lossy().into_owned(),
                (None, Home::Cloud(id)) => n.year.map_or_else(|| format!("{id}|{}", f.path), |y| format!("{id}|{folded}|{y}")),
                _ => f.path.clone(),
            };
            if let Some(y) = n.year { twins.insert((folded, y), films.len()); }
            films.push(Title { year: n.year, wide: still, poster: picture, versions: vec![v], added: f.modified as i64, ..Title::new(key, Kind::Movie, n.name, home.clone()) });
            continue;
        };
        let place = match home { Home::Folder(p) => format!("{}#{}", p.display(), n.name.to_lowercase()), Home::Cloud(id) => format!("{id}#{folded}"), Home::Demo => folded.clone() };
        let show = shows.entry(if folded.is_empty() { n.name.to_lowercase() } else { folded }).or_insert_with(|| Title {
            wide: still, poster: picture.filter(|p| !matches!(p, Pic::File(f) if local.as_ref().is_some_and(|l| f.file_stem() == l.file_stem()))), ..Title::new(place, Kind::Series, n.name.clone(), home.clone())
        });
        show.added = show.added.max(f.modified as i64);
        show.year = show.year.or(n.year);
        // "dark" und "Dark": der schoener geschriebene Name gewinnt.
        if n.name.chars().filter(|c| c.is_uppercase()).count() > show.name.chars().filter(|c| c.is_uppercase()).count() { show.name = n.name }
        let key = match (&local, home) { (None, Home::Cloud(id)) => format!("{id}|{}", f.path), _ => f.path.clone() };
        let key = local.map_or(key, |p| p.to_string_lossy().into_owned());
        let e = Episode { key: key.clone(), season, number, name: n.episode, media: Some(f.media) };
        // Gleiche Folge mehrfach: die groesste Datei ist meist die beste.
        match show.episodes.iter_mut().find(|e| (e.season, e.number) == (season, number)) {
            Some(old) => if f.size > sizes.get(&old.key).copied().unwrap_or(0) { *old = e; sizes.insert(key, f.size); },
            None => { sizes.insert(key, f.size); show.episodes.push(e) }
        }
    }
    films.iter_mut().for_each(|t| tidy(&mut t.versions));
    for mut s in shows.into_values() {
        s.episodes.sort_by_key(|e| (e.season == 0, e.season, e.number));
        films.push(s);
    }
    films
}

/// Zum Vergleichen: klein, ohne Punkte auf Buchstaben und ohne Satzzeichen.
pub fn fold(s: &str) -> String {
    plain(s).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Klein und ohne Punkte auf Buchstaben, damit "Fantomas" auch "Fantômas" findet.
pub fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.trim().to_lowercase().chars() {
        match c {
            'ä' | 'à' | 'á' | 'â' | 'ã' | 'å' => out.push('a'), 'ö' | 'ô' | 'ó' | 'ò' | 'õ' | 'ø' => out.push('o'), 'ü' | 'û' | 'ú' | 'ù' => out.push('u'), 'é' | 'è' | 'ê' | 'ë' => out.push('e'),
            'í' | 'ì' | 'î' | 'ï' => out.push('i'), 'ß' => out.push_str("ss"), 'ç' | 'č' | 'ć' => out.push('c'), 'ñ' => out.push('n'), 'š' | 'ş' => out.push('s'), 'ž' => out.push('z'), 'ğ' => out.push('g'), 'ı' => out.push('i'),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn film(name: &str, year: Option<i32>) -> Name {
        Name { name: name.into(), year, part: None, episode: String::new() }
    }

    fn part(name: &str, s: u32, e: u32, episode: &str) -> Name {
        Name { name: name.into(), year: None, part: Some((s, e)), episode: episode.into() }
    }

    /// Dieselben Beispiele wie im Test der App fuer Fire TV.
    #[test]
    fn dateinamen() {
        for (path, want) in [
            ("Filme/Dune.2021.German.DL.2160p.UHD.BluRay.x265-GRP.mkv", film("Dune", Some(2021))),
            ("Dune (2021)/film.mkv", film("Dune", Some(2021))),
            ("Blade.Runner.2049.2017.1080p.mkv", film("Blade Runner 2049", Some(2017))),
            ("1917.2019.1080p.mkv", film("1917", Some(2019))),
            ("Dr. Seltsam (1964).mkv", film("Dr. Seltsam", Some(1964))),
            ("The.German.Doctor.2013.mkv", film("The German Doctor", Some(2013))),
            ("Urlaub 2019 Kroatien.mp4", film("Urlaub 2019 Kroatien", None)),
            ("Dark.S01E03.Gestern.und.Heute.1080p.WEB-DL.mkv", part("Dark", 1, 3, "Gestern und Heute")),
            ("Serien/Dark/Staffel 2/05 - Verloren.mkv", part("Dark", 2, 5, "Verloren")),
            ("The.Office.3x07.mkv", part("The Office", 3, 7, "")),
            ("dark.s01.german.1080p.web/dark.s01e01.german.1080p.web.h264.mkv", part("Dark", 1, 1, "")),
        ] {
            assert_eq!(parse(Path::new(path)), want, "{path}");
        }
    }

    #[test]
    fn ordner_wird_zur_bibliothek() {
        let dir = std::env::temp_dir().join(format!("scart-test-{}", std::process::id()));
        for f in ["Metropolis (1927).mkv", "Metropolis (1927)-poster.jpg", "Serien/Dark/Staffel 1/02 - Lügen.mkv", "Serien/Dark/Staffel 1/01 - Geheimnisse.mkv", "Serien/dark.s02e01.mkv", "Sample/sample.mkv", ".versteckt/x.mkv", "liesmich.txt"] {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "x").unwrap();
        }
        let all = scan(&dir);
        assert_eq!(all.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Metropolis", "Dark"]);
        assert_eq!(all[0].poster, Some(Pic::File(dir.join("Metropolis (1927)-poster.jpg"))));
        assert_eq!(all[1].episodes.iter().map(|e| (e.season, e.number, e.name.as_str())).collect::<Vec<_>>(), [(1, 1, "Geheimnisse"), (1, 2, "Lügen"), (2, 1, "")]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn weiter_geht_es_an_der_richtigen_stelle() {
        let all = examples();
        let show = all.iter().find(|t| t.key == "s1").unwrap();
        let mut s = Store::default();
        assert_eq!(s.current(show).unwrap().number, 3);
        s.remember("s1-1-3", Some("s1"), 2390.0, 2400.0);
        assert!(s.seen.contains("s1-1-3"), "der Abspann zaehlt als gesehen");
        assert_eq!(s.current(show).unwrap().number, 4);
        s.remember("s1-2-5", Some("s1"), 600.0, 2400.0);
        assert_eq!(s.current(show).map(|e| (e.season, e.number)), Some((2, 5)), "zuletzt angefangen geht vor");
        s.mark_title(show, true);
        assert!(s.done(show) && s.going(show).is_none());
        s.mark_title(show, false);
        assert_eq!(s.current(show).unwrap().number, 1);
        s.remember("m1", None, 2.0, 9000.0);
        assert!(s.progress["m1"].position > 100.0, "ein Versehen ueberschreibt nichts");
    }

    #[test]
    fn kopien_werden_eine_auswahl() {
        let f = |p: &str, size| Found { path: p.into(), media: Media::Web { account: "torbox".into(), url: format!("https://x/{p}") }, size, modified: 5 };
        let home = Home::Cloud("torbox".into());
        let all = arrange(vec![f("Metropolis.1927.German.1080p.BluRay.x264-GRP.mkv", 9_000_000_000), f("Metropolis (1927) 2160p/Metropolis (1927) 2160p.mkv", 40_000_000_000), f("a/clip.mp4", 1), f("b/clip.mp4", 2), f("The.German.Doctor.2013.mkv", 3_200_000_000), f("dark.s01e01.720p.mkv", 5), f("Dark.S01E01.1080p.mkv", 9)], &home);
        let names: Vec<_> = all.iter().map(|t| (t.name.as_str(), t.versions.iter().map(|v| v.label.as_str()).collect::<Vec<_>>())).collect();
        assert_eq!(names, [("Metropolis", vec!["4K", "1080p, Deutsch"]), ("Clip", vec!["1 MB"]), ("Clip", vec!["1 MB"]), ("The German Doctor", vec!["3,2 GB"]), ("Dark", vec![])]);
        assert_eq!(all[0].key, "torbox|metropolis|1927");
        assert_eq!(all[4].episodes.len(), 1);
        assert!(all[4].episodes[0].key.ends_with("1080p.mkv"), "die groessere Datei gewinnt");
        let mut s = Store::default();
        assert_eq!(s.version(&all[0]).unwrap().label, "4K");
        s.choice.insert(all[0].key.clone(), "1080p, Deutsch".into());
        assert_eq!(s.version(&all[0]).unwrap().label, "1080p, Deutsch");
    }

    #[test]
    fn name_der_serie_steht_im_gewaehlten_ordner() {
        let dir = std::env::temp_dir().join(format!("scart-test-{}-b", std::process::id()));
        let show = dir.join("Dark");
        std::fs::create_dir_all(show.join("Staffel 1")).unwrap();
        std::fs::write(show.join("Staffel 1/01 - Geheimnisse.mkv"), "x").unwrap();
        assert_eq!(scan(&show)[0].name, "Dark");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
