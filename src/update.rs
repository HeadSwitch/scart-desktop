//! Sagt Bescheid, wenn es eine neue Version gibt. Gefragt wird nur GitHub, hoechstens alle sechs Stunden, und gar nicht, wenn man es
//! abschaltet. Geladen und ausgetauscht wird nichts von allein.

use crate::app::App;
use crate::cloud::HTTP;
use crate::lang::tr;
use crate::library::now;
use crate::say;
use crate::sources::News;
use crate::theme::*;
use eframe::egui::{self, Align2, Context, Id, Key, Modifiers, Order, Rect, ScrollArea, Sense, pos2, vec2};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

pub const OWN: &str = env!("CARGO_PKG_VERSION");
const REPO: &str = "https://github.com/HeadSwitch/scart-desktop";
const PAUSE: u64 = 6 * 3600;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub notes: String,
}

fn parts(v: &str) -> Option<Vec<u32>> {
    let all: Option<Vec<u32>> = v.split('.').map(|p| p.parse().ok()).collect();
    all.filter(|p| p.len() == 3)
}

/// Ob [other] neuer ist als [own]. Was keine Nummer wie 1.2.3 ist, zaehlt nie als neuer.
fn newer(other: &str, own: &str) -> bool {
    parts(other).zip(parts(own)).is_some_and(|(a, b)| a > b)
}

/// Der Text der Version ohne Auszeichnung. Wie man installiert, steht im Fenster selbst.
fn plain(notes: &str) -> String {
    let lines = notes.lines().take_while(|l| !matches!(l.trim().trim_matches(['*', '#', ' ']), "Install" | "Install on Windows" | "Install on Linux"));
    let text: Vec<String> = lines.map(|l| l.trim_end().replace("**", "").replace('`', "").trim_start_matches('#').trim_start().to_owned()).map(|l| l.strip_prefix("- ").map_or(l.clone(), |r| format!("•  {r}"))).collect();
    text.join("\n").trim().chars().take(4000).collect()
}

fn read(j: &Value) -> Option<Release> {
    // Die Nummer landet in einer Adresse, deshalb zaehlt nur eine saubere.
    let version = j["tag_name"].as_str()?.trim_start_matches('v').to_owned();
    parts(&version)?;
    Some(Release { version, notes: plain(j["body"].as_str().unwrap_or("")) })
}

/// Fragt nach der neuesten Version. None, wenn noch keine veroeffentlicht ist.
fn ask(from: &str) -> Result<Option<Release>, String> {
    let down = || tr("GitHub can't be reached.", "GitHub ist nicht erreichbar.").to_owned();
    let mut r = HTTP.get(from).header("Accept", "application/vnd.github+json").config().max_redirects(3).timeout_global(Some(Duration::from_secs(20))).build().call().map_err(|_| down())?;
    match r.status().as_u16() {
        200 => r.body_mut().with_config().limit(1 << 20).read_json::<Value>().map(|j| read(&j)).map_err(|_| down()),
        404 => Ok(None),
        403 | 429 => Err(tr("GitHub is busy. Please try again later.", "GitHub ist gerade ausgelastet. Bitte später noch einmal versuchen.").into()),
        _ => Err(down()),
    }
}

#[cfg(any(not(windows), test))]
fn quoted(path: &str) -> String {
    if path.chars().all(|c| c.is_ascii_alphanumeric() || "/._-+".contains(c)) { path.to_owned() } else { format!("'{}'", path.replace('\'', "'\\''")) }
}

#[cfg(windows)]
const FILE: &str = "Scart-Setup.exe";
#[cfg(not(windows))]
const FILE: &str = "scart";

/// Legt die geladene Datei genau dorthin, wo diese hier liegt.
#[cfg(not(windows))]
fn command() -> String {
    let me = std::env::current_exe().map_or("~/.local/bin/scart".into(), |p| quoted(&p.to_string_lossy()));
    format!("install -Dm755 ~/Downloads/scart {me}")
}

impl App {
    /// Was bereitliegt, solange es wirklich neuer ist als diese Version.
    pub fn release(&self) -> Option<&Release> {
        self.store.release.as_ref().filter(|r| newer(&r.version, OWN))
    }

    pub fn look_for_update(&mut self, by_hand: bool, ctx: &Context) {
        let due = self.store.updates && now().saturating_sub(self.store.asked) > PAUSE;
        if self.looking || !by_hand && !due {
            return;
        }
        self.looking = true;
        let (send, ctx) = (self.send.clone(), ctx.clone());
        std::thread::spawn(move || {
            let from = std::env::var("SCART_UPDATES").unwrap_or("https://api.github.com/repos/HeadSwitch/scart-desktop/releases/latest".into());
            let _ = send.send(News::Update(ask(&from), by_hand));
            ctx.request_repaint();
        });
    }

    pub fn updated(&mut self, got: Result<Option<Release>, String>, by_hand: bool) {
        self.looking = false;
        // Auch nach einem Fehler sechs Stunden Ruhe, sonst fragt ein Rechner ohne Netz jede Minute.
        self.store.asked = now();
        match got {
            Ok(r) => {
                self.store.release = r;
                if by_hand { if self.release().is_some() { self.update_open = true } else { self.toast_plain(&say!("Scart {} is up to date", "Scart {} ist aktuell", OWN)) } }
            }
            Err(e) => if by_hand { self.toast_plain(&e) },
        }
        self.store.save();
    }

    /// Das Fenster zur neuen Version.
    pub fn update(&mut self, ctx: &Context, all: Rect) {
        if !self.update_open {
            return;
        }
        let Some(r) = self.release().cloned() else { self.update_open = false; return };
        let mut close = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let rect = Rect::from_center_size(all.center(), vec2(600.0, 500.0).min(all.size() - vec2(24.0, 24.0)));
        egui::Area::new(Id::unique("neue-version")).order(Order::Foreground).fixed_pos(all.min).show(ctx, |ui| {
            if ui.allocate_rect(all, Sense::click()).clicked() { close = true }
            ui.painter().rect_filled(all, 0.0, black(0.55));
            shadow(ui.painter(), rect, 16, 60, 0.6);
            ui.painter().rect_filled(rect, 16.0, RAISED);
            ui.interact(rect, Id::unique("neue-version-grund"), Sense::click());
            let (x, w) = (rect.left() + 32.0, rect.width() - 64.0);
            text(ui.painter(), pos2(x, rect.top() + 28.0), Align2::LEFT_TOP, &say!("Version {} is here", "Version {} ist da", r.version), 22.0, Bold, PAPER, w - 40.0);
            text(ui.painter(), pos2(x, rect.top() + 60.0), Align2::LEFT_TOP, &say!("You have {}", "Du hast {}", OWN), 13.5, Regular, DIM, w);

            // Unten: laden, dann ein Befehl. Dazwischen gehoert der Platz dem, was neu ist.
            let foot = rect.bottom() - if cfg!(windows) { 112.0 } else { 164.0 };
            let part = Rect::from_min_max(pos2(x, rect.top() + 94.0), pos2(rect.right() - 20.0, foot - 14.0));
            ScrollArea::vertical().id_salt("neues").auto_shrink(false).show(&mut crate::area(ui, part, "neues"), |ui| {
                let t = lines(ui.painter(), ui.max_rect().min, Align2::LEFT_TOP, &r.notes, 14.0, Regular, SOFT, w - 8.0, 400, Some(21.0));
                ui.allocate_rect(t, Sense::hover());
            });
            line(ui.painter(), pos2(rect.left(), foot), pos2(rect.right(), foot));
            let mut c = crate::area(ui, rect, "neue-version-knoepfe");
            let b = button(&mut c, pos2(x, foot + 20.0), tr("Download", "Herunterladen"), None, true);
            if b.clicked() { crate::system::browse(&format!("{REPO}/releases/download/v{}/{FILE}", r.version)) }
            if button(&mut c, pos2(b.rect.right() + 10.0, foot + 20.0), tr("View on GitHub", "Auf GitHub ansehen"), None, false).clicked() { crate::system::browse(&format!("{REPO}/releases/tag/v{}", r.version)) }
            #[cfg(windows)]
            text(c.painter(), pos2(x, foot + 72.0), Align2::LEFT_TOP, tr("Then close Scart and open the downloaded file.", "Danach Scart schließen und die geladene Datei öffnen."), 13.5, Regular, DIM, w);
            #[cfg(not(windows))]
            {
                let run = command();
                text(c.painter(), pos2(x, foot + 72.0), Align2::LEFT_TOP, tr("Then run this command and restart Scart:", "Danach diesen Befehl ausführen und Scart neu starten:"), 13.5, Regular, DIM, w);
                let field = Rect::from_min_size(pos2(x, foot + 98.0), vec2(w, 44.0));
                c.painter().rect_filled(field, 10.0, black(0.3));
                let copy = tr("Copy", "Kopieren");
                let cw = width(c.painter(), copy, 14.0, Medium) + 34.0;
                text(c.painter(), field.left_center() + vec2(14.0, 0.0), Align2::LEFT_CENTER, &run, 13.0, Regular, PAPER, w - cw - 30.0);
                if button(&mut c, field.right_top() + vec2(-cw - 4.0, 4.0), copy, None, false).clicked() {
                    ctx.copy_text(run);
                    self.toast_plain(tr("Command copied", "Befehl kopiert"));
                }
            }
            if round(&mut c, rect.right_top() + vec2(-28.0, 30.0), 32.0, Icon::Close, DIM, false, tr("Close", "Schließen"), "Esc").clicked() { close = true }
        });
        if close { self.update_open = false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};

    #[test]
    fn nur_hoehere_nummern_sind_neu() {
        for (other, want) in [("0.4.1", true), ("0.10.0", true), ("1.0.0", true), ("0.4.0", false), ("0.3.9", false), ("0.5", false), ("0.5.0-beta", false), ("", false), ("9.9.9/../..", false)] {
            assert_eq!(newer(other, "0.4.0"), want, "{other}");
        }
        assert!(parts(OWN).is_some(), "die eigene Nummer muss sich vergleichen lassen");
    }

    fn serve(answer: &str) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let (at, answer) = (format!("http://{}/", l.local_addr().unwrap()), answer.to_owned());
        std::thread::spawn(move || for s in l.incoming().flatten() {
            let (mut r, mut all) = (BufReader::new(s), String::new());
            while r.read_line(&mut all).unwrap() > 2 {}
            let (status, body) = answer.split_once('|').unwrap();
            let _ = write!(r.get_mut(), "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        });
        at
    }

    #[test]
    fn antwort_von_github() {
        let got = ask(&serve(r###"200 OK|{"tag_name":"v0.9.1","body":"## New\n\n**Faster**\n- Opens `scart` at once\n\n**Install**\n\nrun this"}"###)).unwrap().unwrap();
        assert_eq!(got, Release { version: "0.9.1".into(), notes: "New\n\nFaster\n•  Opens scart at once".into() });
        assert_eq!(ask(&serve(r#"200 OK|{"tag_name":"v1/../../boese","body":""}"#)), Ok(None), "eine krumme Nummer kommt nicht in die Adresse");
        assert_eq!(ask(&serve("404 Weg|{}")), Ok(None));
        assert_eq!(ask(&serve("403 Zu viel|{}")).unwrap_err(), "GitHub ist gerade ausgelastet. Bitte später noch einmal versuchen.");
        assert_eq!(ask("http://127.0.0.1:9/").unwrap_err(), "GitHub ist nicht erreichbar.");
    }

    #[test]
    fn pfade_im_befehl_sind_sicher() {
        assert_eq!(quoted("/home/ich/.local/bin/scart"), "/home/ich/.local/bin/scart");
        assert_eq!(quoted("/home/ich/Meine Apps/it's $x"), "'/home/ich/Meine Apps/it'\\''s $x'");
    }
}
