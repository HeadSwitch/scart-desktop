//! Filme, Serien und Sender einer Xtream-Quelle, mit dem eigenen Zugang beim eigenen Anbieter.

use crate::lang::tr;
use crate::say;
use crate::cloud::{Account, HTTP};
use crate::library::{Episode, Home, Kind, Media, Pic, Title, Version, fold, marks, tidy};
use base64::Engine;
use regex::Regex;
use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fmt;
use std::io::{BufReader, Read};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use url::Url;

/// Nimmt "host:port", eine volle Adresse oder einen kompletten get.php-Link mit Zugangsdaten.
pub fn parse(server: &str, user: &str, pass: &str) -> Option<(String, String, String)> {
    let text = server.trim();
    if text.is_empty() {
        return None;
    }
    let mut url = Url::parse(&if text.contains("://") { text.to_owned() } else { format!("https://{text}") }).ok()?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return None;
    }
    let own = |typed: &str, name: &str| if typed.trim().is_empty() { url.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned()) } else { Some(typed.trim().to_owned()) }.filter(|s| !s.is_empty());
    let (user, pass) = (own(user, "username")?, own(pass, "password")?);
    let path = url.path().trim_end_matches('/').to_owned();
    let path = if path.ends_with(".php") { path.rsplit_once('/').map_or("", |p| p.0).to_owned() } else { path };
    url.set_path(&format!("{path}/"));
    let _ = (url.set_username(""), url.set_password(None));
    url.set_query(None);
    url.set_fragment(None);
    Some((url.into(), user, pass))
}

fn explain(e: &ureq::Error) -> String {
    match e {
        ureq::Error::Timeout(_) => tr("The source is not responding.", "Die Quelle antwortet nicht."),
        ureq::Error::HostNotFound => tr("The address of the source was not found.", "Die Adresse der Quelle wurde nicht gefunden."),
        ureq::Error::Tls(_) | ureq::Error::Rustls(_) => tr("No secure connection is possible. If your provider has no HTTPS, put http:// in front.", "Keine sichere Verbindung möglich. Falls dein Anbieter kein HTTPS hat, schreibe http:// davor."),
        ureq::Error::Io(e) if e.kind() == std::io::ErrorKind::InvalidData => tr("No secure connection is possible. If your provider has no HTTPS, put http:// in front.", "Keine sichere Verbindung möglich. Falls dein Anbieter kein HTTPS hat, schreibe http:// davor."),
        _ => tr("The source can't be reached.", "Die Quelle ist nicht erreichbar."),
    }.into()
}

fn call(a: &Account, pass: &str, action: &str, extra: &[(&str, &str)]) -> Result<impl Read + use<>, String> {
    let mut url = Url::parse(&a.base).and_then(|u| u.join("player_api.php")).map_err(|_| tr("This address is not valid.", "Diese Adresse ist ungültig."))?;
    url.query_pairs_mut().append_pair("username", &a.user).append_pair("password", pass);
    if !action.is_empty() { url.query_pairs_mut().append_pair("action", action); }
    url.query_pairs_mut().extend_pairs(extra);
    // Grosse Listen brauchen ihre Zeit, und manche Server leiten auf ein anderes Tor um.
    let r = HTTP.get(url.as_str()).config().timeout_global(Some(Duration::from_secs(300))).timeout_recv_response(Some(Duration::from_secs(60))).max_redirects(5).build().call().map_err(|e| explain(&e))?;
    match r.status().as_u16() {
        200..=299 => Ok(BufReader::new(r.into_body().into_with_config().limit(1 << 30).reader())),
        c @ (401 | 403) => Err(say!("The source refuses ({c}). Are the username and password right?", "Die Quelle lehnt ab ({c}). Stimmen Benutzername und Passwort?")),
        404 => Err(tr("No Xtream source answers at this address.", "Unter dieser Adresse antwortet keine Xtream-Quelle.").into()),
        c => Err(say!("The source reports an error ({c}).", "Die Quelle meldet einen Fehler ({c}).")),
    }
}

/// Prueft den Zugang.
pub fn check(a: &Account, pass: &str) -> Result<(), String> {
    let j: Value = serde_json::from_reader(call(a, pass, "", &[])?).map_err(|_| tr("No Xtream source answers at this address.", "Unter dieser Adresse antwortet keine Xtream-Quelle."))?;
    let info = j.get("user_info").ok_or(tr("No Xtream source answers at this address.", "Unter dieser Adresse antwortet keine Xtream-Quelle."))?;
    if text(&info["auth"]).as_deref() != Some("1") {
        return Err(tr("The username or password is wrong.", "Benutzername oder Passwort ist falsch.").into());
    }
    match text(&info["status"]) {
        Some(s) if !s.eq_ignore_ascii_case("active") && s != "null" => Err(say!("Your access is not active ({}).", "Dein Zugang ist nicht aktiv ({}).", s.chars().take(20).collect::<String>())),
        _ => Ok(()),
    }
}

/// Zahl, Text und Wahrheitswert als Text, von einer Liste der erste Eintrag.
fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.trim().to_owned()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Array(a) => a.iter().find_map(|v| v.as_str()).map(|s| s.trim().to_owned()),
        _ => None,
    }.filter(|s| !s.is_empty())
}

/// Ein Feld, das je nach Server Zahl, Text, Liste oder gar nichts ist.
#[derive(Default)]
struct Loose(Option<String>);

impl<'de> Deserialize<'de> for Loose {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Loose;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("irgendetwas") }
            fn visit_str<E>(self, s: &str) -> Result<Loose, E> { Ok(Loose(Some(s.trim()).filter(|s| !s.is_empty()).map(str::to_owned))) }
            fn visit_i64<E>(self, n: i64) -> Result<Loose, E> { Ok(Loose(Some(n.to_string()))) }
            fn visit_u64<E>(self, n: u64) -> Result<Loose, E> { Ok(Loose(Some(n.to_string()))) }
            fn visit_f64<E>(self, n: f64) -> Result<Loose, E> { Ok(Loose(Some(n.to_string()))) }
            fn visit_bool<E>(self, b: bool) -> Result<Loose, E> { Ok(Loose(Some(if b { "1" } else { "0" }.into()))) }
            fn visit_unit<E>(self) -> Result<Loose, E> { Ok(Loose(None)) }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Loose, A::Error> {
                let mut first = None;
                while let Some(Loose(v)) = a.next_element()? { first = first.or(v) }
                Ok(Loose(first))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Loose, A::Error> {
                while a.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(Loose(None))
            }
        }
        d.deserialize_any(V)
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Raw {
    stream_id: Loose,
    series_id: Loose,
    name: Loose,
    stream_icon: Loose,
    cover: Loose,
    backdrop_path: Loose,
    plot: Loose,
    genre: Loose,
    added: Loose,
    last_modified: Loose,
    category_id: Loose,
    category_name: Loose,
    container_extension: Loose,
    num: Loose,
    #[serde(rename = "releaseDate")]
    release: Loose,
    release_date: Loose,
    year: Loose,
    tv_archive: Loose,
    tv_archive_duration: Loose,
}

/// Liest eine Liste Eintrag fuer Eintrag, damit auch sehr grosse Listen in den Speicher passen.
struct Each<F>(F);

impl<'de, F: FnMut(Raw)> DeserializeSeed<'de> for Each<F> {
    type Value = ();
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de, F: FnMut(Raw)> Visitor<'de> for Each<F> {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("eine Liste") }
    fn visit_seq<A: SeqAccess<'de>>(mut self, mut a: A) -> Result<(), A::Error> {
        while let Some(r) = a.next_element()? { (self.0)(r) }
        Ok(())
    }
    // Einige Server liefern {"0":{...},"1":{...}}.
    fn visit_map<A: MapAccess<'de>>(mut self, mut a: A) -> Result<(), A::Error> {
        while let Some((_, r)) = a.next_entry::<IgnoredAny, Entry>()? { if let Entry(Some(r)) = r { (self.0)(r) } }
        Ok(())
    }
    fn visit_unit<E>(self) -> Result<(), E> { Ok(()) }
    fn visit_bool<E>(self, _: bool) -> Result<(), E> { Ok(()) }
}

struct Entry(Option<Raw>);
impl<'de> Deserialize<'de> for Entry {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Any { Raw(Box<Raw>), Other(IgnoredAny) }
        Ok(Entry(match Any::deserialize(d)? { Any::Raw(r) => Some(*r), Any::Other(_) => None }))
    }
}

fn list(a: &Account, pass: &str, action: &str, stop: &AtomicBool, mut on: impl FnMut(Raw)) -> Result<(), String> {
    let mut d = serde_json::Deserializer::from_reader(call(a, pass, action, &[])?);
    Each(|r| if !stop.load(Ordering::Relaxed) { on(r) }).deserialize(&mut d).map_err(|e| if e.is_io() { tr("The connection to the source was lost.", "Die Verbindung zur Quelle ist abgerissen.").into() } else { tr("The source's answer can't be read.", "Die Antwort der Quelle ist unlesbar.").to_owned() })
}

const TAG: &str = r"DE|AT|CH|GER|GERMAN|DEUTSCH|EN|ENG|ENGLISH|US|USA|UK|FR|IT|ES|NL|PL|TR|PT|BR|RU|AR|GR|SE|NO|DK|FI|AL|RO|BG|HU|CZ|IN|LAT|EX-?YU|MULTI(?:-?SUBS?)?|SUBS?|DL|DUAL|VOD|SD|HD|FHD|QHD|UHD|4K|8K|3D|HDR(?:10\+?)?|DV|HEVC|H\.?26[45]|X26[45]|720P|1080P|2160P|WEB-?DL|BLURAY|NF|AMZ|D\+|ATMOS|CAM|HDCAM|TS|HDTS";
fn re(s: &str) -> Regex {
    Regex::new(&s.replace("TAGS", &format!(r"(?:{TAG})(?:[\s\-+/|,]+(?:{TAG}))*"))).unwrap()
}
// Ein Laenderkuerzel zaehlt nur mit Trennzeichen, damit "IT (2017)" ein Titel bleibt.
static FRAMED: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*(?:\|\s*TAGS\s*\||\[\s*TAGS\s*\]|\(\s*TAGS\s*\))\s*[-:]?\s*"));
static PREFIX: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*TAGS\s*(?:\||:|\s-|-\s)\s*"));
static BRACKETS: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\s*(?:\[[^\]]*\]|\(\s*TAGS\s*\))"));
static TRAILING: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\s+(?:4K|8K|UHD|FHD|HDR|HEVC|1080P|2160P|720P)$"));
static YEAR: LazyLock<Regex> = LazyLock::new(|| re(r"\s*\(((?:19|20)\d{2})(?:\s*-\s*(?:\d{4})?)?\)|\s+-\s+((?:19|20)\d{2})$|\[((?:19|20)\d{2})\]"));
static DIVIDER: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*[#*=~•_-]{2,}.*"));
static PART: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)S\d{1,3}\s*E\d{1,4}"));

fn squeeze(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn unframed(raw: &str) -> String {
    let mut s = raw.trim().to_owned();
    for _ in 0..3 {
        s = FRAMED.replace(&s, "").into_owned();
        s = PREFIX.replace(&s, "").into_owned();
    }
    s
}

/// Macht aus "|DE| Metropolis (1927) [4K]" den Titel "Metropolis" und das Jahr 1927.
fn clean(raw: &str) -> (String, Option<i32>) {
    let mut s = unframed(&raw.replace('_', " "));
    let mut year = None;
    if let Some(c) = YEAR.captures_iter(&s).last() {
        year = c.get(1).or(c.get(2)).or(c.get(3)).and_then(|m| m.as_str().parse().ok());
        s.replace_range(c.get(0).unwrap().range(), "");
    }
    s = BRACKETS.replace_all(&s, "").into_owned();
    for _ in 0..3 { s = TRAILING.replace(s.trim_end(), "").into_owned() }
    let s = squeeze(&s).trim_matches([' ', '-', '|', ':']).to_owned();
    (if s.is_empty() { raw.trim().to_owned() } else { s }, year)
}

/// Fassung aus Rohname und Kategorie. Der Titel selbst zaehlt nicht mit, "IT" ist dort kein Kuerzel.
fn version(raw: &str, name: &str, category: &str) -> (String, u8) {
    let words = |s: &str| -> Vec<String> {
        // Kurze Kuerzel zaehlen nur in Grossbuchstaben, sonst wird aus "it" Italienisch.
        s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && (w.len() > 2 || w.chars().all(|c| !c.is_lowercase()))).map(str::to_lowercase).collect()
    };
    let own = words(&raw.replacen(name, " ", 1));
    let (label, rank) = marks(&own, 0);
    if label != "Original" { return (label, rank) }
    marks(&words(category), 0)
}

/// Sendername ohne Laenderkuerzel. None bei Trennzeilen wie "##### SPORT #####".
fn channel(raw: &str) -> Option<String> {
    if DIVIDER.is_match(raw) {
        return None;
    }
    let s = squeeze(&unframed(raw));
    Some(if s.is_empty() { raw.trim().to_owned() } else { s }).filter(|s| !s.is_empty())
}

/// Laesst nur http(s)-Bilder zu, damit eine Quelle keine lokalen Dateien ansprechen kann.
fn image(s: Option<String>) -> Option<Pic> {
    let u = Url::parse(s?.trim()).ok()?;
    (matches!(u.scheme(), "http" | "https") && u.host_str().is_some()).then(|| Pic::Web(u.into()))
}

fn genres(s: Option<String>) -> String {
    s.map_or(String::new(), |s| s.split([',', '/', '|']).map(str::trim).filter(|g| !g.is_empty()).take(3).collect::<Vec<_>>().join(", "))
}

fn year(s: &Option<String>) -> Option<i32> {
    s.as_ref()?.get(..4)?.parse().ok().filter(|y| (1900..2100).contains(y))
}

/// Alle Filme, Serien und Sender. [count] meldet, wie viele es bisher sind.
pub fn titles(a: &Account, pass: &str, stop: &AtomicBool, count: impl Fn(usize)) -> Result<Vec<Title>, String> {
    let mut out: Vec<Title> = vec![];
    let mut twins: HashMap<(Kind, String, i32), usize> = HashMap::new();
    for (kind, what, cats) in [(Kind::Movie, "get_vod_streams", "get_vod_categories"), (Kind::Series, "get_series", "get_series_categories"), (Kind::Live, "get_live_streams", "get_live_categories")] {
        let mut names = HashMap::new();
        list(a, pass, cats, stop, |r| if let (Some(id), Some(n)) = (r.category_id.0, r.category_name.0) { names.insert(id, n); })?;
        list(a, pass, what, stop, |r| {
            let Some(id) = r.stream_id.0.or(r.series_id.0).and_then(|s| s.parse::<u64>().ok()) else { return };
            let Some(raw) = r.name.0 else { return };
            let category = r.category_id.0.and_then(|c| names.get(&c)).cloned().unwrap_or_default();
            let nice = squeeze(unframed(&category).trim_matches(['|', '-', ' ', '#', '*', '=']));
            let home = Home::Cloud(a.id.clone());
            let stream = |ext: String| Media::Stream { account: a.id.clone(), kind, id, ext };
            if kind == Kind::Live {
                let Some(name) = channel(&raw) else { return };
                let archive = if r.tv_archive.0.as_deref() == Some("1") { r.tv_archive_duration.0.and_then(|d| d.parse().ok()).unwrap_or(1).clamp(1, 30) } else { 0 };
                out.push(Title {
                    poster: image(r.stream_icon.0), category: nice, id, archive, versions: vec![Version { label: String::new(), rank: 0, media: stream("ts".into()), size: 0 }],
                    added: r.num.0.and_then(|n| n.parse().ok()).unwrap_or(id as i64), ..Title::new(format!("{}|l{id}", a.id), kind, name, home)
                });
            } else {
                let (name, y) = clean(&raw);
                let y = y.or(year(&r.year.0)).or(year(&r.release.0)).or(year(&r.release_date.0));
                let (label, rank) = version(&raw, &name, &category);
                let v = Version { label, rank, media: stream(r.container_extension.0.unwrap_or_else(|| "mp4".into())), size: 0 };
                let added = r.added.0.or(r.last_modified.0).and_then(|n| n.parse().ok()).unwrap_or(0);
                // Derselbe Film steht oft in mehreren Kategorien und Sprachen. Serien bleiben getrennt, ihre Folgen koennen sich unterscheiden.
                let twin = y.filter(|_| kind == Kind::Movie).map(|y| (kind, fold(&name), y));
                if let Some(&i) = twin.as_ref().and_then(|t| twins.get(t)) {
                    let t = &mut out[i];
                    if !t.versions.iter().any(|o| o.media == v.media) { t.versions.push(v) }
                    if t.poster.is_none() { t.poster = image(r.stream_icon.0) }
                    t.added = t.added.max(added);
                    return;
                }
                if let Some(t) = twin { twins.insert(t, out.len()); }
                out.push(Title {
                    year: y, genre: genres(r.genre.0), category: nice, plot: r.plot.0.unwrap_or_default(), wide: image(r.backdrop_path.0).unwrap_or(Pic::None), poster: image(r.stream_icon.0.or(r.cover.0)), added, id,
                    versions: if kind == Kind::Movie { vec![v] } else { vec![] }, ..Title::new(format!("{}|{}{id}", a.id, if kind == Kind::Movie { "m" } else { "s" }), kind, name, home)
                });
            }
            if out.len().is_multiple_of(500) { count(out.len()) }
        })?;
        count(out.len());
    }
    out.iter_mut().for_each(|t| tidy(&mut t.versions));
    out.shrink_to_fit();
    Ok(out)
}

/// Was die Quelle zu einem einzelnen Titel weiss. Bei Serien gehoeren die Folgen dazu.
#[derive(Default, Debug)]
pub struct Info {
    pub plot: String,
    pub genre: String,
    pub minutes: u32,
    pub wide: Option<Pic>,
    pub episodes: Vec<Episode>,
}

pub fn info(a: &Account, pass: &str, t: &Title) -> Result<Info, String> {
    let (action, name) = if t.series() { ("get_series_info", "series_id") } else { ("get_vod_info", "vod_id") };
    // Manche Server liefern [] statt eines Objekts, wenn sie nichts wissen.
    let j: Value = serde_json::from_reader(call(a, pass, action, &[(name, &t.id.to_string())])?).unwrap_or_default();
    let i = &j["info"];
    Ok(Info {
        plot: text(&i["plot"]).or(text(&i["description"])).unwrap_or_default(), genre: genres(text(&i["genre"])),
        minutes: text(&i["duration_secs"]).and_then(|s| s.parse::<f64>().ok()).map_or(0, |s| (s / 60.0) as u32), wide: image(text(&i["backdrop_path"])),
        episodes: if t.series() { episodes(&a.id, &j["episodes"]) } else { vec![] },
    })
}

/// "episodes" kommt je nach Server als {"1":[...]}, als [[...]] oder als flache Liste.
fn episodes(account: &str, raw: &Value) -> Vec<Episode> {
    fn walk(account: &str, v: &Value, hint: Option<u32>, out: &mut Vec<Episode>) {
        match v {
            Value::Object(o) if o.contains_key("id") => {
                let Some(id) = text(&v["id"]).and_then(|s| s.parse().ok()) else { return };
                let n = |k: &str| text(&v[k]).and_then(|s| s.parse::<u32>().ok());
                let season = n("season").or(hint).unwrap_or(1);
                let number = n("episode_num").unwrap_or_else(|| out.iter().filter(|e| e.season == season).count() as u32 + 1);
                let title = text(&v["title"]).unwrap_or_default();
                // Aus "Serie - S01E03 - Der Fund" wird "Der Fund".
                let name = PART.find_iter(&title).last().map_or_else(|| clean(&title).0, |m| title[m.end()..].trim_matches([' ', '-', ':', '.', '|']).to_owned());
                out.push(Episode { key: format!("{account}|e{id}"), season, number, name, media: Some(Media::Stream { account: account.into(), kind: Kind::Series, id, ext: text(&v["container_extension"]).unwrap_or("mp4".into()) }) });
            }
            Value::Object(o) => o.iter().for_each(|(k, v)| walk(account, v, k.parse().ok(), out)),
            Value::Array(a) => a.iter().for_each(|v| walk(account, v, hint, out)),
            _ => {}
        }
    }
    let mut out = vec![];
    walk(account, raw, None, &mut out);
    out.sort_by_key(|e| (e.season == 0, e.season, e.number));
    out.dedup_by(|a, b| a.key == b.key);
    out
}

/// Die Adresse zum Abspielen. Bei Xtream gehoeren die Zugangsdaten hinein, deshalb entsteht sie erst jetzt.
pub fn stream(a: &Account, pass: &str, kind: Kind, id: u64, ext: &str) -> Option<String> {
    address(a, &[match kind { Kind::Movie => "movie", Kind::Series => "series", Kind::Live => "live" }, &a.user, pass, &format!("{id}.{ext}")])
}

fn address(a: &Account, parts: &[&str]) -> Option<String> {
    let mut u = Url::parse(&a.base).ok()?;
    u.path_segments_mut().ok()?.pop_if_empty().extend(parts);
    Some(u.into())
}

/// Eine Sendung im Programm.
#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct Program {
    pub title: String,
    pub start: i64,
    pub stop: i64,
    /// Beginn in der Zeit des Servers, wenn sie sich nachholen laesst.
    pub again: Option<String>,
}

/// Eine vergangene Sendung.
pub fn again(a: &Account, pass: &str, channel: u64, p: &Program) -> Option<String> {
    address(a, &["timeshift", &a.user, pass, &((p.stop - p.start) / 60).to_string(), p.again.as_deref()?, &format!("{channel}.ts")])
}

pub fn programs(a: &Account, pass: &str, t: &Title, now: i64) -> Result<Vec<Program>, String> {
    let j: Value = serde_json::from_reader(call(a, pass, "get_short_epg", &[("stream_id", &t.id.to_string()), ("limit", "96")])?).unwrap_or_default();
    let list = |j: &Value| listings(j, now - t.archive as i64 * 86_400, now);
    let short = list(&j);
    if t.archive == 0 { return Ok(short) }
    // Das kurze Programm beginnt meist erst jetzt. Zum Nachholen braucht es das ganze.
    let whole = call(a, pass, "get_simple_data_table", &[("stream_id", &t.id.to_string())]).ok().and_then(|r| serde_json::from_reader(r).ok()).map(|j: Value| list(&j)).unwrap_or_default();
    Ok(if whole.len() > short.len() { whole } else { short })
}

fn listings(j: &Value, since: i64, now: i64) -> Vec<Program> {
    let mut out: Vec<Program> = j["epg_listings"].as_array().into_iter().flatten().filter_map(|p| {
        let raw = text(&p["title"])?;
        // Die Texte kommen in Base64, bei manchen Servern aber auch einfach so.
        let title = base64::engine::general_purpose::STANDARD.decode(&raw).ok().and_then(|b| String::from_utf8(b).ok()).filter(|s| !s.chars().any(|c| c < ' ')).unwrap_or(raw).trim().to_owned();
        let time = |k: &str| text(&p[k]).and_then(|s| s.parse::<i64>().ok());
        let (start, stop) = (time("start_timestamp")?, time("stop_timestamp")?);
        let server = text(&p["start"]).filter(|s| s.len() >= 16 && s.is_ascii()).map(|s| format!("{}:{}-{}", &s[..10], &s[11..13], &s[14..16]));
        let again = server.filter(|_| start >= since && start < now && text(&p["has_archive"]).as_deref() != Some("0"));
        (!title.is_empty() && stop > start).then_some(Program { title, start, stop, again })
    }).collect();
    out.sort_by_key(|p| p.start);
    out.dedup_by_key(|p| p.start);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::Service;
    use std::io::{BufRead, Write};

    #[test]
    fn namen_wie_auf_dem_fernseher() {
        for (raw, name, year) in [("|DE| Metropolis (1927) [4K]", "Metropolis", Some(1927)), ("DE - Nosferatu (1922)", "Nosferatu", Some(1922)), ("IT (2017)", "IT", Some(2017)), ("[DE/EN] Faust - 1926", "Faust", Some(1926)), ("4K-DE: Der General 1080p", "Der General", None), ("Die Reise zum Mond [1902]", "Die Reise zum Mond", Some(1902)), ("2012 (2009)", "2012", Some(2009))] {
            assert_eq!(clean(raw), (name.to_owned(), year), "{raw}");
        }
        assert_eq!(version("|DE| Metropolis (1927) [4K]", "Metropolis", "").0, "4K, Deutsch");
        assert_eq!(version("IT (2017)", "IT", "").0, "Original", "der Titel ist kein Kuerzel");
        assert_eq!(version("IT (2017)", "IT", "DE | Horror").0, "Deutsch", "die Kategorie hilft aus");
        assert_eq!(channel("DE: Das Erste HD").as_deref(), Some("Das Erste HD"));
        assert_eq!(channel("##### SPORT #####"), None);
    }

    #[test]
    fn zugang_in_jeder_schreibweise() {
        let want = Some(("http://tv.beispiel.de:8080/".to_owned(), "ich".to_owned(), "ge heim".to_owned()));
        assert_eq!(parse("http://tv.beispiel.de:8080/get.php?username=ich&password=ge%20heim&type=m3u_plus", "", ""), want);
        assert_eq!(parse("http://tv.beispiel.de:8080", "ich", "ge heim"), want);
        assert_eq!(parse("tv.beispiel.de", "ich", "x").unwrap().0, "https://tv.beispiel.de/");
        assert_eq!(parse("tv.beispiel.de", "ich", ""), None);
        let a = Account { id: "x".into(), service: Service::Xtream, base: "http://tv.beispiel.de:8080/".into(), user: "ich".into(), read: 0 };
        assert_eq!(stream(&a, "a/b", Kind::Live, 7, "ts").unwrap(), "http://tv.beispiel.de:8080/live/ich/a%2Fb/7.ts");
        let p = Program { title: "Tagesschau".into(), start: 0, stop: 900, again: Some("2026-12-29:20-00".into()) };
        assert_eq!(again(&a, "p", 7, &p).unwrap(), "http://tv.beispiel.de:8080/timeshift/ich/p/15/2026-12-29:20-00/7.ts");
    }

    fn serve() -> Account {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/", l.local_addr().unwrap());
        std::thread::spawn(move || for mut s in l.incoming().flatten() {
            let mut line = String::new();
            let mut r = std::io::BufReader::new(s.try_clone().unwrap());
            r.read_line(&mut line).unwrap();
            loop { let mut h = String::new(); if r.read_line(&mut h).unwrap() < 3 { break } }
            let action = line.split("action=").nth(1).and_then(|a| a.split(['&', ' ']).next()).unwrap_or("");
            let body = match action {
                "" if line.contains("password=geheim") => r#"{"user_info":{"auth":1,"status":"Active"}}"#,
                "" => r#"{"user_info":{"auth":0}}"#,
                "get_vod_categories" => r#"[{"category_id":"1","category_name":"DE | Science-Fiction"},{"category_id":2,"category_name":"EN | Horror"}]"#,
                "get_vod_streams" => r#"[{"num":1,"name":"DE - Metropolis (1927)","stream_id":1,"stream_icon":"http://bild/1.jpg","added":"5","category_id":"1","container_extension":"mkv","x":{"y":[1]}},
                    {"name":"EN - Metropolis (1927) [4K]","stream_id":"2","stream_icon":"file:///etc/passwd","category_id":"2","rating":null},{"name":"Ohne Nummer"},{"name":"IT (2017)","stream_id":3,"category_id":"2"}]"#,
                "get_series" => r#"{"0":{"name":"DE - Dark","series_id":9,"cover":"","backdrop_path":["http://bild/d.jpg","x"],"genre":"Krimi / Drama"},"1":false}"#,
                "get_live_streams" => r#"[{"name":"--- NEWS ---","stream_id":4},{"num":2,"name":"DE: Das Erste HD","stream_id":5,"tv_archive":1,"tv_archive_duration":"3"}]"#,
                "get_series_info" => r#"{"info":{"plot":"Zeit."},"episodes":{"2":[{"id":"30","episode_num":1,"title":"Dark - S02E01 - Anfänge"}],"1":[{"id":21,"episode_num":"2","title":"Lügen","container_extension":"mkv"},{"id":"20","episode_num":1,"title":""}]}}"#,
                "get_short_epg" => r#"{"epg_listings":[{"title":"VGFnZXNzY2hhdQ==","start":"2026-12-29 20:00:00","start_timestamp":"1000","stop_timestamp":"1900"},{"title":"Tatort!","start_timestamp":1900,"stop_timestamp":"7300"}]}"#,
                _ => "[]",
            };
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        });
        Account::new(Service::Xtream, &base, "ich", "geheim").unwrap().0
    }

    #[test]
    fn liest_eine_quelle_mit_allen_eigenheiten() {
        let a = serve();
        assert_eq!(check(&a, "geheim"), Ok(()));
        assert_eq!(check(&a, "falsch").unwrap_err(), "Benutzername oder Passwort ist falsch.");
        let all = titles(&a, "geheim", &AtomicBool::new(false), |_| {}).unwrap();
        assert_eq!(all.iter().map(|t| (t.kind, t.name.as_str(), t.category.as_str())).collect::<Vec<_>>(), [(Kind::Movie, "Metropolis", "Science-Fiction"), (Kind::Movie, "IT", "Horror"), (Kind::Series, "Dark", ""), (Kind::Live, "Das Erste HD", "")]);
        assert_eq!(all[0].versions.iter().map(|v| v.label.as_str()).collect::<Vec<_>>(), ["Deutsch", "4K, Englisch"], "die eigene Sprache zuerst");
        assert_eq!((all[1].poster.clone(), all[2].genre.as_str(), all[3].archive), (None, "Krimi, Drama", 3));
        let i = info(&a, "geheim", &all[2]).unwrap();
        assert_eq!(i.episodes.iter().map(|e| (e.season, e.number, e.name.as_str())).collect::<Vec<_>>(), [(1, 1, ""), (1, 2, "Lügen"), (2, 1, "Anfänge")]);
        let p = programs(&a, "geheim", &all[3], 2000).unwrap();
        assert_eq!(p.iter().map(|p| (p.title.as_str(), p.again.as_deref())).collect::<Vec<_>>(), [("Tagesschau", Some("2026-12-29:20-00")), ("Tatort!", None)]);
        assert!(!serde_json::to_string(&all).unwrap().contains("geheim"), "Zugangsdaten landen nicht im Zwischenspeicher");
    }
}
