//! Live-TV: links alle Sender mit dem, was gerade laeuft, rechts das Programm des gewaehlten.

use crate::lang::tr;
use crate::say;
use crate::app::{App, day_time, hour};
use crate::library::{Pic, Title, now};
use crate::theme::*;
use eframe::egui::{Align2, Color32, CursorIcon, Rect, ScrollArea, Sense, Ui, pos2, vec2};
use std::sync::Arc;

impl App {
    /// Senderlogo, ganz zu sehen und nicht beschnitten.
    pub fn logo(&mut self, ui: &Ui, t: &Title, rect: Rect) {
        ui.painter().rect_filled(rect, 6.0, TILE);
        let time = ui.input(|i| i.time);
        let pic = t.poster().clone();
        if pic != Pic::None && let Some(p) = self.pictures.get(&pic, time) {
            let [w, h] = p.main.resolution().map(|v| v as f32);
            let room = rect.shrink(rect.height() * 0.14);
            let s = (room.width() / w).min(room.height() / h);
            ui.painter().image(p.main.id(), Rect::from_center_size(rect.center(), vec2(w, h) * s), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        } else {
            icon(ui, Icon::Live, rect.center(), rect.height() * 0.45, FADED);
        }
    }

    pub fn channels(&mut self, ui: &mut Ui, all: &[Arc<Title>], x: f32, y: f32, w: f32) -> f32 {
        self.columns = 1;
        const ROW: f32 = 60.0;
        let ctx = ui.ctx().clone();
        let time = now() as i64;
        let names = if w > 620.0 { (w * 0.36).min(330.0) } else { w };
        let later = if w > 860.0 { w * 0.24 } else { 0.0 };
        for i in self.rows(ui, all, x, y, w, ROW) {
            let (t, row) = (&all[i], Rect::from_min_size(pos2(x, y + i as f32 * ROW), vec2(w, ROW - 4.0)));
            let on = self.chosen.contains(&t.key);
            let playing = self.now.as_ref().is_some_and(|n| n.key == t.key);
            let r = ui.interact(row, ui.scope_id().with(("sender", &t.key)), Sense::click());
            if on || playing || r.contains_pointer() || r.has_focus() { ui.painter().rect_filled(row, 9.0, white(if on { 0.13 } else { 0.05 })); }
            let pic = Rect::from_min_size(row.min + vec2(8.0, 8.0), vec2(71.0, 40.0));
            self.logo(ui, t, pic);
            let dot = play_dot(ui, r.id.with("los"), pic.center(), 28.0, r.contains_pointer());
            let nx = pic.right() + 14.0;
            text(ui.painter(), pos2(nx, row.center().y), Align2::LEFT_CENTER, &t.name, 14.0, Medium, PAPER, names - 110.0);
            if names < w {
                let px = x + names;
                let pw = w - names - later - 14.0;
                // Erst wenn das Rollen ruht, sonst fragt ein Wisch durch die Liste hunderte Sender ab.
                let quiet = !self.rolling;
                let list = if quiet || self.programs.contains_key(&t.key) { self.programs_of(t, &ctx) } else { &[] };
                let at = list.iter().position(|p| (p.start..p.stop).contains(&time));
                let (p, then) = (at.map(|i| list[i].clone()), at.and_then(|i| list.get(i + 1)).cloned());
                if let Some(p) = p {
                    text(ui.painter(), pos2(px, row.center().y - 9.0), Align2::LEFT_CENTER, &p.title, 13.5, Regular, SOFT, pw);
                    let c = row.center().y + 12.0;
                    let r = text(ui.painter(), pos2(px, c), Align2::LEFT_CENTER, &say!("until {}", "bis {}", hour(p.stop)), 12.0, Regular, FADED, 70.0);
                    bar(ui.painter(), Rect::from_min_size(pos2(r.right() + 10.0, c - 1.5), vec2((pw - r.width() - 10.0).clamp(20.0, 150.0), 3.0)), (time - p.start) as f32 / (p.stop - p.start) as f32);
                }
                if later > 0.0 && let Some(n) = then {
                    text(ui.painter(), pos2(x + w - later, row.center().y - 9.0), Align2::LEFT_CENTER, &n.title, 13.0, Regular, DIM, later - 12.0);
                    text(ui.painter(), pos2(x + w - later, row.center().y + 12.0), Align2::LEFT_CENTER, &say!("from {}", "ab {}", hour(n.start)), 12.0, Regular, FADED, later - 12.0);
                }
            }
            self.menu(ui, &r, t);
            if dot || r.double_clicked() { self.play(&t.key, false, &ctx) } else if r.clicked() { self.pick(ui, &t.key, true) }
        }
        ctx.request_repaint_after_secs(20.0);
        y + all.len() as f32 * ROW
    }

    /// Ein Sender mit seinem Programm. Was vorbei ist, laesst sich nachholen, wenn die Quelle es aufhebt.
    pub fn one_channel(&mut self, ui: &mut Ui, rect: Rect, t: &Arc<Title>) {
        let ctx = ui.ctx().clone();
        let time = now() as i64;
        let list = self.programs_of(t, &ctx).to_vec();
        let (x, w) = (rect.left() + 20.0, rect.width() - 40.0);
        self.logo(ui, t, Rect::from_min_size(pos2(x, rect.top() + 20.0), vec2(96.0, 54.0)));
        text(ui.painter(), pos2(x, rect.top() + 90.0), Align2::LEFT_TOP, &t.name, 21.0, Bold, PAPER, w);
        let mut y = rect.top() + 122.0;
        if !t.category.is_empty() { text(ui.painter(), pos2(x, y), Align2::LEFT_TOP, &t.category, 13.5, Regular, DIM, w); }
        y += 28.0;
        let b = button(ui, pos2(x, y), tr("Watch", "Ansehen"), Some(Icon::Play), true);
        if b.clicked() { self.play(&t.key, false, &ctx) }
        let liked = self.store.favorites.contains(&t.key);
        if round(ui, pos2(b.rect.right() + 26.0, b.rect.center().y), 36.0, if liked { Icon::HeartFull } else { Icon::Heart }, if liked { PAPER } else { SOFT }, false, if liked { tr("Remove from favorites", "Aus Favoriten nehmen") } else { tr("Add to favorites", "Zu Favoriten") }, tr("Ctrl+D", "Strg+D")).clicked() { self.like(vec![t.key.clone()], !liked, &ctx) }
        y += 54.0;
        line(ui.painter(), pos2(rect.left(), y), pos2(rect.right(), y));
        let part = Rect::from_min_max(pos2(rect.left(), y), rect.max);
        ScrollArea::vertical().id_salt(("programm", &t.key)).auto_shrink(false).show(&mut crate::area(ui, part, "programm"), |ui| {
            let mut y = ui.max_rect().top() + 10.0;
            if list.is_empty() { text(ui.painter(), pos2(x, y + 8.0), Align2::LEFT_TOP, if self.programs.contains_key(&t.key) { tr("There is no program guide for this channel.", "Zu diesem Sender gibt es kein Programm.") } else { tr("Loading the program guide", "Programm wird geladen") }, 13.5, Regular, DIM, w); }
            let current = list.iter().position(|p| p.stop > time);
            for (i, p) in list.iter().enumerate() {
                let row = Rect::from_min_size(pos2(x - 10.0, y), vec2(w + 20.0, 46.0));
                y += 48.0;
                let on = (p.start..p.stop).contains(&time);
                let again = p.again.is_some() && !on;
                let r = ui.interact(row, ui.scope_id().with(("sendung", p.start)), if again || on { Sense::click() } else { Sense::hover() });
                // Beim ersten Oeffnen steht oben, was gerade laeuft.
                let first = r.id.with("gezeigt");
                if Some(i) == current && !ctx.data(|d| d.get_temp::<bool>(first)).unwrap_or(false) {
                    ctx.data_mut(|d| d.insert_temp(first, true));
                    ui.scroll_to_rect(row.expand2(vec2(0.0, 10.0)), Some(eframe::egui::Align::TOP));
                }
                if on || (again && r.contains_pointer()) { ui.painter().rect_filled(row, 8.0, white(if on { 0.1 } else { 0.06 })); }
                let past = p.stop <= time;
                text(ui.painter(), pos2(row.left() + 10.0, row.center().y - if on { 5.0 } else { 0.0 }), Align2::LEFT_CENTER, &p.title, 13.5, if on { Medium } else { Regular }, if on { PAPER } else if past && !again { FADED } else { SOFT }, w - if crate::app::day(p.start).is_empty() { 90.0 } else { 160.0 });
                if on { bar(ui.painter(), Rect::from_min_size(pos2(row.left() + 10.0, row.center().y + 9.0), vec2(w - 100.0, 3.0)), (time - p.start) as f32 / (p.stop - p.start) as f32) }
                let when = day_time(p.start);
                let when = text(ui.painter(), row.right_center() - vec2(10.0, 0.0), Align2::RIGHT_CENTER, &when, 12.5, Regular, FADED, 140.0);
                if again {
                    if r.contains_pointer() { ui.ctx().set_cursor_icon(CursorIcon::PointingHand); icon(ui, Icon::Restart, pos2(when.left() - 14.0, row.center().y), 14.0, PAPER) }
                    if r.clicked() { self.play_again(t, p, &ctx) }
                } else if on && r.clicked() { self.play(&t.key, false, &ctx) }
            }
            ui.allocate_rect(Rect::from_min_max(part.min, pos2(part.right(), part.top() + y - ui.max_rect().top() + 20.0)), Sense::hover());
        });
    }
}
