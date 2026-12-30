//! Seitenleiste, Startseite, Raster und Liste.

use crate::lang::tr;
use crate::app::{App, Place, Sort};
use crate::area;
use crate::connect::{Dialog, Page};
use crate::cloud::Service;
use crate::library::{Pic, Title};
use crate::system::reveal;
use crate::theme::*;
use eframe::egui::{self, Align2, Color32, CursorIcon, Id, Mesh, Rect, Response, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use std::sync::Arc;

const TOP: f32 = 56.0;
const GAP: f32 = 18.0;

impl App {
    pub fn window(&mut self, ui: &mut Ui, all: Rect) {
        let slim = all.width() < 900.0;
        let side = if slim { 64.0 } else { 212.0 };
        let (left, mut main) = all.split_left_right_at_x(all.left() + side);
        self.sidebar(&mut area(ui, left, "seite"), left, slim);
        // Erst abwarten, ob ein zweiter Klick kommt: Sonst rutscht das Raster weg, und der Doppelklick trifft den falschen Titel.
        let id = Id::unique("details");
        let time = ui.input(|i| i.time);
        let was = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        let want = self.panel && !self.chosen.is_empty();
        let show = want && (was || time - self.picked_at.0 > 0.32);
        if want && !show { ui.request_repaint_after_secs(0.05) }
        ui.data_mut(|d| d.insert_temp(id, show));
        let open = ease(ui, id, show, 0.18);
        // Der gewaehlte Titel bleibt im Blick, waehrend sich das Raster umordnet.
        if open > 0.0 && open < 1.0 && self.picked_at.1 { self.follow = true }
        let wide = 348.0f32.min(main.width() - 40.0);
        let mut details = main;
        details.min.x = main.right() - wide * open;
        // Im schmalen Fenster legt sich die Leiste ueber das Raster, statt es zu zerdruecken.
        let above = main.width() < 720.0;
        if !above { main.max.x = details.min.x }
        self.edge = main.right();

        self.backdrop(ui, main);
        let mut bar = main;
        bar.max.y = bar.top() + TOP;
        self.topbar(&mut area(ui, bar, "oben"), bar, open == 0.0 || above);
        let mut body = main;
        body.min.y = bar.max.y;
        self.content(&mut area(ui, body, "inhalt"), body);
        if open > 0.0 {
            let mut fixed = details;
            fixed.max.x = fixed.min.x + wide;
            let mut c = area(ui, details, "details");
            c.interact(details, Id::unique("details-grund"), Sense::click_and_drag());
            self.details(&mut c, fixed);
        }
    }

    /// Ein Hauch der Farben des gewaehlten Titels hinter allem.
    fn backdrop(&mut self, ui: &mut Ui, rect: Rect) {
        let Some(t) = self.chosen.last().and_then(|k| self.title(k)).cloned().or_else(|| self.going().first().cloned()) else { return };
        let now = ui.input(|i| i.time);
        let pic = self.face(&t, true);
        let Some(p) = self.pictures.get(&pic, now) else { return };
        let mut mesh = Mesh::with_texture(p.glow.id());
        let (top, h) = (Color32::from_white_alpha(52), rect.height() * 0.75);
        for (x, y, c) in [(0.0, 0.0, top), (1.0, 0.0, top), (0.0, 1.0, Color32::TRANSPARENT), (1.0, 1.0, Color32::TRANSPARENT)] {
            mesh.vertices.push(egui::epaint::Vertex { pos: pos2(rect.left() + rect.width() * x, rect.top() + h * y), uv: pos2(x, y), color: c });
        }
        mesh.indices = vec![0, 1, 2, 1, 3, 2];
        ui.painter().with_clip_rect(rect).add(Shape::mesh(mesh));
    }

    fn sidebar(&mut self, ui: &mut Ui, rect: Rect, slim: bool) {
        ui.painter().rect_filled(rect, 0.0, black(0.35));
        self.grip(ui, Rect::from_min_size(rect.min, vec2(rect.width(), TOP)), "seite");
        let logo = if slim { Rect::from_center_size(pos2(rect.center().x, 30.0), vec2(44.0, 19.0)) } else { Rect::from_min_size(rect.min + vec2(20.0, 14.0), vec2(74.0, 32.0)) };
        plug(ui, logo);
        let mut y = rect.top() + TOP + 8.0;
        for (p, name, key) in [(Place::Start, tr("Home", "Start"), tr("Ctrl+1", "Strg+1")), (Place::Movies, tr("Movies", "Filme"), tr("Ctrl+2", "Strg+2")), (Place::Series, tr("Series", "Serien"), tr("Ctrl+3", "Strg+3")), (Place::Live, tr("Live TV", "Live-TV"), tr("Ctrl+4", "Strg+4")), (Place::Favorites, tr("Favorites", "Favoriten"), tr("Ctrl+5", "Strg+5"))] {
            if p == Place::Live && !self.has_live() { continue }
            if self.side_row(ui, rect, y, App::icon(p), name, key, self.place == p, slim).clicked() { self.go(p) }
            y += 40.0;
        }
        y += 18.0;
        if slim { line(ui.painter(), pos2(rect.left() + 18.0, y - 9.0), pos2(rect.right() - 18.0, y - 9.0)) } else {
            text(ui.painter(), pos2(rect.left() + 22.0, y + 12.0), Align2::LEFT_CENTER, tr("Your sources", "Deine Quellen"), 12.5, Medium, FADED, 150.0);
            y += 30.0;
        }
        // Der Rest rollt, falls viele Quellen verbunden sind.
        let new = self.release().is_some();
        let part = Rect::from_min_max(pos2(rect.left(), y), pos2(rect.right(), rect.bottom() - if new { 180.0 } else { 140.0 }));
        ScrollArea::vertical().id_salt("quellen").auto_shrink(false).show(&mut area(ui, part, "quellen"), |ui| {
            let mut y = ui.max_rect().top();
            let mut gone = None;
            for (i, a) in self.store.accounts.clone().iter().enumerate() {
                let state = self.sync.get(&a.id).cloned().unwrap_or_default();
                let hint = if state.text.is_empty() { a.service.label().to_owned() } else { state.text.clone() };
                let r = self.side_row(ui, rect, y, match a.service { Service::Xtream => Icon::Live, Service::WebDav => Icon::Folder, _ => Icon::Cloud }, &a.name(), &hint, self.place == Place::Cloud(i), slim);
                let dot = r.rect.right_center() - vec2(if slim { 6.0 } else { 16.0 }, 0.0);
                if state.running { ui.put(Rect::from_center_size(dot, vec2(12.0, 12.0)), egui::Spinner::new().size(12.0).color(DIM)); } else if state.failed { text(ui.painter(), dot, Align2::CENTER_CENTER, "!", 14.0, Bold, PAPER, 10.0); }
                if r.clicked() { self.go(Place::Cloud(i)) }
                context(&r, |ui| {
                    if entry(ui, tr("Read again", "Neu einlesen"), "", false) { let ctx = ui.ctx().clone(); self.refresh(&a.id, &ctx) }
                    if entry(ui, tr("Sign in again", "Neu anmelden"), "", false) { self.dialog = Some(Dialog::new(Page::Service(a.service))) }
                    if entry(ui, tr("Remove access", "Zugang entfernen"), "", false) { gone = Some(a.id.clone()) }
                });
                y += 40.0;
            }
            if let Some(id) = gone { self.leave(&id) }
            let mut gone = None;
            for (i, f) in self.store.folders.clone().iter().enumerate() {
                let name = f.file_name().map_or(f.display().to_string(), |n| n.to_string_lossy().into_owned());
                let r = self.side_row(ui, rect, y, Icon::Folder, &name, &f.to_string_lossy(), self.place == Place::Folder(i), slim);
                if r.clicked() { self.go(Place::Folder(i)) }
                context(&r, |ui| {
                    if entry(ui, tr("Read again", "Neu einlesen"), "", false) { self.add_folder(f.clone(), ui.ctx()) }
                    if entry(ui, tr("Show in file manager", "Im Dateimanager zeigen"), "", false) { reveal(f) }
                    if entry(ui, tr("Remove from Scart", "Aus Scart entfernen"), "", false) { gone = Some(i) }
                });
                y += 40.0;
            }
            if let Some(i) = gone { self.remove_folder(i) }
            if self.side_row(ui, rect, y, Icon::Plus, tr("Add a source", "Quelle hinzufügen"), tr("Xtream, debrid, NAS or folder", "Xtream, Debrid, NAS oder Ordner"), false, slim).clicked() { self.dialog = Some(Dialog::new(Page::Service(Service::RealDebrid))) }
            ui.allocate_rect(Rect::from_min_size(part.min, vec2(part.width(), y + 40.0 - ui.max_rect().top())), Sense::hover());
        });
        let r = self.side_row(ui, rect, rect.bottom() - 132.0, Icon::Settings, tr("Settings", "Einstellungen"), tr("Language and updates", "Sprache und Updates"), false, slim);
        dropdown(&r, |ui| {
            let ctx = ui.ctx().clone();
            heading(ui, tr("Language", "Sprache"));
            for (code, name) in [("en", "English"), ("de", "Deutsch")] { if entry(ui, name, "", crate::lang::german() == (code == "de")) { self.speak(code, &ctx) } }
            heading(ui, "Updates");
            if entry(ui, tr("Check automatically", "Automatisch nachsehen"), "", self.store.updates) {
                self.store.updates = !self.store.updates;
                self.store.save();
            }
            if entry(ui, tr("Check now", "Jetzt nachsehen"), "", false) { self.look_for_update(true, &ctx) }
            heading(ui, &format!("Scart {}", crate::update::OWN));
        });
        if new {
            let r = self.side_row(ui, rect, rect.bottom() - 172.0, Icon::Arrival, tr("New version", "Neue Version"), &self.release().map_or(String::new(), |r| r.version.clone()), false, slim);
            ui.painter().circle_filled(if slim { r.rect.center() + vec2(12.0, -10.0) } else { r.rect.right_center() - vec2(16.0, 0.0) }, 3.5, PAPER);
            if r.clicked() { self.update_open = true }
        }
        if self.side_row(ui, rect, rect.bottom() - 92.0, Icon::Play, tr("Open video", "Video öffnen"), tr("Ctrl+O", "Strg+O"), false, slim).clicked() { self.ask_video(ui.ctx()) }
        if self.side_row(ui, rect, rect.bottom() - 52.0, Icon::Keys, tr("Shortcuts", "Tasten"), "F1", false, slim).clicked() { self.help = true }
    }

    fn side_row(&self, ui: &mut Ui, side: Rect, y: f32, ic: Icon, name: &str, key: &str, on: bool, slim: bool) -> Response {
        let rect = Rect::from_min_size(pos2(side.left() + 10.0, y), vec2(side.width() - 20.0, 38.0));
        let r = ui.interact(rect, ui.scope_id().with(("ort", name, key)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        if on || r.hovered() || r.has_focus() { ui.painter().rect_filled(rect, 9.0, white(if on { 0.12 } else { 0.06 })); }
        let c = if on || r.hovered() { PAPER } else { SOFT };
        icon(ui, ic, if slim { rect.center() } else { rect.left_center() + vec2(22.0, 0.0) }, 19.0, c);
        if !slim { text(ui.painter(), rect.left_center() + vec2(44.0, 0.0), Align2::LEFT_CENTER, name, 14.0, if on { Medium } else { Regular }, c, rect.width() - 52.0); }
        r.on_hover_ui(|ui| {
            ui.label(egui::RichText::new(if slim { format!("{name}  {key}") } else { key.into() }).font(font(12.5, Regular)).color(SOFT));
        })
    }

    fn topbar(&mut self, ui: &mut Ui, rect: Rect, buttons: bool) {
        self.grip(ui, rect, "oben");
        let room = rect.width() - if buttons { 170.0 } else { 48.0 };
        let pill = Rect::from_min_size(rect.min + vec2(24.0, 11.0), vec2(room.clamp(80.0, 380.0), 36.0));
        let r = ui.interact(pill, ui.scope_id().with("suche"), Sense::click()).on_hover_cursor(CursorIcon::Text);
        ui.painter().rect_filled(pill, 18.0, white(if r.hovered() { 0.11 } else { 0.07 }));
        icon(ui, Icon::Search, pill.left_center() + vec2(20.0, 0.0), 16.0, DIM);
        text(ui.painter(), pill.left_center() + vec2(38.0, 0.0), Align2::LEFT_CENTER, tr("Search: just start typing", "Suchen: einfach lostippen"), 13.5, Regular, DIM, pill.width() - 100.0);
        if pill.width() > 260.0 { text(ui.painter(), pill.right_center() - vec2(16.0, 0.0), Align2::RIGHT_CENTER, tr("Ctrl+K", "Strg+K"), 12.0, Regular, FADED, 60.0); }
        if r.clicked() { self.search("", ui.ctx()) }
        if buttons { self.window_buttons(ui, rect.right(), rect.top() + 29.0) }
    }

    fn content(&mut self, ui: &mut Ui, rect: Rect) {
        self.look();
        let all = self.shown.list.clone();
        let place = self.place;
        ScrollArea::vertical().id_salt(("rollen", format!("{place:?}"))).auto_shrink(false).show(ui, |ui| {
            let x = rect.left() + 24.0;
            let w = rect.width() - 48.0;
            let mut y = ui.max_rect().top() + 8.0;
            if place == Place::Start { y = self.start_page(ui, x, y, w) }
            y = self.toolbar(ui, x, y, w, all.len());
            y = if all.is_empty() { self.empty(ui, x, y, w) } else if place == Place::Live { self.channels(ui, &all, x, y, w) } else if self.store.list { self.list(ui, &all, x, y, w) } else { self.grid(ui, &all, x, y, w) };
            let r = Rect::from_min_max(ui.max_rect().min, pos2(rect.right(), y + 24.0));
            ui.allocate_rect(r, Sense::hover());
        });
        self.follow = false;
    }

    fn start_page(&mut self, ui: &mut Ui, x: f32, mut y: f32, w: f32) -> f32 {
        if self.store.examples {
            let r = Rect::from_min_size(pos2(x, y), vec2(w, 52.0));
            ui.painter().rect_filled(r, 12.0, white(0.055));
            let (s, bw) = (tr("Add a source", "Quelle hinzufügen"), width(ui.painter(), tr("Add a source", "Quelle hinzufügen"), 14.0, Medium) + 54.0);
            text(ui.painter(), r.left_center() + vec2(18.0, 0.0), Align2::LEFT_CENTER, tr("These are examples. Connect Xtream, a debrid service, your NAS or a folder.", "Das hier sind Beispiele. Verbinde Xtream, einen Debrid-Dienst, dein NAS oder einen Ordner."), 13.5, Regular, SOFT, w - bw - 44.0);
            if button(ui, r.right_top() + vec2(-bw - 8.0, 8.0), s, Some(Icon::Plus), false).clicked() { self.dialog = Some(Dialog::new(Page::Service(Service::RealDebrid))) }
            y += 72.0;
        }
        let going = self.going();
        let Some(first) = going.first().cloned() else { return y };
        let side = if w > 720.0 && going.len() > 1 { 290.0 } else { 0.0 };
        let lead = Rect::from_min_size(pos2(x, y), vec2(w - side - if side > 0.0 { 24.0 } else { 0.0 }, 0.0));
        let lead = Rect::from_min_size(lead.min, vec2(lead.width(), (lead.width() * 0.5).clamp(180.0, 330.0)));
        let r = ui.interact(lead, ui.scope_id().with("vorn"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        self.paint_title(ui, &first, true, lead, 14.0);
        ui.painter().add(egui::epaint::RectShape::filled(Rect::from_min_max(pos2(lead.left(), lead.top() + lead.height() * 0.35), lead.max), egui::CornerRadius { sw: 14, se: 14, ..Default::default() }, Color32::WHITE).with_texture(self.shade.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))));
        text(ui.painter(), lead.left_bottom() + vec2(24.0, -76.0), Align2::LEFT_BOTTOM, &first.name, 32.0, Bold, PAPER, lead.width() - 48.0);
        let b = button(ui, lead.left_bottom() + vec2(24.0, -60.0), tr("Resume", "Fortsetzen"), Some(Icon::Play), true);
        let n = text(ui.painter(), pos2(b.rect.right() + 16.0, b.rect.center().y), Align2::LEFT_CENTER, &self.store.note(&first), 13.0, Medium, SOFT, 200.0);
        if let Some(p) = self.store.going(&first) && lead.right() - n.right() > 80.0 { bar(ui.painter(), Rect::from_min_max(pos2(n.right() + 16.0, n.center().y - 1.5), pos2(lead.right() - 24.0, n.center().y + 1.5)), p.fraction()) }
        self.menu(ui, &r, &first);
        if b.clicked() || r.double_clicked() { self.play(&first.key, false, ui.ctx()) } else if r.clicked() { self.pick(ui, &first.key, false) }
        if side > 0.0 {
            let sx = lead.right() + 24.0;
            text(ui.painter(), pos2(sx + 8.0, y + 2.0), Align2::LEFT_TOP, tr("Continue watching", "Weiterschauen"), 16.0, Medium, PAPER, side);
            let rows = (((lead.height() - 32.0) / 76.0) as usize).max(1);
            for (i, t) in going.iter().skip(1).take(rows).enumerate() {
                let row = Rect::from_min_size(pos2(sx, y + 32.0 + i as f32 * 76.0), vec2(side, 72.0));
                let r = ui.interact(row, ui.scope_id().with(("weiter", &t.key)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                if r.contains_pointer() || self.chosen.contains(&t.key) { ui.painter().rect_filled(row, 10.0, white(0.07)); }
                let pic = Rect::from_min_size(row.min + vec2(8.0, 8.0), vec2(99.0, 56.0));
                self.paint_title(ui, t, true, pic, 7.0);
                let dot = play_dot(ui, r.id.with("los"), pic.center(), 28.0, r.contains_pointer());
                let tx = pic.right() + 12.0;
                text(ui.painter(), pos2(tx, row.top() + 12.0), Align2::LEFT_TOP, &t.name, 14.0, Medium, PAPER, row.right() - tx - 8.0);
                text(ui.painter(), pos2(tx, row.top() + 31.0), Align2::LEFT_TOP, &self.store.note(t), 12.5, Regular, DIM, row.right() - tx - 8.0);
                if let Some(p) = self.store.going(t) { bar(ui.painter(), Rect::from_min_size(pos2(tx, row.bottom() - 17.0), vec2(row.right() - tx - 12.0, 3.0)), p.fraction()) }
                self.menu(ui, &r, t);
                if dot || r.double_clicked() { self.play(&t.key, false, ui.ctx()) } else if r.clicked() { self.pick(ui, &t.key, false) }
            }
        }
        lead.bottom() + 30.0
    }

    pub fn pick(&mut self, ui: &Ui, key: &str, grid: bool) {
        self.picked_at = (ui.input(|i| i.time), grid);
        self.choose(key, ui.input(|i| i.modifiers));
    }

    fn toolbar(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, count: usize) -> f32 {
        let c = y + 17.0;
        let name = match self.place { Place::Start => tr("Everything", "Alles").into(), Place::Movies => tr("Movies", "Filme").into(), Place::Series => tr("Series", "Serien").into(), Place::Live => tr("Live TV", "Live-TV").into(), Place::Favorites => tr("Favorites", "Favoriten").into(), Place::Cloud(i) => self.store.accounts.get(i).map_or(String::new(), |a| a.name()), Place::Folder(i) => self.store.folders.get(i).and_then(|f| f.file_name()).map_or(tr("Folder", "Ordner").into(), |n| n.to_string_lossy().into_owned()) };
        // Von rechts her: Ansicht, Sortierung, Genre, Ungesehen. Was nicht passt, bleibt weg.
        let mut right = x + w;
        let live = self.place == Place::Live;
        if !live && round(ui, pos2(right - 16.0, c), 32.0, Icon::List, DIM, self.store.list, tr("List", "Liste"), "").clicked() { self.store.list = true }
        if !live && round(ui, pos2(right - 50.0, c), 32.0, Icon::Grid, DIM, !self.store.list, tr("Grid", "Raster"), tr("Resize with Ctrl+mouse wheel", "Größe mit Strg+Mausrad")).clicked() { self.store.list = false }
        if !live { right -= 80.0 }
        let group = if self.shown.categories { tr("Category", "Kategorie") } else { "Genre" };
        let sorts = [if live { (Sort::Added, tr("Same as the source", "Wie bei der Quelle"), tr("Order", "Reihenfolge")) } else { (Sort::Added, tr("Recently added", "Zuletzt dazugekommen"), tr("New", "Neu")) }, (Sort::Name, "Name", "Name"), (Sort::Genre, group, group), (Sort::Year, tr("Year", "Jahr"), tr("Year", "Jahr")), (Sort::Length, tr("Length", "Länge"), tr("Length", "Länge"))];
        let sorts = &sorts[..if live { 3 } else { 5 }];
        let short = sorts.iter().find(|s| s.0 == self.sort).map_or("", |s| s.2);
        let r = drop_button(ui, &mut right, c, "sort", short);
        dropdown(&r, |ui| {
            for (s, label, _) in sorts { if entry(ui, label, "", self.sort == *s) { self.sort = *s; self.reverse = false } }
            if entry(ui, tr("Reversed", "Umgekehrt"), "", self.reverse) { self.reverse = !self.reverse }
        });
        let groups = self.shown.groups.clone();
        if groups.len() > 1 && w > 460.0 {
            let every = if self.shown.categories { tr("All categories", "Alle Kategorien") } else { tr("All genres", "Alle Genres") };
            let now = self.genre.clone().unwrap_or(every.into());
            let r = drop_button(ui, &mut right, c, "genre", &if now.chars().count() > 24 { now.chars().take(23).chain(['…']).collect() } else { now });
            dropdown(&r, |ui| {
                ScrollArea::vertical().max_height((ui.ctx().content_rect().height() - 200.0).clamp(120.0, 520.0)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                    if entry(ui, every, "", self.genre.is_none()) { self.genre = None }
                    for g in groups.iter() { if entry(ui, g, "", self.genre.as_ref() == Some(g)) { self.genre = Some(g.clone()) } }
                });
            });
        }
        if w > 560.0 && !live {
            let bw = width(ui.painter(), tr("Unwatched", "Ungesehen"), 13.0, Medium) + 26.0;
            let rect = Rect::from_min_size(pos2(right - bw, c - 16.0), vec2(bw, 32.0));
            let r = ui.interact(rect, ui.scope_id().with("ungesehen"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            ui.painter().rect_filled(rect, 9.0, if self.unseen { PAPER } else { white(if r.hovered() { 0.12 } else { 0.06 }) });
            text(ui.painter(), rect.center(), Align2::CENTER_CENTER, tr("Unwatched", "Ungesehen"), 13.0, Medium, if self.unseen { INK } else { SOFT }, bw);
            if r.clicked() { self.unseen = !self.unseen }
            right = rect.left() - 8.0;
        }
        let r = text(ui.painter(), pos2(x, c), Align2::LEFT_CENTER, &name, 21.0, Bold, PAPER, right - x - 60.0);
        let state = if let Place::Cloud(i) = self.place { self.store.accounts.get(i).map(|a| a.id.clone()).and_then(|id| self.sync.get(&id).cloned().map(|s| (id, s))) } else { None };
        let more = match &state { Some((_, s)) if s.running => s.text.clone(), _ if self.scanning > 0 => tr("Reading", "Wird eingelesen").into(), _ => thousands(count) };
        if right - r.right() > 40.0 { text(ui.painter(), pos2(r.right() + 11.0, c + 2.0), Align2::LEFT_CENTER, &more, 13.5, Regular, FADED, right - r.right() - 20.0); }
        if let Some((id, s)) = state.filter(|(_, s)| s.failed) {
            let r = Rect::from_min_size(pos2(x, y + 48.0), vec2(w, 52.0));
            ui.painter().rect_filled(r, 12.0, white(0.08));
            let bw = width(ui.painter(), tr("Try again", "Noch einmal"), 14.0, Medium) + 34.0;
            text(ui.painter(), r.left_center() + vec2(18.0, 0.0), Align2::LEFT_CENTER, &s.text, 13.5, Medium, PAPER, w - bw - 40.0);
            if button(ui, r.right_top() + vec2(-bw - 8.0, 8.0), tr("Try again", "Noch einmal"), None, false).clicked() {
                let service = self.account(&id).map(|a| a.service);
                if self.passes.contains_key(&id) { self.refresh(&id, &ui.ctx().clone()) } else if let Some(s) = service { self.dialog = Some(Dialog::new(Page::Service(s))) }
            }
            return y + 118.0;
        }
        y + 52.0
    }

    fn empty(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let state = if let Place::Cloud(i) = self.place { self.store.accounts.get(i).and_then(|a| self.sync.get(&a.id)).cloned() } else { None };
        let (head, sub) = if state.as_ref().is_some_and(|s| s.failed) { return y }
            else if state.as_ref().is_some_and(|s| s.running) { (tr("Reading your collection", "Deine Sammlung wird gelesen"), tr("This can take a few minutes the first time.", "Beim ersten Mal kann das ein paar Minuten dauern.")) }
            else if matches!(self.place, Place::Cloud(_)) && !self.unseen && self.genre.is_none() { (tr("No videos here", "Hier liegen keine Videos"), tr("As soon as there are some in your account, they show up here.", "Sobald in deinem Konto welche liegen, tauchen sie hier auf.")) }
            else if self.scanning > 0 { (tr("Reading the folder", "Ordner wird eingelesen"), tr("One moment.", "Einen Moment noch.")) }
            else if self.unseen || self.genre.is_some() { (tr("Nothing matches these filters", "Nichts passt zu dieser Auswahl"), tr("Remove a filter to see more.", "Mit weniger Filtern taucht wieder etwas auf.")) }
            else if self.place == Place::Favorites { (tr("No favorites yet", "Noch keine Favoriten"), tr("Select a title and press Ctrl+D.", "Wähle einen Titel und drücke Strg+D.")) }
            else { (tr("There are no videos here", "Hier sind keine Videos"), tr("Scart looks in subfolders too. Right-click the folder to read it again.", "Scart sucht auch in Unterordnern. Rechtsklick auf den Ordner liest ihn neu ein.")) };
        text(ui.painter(), pos2(x + w / 2.0, y + 110.0), Align2::CENTER_CENTER, head, 18.0, Medium, PAPER, w);
        text(ui.painter(), pos2(x + w / 2.0, y + 138.0), Align2::CENTER_CENTER, sub, 14.0, Regular, DIM, w);
        if (self.unseen || self.genre.is_some()) && button(ui, pos2(x + w / 2.0 - 78.0, y + 162.0), tr("Clear filters", "Filter aufheben"), None, false).clicked() { (self.unseen, self.genre) = (false, None) }
        y + 220.0
    }

    fn grid(&mut self, ui: &mut Ui, all: &[Arc<Title>], x: f32, y: f32, w: f32) -> f32 {
        // Eigene Aufnahmen haben selten ein Poster. Gibt es gar keins, sind breite Bilder schoener.
        let wide = self.shown.wide;
        let want = self.store.size * if wide { 1.55 } else { 1.0 };
        let columns = (((w + GAP) / (want + GAP)).round() as usize).max(1);
        let tw = (w - GAP * (columns - 1) as f32) / columns as f32;
        let ph = if wide { tw * 9.0 / 16.0 } else { tw * 1.5 };
        let step = ph + 58.0;
        self.columns = columns;
        let clip = ui.clip_rect();
        if self.follow && let Some(i) = self.chosen.last().and_then(|c| all.iter().position(|t| t.key == *c)) {
            ui.scroll_to_rect(Rect::from_min_size(pos2(x, y + (i / columns) as f32 * step), vec2(tw, ph + 44.0)).expand(12.0), None);
        }
        // Nur was zu sehen ist, auch bei hunderttausend Titeln.
        let from = (((clip.top() - y) / step).floor().max(0.0) as usize * columns).min(all.len());
        let to = (((clip.bottom() - y) / step).ceil().max(0.0) as usize * columns).min(all.len());
        for (i, t) in all.iter().enumerate().take(to).skip(from) {
            let pic = Rect::from_min_size(pos2(x + (i % columns) as f32 * (tw + GAP), y + (i / columns) as f32 * step), vec2(tw, ph));
            let tile = Rect::from_min_max(pic.min, pic.max + vec2(0.0, 44.0));
            let on = self.chosen.contains(&t.key);
            let r = ui.interact(tile, ui.scope_id().with(("titel", &t.key)), Sense::click());
            let over = r.contains_pointer();
            self.paint_title(ui, t, wide, pic, 10.0);
            let done = self.store.done(t);
            if over { ui.painter().rect_filled(pic, 10.0, white(0.06)); }
            if on || r.has_focus() { ui.painter().rect_stroke(pic.expand(3.0), 13.0, Stroke::new(2.0, PAPER), StrokeKind::Middle); }
            if done {
                let c = pic.right_top() + vec2(-19.0, 19.0);
                ui.painter().circle_filled(c, 11.0, black(0.65));
                icon(ui, Icon::Check, c, 13.0, PAPER);
            }
            if let Some(p) = self.store.going(t) { bar(ui.painter(), Rect::from_min_max(pic.left_bottom() + vec2(10.0, -7.0), pic.right_bottom() - vec2(10.0, 4.0)), p.fraction()) }
            // Unten in der Ecke: In die Mitte klickt, wer nur auswaehlen will.
            let dot = play_dot(ui, r.id.with("los"), pic.right_bottom() - vec2(30.0, 32.0), 42.0, over);
            text(ui.painter(), pic.left_bottom() + vec2(1.0, 9.0), Align2::LEFT_TOP, &t.name, 13.5, Medium, PAPER, tw);
            text(ui.painter(), pic.left_bottom() + vec2(1.0, 27.0), Align2::LEFT_TOP, &self.store.note(t), 12.5, Regular, FADED, tw);
            self.menu(ui, &r, t);
            if dot || r.double_clicked() { self.play(&t.key, false, ui.ctx()) } else if r.clicked() { self.pick(ui, &t.key, true) }
        }
        y + all.len().div_ceil(columns) as f32 * step
    }

    fn list(&mut self, ui: &mut Ui, all: &[Arc<Title>], x: f32, y: f32, w: f32) -> f32 {
        self.columns = 1;
        const ROW: f32 = 50.0;
        // Spalten von rechts, der Name bekommt den Rest.
        let group = if self.shown.categories { tr("Category", "Kategorie") } else { "Genre" };
        let mut cols: Vec<(Sort, &str, f32)> = vec![];
        let mut rest = w;
        for (s, n, cw, min) in [(Sort::Added, tr("Progress", "Stand"), 130.0, 420.0), (Sort::Length, tr("Length", "Länge"), 120.0, 560.0), (Sort::Year, tr("Year", "Jahr"), 70.0, 480.0), (Sort::Genre, group, 130.0, 700.0)] {
            if w > min && (s != Sort::Genre || !self.shown.groups.is_empty()) { rest -= cw; cols.insert(0, (s, n, cw)) }
        }
        cols.insert(0, (Sort::Name, "Name", rest));
        let mut cx = x;
        for (s, n, cw) in &cols {
            let rect = Rect::from_min_size(pos2(cx, y), vec2(*cw, 30.0));
            let sortable = *n != tr("Progress", "Stand");
            let r = ui.interact(rect, ui.scope_id().with(("spalte", n)), if sortable { Sense::click() } else { Sense::hover() });
            let on = sortable && self.sort == *s;
            let t = text(ui.painter(), pos2(cx + 10.0, rect.center().y), Align2::LEFT_CENTER, n, 12.5, Medium, if on || sortable && r.hovered() { PAPER } else { FADED }, *cw);
            if on {
                let up = (self.sort == Sort::Name || self.sort == Sort::Genre) != self.reverse;
                let m = pos2(t.right() + 11.0, t.center().y);
                let d = if up { -2.0 } else { 2.0 };
                ui.painter().line(vec![m + vec2(-3.5, -d), m + vec2(0.0, d), m + vec2(3.5, -d)], Stroke::new(1.4, PAPER));
            }
            if r.clicked() { if on { self.reverse = !self.reverse } else { self.sort = *s; self.reverse = false } }
            cx += cw;
        }
        line(ui.painter(), pos2(x, y + 32.0), pos2(x + w, y + 32.0));
        let top = y + 37.0;
        for i in self.rows(ui, all, x, top, w, ROW) {
            let (t, row) = (&all[i], Rect::from_min_size(pos2(x, top + i as f32 * ROW), vec2(w, ROW - 2.0)));
            let on = self.chosen.contains(&t.key);
            let r = ui.interact(row, ui.scope_id().with(("titel", &t.key)), Sense::click());
            if on || r.contains_pointer() || r.has_focus() { ui.painter().rect_filled(row, 8.0, white(if on { 0.13 } else { 0.05 })); }
            let pic = Rect::from_min_size(row.min + vec2(8.0, 6.0), vec2(64.0, 36.0));
            self.paint_title(ui, t, true, pic, 5.0);
            let dot = play_dot(ui, r.id.with("los"), pic.center(), 24.0, r.contains_pointer());
            let mut cx = x;
            for (s, _, cw) in &cols {
                let (px, m) = (cx + 10.0, row.center().y);
                match s {
                    Sort::Name => { text(ui.painter(), pos2(pic.right() + 13.0, m), Align2::LEFT_CENTER, &t.name, 14.0, Medium, PAPER, cw - 95.0); }
                    Sort::Genre => { text(ui.painter(), pos2(px, m), Align2::LEFT_CENTER, if self.shown.categories { &t.category } else { &t.genre }, 13.0, Regular, DIM, cw - 16.0); }
                    Sort::Year => { text(ui.painter(), pos2(px, m), Align2::LEFT_CENTER, &t.year.map_or(String::new(), |y| y.to_string()), 13.0, Regular, DIM, cw - 16.0); }
                    Sort::Length => { text(ui.painter(), pos2(px, m), Align2::LEFT_CENTER, &t.length(), 13.0, Regular, DIM, cw - 16.0); }
                    Sort::Added => if let Some(p) = self.store.going(t) { bar(ui.painter(), Rect::from_min_size(pos2(px, m - 1.5), vec2(cw - 30.0, 3.0)), p.fraction()) }
                        else if self.store.done(t) { icon(ui, Icon::Check, pos2(px + 7.0, m), 15.0, DIM); text(ui.painter(), pos2(px + 22.0, m), Align2::LEFT_CENTER, tr("Watched", "Gesehen"), 13.0, Regular, DIM, cw - 30.0); },
                }
                cx += cw;
            }
            self.menu(ui, &r, t);
            if dot || r.double_clicked() { self.play(&t.key, false, ui.ctx()) } else if r.clicked() { self.pick(ui, &t.key, true) }
        }
        top + all.len() as f32 * ROW
    }

    /// Welche Zeilen einer Liste zu sehen sind. Rollt zur gewaehlten, wenn sie gerade per Taste gewaehlt wurde.
    pub fn rows(&self, ui: &Ui, all: &[Arc<Title>], x: f32, top: f32, w: f32, row: f32) -> std::ops::Range<usize> {
        if self.follow && let Some(i) = self.chosen.last().and_then(|c| all.iter().position(|t| t.key == *c)) { ui.scroll_to_rect(Rect::from_min_size(pos2(x, top + i as f32 * row), vec2(w, row)).expand(8.0), None) }
        let clip = ui.clip_rect();
        let at = |y: f32| (((y - top) / row).max(0.0) as usize).min(all.len());
        at(clip.top())..(at(clip.bottom()) + 1).min(all.len())
    }

    /// Rechtsklick gilt der ganzen Auswahl, wenn er darin landet, sonst nur diesem Titel.
    pub fn menu(&mut self, ui: &Ui, r: &Response, t: &Arc<Title>) {
        if r.secondary_clicked() && !self.chosen.contains(&t.key) {
            let panel = self.panel;
            self.choose(&t.key, egui::Modifiers::NONE);
            self.panel = panel;
        }
        if !r.context_menu_opened() && !r.secondary_clicked() {
            return;
        }
        let keys = if self.chosen.contains(&t.key) { self.chosen.clone() } else { vec![t.key.clone()] };
        let one = keys.len() == 1;
        let done = keys.iter().all(|k| self.title(k).is_some_and(|t| self.store.done(t)));
        let liked = keys.iter().all(|k| self.store.favorites.contains(k));
        let ctx = ui.ctx().clone();
        context(r, |ui| {
            if one {
                let going = self.store.going(t).is_some();
                if entry(ui, if t.live() { tr("Watch", "Ansehen") } else if going { tr("Resume", "Fortsetzen") } else { tr("Play", "Abspielen") }, "Enter", false) { self.play(&t.key, false, &ctx) }
                if going && entry(ui, tr("Start over", "Von vorn"), "", false) { self.play(&t.key, true, &ctx) }
            }
            if !t.live() && entry(ui, if done { tr("Mark as unwatched", "Als nicht gesehen markieren") } else { tr("Mark as watched", "Als gesehen markieren") }, tr("Ctrl+G", "Strg+G"), false) { self.mark(keys.clone(), !done, &ctx) }
            if entry(ui, if liked { tr("Remove from favorites", "Aus Favoriten nehmen") } else { tr("Add to favorites", "Zu Favoriten") }, tr("Ctrl+D", "Strg+D"), false) { self.like(keys.clone(), !liked, &ctx) }
            if one && let Some(p) = t.file() && entry(ui, tr("Show in file manager", "Im Dateimanager zeigen"), "", false) { reveal(p) }
        });
    }

    /// Das Bild eines Titels. Gibt es keins, steht dort sein Name.
    pub fn paint_title(&mut self, ui: &Ui, t: &Title, wide: bool, rect: Rect, radius: f32) {
        let pic = self.face(t, wide);
        if pic != Pic::None && !self.pictures.missing(&pic) { return self.paint(ui, &pic, rect, radius) }
        // Jeder Name bekommt seinen eigenen, ruhigen Farbton.
        let hue = t.name.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) % 360;
        ui.painter().rect_filled(rect, radius, egui::ecolor::Hsva::new(hue as f32 / 360.0, 0.32, 0.055, 1.0));
        if rect.width() < 90.0 { return icon(ui, if t.series() { Icon::Series } else { Icon::Movies }, rect.center(), 18.0, FADED) }
        let size = (rect.width() * 0.115).clamp(14.0, 34.0);
        lines(ui.painter(), rect.left_top() + vec2(rect.width() * 0.09, rect.width() * 0.1), Align2::LEFT_TOP, &t.name, size, Bold, SOFT, rect.width() * 0.82, 4, Some(size * 1.18));
    }

    /// Ein Bild mit weichem Auftauchen. Solange es laedt, steht dort eine ruhige Flaeche.
    pub fn paint(&mut self, ui: &Ui, pic: &Pic, rect: Rect, radius: f32) {
        let now = ui.input(|i| i.time);
        ui.painter().rect_filled(rect, radius, TILE);
        if let Some(p) = self.pictures.get(pic, now) {
            let a = ((now - p.born) / 0.22).clamp(0.0, 1.0) as f32;
            cover(ui.painter(), &p.main, rect, radius, Color32::WHITE.gamma_multiply(a));
            if a < 1.0 { ui.request_repaint() }
        } else if self.pictures.missing(pic) {
            icon(ui, Icon::Movies, rect.center(), (rect.height() * 0.3).min(34.0), FADED);
        }
    }
}

fn drop_button(ui: &mut Ui, right: &mut f32, y: f32, id: &str, label: &str) -> Response {
    let w = width(ui.painter(), label, 13.0, Medium) + 44.0;
    let rect = Rect::from_min_size(pos2(*right - w, y - 16.0), vec2(w, 32.0));
    let r = ui.interact(rect, ui.scope_id().with(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    ui.painter().rect_filled(rect, 9.0, white(if r.hovered() { 0.12 } else { 0.06 }));
    text(ui.painter(), rect.left_center() + vec2(13.0, 0.0), Align2::LEFT_CENTER, label, 13.0, Medium, SOFT, w);
    icon(ui, Icon::Down, rect.right_center() - vec2(17.0, 0.0), 13.0, DIM);
    *right = rect.left() - 8.0;
    r
}

/// 12345 wird "12.345" oder "12,345".
pub fn thousands(n: usize) -> String {
    let s = n.to_string();
    s.chars().enumerate().flat_map(|(i, c)| (i > 0 && (s.len() - i).is_multiple_of(3)).then_some(if crate::lang::german() { '.' } else { ',' }).into_iter().chain([c])).collect()
}
