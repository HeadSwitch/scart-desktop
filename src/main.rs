//! Scart fuer den PC.

// Unter Windows ohne schwarzes Konsolenfenster.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod browse;
mod channels;
mod cloud;
mod connect;
mod lang;
mod library;
mod mpv;
mod palette;
mod panel;
mod pictures;
mod player;
mod secret;
mod sources;
mod system;
mod theme;
mod tmdb;
mod update;
#[cfg(windows)]
mod windows;
mod xtream;

use crate::lang::tr;
use app::{App, View};
use eframe::egui::{self, CursorIcon, Id, Rect, ResizeDirection, Sense, Ui, UiBuilder, ViewportCommand, pos2, vec2};
use theme::*;

fn main() -> eframe::Result {
    let store = library::Store::load();
    lang::set(store.language.as_deref());
    #[cfg(not(windows))]
    if std::env::args().any(|a| a == "--install") {
        match system::register() {
            Ok(p) => println!("{}", say!("Scart is now in your app menu ({}).", "Scart steht jetzt im Startmenü ({}).", p.display())),
            Err(e) => eprintln!("{}", say!("That didn't work: {e}", "Das ging nicht: {e}")),
        }
        return Ok(());
    }
    let files = std::env::args_os().skip(1).map(Into::into).collect();
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default();
    let viewport = egui::ViewportBuilder::default().with_title("Scart").with_app_id("scart").with_icon(icon).with_decorations(false).with_inner_size(store.window).with_min_inner_size([640.0, 460.0]).with_drag_and_drop(true);
    #[cfg(windows)]
    let viewport = {
        let (at, size) = windows::place(store.window);
        viewport.with_position(at).with_inner_size(size)
    };
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    let done = eframe::run_native("Scart", options, Box::new(|cc| Ok(Box::new(App::new(cc, files)))));
    // Ohne Konsole saehe sonst niemand, warum nichts aufgeht.
    #[cfg(windows)]
    if let Err(e) = &done {
        windows::tell(&say!("Scart can't start. Please update your graphics driver.\n\n{}", "Scart kann nicht starten. Bitte aktualisiere deinen Grafiktreiber.\n\n{}", e));
    }
    done
}

/// Ein eigener Bereich an fester Stelle.
pub fn area(ui: &mut Ui, rect: Rect, salt: &str) -> Ui {
    let mut c = ui.new_child(UiBuilder::new().max_rect(rect).id_salt(salt));
    c.set_clip_rect(rect.intersect(ui.clip_rect()));
    c
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.tick(&ctx);
        self.keys(&ctx);
        let all = ctx.content_rect();
        ui.painter().rect_filled(all, 0.0, INK);
        if self.watching() {
            self.player(ui, all, frame);
        } else {
            self.window(ui, all);
            if self.now.is_some() { self.corner(ui, all, frame) }
        }
        self.toast(ui, all);
        self.palette(&ctx, all);
        self.connect(&ctx, all);
        self.help(&ctx, all);
        self.update(&ctx, all);
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("ablegen")));
            p.rect_filled(all, 0.0, black(0.7));
            p.rect_stroke(all.shrink(24.0), 18.0, egui::Stroke::new(2.0, white(0.5)), egui::StrokeKind::Inside);
            text(&p, all.center(), egui::Align2::CENTER_CENTER, tr("Drop to open videos or add folders", "Loslassen, um Videos zu öffnen oder Ordner hinzuzufügen"), 20.0, Medium, PAPER, all.width() - 80.0);
        }
        self.edges(ui, all);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.remember();
        self.store.save();
        self.tmdb.save();
        // Solange die Grafik noch da ist, sonst raeumt mpv ins Leere.
        self.mpv = None;
    }
}

impl App {
    /// Griffe am Fensterrand, denn den Rahmen des Systems gibt es hier nicht.
    fn edges(&mut self, ui: &mut Ui, all: Rect) {
        let max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        if self.view != View::Pinned && !max && !self.full { self.store.window = all.size().into() }
        if max || self.full {
            return;
        }
        ui.painter().rect_stroke(all, 0.0, egui::Stroke::new(1.0, white(0.09)), egui::StrokeKind::Inside);
        let (e, c) = (5.0, 14.0);
        use ResizeDirection::*;
        for (dir, a, b, cursor) in [
            (North, pos2(all.left(), all.top()), pos2(all.right(), all.top() + e), CursorIcon::ResizeNorth),
            (South, pos2(all.left(), all.bottom() - e), pos2(all.right(), all.bottom()), CursorIcon::ResizeSouth),
            (West, pos2(all.left(), all.top()), pos2(all.left() + e, all.bottom()), CursorIcon::ResizeWest),
            (East, pos2(all.right() - e, all.top()), pos2(all.right(), all.bottom()), CursorIcon::ResizeEast),
            (NorthWest, all.min, all.min + vec2(c, e), CursorIcon::ResizeNorthWest),
            (NorthEast, pos2(all.right() - c, all.top()), pos2(all.right(), all.top() + e), CursorIcon::ResizeNorthEast),
            (SouthWest, pos2(all.left(), all.bottom() - c), pos2(all.left() + c, all.bottom()), CursorIcon::ResizeSouthWest),
            (SouthEast, all.max - vec2(c, c), all.max, CursorIcon::ResizeSouthEast),
        ] {
            let r = ui.interact(Rect::from_min_max(a, b), Id::unique(("rand", cursor as u32)), Sense::drag());
            if r.hovered() { ui.set_cursor_icon(cursor) }
            if r.drag_started() { ui.send_viewport_cmd(ViewportCommand::BeginResize(dir)) }
        }
    }

    /// Freie Flaeche zum Verschieben, Doppelklick fuellt den Bildschirm.
    pub fn grip(&self, ui: &mut Ui, rect: Rect, salt: &str) {
        let r = ui.interact(rect, Id::unique(("griff", salt)), Sense::click_and_drag());
        if r.double_clicked() { ui.send_viewport_cmd(ViewportCommand::Maximized(!ui.input(|i| i.viewport().maximized.unwrap_or(false)))) }
        else if r.drag_started_by(egui::PointerButton::Primary) { ui.send_viewport_cmd(ViewportCommand::StartDrag) }
    }

    pub fn window_buttons(&self, ui: &mut Ui, right: f32, y: f32) {
        let max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        if round(ui, pos2(right - 28.0, y), 32.0, Icon::Close, DIM, false, tr("Close", "Schließen"), tr("Ctrl+Q", "Strg+Q")).clicked() { ui.send_viewport_cmd(ViewportCommand::Close) }
        if round(ui, pos2(right - 64.0, y), 32.0, Icon::Max, DIM, false, if max { tr("Restore", "Verkleinern") } else { tr("Maximize", "Maximieren") }, "").clicked() { ui.send_viewport_cmd(ViewportCommand::Maximized(!max)) }
        if round(ui, pos2(right - 100.0, y), 32.0, Icon::Min, DIM, false, tr("Minimize", "Minimieren"), "").clicked() { ui.send_viewport_cmd(ViewportCommand::Minimized(true)) }
    }
}
