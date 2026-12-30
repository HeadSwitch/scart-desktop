//! Poster, Hintergruende und Inhaltsangaben von themoviedb.org, mit dem eigenen Schluessel. Gesendet werden Titel und Jahr, sonst nichts,
//! und nur fuer Titel, die gerade zu sehen sind. Ohne Schluessel fragt Scart dort nie an.

use crate::lang::tr;
use crate::cloud::HTTP;
use crate::library::{Pic, Title, cache, fold, now};
use eframe::egui;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use url::Url;

#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
pub struct Extra {
    pub plot: String,
    pub genre: String,
    pub minutes: u32,
    pub year: Option<i32>,
    pub poster: Option<String>,
    pub wide: Option<String>,
    pub at: u64,
}

pub struct Tmdb {
    known: HashMap<String, Extra>,
    asked: HashSet<String>,
    ask: Option<Sender<(String, Title)>>,
    done: Receiver<(String, Option<Extra>)>,
    send: Sender<(String, Option<Extra>)>,
    fresh: bool,
}

fn api() -> String {
    std::env::var("SCART_TMDB").unwrap_or("https://api.themoviedb.org/3/".into())
}

fn images() -> String {
    std::env::var("SCART_TMDB_BILDER").unwrap_or("https://image.tmdb.org/t/p/".into())
}

fn name(t: &Title) -> String {
    format!("{}|{}|{}|{}", tr("en", "de"), if t.series() { "tv" } else { "movie" }, fold(&t.name), t.year.unwrap_or(0))
}

/// None bei 404 oder abgelehntem Schluessel, Err bei allem, was sich spaeter noch einmal lohnt.
fn get(key: &str, path: &str, query: &[(&str, &str)]) -> Result<Option<Value>, ()> {
    let mut url = Url::parse(&format!("{}{path}", api())).map_err(|_| ())?;
    url.query_pairs_mut().append_pair("language", tr("en-US", "de-DE")).extend_pairs(query);
    // Der lange v4-Token gehoert in den Header, der kurze v3-Schluessel geht nur als Parameter.
    if key.len() <= 40 { url.query_pairs_mut().append_pair("api_key", key); }
    let mut r = HTTP.get(url.as_str());
    if key.len() > 40 { r = r.header("Authorization", format!("Bearer {key}")) }
    let mut a = r.call().map_err(|_| ())?;
    match a.status().as_u16() { 401 | 404 => Ok(None), 200 => a.body_mut().read_json().map(Some).map_err(|_| ()), _ => Err(()) }
}

/// Ob TMDB den Schluessel annimmt.
pub fn check(key: &str) -> Result<(), String> {
    match get(key, "configuration", &[]) { Ok(Some(_)) => Ok(()), Ok(None) => Err(tr("TMDB rejects this key.", "TMDB lehnt diesen Schlüssel ab.").into()), Err(()) => Err(tr("TMDB can't be reached.", "TMDB ist nicht erreichbar.").into()) }
}

fn s<'a>(j: &'a Value, k: &str) -> Option<&'a str> {
    j[k].as_str().map(str::trim).filter(|s| !s.is_empty())
}

fn year(j: &Value) -> Option<i32> {
    s(j, "release_date").or(s(j, "first_air_date"))?.get(..4)?.parse().ok()
}

/// Lieber kein Treffer als ein falsches Bild: Der Name muss passen, nicht nur aehnlich sein.
fn pick(hits: &Value, t: &Title) -> Option<u64> {
    let want = fold(&t.name);
    let names = |j: &Value| ["title", "name", "original_title", "original_name"].iter().filter_map(|k| s(j, k)).map(fold).collect::<Vec<_>>();
    let fits: Vec<&Value> = hits["results"].as_array()?.iter().filter(|j| t.year.zip(year(j)).is_none_or(|(a, b)| (a - b).abs() <= 1)).collect();
    fits.iter().find(|j| names(j).contains(&want)).or_else(|| fits.iter().filter(|_| t.year.is_some()).find(|j| names(j).iter().any(|n| n.starts_with(&format!("{want} ")) || want.starts_with(&format!("{n} ")))))?["id"].as_u64()
}

fn find(key: &str, t: &Title) -> Result<Extra, ()> {
    let kind = if t.series() { "tv" } else { "movie" };
    let none = Extra { at: now(), ..Default::default() };
    let Some(id) = get(key, &format!("search/{kind}"), &[("query", &t.name)])?.and_then(|h| pick(&h, t)) else { return Ok(none) };
    let Some(j) = get(key, &format!("{kind}/{id}"), &[])? else { return Ok(none) };
    let image = |k: &str| s(&j, k).filter(|p| p.starts_with('/')).map(str::to_owned);
    Ok(Extra {
        plot: s(&j, "overview").unwrap_or("").into(),
        genre: j["genres"].as_array().into_iter().flatten().filter_map(|g| s(g, "name")).take(3).collect::<Vec<_>>().join(", "),
        minutes: j["runtime"].as_u64().or(j["episode_run_time"][0].as_u64()).unwrap_or(0) as u32,
        year: year(&j), poster: image("poster_path"), wide: image("backdrop_path"), at: now(),
    })
}

impl Tmdb {
    pub fn new() -> Self {
        let (send, done) = channel();
        let known = std::fs::read_to_string(cache().join("tmdb.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Tmdb { known, asked: HashSet::new(), ask: None, done, send, fresh: false }
    }

    /// In einer anderen Sprache ist alles neu zu fragen.
    pub fn forget_asked(&mut self) {
        self.asked.clear();
    }

    pub fn on(&self) -> bool {
        self.ask.is_some()
    }

    /// Mit Schluessel fragen zwei Faeden nach dem, was zu sehen ist. Ohne hoert alles auf.
    pub fn key(&mut self, key: Option<String>, ctx: &egui::Context) {
        self.ask = None;
        self.asked.clear();
        let Some(key) = key else { return };
        let (ask, asked) = channel::<(String, Title)>();
        let asked = Arc::new(Mutex::new(asked));
        for _ in 0..2 {
            let (asked, send, key, ctx) = (asked.clone(), self.send.clone(), key.clone(), ctx.clone());
            std::thread::spawn(move || {
                loop {
                    let next = asked.lock().unwrap().recv();
                    let Ok((id, t)) = next else { return };
                    if send.send((id, find(&key, &t).ok())).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
        }
        self.ask = Some(ask);
    }

    /// Fragt nach, wenn noch nichts bekannt ist oder es lange her ist.
    pub fn want(&mut self, t: &Title) {
        let Some(ask) = &self.ask else { return };
        let id = name(t);
        let day = 86_400;
        let old = self.known.get(&id).is_none_or(|e| now().saturating_sub(e.at) > if e.poster.is_some() { 30 * day } else { 7 * day });
        if old && self.asked.insert(id.clone()) { let _ = ask.send((id, t.clone())); }
    }

    /// Uebernimmt Antworten. true, wenn es etwas Neues gibt.
    pub fn take(&mut self) -> bool {
        let mut new = false;
        while let Ok((id, e)) = self.done.try_recv() {
            if let Some(e) = e {
                self.known.insert(id, e);
                new = true;
            }
        }
        self.fresh |= new;
        new
    }

    pub fn save(&mut self) {
        if std::mem::take(&mut self.fresh) && std::fs::create_dir_all(cache()).is_ok() { let _ = std::fs::write(cache().join("tmdb.json"), serde_json::to_string(&self.known).unwrap_or_default()); }
    }

    pub fn extra(&self, t: &Title) -> Option<&Extra> {
        self.known.get(&name(t)).filter(|_| self.on())
    }

    pub fn picture(&self, t: &Title, wide: bool) -> Option<Pic> {
        let e = self.extra(t)?;
        let (path, size) = if wide { (e.wide.as_ref()?, "w1280") } else { (e.poster.as_ref()?, "w342") };
        Some(Pic::Web(format!("{}{size}{path}", images())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_sichere_treffer() {
        let mut t = crate::library::examples().remove(0);
        t.name = "Metropolis".into();
        t.year = Some(1927);
        let hits: Value = serde_json::from_str(r#"{"results":[{"id":1,"title":"Metropolis","release_date":"2001-05-26"},{"id":2,"title":"Metropolis neu","release_date":"1927-01-01"},{"id":3,"title":"Métropolis","release_date":"1927-02-06"}]}"#).unwrap();
        assert_eq!(pick(&hits, &t), Some(3), "Jahr und Name muessen passen");
        t.year = Some(1950);
        assert_eq!(pick(&hits, &t), None);
        t.year = None;
        assert_eq!(pick(&hits, &t), Some(1));
        t.name = "Metro".into();
        assert_eq!(pick(&hits, &t), None, "aehnlich reicht nicht");
    }
}
