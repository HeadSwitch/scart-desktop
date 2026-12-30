//! Die eigenen Dateien bei TorBox, Real-Debrid, AllDebrid, Premiumize oder auf einem anderen Speicher mit WebDAV.
//! Scart liest nur, was dort im Konto liegt. Gesucht, hinzugefuegt oder geprueft wird nichts.

use crate::lang::tr;
use crate::say;
use crate::library::{Media, is_extra, is_video};
use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use std::path::Path;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, UNIX_EPOCH};
use ureq::Agent;
use ureq::http::Request;
use url::Url;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Service {
    TorBox,
    RealDebrid,
    AllDebrid,
    Premiumize,
    WebDav,
    Xtream,
}

impl Service {
    pub const ALL: [Service; 6] = [Service::Xtream, Service::TorBox, Service::RealDebrid, Service::AllDebrid, Service::Premiumize, Service::WebDav];

    pub fn label(self) -> &'static str {
        match self { Service::TorBox => "TorBox", Service::RealDebrid => "Real-Debrid", Service::AllDebrid => "AllDebrid", Service::Premiumize => "Premiumize", Service::WebDav => "WebDAV", Service::Xtream => "Xtream" }
    }

    /// Feste Adresse des Dienstes. Ohne gibt der Nutzer sie selbst an.
    pub fn address(self) -> Option<&'static str> {
        match self {
            Service::TorBox => Some("https://webdav.torbox.app/"),
            Service::RealDebrid => Some("https://dav.real-debrid.com/"),
            Service::AllDebrid => Some("https://webdav.debrid.it/"),
            Service::Premiumize => Some("https://webdav.premiumize.me/"),
            Service::WebDav | Service::Xtream => None,
        }
    }

    /// Wie die beiden Felder heissen. Ohne zweites reicht dem Dienst ein Schluessel.
    pub fn fields(self) -> (&'static str, Option<&'static str>) {
        match self {
            Service::TorBox => (tr("TorBox email", "E-Mail bei TorBox"), Some(tr("Password", "Passwort"))),
            Service::RealDebrid => (tr("Username", "Benutzername"), Some(tr("WebDAV password", "WebDAV-Passwort"))),
            Service::AllDebrid => (tr("API key", "API-Schlüssel"), None),
            Service::Premiumize => (tr("Customer ID", "Kundennummer"), Some(tr("PIN (API key)", "PIN (API-Schlüssel)"))),
            Service::WebDav | Service::Xtream => (tr("Username", "Benutzername"), Some(tr("Password", "Passwort"))),
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Service::TorBox => tr("Shows the movies and series in your account. Sign in with your TorBox email and password.", "Zeigt die Filme und Serien aus deinem Konto. Du meldest dich mit E-Mail und Passwort von TorBox an."),
            Service::RealDebrid => tr("You find the username and WebDAV password in your account on real-debrid.com. The WebDAV password is not the one you sign in with there.", "Benutzername und WebDAV-Passwort stehen auf real-debrid.com in deinem Konto. Das WebDAV-Passwort ist ein anderes als das, mit dem du dich dort anmeldest."),
            Service::AllDebrid => tr("Create a key on alldebrid.com under “API keys” and enter it here. You don't need a password.", "Lege auf alldebrid.com unter „API keys“ einen Schlüssel an und trage ihn hier ein. Ein Passwort brauchst du nicht."),
            Service::Premiumize => tr("You find the customer ID and PIN, also called API key, in your account on premiumize.me.", "Kundennummer und PIN, auch API-Schlüssel genannt, stehen auf premiumize.me in deinem Konto."),
            Service::Xtream => tr("Movies, series and live channels from your provider. You can also paste the whole link, it already contains the username and password.", "Filme, Serien und Live-Sender von deinem Anbieter. Du kannst auch den ganzen Link einfügen, dann stehen Benutzername und Passwort schon darin."),
            Service::WebDav => tr("For a NAS, Nextcloud or any other storage with WebDAV.", "Für ein NAS, Nextcloud oder einen anderen Speicher mit WebDAV."),
        }
    }

    fn missing(self) -> &'static str {
        match self {
            Service::TorBox => tr("Please enter your email and password.", "Bitte E-Mail und Passwort angeben."),
            Service::RealDebrid => tr("Please enter your username and WebDAV password.", "Bitte Benutzername und WebDAV-Passwort angeben."),
            Service::AllDebrid => tr("Please enter the API key.", "Bitte den API-Schlüssel angeben."),
            Service::Premiumize => tr("Please enter your customer ID and PIN.", "Bitte Kundennummer und PIN angeben."),
            Service::Xtream => tr("Please enter the address, username and password.", "Bitte Adresse, Benutzername und Passwort angeben."),
            Service::WebDav => tr("Please enter an address, for example https://nas.example.com/dav", "Bitte eine Adresse angeben, etwa https://nas.beispiel.de/dav"),
        }
    }

    /// Seite, auf der die Zugangsdaten stehen.
    pub fn page(self) -> Option<&'static str> {
        match self {
            Service::TorBox => Some("https://torbox.app/settings"),
            Service::RealDebrid => Some("https://real-debrid.com/account"),
            Service::AllDebrid => Some("https://alldebrid.com/apikeys"),
            Service::Premiumize => Some("https://www.premiumize.me/account"),
            Service::WebDav | Service::Xtream => None,
        }
    }
}

/// Ein verbundener Speicher. Das Passwort steht nicht hier, sondern im Schluesselbund, siehe secret.rs.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub service: Service,
    pub base: String,
    pub user: String,
    /// Wann zuletzt eingelesen, in Sekunden.
    #[serde(default)]
    pub read: u64,
}

impl Account {
    /// Ohne Schema gilt https, auf http wechselt nur der Nutzer selbst.
    pub fn new(service: Service, server: &str, user: &str, pass: &str) -> Result<(Account, String), String> {
        let missing = || service.missing().to_owned();
        if service == Service::Xtream {
            let (base, user, pass) = crate::xtream::parse(server, user, pass).ok_or_else(missing)?;
            let id = format!("xt:{user}@{}", base.split_once("://").map_or("", |b| b.1));
            return Ok((Account { id, service, base, user, read: 0 }, pass));
        }
        let text = service.address().unwrap_or(server.trim());
        // Neben dem Schluessel verlangt AllDebrid irgendein Passwort, welches, ist egal.
        let pass = if service.fields().1.is_none() { "scart" } else { pass.trim() };
        let user = user.trim();
        if text.is_empty() || service.address().is_some() && (user.is_empty() || pass.is_empty()) {
            return Err(missing());
        }
        let mut url = Url::parse(&if text.contains("://") { text.to_owned() } else { format!("https://{text}") }).map_err(|_| missing())?;
        if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
            return Err(missing());
        }
        let _ = (url.set_username(""), url.set_password(None));
        url.set_query(None);
        url.set_fragment(None);
        let path = format!("{}/", url.path().trim_end_matches('/'));
        url.set_path(&path);
        let id = if service == Service::WebDav { format!("dav:{user}@{}", &url.as_str()[url.scheme().len() + 3..]) } else { service.label().to_lowercase() };
        Ok((Account { id, service, base: url.into(), user: user.into(), read: 0 }, pass.to_owned()))
    }

    pub fn name(&self) -> String {
        if self.service.address().is_some() { return self.service.label().into() }
        self.url().host_str().unwrap_or("WebDAV").to_owned()
    }

    fn url(&self) -> Url {
        Url::parse(&self.base).expect("wurde beim Verbinden geprueft")
    }

    /// Liegt die Adresse in diesem Speicher? Nur dorthin gehen die Zugangsdaten.
    fn covers(&self, url: &Url) -> bool {
        let b = self.url();
        url.scheme() == b.scheme() && url.host() == b.host() && url.port_or_known_default() == b.port_or_known_default() && url.path().starts_with(b.path())
    }

    /// Die Adresse samt Anmeldung, nur fuer diesen Speicher selbst.
    fn signed(&self, url: &str, pass: &str) -> Option<String> {
        let mut url = Url::parse(url).ok()?;
        if !self.covers(&url) {
            return None;
        }
        if !self.user.is_empty() {
            url.set_username(&self.user).ok()?;
            url.set_password(Some(pass)).ok()?;
        }
        Some(url.into())
    }
}

/// Eine Datei im Speicher. [path] ist lesbar und beginnt unter dem Startordner.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Found {
    pub path: String,
    pub media: Media,
    pub size: u64,
    pub modified: u64,
}

#[derive(Debug, PartialEq)]
struct Entry {
    url: Url,
    path: String,
    folder: bool,
    size: u64,
    modified: u64,
}

pub static HTTP: LazyLock<Agent> = LazyLock::new(|| {
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    Agent::config_builder().tls_config(tls).http_status_as_error(false).allow_non_standard_methods(true).max_redirects(0).max_redirects_will_error(false)
        .timeout_connect(Some(Duration::from_secs(15))).timeout_global(Some(Duration::from_secs(60))).user_agent("Scart").build().into()
});

fn basic(user: &str, pass: &str) -> String {
    use base64::Engine;
    format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{user}:{pass}")))
}

/// Die Adresse, unter der ein Video wirklich liegt. Debrid-Dienste leiten dafuer auf einen anderen Rechner um, und der bekommt die
/// Zugangsdaten nicht zu sehen. mpv kann das nicht uebernehmen: Beim Spulen vergisst es die Anmeldung.
pub fn resolve(a: &Account, pass: &str, url: &str) -> Result<String, String> {
    let signed = a.signed(url, pass).ok_or(tr("This address doesn't belong to the source.", "Diese Adresse passt nicht zur Quelle."))?;
    let mut at = Url::parse(url).map_err(|_| tr("This address is not valid.", "Diese Adresse ist ungültig."))?;
    for _ in 0..6 {
        let own = a.covers(&at);
        let mut r = HTTP.get(at.as_str()).header("Range", "bytes=0-0");
        if own && !a.user.is_empty() { r = r.header("Authorization", basic(&a.user, pass)) }
        let r = r.config().timeout_global(Some(Duration::from_secs(30))).build().call().map_err(|e| explain(&e))?;
        match r.status().as_u16() {
            200..=299 => return Ok(if own { a.signed(at.as_str(), pass).unwrap_or(signed) } else { at.into() }),
            300..=399 => {
                let to = r.headers().get("Location").and_then(|l| l.to_str().ok()).and_then(|l| at.join(l).ok()).filter(|u| matches!(u.scheme(), "http" | "https")).ok_or(tr("The storage redirects to nowhere.", "Der Speicher leitet ins Leere um."))?;
                at = to;
            }
            401 | 403 => return Err(say!("{} refuses this video.", "{} verweigert dieses Video.", a.name())),
            404 | 410 => return Err(tr("This video is no longer there.", "Dieses Video liegt dort nicht mehr.").into()),
            429 => return Err(tr("Too many requests. Please try again in a few minutes.", "Zu viele Anfragen. Bitte in ein paar Minuten noch einmal versuchen.").into()),
            c => return Err(say!("{} reports an error ({c}).", "{} meldet einen Fehler ({c}).", a.name())),
        }
    }
    Err(tr("The storage redirects in circles.", "Der Speicher leitet im Kreis um.").into())
}

/// Uebersetzt Netzfehler in etwas, womit man etwas anfangen kann.
pub fn explain(e: &ureq::Error) -> &'static str {
    match e {
        ureq::Error::Timeout(_) => tr("The storage is not responding.", "Der Speicher antwortet nicht."),
        ureq::Error::HostNotFound => tr("The address was not found. Are you connected to the internet?", "Die Adresse wurde nicht gefunden. Bist du mit dem Internet verbunden?"),
        ureq::Error::Tls(_) | ureq::Error::Rustls(_) => tr("No secure connection (HTTPS) to this storage is possible.", "Keine sichere Verbindung (HTTPS) zu diesem Speicher möglich."),
        ureq::Error::Io(e) if e.kind() == std::io::ErrorKind::InvalidData => tr("No secure connection (HTTPS) to this storage is possible.", "Keine sichere Verbindung (HTTPS) zu diesem Speicher möglich."),
        _ => tr("The storage can't be reached.", "Der Speicher ist nicht erreichbar."),
    }
}

const ASK: &str = r#"<?xml version="1.0" encoding="utf-8"?><propfind xmlns="DAV:"><prop><resourcetype/><getcontentlength/><getlastmodified/></prop></propfind>"#;
fn none() -> &'static str {
    tr("There is no WebDAV at this address.", "Unter dieser Adresse gibt es kein WebDAV.")
}

enum Fail {
    Gone,
    Said(String),
}

fn list(a: &Account, pass: &str, folder: &Url) -> Result<Vec<Entry>, Fail> {
    let said = |s: &str| Err(Fail::Said(s.to_owned()));
    let fixed = a.service.address().is_some();
    let mut waits = [2, 8].into_iter();
    loop {
        let mut r = Request::builder().method("PROPFIND").uri(folder.as_str()).header("Depth", "1").header("Content-Type", "application/xml; charset=utf-8");
        if !a.user.is_empty() { r = r.header("Authorization", basic(&a.user, pass)) }
        let mut answer = match HTTP.run(r.body(ASK).map_err(|_| Fail::Said(none().into()))?) { Ok(r) => r, Err(e) => return said(explain(&e)) };
        let base = folder.as_str() == a.base;
        return match answer.status().as_u16() {
            207 => {
                let text = match answer.body_mut().with_config().limit(64 << 20).read_to_string() { Ok(t) => t, Err(e) => return said(explain(&e)) };
                parse(&text, &a.url(), folder).ok_or(Fail::Said(none().into()))
            }
            401 if fixed => said(&say!("{} doesn't accept these details. Please compare them with your account there.", "{} nimmt diese Angaben nicht an. Bitte vergleiche sie mit deinem Konto dort.", a.name())),
            401 => said(tr("The username or password is wrong.", "Benutzername oder Passwort ist falsch.")),
            403 if fixed => said(&say!("{} denies access. If you use a VPN, try another server.", "{} verweigert den Zugriff. Läuft ein VPN, versuche einen anderen Server.", a.name())),
            403 => said(tr("The storage denies access.", "Der Speicher verweigert den Zugriff.")),
            404 if !base => Err(Fail::Gone),
            404 => said(tr("This folder doesn't exist there.", "Diesen Ordner gibt es dort nicht.")),
            429 => match waits.next() {
                Some(s) => { std::thread::sleep(Duration::from_secs(s)); continue }
                None => said(tr("Too many requests. Please try again in a few minutes.", "Zu viele Anfragen. Bitte in ein paar Minuten noch einmal versuchen.")),
            },
            300..=399 => said(&match answer.headers().get("Location").and_then(|l| l.to_str().ok()).and_then(|l| folder.join(l).ok()) {
                Some(l) => say!("The storage has moved to {}{}. Please use that address.", "Der Speicher ist umgezogen nach {}{}. Bitte diese Adresse angeben.", l.origin().ascii_serialization(), l.path()),
                None => none().into(),
            }),
            200..=299 | 405 | 501 => said(none()),
            c => said(&say!("The storage reports an error ({c}).", "Der Speicher meldet einen Fehler ({c}).")),
        };
    }
}

/// Liest die Antwort auf PROPFIND. Von jeder Adresse zaehlt nur der Pfad: So kann ein Server nicht auf fremde Rechner verweisen, und
/// falsch angegebene Namen hinter einem Proxy stoeren nicht.
fn parse(xml: &str, base: &Url, folder: &Url) -> Option<Vec<Entry>> {
    let doc = roxmltree::Document::parse(xml.trim_start_matches('\u{feff}')).ok()?;
    let root = doc.root_element();
    let is = |n: &roxmltree::Node, s: &str| n.tag_name().name().eq_ignore_ascii_case(s);
    if !is(&root, "multistatus") {
        return None;
    }
    let mut out = vec![];
    for r in root.children().filter(|n| is(n, "response")) {
        let text = |s: &str| r.descendants().find(|n| is(n, s)).and_then(|n| n.text()).map(str::trim);
        let Some(there) = text("href").and_then(|h| folder.join(h).ok()) else { continue };
        let is_folder = r.descendants().any(|n| is(&n, "collection"));
        let here = there.path().trim_end_matches('/');
        if !there.path().starts_with(base.path()) || here == folder.path().trim_end_matches('/') {
            continue;
        }
        let mut url = base.clone();
        url.set_path(&if is_folder { format!("{here}/") } else { there.path().to_owned() });
        let path = percent_decode_str(&here[base.path().len().min(here.len())..]).decode_utf8_lossy().into_owned();
        out.push(Entry {
            url, path, folder: is_folder, size: text("getcontentlength").and_then(|s| s.parse().ok()).unwrap_or(0),
            modified: text("getlastmodified").and_then(|s| httpdate::parse_http_date(s).ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs()),
        });
    }
    Some(out)
}

pub fn check(a: &Account, pass: &str) -> Result<(), String> {
    if a.service == Service::Xtream { return crate::xtream::check(a, pass) }
    match list(a, pass, &a.url()) { Ok(_) => Ok(()), Err(Fail::Said(s)) => Err(s), Err(Fail::Gone) => Err(none().into()) }
}

/// Alle Videos unter dem Startordner. [count] meldet, wie viele es bisher sind.
pub fn videos(a: &Account, pass: &str, stop: &AtomicBool, count: impl Fn(usize)) -> Result<Vec<Found>, String> {
    let base = a.url();
    let mut seen = HashSet::from([base.path().to_owned()]);
    let mut open = VecDeque::from([(base, 0)]);
    let (mut out, mut folders) = (vec![], 0);
    while let Some((at, depth)) = open.pop_front() {
        if stop.load(Ordering::Relaxed) || folders >= 5_000 || out.len() >= 20_000 {
            break;
        }
        let entries = match list(a, pass, &at) {
            Ok(e) => e,
            // Zwischen Auflisten und Oeffnen geloescht.
            Err(Fail::Gone) => continue,
            Err(Fail::Said(s)) => return Err(s),
        };
        folders += 1;
        for e in entries {
            let p = Path::new(&e.path);
            if is_extra(p) {
                continue;
            }
            if !e.folder {
                if is_video(p) { out.push(Found { path: e.path, media: Media::Web { account: a.id.clone(), url: e.url.into() }, size: e.size, modified: e.modified }) }
            } else if depth < 8 && seen.insert(e.url.path().to_owned()) {
                open.push_back((e.url, depth + 1));
            }
        }
        count(out.len());
    }
    Ok(once(out))
}

/// Dieselbe Datei kann bei Debrid-Diensten in mehreren Ordnern stehen. Es bleibt die mit den meisten Ordnern darueber: Deren Namen
/// helfen beim Erkennen.
fn once(mut files: Vec<Found>) -> Vec<Found> {
    files.sort_by(|a, b| b.path.matches('/').count().cmp(&a.path.matches('/').count()).then_with(|| a.path.cmp(&b.path)));
    let mut seen = HashSet::new();
    files.retain(|f| seen.insert(if f.size > 0 { (f.path.rsplit('/').next().unwrap_or("").to_owned(), f.size) } else { (f.path.clone(), 0) }));
    files
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};

    /// Kleiner WebDAV-Speicher unter /dav/ mit Anmeldung ich / geheim2, wie im Test der App fuer Fire TV.
    pub struct Dav {
        pub address: String,
        pub seen: Arc<Mutex<Vec<(String, String)>>>,
    }

    pub const FILES: [&str; 10] = [
        "Filme/Metropolis.1927.German.1080p.BluRay.x264-GRP.mkv", "Filme/Metropolis (1927) 2160p/Metropolis (1927) 2160p.mkv", "Filme/Nosferatu (1922)/film.mkv", "Filme/Nosferatu (1922)/Sample/sample.mkv",
        "Filme/liesmich.txt", "Serien/Dark/Staffel 1/01 - Geheimnisse.mkv", "Serien/Dark/Staffel 1/02 - Lügen.mkv", "Serien/dark.s02e01.german.1080p.web.h264.mkv", "Privat/Urlaub/clip.mp4", "Privat/Feier/clip.mp4",
    ];

    pub fn serve(status: Option<&'static str>) -> Dav {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let dav = Dav { address: format!("http://{}/dav", l.local_addr().unwrap()), seen: Default::default() };
        let seen = dav.seen.clone();
        std::thread::spawn(move || for s in l.incoming().flatten() { answer(s, status, &seen) });
        dav
    }

    fn answer(s: TcpStream, status: Option<&str>, seen: &Mutex<Vec<(String, String)>>) {
        let mut r = BufReader::new(s);
        let (mut first, mut auth, mut depth, mut long) = (String::new(), String::new(), String::new(), 0);
        r.read_line(&mut first).unwrap();
        loop {
            let mut h = String::new();
            r.read_line(&mut h).unwrap();
            let Some((k, v)) = h.trim().split_once(": ") else { break };
            match k.to_lowercase().as_str() { "authorization" => auth = v.into(), "depth" => depth = v.into(), "content-length" => long = v.parse().unwrap(), _ => {} }
        }
        std::io::copy(&mut r.by_ref().take(long), &mut std::io::sink()).unwrap();
        let mut w = first.split(' ');
        let (method, path) = (w.next().unwrap().to_owned(), w.next().unwrap().to_owned());
        seen.lock().unwrap().push((format!("{method} {path}"), auth.clone()));
        let at = percent_decode_str(path.trim_start_matches("/dav").trim_matches('/')).decode_utf8().unwrap().into_owned();
        let mut under: Vec<(String, bool)> = FILES.iter().filter_map(|f| if at.is_empty() { Some(*f) } else { f.strip_prefix(&format!("{at}/")) }).map(|f| f.split_once('/').map_or((f.to_owned(), false), |(d, _)| (d.to_owned(), true))).collect();
        under.dedup();
        let (code, body) = if let Some(s) = status { (s, "<html>Hallo</html>".to_owned()) }
            else if auth != "Basic aWNoOmdlaGVpbTI=" { ("401 Nein", String::new()) }
            else if method != "PROPFIND" || depth != "1" { ("405 Nein", String::new()) }
            else if under.is_empty() { ("404 Weg", String::new()) }
            else {
                let mut base = Url::parse("http://x/dav/").unwrap();
                base.set_path(&format!("/dav/{}", if at.is_empty() { String::new() } else { format!("{at}/") }));
                let row = |name: &str, folder: bool| {
                    let p = base.join(&percent_encoding::utf8_percent_encode(name, percent_encoding::NON_ALPHANUMERIC).to_string()).unwrap().path().to_owned();
                    // Mal nur der Pfad, mal eine ganze Adresse mit fremdem Namen, wie hinter einem Proxy.
                    let href = if folder { format!("{p}/") } else { format!("http://innen:9000{p}") };
                    let kind = if folder { "<D:resourcetype><D:collection/></D:resourcetype>".to_owned() } else { format!("<D:resourcetype/><D:getcontentlength>{}</D:getcontentlength>", 1000 + name.len()) };
                    format!("<D:response><D:href>{href}</D:href><D:propstat><D:prop>{kind}<D:getlastmodified>Sat, 26 Dec 2026 10:00:00 GMT</D:getlastmodified></D:prop></D:propstat></D:response>")
                };
                let own = format!("<D:response><D:href>{}</D:href><D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop></D:propstat></D:response>", base.path());
                ("207 Multi-Status", format!("<?xml version=\"1.0\"?><D:multistatus xmlns:D=\"DAV:\">{own}{}</D:multistatus>", under.iter().map(|(n, f)| row(n, *f)).collect::<String>()))
            };
        let _ = write!(r.get_mut(), "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    }

    pub fn account(d: &Dav, pass: &str) -> (Account, String) {
        Account::new(Service::WebDav, &d.address, "ich", pass).unwrap()
    }

    #[test]
    fn liest_alle_videos_samt_unterordnern() {
        let d = serve(None);
        let (a, pass) = account(&d, "geheim2");
        let all = videos(&a, &pass, &AtomicBool::new(false), |_| {}).unwrap();
        // Zwei verschiedene "clip.mp4" sind im Test gleich gross und zaehlen deshalb als dieselbe Datei.
        assert_eq!(all.len(), 7);
        let f = all.iter().find(|f| f.path == "Filme/Nosferatu (1922)/film.mkv").unwrap();
        assert_eq!(f.modified, 1_798_279_200);
        let Media::Web { url, .. } = &f.media else { panic!() };
        assert!(url.starts_with(&d.address), "fester Rechner, egal was der Server angibt: {url}");
        assert!(!url.contains("geheim2"), "Zugangsdaten stehen nicht in der gemerkten Adresse");
        assert!(d.seen.lock().unwrap().iter().all(|(r, _)| !r.contains("Sample")), "Beiwerk wird nicht einmal geoeffnet");
    }

    #[test]
    fn fehler_werden_erklaert() {
        let d = serve(None);
        let (a, pass) = account(&d, "falsch");
        assert_eq!(check(&a, &pass).unwrap_err(), "Benutzername oder Passwort ist falsch.");
        for (status, want) in [("200 OK", none()), ("500 Kaputt", "Der Speicher meldet einen Fehler (500)."), ("403 Nein", "Der Speicher verweigert den Zugriff.")] {
            let d = serve(Some(status));
            let (mut a, pass) = account(&d, "x");
            assert_eq!(check(&a, &pass).unwrap_err(), want);
            if status.starts_with("403") {
                a.service = Service::RealDebrid;
                assert!(check(&a, &pass).unwrap_err().starts_with("Real-Debrid verweigert den Zugriff."));
            }
        }
        let gone = Account::new(Service::WebDav, "http://127.0.0.1:9/dav", "", "").unwrap().0;
        assert_eq!(check(&gone, "").unwrap_err(), "Der Speicher ist nicht erreichbar.");
    }

    #[test]
    fn dienste_mit_ihren_zugaengen() {
        for s in Service::ALL.into_iter().filter(|s| s.address().is_some()) {
            assert!(Account::new(s, "", " ", "wort").is_err(), "{s:?} ohne Namen");
            assert_eq!(Account::new(s, "", "ich", "").is_ok(), s == Service::AllDebrid, "{s:?} ohne Passwort");
            let (a, _) = Account::new(s, "http://boese.example/", "ich", "wort").unwrap();
            assert_eq!((a.name().as_str(), a.base.as_str()), (s.label(), s.address().unwrap()), "die Adresse steht fest");
        }
        let (a, _) = Account::new(Service::WebDav, "nas.beispiel.de/dav?x=1", "", "").unwrap();
        assert_eq!(a.base, "https://nas.beispiel.de/dav/");
        assert!(Account::new(Service::WebDav, "ftp://nas/", "", "").is_err());
    }

    #[test]
    fn zugangsdaten_gehen_nur_an_den_eigenen_speicher() {
        let (a, pass) = Account::new(Service::WebDav, "https://nas.beispiel.de/dav", "ich@post.de", "ge:h/e@im").unwrap();
        assert_eq!(a.signed("https://nas.beispiel.de/dav/film.mkv", &pass).unwrap(), "https://ich%40post.de:ge%3Ah%2Fe%40im@nas.beispiel.de/dav/film.mkv");
        for other in ["https://boese.example/dav/film.mkv", "https://nas.beispiel.de/sonstwo/film.mkv", "https://nas.beispiel.de/davor/film.mkv", "http://nas.beispiel.de/dav/film.mkv", "https://nas.beispiel.de:8443/dav/film.mkv"] {
            assert_eq!(a.signed(other, &pass), None, "{other}");
        }
        assert!(!format!("{a:?}").contains("ge:h"));
    }

    /// Antwortet auf jede Anfrage gleich und merkt sich, was ankam.
    fn fixed(answer: String) -> (String, Arc<Mutex<Vec<String>>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let (base, seen) = (format!("http://{}/", l.local_addr().unwrap()), Arc::new(Mutex::new(vec![])));
        let log = seen.clone();
        std::thread::spawn(move || for s in l.incoming().flatten() {
            let (mut r, mut all) = (BufReader::new(s), String::new());
            while r.read_line(&mut all).unwrap() > 2 {}
            log.lock().unwrap().push(all.to_lowercase());
            let _ = write!(r.get_mut(), "HTTP/1.1 {answer}\r\nConnection: close\r\n\r\n");
        });
        (base, seen)
    }

    #[test]
    fn umleitung_verraet_keine_zugangsdaten() {
        let (cdn, cdn_seen) = fixed("206 Teil\r\nContent-Length: 0".into());
        let (store, store_seen) = fixed(format!("302 Dort\r\nContent-Length: 0\r\nLocation: {cdn}film.mkv?token=1"));
        let (a, pass) = Account::new(Service::WebDav, &store, "ich", "geheim2").unwrap();
        assert_eq!(resolve(&a, &pass, &format!("{store}film.mkv")).unwrap(), format!("{cdn}film.mkv?token=1"));
        assert!(store_seen.lock().unwrap()[0].contains("authorization: basic"), "Gegenprobe: der Speicher bekommt sie");
        assert!(!cdn_seen.lock().unwrap()[0].contains("authorization"));
        // Ohne Umleitung bleibt es beim Speicher, dann mit Anmeldung.
        let (a, pass) = Account::new(Service::WebDav, &cdn, "ich", "geheim2").unwrap();
        assert!(resolve(&a, &pass, &format!("{cdn}film.mkv")).unwrap().starts_with("http://ich:geheim2@127.0.0.1"));
        assert!(resolve(&a, &pass, "http://boese.example/film.mkv").is_err());
        let (gone, _) = fixed("404 Weg\r\nContent-Length: 0".into());
        let (a, pass) = Account::new(Service::WebDav, &gone, "", "").unwrap();
        assert_eq!(resolve(&a, &pass, &format!("{gone}film.mkv")).unwrap_err(), "Dieses Video liegt dort nicht mehr.");
    }

    #[test]
    fn nur_gleiche_dateien_fallen_zusammen() {
        let f = |p: &str, size| Found { path: p.into(), media: Media::File(p.into()), size, modified: 0 };
        let got = once(vec![f("a/film.mkv", 5), f("b/film.mkv", 6), f("c/film.mkv", 0), f("d/film.mkv", 0), f("film.mkv", 5)]);
        assert_eq!(got.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["a/film.mkv", "b/film.mkv", "c/film.mkv", "d/film.mkv"]);
    }
}
