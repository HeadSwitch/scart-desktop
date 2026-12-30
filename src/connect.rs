//! Das Fenster, in dem man Quellen verbindet.

use crate::lang::tr;
use crate::say;
use crate::app::App;
use crate::cloud::Service;
use crate::theme::*;
use eframe::egui::{self, Align2, Context, CursorIcon, Id, Key, Modifiers, Order, Rect, Sense, TextEdit, Ui, pos2, vec2};

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Service(Service),
    Pictures,
}

pub struct Dialog {
    pub page: Page,
    server: String,
    user: String,
    pass: String,
    pub error: Option<String>,
    pub busy: bool,
    fresh: bool,
}

impl Dialog {
    pub fn new(page: Page) -> Self {
        Dialog { page, server: String::new(), user: String::new(), pass: String::new(), error: None, busy: false, fresh: true }
    }
}

fn pictures() -> &'static str {
    tr("With a free key from themoviedb.org, Scart shows posters, large pictures and descriptions. TMDB then sees which titles you look at and your IP address.", "Mit einem kostenlosen Schlüssel von themoviedb.org zeigt Scart Poster, große Bilder und Beschreibungen. TMDB sieht dann, welche Titel du ansiehst, und deine IP-Adresse.")
}

fn field(ui: &mut Ui, at: egui::Pos2, w: f32, label: &str, hint: &str, secret: bool, value: &mut String) -> egui::Response {
    text(ui.painter(), at, Align2::LEFT_TOP, label, 12.5, Medium, DIM, w);
    let rect = Rect::from_min_size(at + vec2(0.0, 20.0), vec2(w, 40.0));
    let id = ui.scope_id().with(("feld", label));
    let on = ui.memory(|m| m.has_focus(id));
    ui.painter().rect_filled(rect, 9.0, white(if on { 0.11 } else { 0.07 }));
    if on { ui.painter().rect_stroke(rect, 9.0, egui::Stroke::new(1.5, white(0.55)), egui::StrokeKind::Inside); }
    let r = ui.put(rect.shrink2(vec2(12.0, 4.0)), TextEdit::singleline(value).id(id).password(secret).frame(egui::Frame::NONE).font(font(14.5, Regular)).text_color(PAPER).align(Align2::LEFT_CENTER).hint_text(egui::RichText::new(hint).color(FADED)));
    // Der ganze Kasten nimmt den Klick, nicht nur die Zeile darin. Sonst verliert das Feld am Rand den Cursor.
    if ui.input(|i| i.pointer.any_pressed() || i.pointer.any_released()) && ui.rect_contains_pointer(rect) { r.request_focus() }
    r
}

impl App {
    pub fn connect(&mut self, ctx: &Context, all: Rect) {
        let Some(mut d) = self.dialog.take() else { return };
        let mut close = !d.busy && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let enter = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        let mut folder = false;
        let size = vec2(780.0, 520.0).min(all.size() - vec2(24.0, 24.0));
        let rect = Rect::from_center_size(all.center(), size);
        let side = if size.x < 640.0 { 170.0 } else { 236.0 };
        egui::Area::new(Id::unique("verbinden")).order(Order::Foreground).fixed_pos(all.min).show(ctx, |ui| {
            if ui.allocate_rect(all, Sense::click()).clicked() && !d.busy { close = true }
            ui.painter().rect_filled(all, 0.0, black(0.55));
            shadow(ui.painter(), rect, 16, 60, 0.6);
            ui.painter().rect_filled(rect, 16.0, RAISED);
            ui.interact(rect, Id::unique("verbinden-grund"), Sense::click());
            let left = Rect::from_min_size(rect.min, vec2(side, size.y));
            ui.painter().rect_filled(left, egui::CornerRadius { nw: 16, sw: 16, ..Default::default() }, black(0.25));
            text(ui.painter(), left.min + vec2(24.0, 26.0), Align2::LEFT_TOP, tr("Sources", "Quellen"), 18.0, Bold, PAPER, 180.0);

            let mut y = left.top() + 66.0;
            let row = |ui: &mut Ui, y: f32, ic: Icon, name: &str, on: bool, linked: bool| {
                let r = Rect::from_min_size(pos2(left.left() + 10.0, y), vec2(side - 20.0, 38.0));
                let i = ui.interact(r, ui.scope_id().with(("dienst", name)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                if on || i.hovered() || i.has_focus() { ui.painter().rect_filled(r, 9.0, white(if on { 0.12 } else { 0.06 })); }
                icon(ui, ic, r.left_center() + vec2(20.0, 0.0), 18.0, if on { PAPER } else { SOFT });
                text(ui.painter(), r.left_center() + vec2(42.0, 0.0), Align2::LEFT_CENTER, name, 14.0, if on { Medium } else { Regular }, if on { PAPER } else { SOFT }, side - 100.0);
                if linked { icon(ui, Icon::Check, r.right_center() - vec2(18.0, 0.0), 14.0, DIM) }
                i.clicked() && !d.busy
            };
            let mut next = None;
            if row(ui, y, Icon::Folder, tr("Folder on this PC", "Ordner auf dem PC"), false, false) { folder = true }
            y += 50.0;
            for s in Service::ALL {
                let linked = self.store.accounts.iter().any(|a| a.service == s);
                let ic = match s { Service::Xtream => Icon::Live, Service::WebDav => Icon::Folder, _ => Icon::Cloud };
                if row(ui, y, ic, if s == Service::WebDav { tr("NAS and WebDAV", "NAS und WebDAV") } else { s.label() }, d.page == Page::Service(s), linked) { next = Some(Page::Service(s)) }
                y += 40.0;
            }
            if row(ui, y + 10.0, Icon::Picture, tr("Pictures from TMDB", "Bilder von TMDB"), d.page == Page::Pictures, self.store.tmdb) { next = Some(Page::Pictures) }
            if let Some(p) = next { d = Dialog::new(p) }

            let x = left.right() + 32.0;
            let w = rect.right() - x - 32.0;
            let (name, help, page) = match d.page {
                Page::Service(s) => (if s == Service::WebDav { tr("NAS and WebDAV", "NAS und WebDAV") } else { s.label() }, s.help(), s.page()),
                Page::Pictures => (tr("Pictures from TMDB", "Bilder von TMDB"), pictures(), Some("https://www.themoviedb.org/settings/api")),
            };
            text(ui.painter(), pos2(x, rect.top() + 28.0), Align2::LEFT_TOP, name, 22.0, Bold, PAPER, w - 40.0);
            let mut y = lines(ui.painter(), pos2(x, rect.top() + 64.0), Align2::LEFT_TOP, help, 14.0, Regular, SOFT, w, 5, Some(21.0)).bottom() + 14.0;
            if let Some(url) = page {
                let label = say!("Open {}", "{} öffnen", url.split('/').nth(2).unwrap_or("").trim_start_matches("www."));
                let tw = width(ui.painter(), &label, 13.5, Medium);
                let r = ui.interact(Rect::from_min_size(pos2(x, y), vec2(tw, 20.0)), ui.scope_id().with("seite"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                let t = text(ui.painter(), r.rect.left_center(), Align2::LEFT_CENTER, &label, 13.5, Medium, if r.hovered() { PAPER } else { SOFT }, w);
                ui.painter().line_segment([t.left_bottom(), t.right_bottom()], egui::Stroke::new(1.0, white(0.35)));
                if r.clicked() { crate::system::browse(url) }
                y += 34.0;
            }
            y += 4.0;
            let mut c = crate::area(ui, rect, &format!("felder-{name}"));
            let mut first = None;
            match d.page {
                Page::Service(s) => {
                    if s.address().is_none() {
                        let hint = if s == Service::Xtream { tr("http://provider.example:8080", "http://anbieter.beispiel:8080") } else { tr("https://nas.example.com/dav", "https://nas.beispiel.de/dav") };
                        first = Some(field(&mut c, pos2(x, y), w, tr("Address", "Adresse"), hint, false, &mut d.server));
                        y += 74.0;
                    }
                    let (user, pass) = s.fields();
                    let half = if pass.is_some() { (w - 14.0) / 2.0 } else { w };
                    let u = field(&mut c, pos2(x, y), half, user, "", pass.is_none(), &mut d.user);
                    if let Some(p) = pass { field(&mut c, pos2(x + half + 14.0, y), half, p, "", true, &mut d.pass); }
                    first = first.or(Some(u));
                }
                Page::Pictures => first = Some(field(&mut c, pos2(x, y), w, tr("API key or read token", "API-Schlüssel oder Lesetoken"), if self.store.tmdb { tr("A key is saved", "Ein Schlüssel ist gespeichert") } else { "" }, true, &mut d.user)),
            }
            if d.fresh && let Some(f) = first {
                f.request_focus();
                d.fresh = false;
            }
            y += 78.0;
            let off = d.page == Page::Pictures && self.store.tmdb && d.user.trim().is_empty();
            let b = button(&mut c, pos2(x, y), if d.busy { tr("Checking", "Wird geprüft") } else if off { tr("Turn off", "Ausschalten") } else { tr("Connect", "Verbinden") }, None, true);
            if d.busy { c.put(Rect::from_center_size(b.rect.right_center() + vec2(24.0, 0.0), vec2(18.0, 18.0)), egui::Spinner::new().size(18.0).color(SOFT)); }
            if (b.clicked() || enter) && !d.busy {
                d.error = None;
                d.busy = true;
                match d.page {
                    Page::Service(s) => if let Err(e) = self.join(s, &d.server, &d.user, &d.pass, ctx) { d.busy = false; d.error = Some(e) },
                    Page::Pictures if d.user.trim().is_empty() && !self.store.tmdb => { d.busy = false; d.error = Some(tr("Please enter the key.", "Bitte den Schlüssel angeben.").into()) }
                    Page::Pictures => self.join_tmdb(&d.user, ctx),
                }
            }
            let open = matches!(d.page, Page::Service(_)) && d.server.trim().to_lowercase().starts_with("http://");
            let note = d.error.as_deref().or(open.then_some(tr("Without HTTPS your password travels unencrypted. That is usually fine at home, but not over the internet.", "Ohne HTTPS geht dein Passwort unverschlüsselt durchs Netz. Zu Hause ist das meist vertretbar, übers Internet nicht.")));
            if let Some(n) = note { lines(c.painter(), pos2(x, y + 50.0), Align2::LEFT_TOP, n, 13.5, if d.error.is_some() { Medium } else { Regular }, if d.error.is_some() { PAPER } else { DIM }, w, 3, Some(19.0)); }
            if round(&mut c, rect.right_top() + vec2(-28.0, 30.0), 32.0, Icon::Close, DIM, false, tr("Close", "Schließen"), "Esc").clicked() && !d.busy { close = true }
        });
        if folder { self.ask_folder(ctx) } else if !close { self.dialog = Some(d) }
    }
}
