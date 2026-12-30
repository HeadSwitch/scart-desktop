//! Was eine App erst zu Hause sein laesst: Medientasten, die Mediensteuerung des Systems und ein Bildschirm, der beim Schauen an
//! bleibt. Fehlt auf einem Rechner etwas davon, laeuft Scart ohne.

use eframe::egui;
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

pub struct System {
    controls: Option<MediaControls>,
    pub events: Receiver<MediaControlEvent>,
    awake: Sender<bool>,
    told: Option<(String, bool, u64)>,
    holding: bool,
}

impl System {
    /// [window] ist das Fenster unter Windows, dort haengt die Mediensteuerung daran.
    pub fn new(ctx: &egui::Context, window: Option<*mut std::ffi::c_void>) -> Self {
        let (send, events) = channel();
        let mut controls = MediaControls::new(PlatformConfig { dbus_name: "scart", display_name: "Scart", hwnd: window }).ok();
        if let Some(c) = &mut controls {
            let ctx = ctx.clone();
            let _ = c.attach(move |e| {
                let _ = send.send(e);
                ctx.request_repaint();
            });
        }
        let (awake, wanted) = channel::<bool>();
        // Eigener Faden: Antwortet der Bildschirmschoner nicht, soll davon nichts stehen bleiben.
        std::thread::spawn(move || {
            let mut held = None;
            while let Ok(on) = wanted.recv() {
                if on && held.is_none() { held = inhibit() }
                // Mit der Verbindung endet auch die Bitte.
                if !on { held = None }
            }
        });
        System { controls, events, awake, told: None, holding: false }
    }

    /// Sagt dem Rechner, was laeuft. null, wenn nichts laeuft.
    pub fn tell(&mut self, now: Option<(&str, &str, f64, f64, bool)>) {
        let playing = now.is_some_and(|n| !n.4);
        if playing != self.holding {
            self.holding = playing;
            let _ = self.awake.send(playing);
        }
        // Die Stelle rechnet der Rechner selbst weiter, ein Hinweis alle fuenf Sekunden reicht.
        let key = now.map(|(name, sub, at, _, paused)| (format!("{name}\n{sub}"), paused, at as u64 / 5));
        if key == self.told {
            return;
        }
        let Some(c) = &mut self.controls else { return };
        let Some((name, sub, at, long, paused)) = now else {
            let _ = c.set_playback(MediaPlayback::Stopped);
            self.told = None;
            return;
        };
        if self.told.as_ref().is_none_or(|t| Some(&t.0) != key.as_ref().map(|k| &k.0)) {
            let _ = c.set_metadata(MediaMetadata { title: Some(if sub.is_empty() { name } else { sub }), artist: (!sub.is_empty()).then_some(name), duration: (long > 0.0).then(|| Duration::from_secs_f64(long)), ..Default::default() });
        }
        let progress = Some(MediaPosition(Duration::from_secs_f64(at.max(0.0))));
        let _ = c.set_playback(if paused { MediaPlayback::Paused { progress } } else { MediaPlayback::Playing { progress } });
        // Ohne bekannte Laenge die Angaben gleich noch einmal schicken.
        self.told = if long > 0.0 { key } else { None };
    }
}

#[cfg(windows)]
use crate::windows::{open as browse_with, reveal as show};

#[cfg(windows)]
fn inhibit() -> Option<crate::windows::Awake> {
    crate::windows::Awake::new()
}

#[cfg(not(windows))]
fn inhibit() -> Option<zbus::blocking::Connection> {
    let c = zbus::blocking::Connection::session().ok()?;
    let why = crate::lang::tr("A movie is playing", "Ein Film läuft");
    c.call_method(Some("org.freedesktop.ScreenSaver"), "/org/freedesktop/ScreenSaver", Some("org.freedesktop.ScreenSaver"), "Inhibit", &("Scart", why)).ok()?;
    Some(c)
}

#[cfg(not(windows))]
fn browse_with(what: impl AsRef<std::ffi::OsStr>) {
    let _ = std::process::Command::new("xdg-open").arg(what).spawn();
}

/// Dateimanager unter Linux koennen selten eine Datei markieren, dort oeffnet sich ihr Ordner.
#[cfg(not(windows))]
fn show(path: &Path) {
    browse_with(path.parent().unwrap_or(path));
}

/// Oeffnet eine Seite im Browser.
pub fn browse(url: &str) {
    browse_with(url);
}

/// Zeigt eine Datei oder einen Ordner im Dateimanager.
pub fn reveal(path: &Path) {
    if path.is_dir() { browse_with(path) } else { show(path) }
}

/// Traegt Scart ins Startmenue ein, unter Windows erledigt das die Installation. Nur fuer diesen Benutzer. Danach taucht es auch unter "Oeffnen mit" auf.
#[cfg(not(windows))]
pub fn register() -> std::io::Result<std::path::PathBuf> {
    let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let share = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).filter(|p| p.is_absolute()).unwrap_or(home.join(".local/share"));
    let (apps, icons) = (share.join("applications"), share.join("icons/hicolor/scalable/apps"));
    std::fs::create_dir_all(&apps)?;
    std::fs::create_dir_all(&icons)?;
    std::fs::write(icons.join("scart.svg"), include_str!("../assets/scart.svg"))?;
    // In Anfuehrungszeichen, damit auch ein Pfad mit Leerzeichen geht.
    let me = std::env::current_exe()?.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"").replace('$', "\\$").replace('`', "\\`").replace('%', "%%");
    let file = apps.join("scart.desktop");
    std::fs::write(&file, format!("[Desktop Entry]\nType=Application\nName=Scart\nComment=Movies, series and live TV in one calm place\nComment[de]=Filme, Serien und Live-TV an einem ruhigen Ort\nExec=\"{me}\" %F\nIcon=scart\nTerminal=false\nStartupWMClass=scart\nCategories=AudioVideo;Video;Player;\nMimeType=video/mp4;video/x-matroska;video/webm;video/quicktime;video/x-msvideo;video/mp2t;video/mpeg;\n"))?;
    Ok(file)
}
