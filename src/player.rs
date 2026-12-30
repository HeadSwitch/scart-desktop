//! Der Player: gross, klein in der Ecke oder als kleines Fenster vor allen anderen.

use crate::lang::tr;
use crate::say;
use crate::app::{App, View, clock, hour};
use crate::theme::*;
use eframe::egui::{self, Align2, Color32, CursorIcon, Id, Rect, Response, Sense, Ui, ViewportCommand, pos2, vec2};

const UV: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));

impl App {
    fn film(&mut self, ui: &Ui, rect: Rect, radius: f32, frame: &mut eframe::Frame) {
        let ppp = ui.pixels_per_point();
        let Some(m) = &mut self.mpv else { return };
        if !m.status.shown { return }
        if let Some(id) = m.picture(frame, (rect.width() * ppp).round() as i32, (rect.height() * ppp).round() as i32) {
            ui.painter().add(egui::epaint::RectShape::filled(rect, radius, Color32::WHITE).with_texture(id, UV));
        }
    }

    pub fn player(&mut self, ui: &mut Ui, all: Rect, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        ui.painter().rect_filled(all, 0.0, Color32::BLACK);
        if self.mpv.is_none() { return self.no_mpv(ui, all) }
        self.film(ui, all, 0.0, frame);
        let pinned = self.view == View::Pinned;
        let time = ui.input(|i| i.time);
        if ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO || i.pointer.any_down()) { self.moved = time }
        let s = self.mpv.as_ref().unwrap().status.clone();

        let r = ui.interact(all, Id::unique("film"), Sense::click_and_drag());
        if r.double_clicked() { if pinned { self.show(View::Big, &ctx) } else { self.fullscreen(!self.full, &ctx) } }
        if r.clicked() && let Some(m) = &mut self.mpv { m.toggle() }
        if r.drag_started_by(egui::PointerButton::Primary) && !self.full { ctx.send_viewport_cmd(ViewportCommand::StartDrag) }
        let wheel = ui.input(|i| i.smooth_scroll_delta().y);
        if wheel != 0.0 && !egui::Popup::is_any_open(&ctx) && let Some(m) = &mut self.mpv {
            m.volume(s.volume + wheel as f64 * 0.12);
            self.moved = time;
        }

        let inside = ui.input(|i| i.pointer.has_pointer());
        let low = ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| p.y > all.bottom() - 110.0);
        let shown = if pinned { inside && time - self.moved < 2.5 } else { s.paused || s.ended || time - self.moved < 2.5 || low && inside || egui::Popup::is_any_open(&ctx) };
        if !shown && inside { ctx.set_cursor_icon(CursorIcon::None) } else { ctx.request_repaint_after_secs(0.3) }
        if let Some(m) = &mut self.mpv { m.lift(shown && !pinned) }
        let a = ease(ui, Id::unique("bedienung"), shown, 0.2);
        let live = self.now.as_ref().is_some_and(|n| n.live);
        if let Some(why) = self.trouble.clone() { return self.stuck(ui, all, &why) }
        if s.loading || !s.shown || s.duration <= 0.0 && !live { ui.put(Rect::from_center_size(all.center(), vec2(34.0, 34.0)), egui::Spinner::new().size(34.0).color(white(0.8))); }
        if a <= 0.0 {
            return;
        }
        let mut c = crate::area(ui, all, "leiste");
        c.set_opacity(a);
        if pinned { self.pinned(&mut c, all, &s) } else { self.controls(&mut c, all, &s) }
    }

    fn fade(&self, ui: &Ui, all: Rect, top: f32, bottom: f32) {
        let up = Rect::from_min_max(pos2(0.0, 1.0), pos2(1.0, 0.0));
        ui.painter().image(self.shade.id(), Rect::from_min_size(all.min, vec2(all.width(), top)), up, Color32::WHITE);
        ui.painter().image(self.shade.id(), Rect::from_min_max(pos2(all.left(), all.bottom() - bottom), all.max), UV, Color32::WHITE);
    }

    fn controls(&mut self, ui: &mut Ui, all: Rect, s: &crate::mpv::Status) {
        let ctx = ui.ctx().clone();
        let Some(now) = self.now.clone() else { return };
        self.fade(ui, all, 130.0, 190.0);
        if round(ui, all.min + vec2(34.0, 32.0), 38.0, Icon::Back, PAPER, false, tr("Keep browsing, the movie continues small", "Weiterstöbern, der Film läuft klein weiter"), "Esc").clicked() { self.show(View::Corner, &ctx) }
        let mid = if now.sub.is_empty() { 32.0 } else { 23.0 };
        text(ui.painter(), all.min + vec2(66.0, mid), Align2::LEFT_CENTER, &now.name, 17.0, Medium, PAPER, all.width() - 240.0);
        text(ui.painter(), all.min + vec2(66.0, 43.0), Align2::LEFT_CENTER, &now.sub, 13.0, Regular, SOFT, all.width() - 240.0);
        if !self.full { self.window_buttons(ui, all.right(), all.top() + 29.0) }

        let line = Rect::from_min_max(pos2(all.left() + 24.0, all.bottom() - 84.0), pos2(all.right() - 24.0, all.bottom() - 60.0));
        if now.live { self.on_air(ui, line, &now) } else { self.timeline(ui, line, s) }
        let y = all.bottom() - 34.0;
        let mut x = all.left() + 42.0;
        let still = s.paused || s.ended;
        let Some(m) = &mut self.mpv else { return };
        if round(ui, pos2(x, y), 42.0, if still { Icon::Play } else { Icon::Pause }, PAPER, false, if still { tr("Play", "Abspielen") } else { "Pause" }, tr("Space", "Leertaste")).clicked() { m.toggle() }
        if now.live { x -= 80.0 } else {
        if round(ui, pos2(x + 46.0, y), 38.0, Icon::Restart, SOFT, false, tr("Back 10 seconds", "10 Sekunden zurück"), tr("Left", "Links")).clicked() { m.skip(-10.0) }
        if round(ui, pos2(x + 86.0, y), 38.0, Icon::Forward, SOFT, false, tr("Forward 10 seconds", "10 Sekunden vor"), tr("Right", "Rechts")).clicked() { m.skip(10.0) }
        }
        if round(ui, pos2(x + 126.0, y), 38.0, if s.muted || s.volume < 0.5 { Icon::Mute } else { Icon::Volume }, SOFT, false, if s.muted { tr("Unmute", "Ton an") } else { tr("Mute", "Ton aus") }, "M").clicked() { m.mute() }
        x += 152.0;
        if all.width() > 700.0 {
            let v = if s.muted { 0.0 } else { s.volume / 100.0 };
            if let Some(v) = slider(ui, Rect::from_min_size(pos2(x, y - 12.0), vec2(88.0, 24.0)), v as f32) { m.volume(v as f64 * 100.0) }
            x += 108.0;
        }
        if !now.live { text(ui.painter(), pos2(x, y), Align2::LEFT_CENTER, &format!("{}  /  {}", clock(s.position), clock(s.duration)), 13.0, Regular, SOFT, 160.0); }

        let mut right = all.right() - 42.0;
        if round(ui, pos2(right, y), 38.0, if self.full { Icon::Small } else { Icon::Full }, SOFT, false, if self.full { tr("Leave full screen", "Vollbild verlassen") } else { tr("Full screen", "Vollbild") }, "F").clicked() { self.fullscreen(!self.full, &ctx) }
        right -= 42.0;
        if round(ui, pos2(right, y), 38.0, Icon::Pin, SOFT, false, tr("Small window on top of the others", "Kleines Fenster vor allen anderen"), tr("Ctrl+P", "Strg+P")).clicked() { self.show(View::Pinned, &ctx) }
        right -= 42.0;
        let r = round(ui, pos2(right, y), 38.0, Icon::Texts, SOFT, false, tr("Audio, subtitles and speed", "Ton, Untertitel und Tempo"), "");
        self.tracks(&r, s);
        right -= 42.0;
        let more = now.title.as_ref().and_then(|k| self.title(k)).is_some_and(|t| now.live || t.episodes.last().is_some_and(|e| e.key != now.key));
        if more && round(ui, pos2(right, y), 38.0, Icon::Next, SOFT, false, if now.live { tr("Next channel", "Nächster Sender") } else { tr("Next episode", "Nächste Folge") }, "N").clicked() { self.next(1, &ctx); }
        if (s.speed - 1.0).abs() > 0.01 { text(ui.painter(), pos2(right - if more { 28.0 } else { -14.0 }, y), Align2::RIGHT_CENTER, &crate::lang::number(format!("{:.2}×", s.speed)), 13.0, Medium, PAPER, 60.0); }
    }

    fn tracks(&mut self, r: &Response, s: &crate::mpv::Status) {
        let Some(m) = &mut self.mpv else { return };
        egui::Popup::menu(r).frame(menu_frame()).gap(12.0).align(egui::RectAlign::TOP_END).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            ui.set_width(270.0);
            egui::ScrollArea::vertical().max_height((ui.ctx().content_rect().height() - 190.0).max(120.0)).show(ui, |ui| {
                let head = |ui: &mut Ui, s: &str| {
                    let r = ui.allocate_exact_size(vec2(260.0, 30.0), Sense::hover()).0;
                    text(ui.painter(), r.left_center() + vec2(11.0, 2.0), Align2::LEFT_CENTER, s, 12.5, Medium, FADED, 240.0);
                };
                head(ui, tr("Audio", "Ton"));
                for t in &s.audio { if entry(ui, &t.name, "", t.on) { m.audio(t.id) } }
                if s.audio.is_empty() { entry(ui, tr("No audio track", "Keine Tonspur"), "", false); }
                head(ui, tr("Subtitles", "Untertitel"));
                if entry(ui, tr("Off", "Aus"), "", !s.texts.iter().any(|t| t.on)) { m.text(None) }
                for t in &s.texts { if entry(ui, &t.name, "", t.on) { m.text(Some(t.id)) } }
                head(ui, tr("Speed", "Tempo"));
                let speeds = [0.75, 1.0, 1.25, 1.5, 2.0];
                let r = ui.allocate_exact_size(vec2(260.0, 40.0), Sense::hover()).0;
                let names = speeds.map(|v| crate::lang::number(format!("{v}")));
                if let (Some(i), _) = tabs(ui, r.min + vec2(8.0, 1.0), &names, speeds.iter().position(|v| (v - s.speed).abs() < 0.01).unwrap_or(99)) { m.speed(speeds[i]) }
            });
        });
    }

    fn timeline(&mut self, ui: &mut Ui, rect: Rect, s: &crate::mpv::Status) {
        let r = ui.interact(rect, Id::unique("zeitleiste"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
        let over = r.contains_pointer() || r.dragged();
        let thick = 4.0 + 2.0 * ease(ui, r.id.with("dick"), over, 0.12);
        let track = Rect::from_center_size(rect.center(), vec2(rect.width(), thick));
        let done = if s.duration > 0.0 { (s.position / s.duration).clamp(0.0, 1.0) as f32 } else { 0.0 };
        ui.painter().rect_filled(track, 3.0, white(0.28));
        ui.painter().rect_filled(Rect::from_min_size(track.min, vec2(track.width() * done, thick)), 3.0, PAPER);
        if over { ui.painter().circle_filled(pos2(track.left() + track.width() * done, track.center().y), 7.0, PAPER); }
        if s.duration <= 0.0 {
            return;
        }
        if let Some(p) = r.interact_pointer_pos().or(r.hover_pos().filter(|_| over)) {
            let f = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
            let to = f as f64 * s.duration;
            let x = (track.left() + f * track.width()).clamp(rect.left() + 28.0, rect.right() - 28.0);
            let b = Rect::from_center_size(pos2(x, rect.top() - 16.0), vec2(width(ui.painter(), &clock(to), 13.0, Medium) + 20.0, 26.0));
            ui.painter().rect_filled(b, 7.0, RAISED);
            text(ui.painter(), b.center(), Align2::CENTER_CENTER, &clock(to), 13.0, Medium, PAPER, 100.0);
            if (r.clicked() || r.dragged() || r.drag_started()) && let Some(m) = &mut self.mpv && (to - s.position).abs() > 0.2 { m.seek(to) }
        }
    }

    fn pinned(&mut self, ui: &mut Ui, all: Rect, s: &crate::mpv::Status) {
        let ctx = ui.ctx().clone();
        ui.painter().rect_filled(all, 0.0, black(0.35));
        let still = s.paused || s.ended;
        if let Some(m) = &mut self.mpv && round(ui, all.center(), 54.0, if still { Icon::Play } else { Icon::Pause }, PAPER, true, "", "").clicked() { m.toggle() }
        if round(ui, all.right_top() + vec2(-24.0, 24.0), 32.0, Icon::Close, PAPER, false, tr("Stop", "Beenden"), "").clicked() { return self.stop(&ctx) }
        if round(ui, all.right_top() + vec2(-60.0, 24.0), 32.0, Icon::Full, PAPER, false, tr("Large window", "Großes Fenster"), tr("Ctrl+P", "Strg+P")).clicked() { return self.show(View::Big, &ctx) }
        if !self.now.as_ref().is_some_and(|n| n.live) { self.timeline(ui, Rect::from_min_max(pos2(all.left() + 14.0, all.bottom() - 30.0), pos2(all.right() - 14.0, all.bottom() - 8.0)), s); }
    }

    /// Klein unten rechts, waehrend man weiterstoebert.
    pub fn corner(&mut self, ui: &mut Ui, all: Rect, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let w = (all.width() * 0.26).clamp(240.0, 380.0);
        let rect = Rect::from_min_size(pos2(self.edge.max(all.left() + w + 60.0), all.bottom()) - vec2(w + 20.0, w * 9.0 / 16.0 + 20.0), vec2(w, w * 9.0 / 16.0));
        shadow(ui.painter(), rect, 12, 40, 0.7);
        ui.painter().rect_filled(rect, 12.0, Color32::BLACK);
        let r = ui.interact(rect, Id::unique("ecke"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        if let Some(m) = &mut self.mpv { m.lift(false) }
        self.film(ui, rect, 12.0, frame);
        let Some(s) = self.mpv.as_ref().map(|m| m.status.clone()) else { return self.show(View::Big, &ctx) };
        let mut c = crate::area(ui, rect, "ecke-knoepfe");
        let a = ease(ui, r.id.with("knoepfe"), r.contains_pointer(), 0.12);
        if a > 0.0 {
            c.set_opacity(a);
            c.painter().rect_filled(rect, 12.0, black(0.5));
            let still = s.paused || s.ended;
            if let Some(m) = &mut self.mpv && round(&mut c, rect.center(), 48.0, if still { Icon::Play } else { Icon::Pause }, PAPER, true, "", "").clicked() { m.toggle() }
            if let Some(n) = &self.now { text(c.painter(), rect.min + vec2(14.0, 22.0), Align2::LEFT_CENTER, &n.name, 13.5, Medium, PAPER, w - 64.0); }
            if round(&mut c, rect.right_top() + vec2(-22.0, 22.0), 30.0, Icon::Close, PAPER, false, tr("Stop", "Beenden"), "").clicked() { return self.stop(&ctx) }
            c.set_opacity(1.0);
        }
        if s.duration > 0.0 && !self.now.as_ref().is_some_and(|n| n.live) { bar(c.painter(), Rect::from_min_max(rect.left_bottom() + vec2(12.0, -11.0), rect.right_bottom() - vec2(12.0, 8.0)), (s.position / s.duration) as f32) }
        if r.clicked() { self.show(View::Big, &ctx) }
    }

    /// Beim Sender steht statt der Zeitleiste, was gerade laeuft.
    fn on_air(&mut self, ui: &mut Ui, rect: Rect, now: &crate::app::Now) {
        let Some(t) = now.title.as_ref().and_then(|k| self.title(k)).cloned() else { return };
        let time = crate::library::now() as i64;
        let list = self.programs_of(&t, ui.ctx());
        let Some(i) = list.iter().position(|p| (p.start..p.stop).contains(&time)) else { return };
        let (p, then) = (list[i].clone(), list.get(i + 1).cloned());
        text(ui.painter(), rect.left_top() - vec2(0.0, 14.0), Align2::LEFT_CENTER, &say!("{} to {}   {}", "{} bis {}   {}", hour(p.start), hour(p.stop), p.title), 14.0, Medium, PAPER, rect.width() * 0.55);
        if let Some(n) = then { text(ui.painter(), rect.right_top() - vec2(0.0, 14.0), Align2::RIGHT_CENTER, &say!("From {}   {}", "Ab {}   {}", hour(n.start), n.title), 13.0, Regular, SOFT, rect.width() * 0.4); }
        bar(ui.painter(), Rect::from_center_size(rect.center(), vec2(rect.width(), 4.0)), (time - p.start) as f32 / (p.stop - p.start) as f32);
    }

    /// Es laeuft nicht, und das hier ist der Grund.
    fn stuck(&mut self, ui: &mut Ui, all: Rect, why: &str) {
        let ctx = ui.ctx().clone();
        ui.painter().rect_filled(all, 0.0, black(0.8));
        let c = all.center();
        if let Some(n) = &self.now { text(ui.painter(), c - vec2(0.0, 58.0), Align2::CENTER_CENTER, &n.name, 15.0, Medium, DIM, all.width() - 40.0); }
        text(ui.painter(), c - vec2(0.0, 26.0), Align2::CENTER_CENTER, why, 21.0, Bold, PAPER, all.width() - 40.0);
        if button(ui, c + vec2(-150.0, 10.0), tr("Try again", "Noch einmal"), Some(Icon::Restart), true).clicked() { return self.again(&ctx) }
        if button(ui, c + vec2(14.0, 10.0), tr("Back", "Zurück"), Some(Icon::Back), false).clicked() { return self.stop(&ctx) }
        if !self.full && self.view == View::Big { self.window_buttons(ui, all.right(), all.top() + 29.0) }
    }

    fn no_mpv(&mut self, ui: &mut Ui, all: Rect) {
        #[cfg(windows)]
        let missing = tr("The file libmpv-2.dll next to Scart is missing or damaged. Install Scart again.", "Die Datei libmpv-2.dll neben Scart fehlt oder ist beschädigt. Installiere Scart noch einmal.");
        #[cfg(not(windows))]
        let missing = tr("Install the mpv package (libmpv2 on Debian and Ubuntu) and restart Scart.", "Installiere das Paket mpv (unter Debian und Ubuntu libmpv2) und starte Scart neu.");
        let c = all.center();
        self.grip(ui, all, "film");
        text(ui.painter(), c - vec2(0.0, 50.0), Align2::CENTER_CENTER, tr("mpv is needed for playback", "Zum Abspielen fehlt mpv"), 22.0, Bold, PAPER, all.width() - 40.0);
        lines(ui.painter(), c - vec2(0.0, 6.0), Align2::CENTER_CENTER, missing, 14.5, Regular, DIM, 400.0f32.min(all.width() - 40.0), 3, Some(21.0));
        if button(ui, c + vec2(-46.0, 34.0), tr("Back", "Zurück"), Some(Icon::Back), false).clicked() { self.now = None }
        self.window_buttons(ui, all.right(), all.top() + 29.0);
    }
}

/// Kleiner Regler. Gibt den neuen Wert zurueck, solange gezogen wird.
fn slider(ui: &mut Ui, rect: Rect, value: f32) -> Option<f32> {
    let r = ui.interact(rect, Id::unique("lautstaerke"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
    let track = Rect::from_center_size(rect.center(), vec2(rect.width() - 10.0, 4.0));
    bar(ui.painter(), track, value);
    ui.painter().circle_filled(pos2(track.left() + track.width() * value.clamp(0.0, 1.0), track.center().y), if r.hovered() || r.dragged() { 7.0 } else { 5.5 }, PAPER);
    r.interact_pointer_pos().filter(|_| r.clicked() || r.dragged()).map(|p| ((p.x - track.left()) / track.width()).clamp(0.0, 1.0))
}
