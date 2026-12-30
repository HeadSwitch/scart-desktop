//! Schnellsuche, Hinweise am unteren Rand und die Uebersicht der Tasten.

use crate::app::{App, Place};
use crate::connect::{Dialog, Page};
use crate::cloud::Service;
use crate::library::{Title, plain};
use crate::theme::*;
use eframe::egui::{self, Align2, Context, CursorIcon, Id, Key, Modifiers, Order, Rect, Sense, TextEdit, Ui, pos2, vec2};
use std::sync::Arc;

#[derive(Clone, Copy)]
enum Do {
    Go(Place),
    Folder,
    Source,
    Video,
    Help,
}

enum Hit {
    Title(Arc<Title>),
    Do(Icon, &'static str, &'static str, Do),
}

impl App {
    pub fn palette(&mut self, ctx: &Context, all: Rect) {
        let Some(mut p) = self.palette.take() else { return };
        let key = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let (up, down, enter, esc) = (key(Key::ArrowUp), key(Key::ArrowDown), ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)), key(Key::Escape));
        let look = ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Enter));
        let empty = p.query.trim().is_empty();
        if !empty && (p.found.0 != p.query || p.found.1 != self.rev) { p.found = (p.query.clone(), self.rev, self.find(&p.query)) }
        let mut hits: Vec<Hit> = if empty { self.going() } else { p.found.2.clone() }.into_iter().take(if empty { 4 } else { 7 }).map(Hit::Title).collect();
        let q = plain(&p.query);
        for (ic, name, keys, what) in [(Icon::Movies, "Filme", "Strg+2", Do::Go(Place::Movies)), (Icon::Series, "Serien", "Strg+3", Do::Go(Place::Series)), (Icon::Heart, "Favoriten", "Strg+5", Do::Go(Place::Favorites)), (Icon::Cloud, "Quelle hinzufügen", "", Do::Source), (Icon::Folder, "Ordner hinzufügen", "Strg+Umschalt+O", Do::Folder), (Icon::Play, "Video öffnen", "Strg+O", Do::Video), (Icon::Keys, "Tasten anzeigen", "F1", Do::Help)] {
            if if empty { matches!(what, Do::Source | Do::Video | Do::Help) } else { plain(name).split(' ').any(|w| w.starts_with(&q)) } { hits.push(Hit::Do(ic, name, keys, what)) }
        }
        let last = hits.len().saturating_sub(1);
        p.at = if down { if p.at >= last { 0 } else { p.at + 1 } } else if up { if p.at == 0 { last } else { p.at - 1 } } else { p.at.min(last) };

        let w = 600.0f32.min(all.width() - 48.0);
        let tall = |h: &Hit| if matches!(h, Hit::Title(_)) { 58.0 } else { 42.0 };
        let h = 60.0 + if hits.is_empty() { 74.0 } else { hits.iter().map(tall).sum::<f32>() + 16.0 };
        let rect = Rect::from_min_size(pos2(all.center().x - w / 2.0, all.top() + (all.height() * 0.14).min(110.0)), vec2(w, h));
        let (mut run, mut close) = (enter || look, esc);
        egui::Area::new(Id::unique("schnellsuche")).order(Order::Foreground).fixed_pos(all.min).show(ctx, |ui| {
            let back = ui.allocate_rect(all, Sense::click());
            ui.painter().rect_filled(all, 0.0, black(0.5));
            shadow(ui.painter(), rect, 16, 60, 0.6);
            ui.painter().rect_filled(rect, 16.0, RAISED);
            ui.painter().rect_stroke(rect, 16.0, egui::Stroke::new(1.0, white(0.09)), egui::StrokeKind::Inside);
            ui.interact(rect, Id::unique("schnellsuche-grund"), Sense::click());
            if back.clicked() { close = true }
            icon(ui, Icon::Search, rect.min + vec2(28.0, 30.0), 19.0, DIM);
            let field = Rect::from_min_max(rect.min + vec2(50.0, 14.0), pos2(rect.right() - 20.0, rect.top() + 46.0));
            let r = ui.put(field, TextEdit::singleline(&mut p.query).id(Id::unique("suchfeld")).frame(egui::Frame::NONE).font(font(18.0, Regular)).text_color(PAPER).align(Align2::LEFT_CENTER).hint_text(egui::RichText::new("Titel, Genre oder Jahr").color(FADED)));
            if r.changed() { p.at = 0 }
            r.request_focus();
            p.fresh = false;
            let mut y = rect.top() + 60.0;
            line(ui.painter(), pos2(rect.left(), y), pos2(rect.right(), y));
            if hits.is_empty() { text(ui.painter(), pos2(rect.center().x, y + 37.0), Align2::CENTER_CENTER, &format!("Nichts gefunden zu „{}“", p.query.trim()), 14.0, Regular, DIM, w - 60.0); }
            y += 8.0;
            let moved = ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO);
            for (i, hit) in hits.iter().enumerate() {
                let row = Rect::from_min_size(pos2(rect.left() + 8.0, y), vec2(w - 16.0, tall(hit)));
                y += tall(hit);
                let r = ui.interact(row, Id::unique(("treffer", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                // Erst wenn sich die Maus bewegt: Sonst springt die Auswahl beim Tippen unter den Zeiger.
                if r.hovered() && moved { p.at = i }
                if r.clicked() { p.at = i; run = true }
                let on = p.at == i;
                if on { ui.painter().rect_filled(row, 10.0, white(0.09)); }
                match hit {
                    Hit::Title(t) => {
                        let pic = Rect::from_min_size(row.min + vec2(9.0, 8.0), vec2(75.0, 42.0));
                        if t.live() { self.logo(ui, t, pic) } else { self.paint_title(ui, t, true, pic, 6.0) }
                        let tx = pic.right() + 14.0;
                        text(ui.painter(), pos2(tx, row.center().y - 9.0), Align2::LEFT_CENTER, &t.name, 14.5, Medium, PAPER, w - 260.0);
                        text(ui.painter(), pos2(tx, row.center().y + 10.0), Align2::LEFT_CENTER, &if t.live() { "Live-Sender".into() } else { self.store.note(t) }, 12.5, Regular, DIM, w - 260.0);
                        if on { text(ui.painter(), row.right_center() - vec2(14.0, 0.0), Align2::RIGHT_CENTER, "Enter spielt ab", 12.0, Regular, DIM, 120.0); }
                    }
                    Hit::Do(ic, name, keys, _) => {
                        icon(ui, *ic, row.left_center() + vec2(26.0, 0.0), 18.0, if on { PAPER } else { DIM });
                        text(ui.painter(), row.left_center() + vec2(52.0, 0.0), Align2::LEFT_CENTER, name, 14.0, Regular, if on { PAPER } else { SOFT }, w - 200.0);
                        text(ui.painter(), row.right_center() - vec2(14.0, 0.0), Align2::RIGHT_CENTER, keys, 12.0, Regular, FADED, 140.0);
                    }
                }
            }
        });
        let at = p.at;
        if !run && !close { self.palette = Some(p); return }
        if !run {
            return;
        }
        match hits.into_iter().nth(at) {
            Some(Hit::Title(t)) if look => { self.go(if t.live() { Place::Live } else if t.series() { Place::Series } else { Place::Movies }); self.choose(&t.key, Modifiers::NONE); self.follow = true }
            Some(Hit::Title(t)) => self.play(&t.key, false, ctx),
            Some(Hit::Do(_, _, _, what)) => match what { Do::Go(p) => self.go(p), Do::Folder => self.ask_folder(ctx), Do::Source => self.dialog = Some(Dialog::new(Page::Service(Service::RealDebrid))), Do::Video => self.ask_video(ctx), Do::Help => self.help = true },
            None => {}
        }
    }

    pub fn toast(&mut self, ui: &mut Ui, all: Rect) {
        let Some((message, since, undo)) = self.toast.clone() else { return };
        let a = ((ui.input(|i| i.time) - since) / 0.16).clamp(0.0, 1.0) as f32;
        if a < 1.0 { ui.request_repaint() }
        let mw = width(ui.painter(), &message, 13.5, Regular).min(all.width() - 220.0);
        let w = mw + if undo { 150.0 } else { 40.0 };
        let rect = Rect::from_center_size(pos2(all.center().x, all.bottom() - 44.0 + (1.0 - a) * 12.0), vec2(w, 44.0));
        shadow(ui.painter(), rect, 22, 28, 0.5 * a);
        ui.painter().rect_filled(rect, 22.0, RAISED.gamma_multiply(a));
        ui.painter().rect_stroke(rect, 22.0, egui::Stroke::new(1.0, white(0.1 * a)), egui::StrokeKind::Inside);
        ui.interact(rect, Id::unique("hinweis"), Sense::click());
        text(ui.painter(), rect.left_center() + vec2(20.0, 0.0), Align2::LEFT_CENTER, &message, 13.5, Regular, PAPER.gamma_multiply(a), mw + 2.0);
        if undo {
            let b = Rect::from_min_max(pos2(rect.right() - 110.0, rect.top() + 6.0), rect.max - vec2(6.0, 6.0));
            let r = ui.interact(b, Id::unique("zurueck"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Strg+Z");
            ui.painter().rect_filled(b, 16.0, white(if r.hovered() { 0.18 } else { 0.1 } * a));
            text(ui.painter(), b.center(), Align2::CENTER_CENTER, "Rückgängig", 13.0, Medium, PAPER.gamma_multiply(a), 110.0);
            if r.clicked() { self.undo(ui.ctx()) }
        }
    }

    pub fn help(&mut self, ctx: &Context, all: Rect) {
        if !self.help {
            return;
        }
        const LEFT: [(&str, &str); 10] = [("Lostippen, Strg+K", "Suchen"), ("Klick", "Details zeigen"), ("Doppelklick, Enter", "Abspielen"), ("Strg oder Umschalt+Klick", "Mehrere wählen"), ("Strg+A", "Alles wählen"), ("Strg+G", "Gesehen"), ("Strg+D", "Favorit"), ("Strg+Z", "Rückgängig"), ("Strg+Mausrad", "Größe der Bilder"), ("Strg+1 bis 5", "Bereiche")];
        const RIGHT: [(&str, &str); 10] = [("Leertaste", "Pause"), ("Links, Rechts", "10 Sekunden"), ("Umschalt+Links, Rechts", "1 Minute"), ("Hoch, Runter, Mausrad", "Lautstärke"), ("M", "Ton aus"), ("F, Doppelklick", "Vollbild"), ("Strg+P", "Kleines Fenster vorn"), ("N, P", "Nächste, vorige Folge"), ("Punkt, Komma", "Bild für Bild"), ("Plus, Minus", "Tempo")];
        let two = all.width() > 820.0;
        let (w, h) = (if two { 780.0 } else { 400.0 }, if two { 420.0 } else { 440.0 });
        let rect = Rect::from_center_size(all.center(), vec2(w, h).min(all.size() - vec2(20.0, 20.0)));
        egui::Area::new(Id::unique("tasten")).order(Order::Foreground).fixed_pos(all.min).show(ctx, |ui| {
            if ui.allocate_rect(all, Sense::click()).clicked() { self.help = false }
            ui.painter().rect_filled(all, 0.0, black(0.55));
            shadow(ui.painter(), rect, 16, 60, 0.6);
            ui.painter().rect_filled(rect, 16.0, RAISED);
            let mut c = crate::area(ui, rect, "tasten-blatt");
            let column = |ui: &mut Ui, x: f32, head: &str, rows: &[(&str, &str)], top: f32| {
                text(ui.painter(), pos2(x, top), Align2::LEFT_TOP, head, 17.0, Bold, PAPER, 300.0);
                for (i, (k, what)) in rows.iter().enumerate() {
                    let y = top + 44.0 + i as f32 * 32.0;
                    text(ui.painter(), pos2(x, y), Align2::LEFT_CENTER, what, 13.5, Regular, SOFT, 170.0);
                    text(ui.painter(), pos2(x + 330.0, y), Align2::RIGHT_CENTER, k, 13.5, Medium, PAPER, 200.0);
                }
            };
            if two {
                column(&mut c, rect.left() + 36.0, "Sammlung", &LEFT, rect.top() + 32.0);
                column(&mut c, rect.left() + 414.0, "Beim Schauen", &RIGHT, rect.top() + 32.0);
            } else {
                egui::ScrollArea::vertical().show(&mut c, |ui| {
                    let r = ui.allocate_exact_size(vec2(rect.width(), 800.0), Sense::hover()).0;
                    column(ui, rect.left() + 30.0, "Sammlung", &LEFT, r.top() + 28.0);
                    column(ui, rect.left() + 30.0, "Beim Schauen", &RIGHT, r.top() + 418.0);
                });
            }
        });
    }
}
