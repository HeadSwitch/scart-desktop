//! Details rechts neben dem Raster: Man sieht alles zum Titel, ohne die Uebersicht zu verlassen.

use crate::lang::tr;
use crate::say;
use crate::app::App;
use crate::library::{Home, Title, bytes};
use crate::theme::*;
use eframe::egui::{self, Align2, CursorIcon, Rect, ScrollArea, Sense, Ui, pos2, vec2};
use std::sync::Arc;

impl App {
    pub fn details(&mut self, ui: &mut Ui, rect: Rect) {
        ui.painter().rect_filled(rect, 0.0, egui::Color32::from_rgb(0x12, 0x12, 0x14));
        line(ui.painter(), rect.left_top(), rect.left_bottom());
        let mut inner = crate::area(ui, rect, "blatt");
        if self.chosen.len() > 1 { self.several(&mut inner, rect) } else if let Some(t) = self.chosen.first().and_then(|k| self.title(k)).cloned() { if t.live() { self.one_channel(&mut inner, rect, &t) } else { self.one(&mut inner, rect, &t) } }
        if round(&mut inner, rect.right_top() + vec2(-28.0, 29.0), 32.0, Icon::Close, PAPER, true, tr("Close details", "Details schließen"), "Esc").clicked() {
            self.panel = false;
        }
    }

    fn several(&mut self, ui: &mut Ui, rect: Rect) {
        let keys = self.chosen.clone();
        let c = pos2(rect.center().x, rect.top() + 190.0);
        // Ein kleiner Stapel zeigt, was gewaehlt ist.
        for (i, k) in keys.iter().rev().take(3).enumerate().collect::<Vec<_>>().into_iter().rev() {
            if let Some(t) = self.title(k).cloned() {
                let r = Rect::from_center_size(c + vec2(i as f32 * 26.0 - 26.0, i as f32 * -9.0), vec2(118.0, 177.0) * (1.0 - i as f32 * 0.07));
                shadow(ui.painter(), r, 10, 24, 0.5);
                self.paint_title(ui, &t, false, r, 10.0);
            }
        }
        text(ui.painter(), c + vec2(0.0, 128.0), Align2::CENTER_CENTER, &say!("{} titles selected", "{} Titel ausgewählt", keys.len()), 19.0, Bold, PAPER, rect.width() - 40.0);
        let done = keys.iter().all(|k| self.title(k).is_some_and(|t| self.store.done(t)));
        let liked = keys.iter().all(|k| self.store.favorites.contains(k));
        let ctx = ui.ctx().clone();
        let mut y = c.y + 158.0;
        for (label, ic, what) in [(if done { tr("Mark as unwatched", "Als nicht gesehen markieren") } else { tr("Mark as watched", "Als gesehen markieren") }, Icon::Check, 0), (if liked { tr("Remove from favorites", "Aus Favoriten nehmen") } else { tr("Add to favorites", "Zu Favoriten") }, Icon::Heart, 1), (tr("Clear selection", "Auswahl aufheben"), Icon::Close, 2)] {
            let w = width(ui.painter(), label, 14.0, Medium) + 54.0;
            if button(ui, pos2(c.x - w / 2.0, y), label, Some(ic), what == 0).clicked() {
                match what { 0 => self.mark(keys.clone(), !done, &ctx), 1 => self.like(keys.clone(), !liked, &ctx), _ => { self.chosen.clear(); self.panel = false } }
            }
            y += 46.0;
        }
    }

    fn one(&mut self, ui: &mut Ui, rect: Rect, t: &Arc<Title>) {
        let ctx = ui.ctx().clone();
        self.details_of(t, &ctx);
        let extra = self.tmdb.extra(t).cloned().unwrap_or_default();
        ScrollArea::vertical().id_salt(("blatt", &t.key)).auto_shrink(false).show(ui, |ui| {
            let (x, w, top) = (rect.left() + 20.0, rect.width() - 40.0, ui.max_rect().top());
            let pic = Rect::from_min_size(pos2(rect.left() + 1.0, top), vec2(rect.width() - 1.0, rect.width() * 9.0 / 16.0));
            self.paint_title(ui, t, true, pic, 0.0);
            let mut y = pic.bottom() + 18.0;
            y = lines(ui.painter(), pos2(x, y), Align2::LEFT_TOP, &t.name, 23.0, Bold, PAPER, w, 3, Some(28.0)).bottom() + 7.0;
            let length = if t.length().is_empty() && extra.minutes > 0 && !t.series() { crate::library::minutes(extra.minutes) } else { t.length() };
            let genre = [&t.genre, &extra.genre, &t.category].into_iter().find(|g| !g.is_empty()).cloned().unwrap_or_default();
            let facts: Vec<String> = [t.year.or(extra.year).map(|y| y.to_string()).unwrap_or_default(), length, genre].into_iter().filter(|s| !s.is_empty()).collect();
            if !facts.is_empty() { y = text(ui.painter(), pos2(x, y), Align2::LEFT_TOP, &facts.join(",  "), 13.5, Regular, DIM, w).bottom() + 16.0 }
            if t.versions.len() > 1 { y = self.versions(ui, t, x, y, w) }
            let going = self.store.going(t).cloned();
            let label = if t.series() { self.store.current(t).map_or(tr("Play", "Abspielen").into(), |e| say!("{} S{} E{}", "{} S{} F{}", if going.is_some() { tr("Resume", "Fortsetzen") } else { tr("Play", "Abspielen") }, e.season, e.number)) } else if going.is_some() { tr("Resume", "Fortsetzen").into() } else { tr("Play", "Abspielen").to_owned() };
            let b = button(ui, pos2(x, y), &label, Some(Icon::Play), true);
            if b.clicked() { self.play(&t.key, false, &ctx) }
            let mut bx = b.rect.right() + 26.0;
            let c = b.rect.center().y;
            if going.is_some() {
                if round(ui, pos2(bx, c), 36.0, Icon::Restart, SOFT, false, tr("Start over", "Von vorn"), "").clicked() { self.play(&t.key, true, &ctx) }
                bx += 38.0;
            }
            let (liked, done) = (self.store.favorites.contains(&t.key), self.store.done(t));
            if round(ui, pos2(bx, c), 36.0, if liked { Icon::HeartFull } else { Icon::Heart }, if liked { PAPER } else { SOFT }, false, if liked { tr("Remove from favorites", "Aus Favoriten nehmen") } else { tr("Add to favorites", "Zu Favoriten") }, tr("Ctrl+D", "Strg+D")).clicked() { self.like(vec![t.key.clone()], !liked, &ctx) }
            if round(ui, pos2(bx + 38.0, c), 36.0, Icon::Check, SOFT, done, if done { tr("Mark as unwatched", "Als nicht gesehen markieren") } else { tr("Mark as watched", "Als gesehen markieren") }, tr("Ctrl+G", "Strg+G")).clicked() { self.mark(vec![t.key.clone()], !done, &ctx) }
            y = b.rect.bottom() + 18.0;
            if let Some(p) = &going {
                bar(ui.painter(), Rect::from_min_size(pos2(x, y), vec2(w, 3.0)), p.fraction());
                y += 20.0;
            }
            let plot = if extra.plot.len() > t.plot.len() { &extra.plot } else { &t.plot };
            if !plot.is_empty() { y = lines(ui.painter(), pos2(x, y), Align2::LEFT_TOP, plot, 14.0, Regular, SOFT, w, 12, Some(21.0)).bottom() + 20.0 }
            if t.series() { y = self.episodes(ui, t, x, y, w) }
            else if let Some(p) = t.file() { y = lines(ui.painter(), pos2(x, y), Align2::LEFT_TOP, &p.to_string_lossy(), 12.0, Regular, FADED, w, 4, Some(17.0)).bottom() }
            else if let Home::Cloud(id) = &t.home && let Some(a) = self.account(id) {
                let size = self.store.version(t).map(|v| v.size).filter(|s| *s > 0).map_or(String::new(), |s| format!(", {}", bytes(s)));
                y = text(ui.painter(), pos2(x, y), Align2::LEFT_TOP, &format!("{}{size}", a.name()), 12.5, Regular, FADED, w).bottom();
            }
            ui.allocate_rect(Rect::from_min_max(ui.max_rect().min, pos2(rect.right(), y + 24.0)), Sense::hover());
        });
    }

    /// Auswahl zwischen den Fassungen eines Films.
    fn versions(&mut self, ui: &mut Ui, t: &Arc<Title>, x: f32, y: f32, w: f32) -> f32 {
        let now = self.store.version(t).map_or(String::new(), |v| v.label.clone());
        let label = say!("Version: {now}", "Fassung: {now}");
        let bw = (width(ui.painter(), &label, 13.0, Medium) + 44.0).min(w);
        let rect = Rect::from_min_size(pos2(x, y), vec2(bw, 32.0));
        let r = ui.interact(rect, ui.scope_id().with("fassung"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        ui.painter().rect_filled(rect, 9.0, white(if r.hovered() { 0.12 } else { 0.07 }));
        text(ui.painter(), rect.left_center() + vec2(13.0, 0.0), Align2::LEFT_CENTER, &label, 13.0, Medium, SOFT, bw - 40.0);
        icon(ui, Icon::Down, rect.right_center() - vec2(17.0, 0.0), 13.0, DIM);
        let ctx = ui.ctx().clone();
        dropdown(&r, |ui| for v in &t.versions { if entry(ui, &v.label, "", v.label == now) { self.choose_version(t, &v.label, &ctx) } });
        y + 48.0
    }

    fn episodes(&mut self, ui: &mut Ui, t: &Arc<Title>, x: f32, mut y: f32, w: f32) -> f32 {
        let ctx = ui.ctx().clone();
        if t.episodes.is_empty() {
            text(ui.painter(), pos2(x, y), Align2::LEFT_TOP, if self.asked.contains(&t.key) { tr("Loading episodes", "Folgen werden geladen") } else { tr("The episodes aren't available right now.", "Die Folgen sind gerade nicht zu bekommen.") }, 13.5, Regular, DIM, w);
            return y + 20.0;
        }
        let seasons = t.seasons();
        let season = self.season.filter(|s| seasons.contains(s)).or_else(|| self.store.current(t).map(|e| e.season)).unwrap_or(1);
        if seasons.len() > 5 {
            let r = button(ui, pos2(x, y), &say!("Season {season}", "Staffel {season}"), Some(Icon::Down), false);
            dropdown(&r, |ui| for s in &seasons { if entry(ui, &say!("Season {s}", "Staffel {s}"), "", *s == season) { self.season = Some(*s) } });
            y += 48.0;
        } else if seasons.len() > 1 {
            let names: Vec<String> = seasons.iter().map(|s| if seasons.len() < 4 { say!("Season {s}", "Staffel {s}") } else { format!("St. {s}") }).collect();
            if let (Some(i), _) = tabs(ui, pos2(x, y), &names, seasons.iter().position(|s| *s == season).unwrap_or(0)) { self.season = Some(seasons[i]) }
            y += 46.0;
        }
        let playing = self.now.as_ref().map(|n| n.key.clone());
        for e in t.episodes.iter().filter(|e| e.season == season) {
            let row = Rect::from_min_size(pos2(x - 10.0, y), vec2(w + 20.0, 46.0));
            y += 48.0;
            if !row.intersects(ui.clip_rect()) {
                continue;
            }
            let r = ui.interact(row, ui.scope_id().with(("folge", &e.key)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let (over, seen, open) = (r.contains_pointer() || r.has_focus(), self.store.seen.contains(&e.key), self.store.open(&e.key).cloned());
            let current = playing.as_ref() == Some(&e.key);
            if over || current { ui.painter().rect_filled(row, 8.0, white(if current { 0.12 } else { 0.06 })); }
            let n = pos2(row.left() + 24.0, row.center().y);
            if over || current { icon(ui, Icon::Play, n, 14.0, PAPER) } else { text(ui.painter(), n, Align2::CENTER_CENTER, &e.number.to_string(), 13.5, Regular, FADED, 30.0); }
            let name = if e.name.is_empty() { say!("Episode {}", "Folge {}", e.number) } else { e.name.clone() };
            let lift = if open.is_some() { 5.0 } else { 0.0 };
            text(ui.painter(), pos2(row.left() + 48.0, n.y - lift), Align2::LEFT_CENTER, &name, 14.0, Medium, if seen && !over { DIM } else { PAPER }, row.width() - 90.0);
            if let Some(p) = &open { bar(ui.painter(), Rect::from_min_size(pos2(row.left() + 48.0, n.y + 9.0), vec2(130.0, 3.0)), p.fraction()) }
            if seen { icon(ui, Icon::Check, pos2(row.right() - 20.0, n.y), 15.0, DIM) }
            if r.clicked() { self.play_episode(t, e, false, &ctx) }
            context(&r, |ui| {
                if entry(ui, if open.is_some() { tr("Resume", "Fortsetzen") } else { tr("Play", "Abspielen") }, "", false) { self.play_episode(t, e, false, &ctx) }
                if open.is_some() && entry(ui, tr("Start over", "Von vorn"), "", false) { self.play_episode(t, e, true, &ctx) }
                if entry(ui, if seen { tr("Mark as unwatched", "Als nicht gesehen markieren") } else { tr("Mark as watched", "Als gesehen markieren") }, "", false) { self.mark_episodes(vec![e.key.clone()], !seen, &ctx) }
                if entry(ui, tr("Mark watched up to here", "Bis hierher als gesehen markieren"), "", false) {
                    let until = t.episodes.iter().position(|o| o.key == e.key).unwrap_or(0);
                    self.mark_episodes(t.episodes[..=until].iter().map(|e| e.key.clone()).collect(), true, &ctx)
                }
                if let Some(p) = e.media.as_ref().and_then(|m| m.file()) && entry(ui, tr("Show in file manager", "Im Dateimanager zeigen"), "", false) { crate::system::reveal(p) }
            });
        }
        y
    }
}
