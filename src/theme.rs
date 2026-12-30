//! Farben, Schrift, Symbole und die paar Bausteine, aus denen alles besteht.

use eframe::egui::{self, Align2, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, Id, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use egui::epaint::{RectShape, Shadow, TextShape};
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use std::sync::Arc;

// Dieselben Farben wie in der App fuer Fire TV (Skins.kt).
pub const INK: Color32 = Color32::from_rgb(0x0B, 0x0B, 0x0C);
pub const RAISED: Color32 = Color32::from_rgb(0x1C, 0x1C, 0x20);
pub const TILE: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1D);
pub const PAPER: Color32 = Color32::from_rgb(0xF4, 0xF4, 0xF5);
pub const SOFT: Color32 = Color32::from_rgb(0xD4, 0xD4, 0xD8);
pub const DIM: Color32 = Color32::from_rgb(0xA1, 0xA1, 0xAA);
pub const FADED: Color32 = Color32::from_rgb(0x71, 0x71, 0x7A);

pub fn white(alpha: f32) -> Color32 {
    Color32::from_white_alpha((alpha * 255.0) as u8)
}

pub fn black(alpha: f32) -> Color32 {
    Color32::from_black_alpha((alpha * 255.0) as u8)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Weight {
    Regular,
    Medium,
    Bold,
}
pub use Weight::*;

pub fn font(size: f32, weight: Weight) -> FontId {
    FontId::new(size, match weight { Regular => FontFamily::Proportional, Medium => FontFamily::Name("medium".into()), Bold => FontFamily::Name("bold".into()) })
}

pub fn setup(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::empty();
    for (name, data, family) in [
        ("regular", include_bytes!("../assets/Roboto-Regular.ttf") as &[u8], FontFamily::Proportional),
        ("medium", include_bytes!("../assets/Roboto-Medium.ttf"), FontFamily::Name("medium".into())),
        ("bold", include_bytes!("../assets/Roboto-Bold.ttf"), FontFamily::Name("bold".into())),
    ] {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(data)));
        fonts.families.insert(family, vec![name.into()]);
    }
    fonts.families.insert(FontFamily::Monospace, vec!["regular".into()]);
    ctx.set_fonts(fonts);
    egui_extras::install_image_loaders(ctx);
    ctx.set_theme(egui::Theme::Dark);
    ctx.global_style_mut(|s| {
        s.animation_time = 0.12;
        s.interaction.selectable_labels = false;
        s.interaction.tooltip_delay = 0.5;
        let v = &mut s.visuals;
        v.panel_fill = INK;
        v.window_fill = RAISED;
        v.window_stroke = Stroke::new(1.0, white(0.08));
        v.menu_corner_radius = CornerRadius::same(10);
        v.popup_shadow = Shadow { offset: [0, 8], blur: 28, spread: 0, color: black(0.55) };
        v.selection.bg_fill = white(0.25);
        v.selection.stroke = Stroke::new(1.0, PAPER);
        v.text_cursor.stroke = Stroke::new(1.5, PAPER);
        v.extreme_bg_color = Color32::TRANSPARENT;
        s.spacing.scroll = egui::style::ScrollStyle { bar_width: 8.0, floating: true, foreground_color: false, dormant_handle_opacity: 0.0, active_handle_opacity: 0.35, interact_handle_opacity: 0.7, dormant_background_opacity: 0.0, active_background_opacity: 0.0, interact_background_opacity: 0.0, ..egui::style::ScrollStyle::floating() };
    });
}

/// Schreibt Text und kuerzt ihn mit "…", wenn er nicht passt. Gibt zurueck, wo er steht.
pub fn text(p: &Painter, at: Pos2, align: Align2, s: &str, size: f32, weight: Weight, color: Color32, width: f32) -> Rect {
    lines(p, at, align, s, size, weight, color, width, 1, None)
}

pub fn lines(p: &Painter, at: Pos2, align: Align2, s: &str, size: f32, weight: Weight, color: Color32, width: f32, rows: usize, height: Option<f32>) -> Rect {
    let format = TextFormat { font_id: font(size, weight), color, line_height: height, ..Default::default() };
    let mut job = LayoutJob::single_section(s.to_owned(), format);
    job.wrap = TextWrapping { max_width: width.max(1.0), max_rows: rows, break_anywhere: rows == 1, overflow_character: Some('…') };
    let galley = p.layout_job(job);
    let rect = align.anchor_size(at, galley.size());
    p.add(TextShape::new(rect.min, galley, color));
    rect
}

pub fn width(p: &Painter, s: &str, size: f32, weight: Weight) -> f32 {
    p.layout_no_wrap(s.to_owned(), font(size, weight), PAPER).size().x
}

macro_rules! icons {
    ($($name:ident $kind:ident $d:literal;)*) => {
        #[derive(Clone, Copy, PartialEq, Debug)]
        pub enum Icon { $($name),* }
        impl Icon {
            fn svg(self) -> (&'static str, &'static [u8]) { match self { $(Icon::$name => (concat!("bytes://", stringify!($name), ".svg"), icons!(@$kind $d).as_bytes())),* } }
        }
    };
    (@line $d:literal) => { concat!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d=""##, $d, r##""/></svg>"##) };
    (@fill $d:literal) => { concat!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#fff"><path d=""##, $d, r##""/></svg>"##) };
}

// Die Symbole der App, dazu ein paar, die es nur am PC braucht.
icons! {
    Home line "M4,11L12,4L20,11V20H14.5V14.5H9.5V20H4Z";
    Search line "M10.5,4.5A6,6 0 1,0 10.5,16.5A6,6 0 1,0 10.5,4.5M15,15L20,20";
    Movies line "M4,5H20V19H4ZM8,5V19M16,5V19M4,12H8M16,12H20";
    Series line "M3.5,7.5H20.5V19.5H3.5ZM8,3.5L12,7.5L16,3.5";
    Heart line "M12,19.5C5,15 3.5,11.5 3.5,9A4.3,4.3 0 0,1 12,7.5A4.3,4.3 0 0,1 20.5,9C20.5,11.5 19,15 12,19.5Z";
    HeartFull fill "M12,20C5,15.3 3.2,11.8 3.2,9A4.5,4.5 0 0,1 12,7.2A4.5,4.5 0 0,1 20.8,9C20.8,11.8 19,15.3 12,20Z";
    Play fill "M7,4.5L19.5,12L7,19.5Z";
    Pause fill "M6.5,5H10V19H6.5ZM14,5H17.5V19H14Z";
    Next fill "M5,5L15,12L5,19ZM16.5,5H19V19H16.5Z";
    Restart line "M5,5V10H10M5.5,10A7,7 0 1,1 5,13.5";
    Forward line "M19,5V10H14M18.5,10A7,7 0 1,0 19,13.5";
    Volume line "M4,9.5V14.5H7.5L12,18.5V5.5L7.5,9.5ZM15.5,9A4,4 0 0,1 15.5,15M18,6.5A8,8 0 0,1 18,17.5";
    Mute line "M4,9.5V14.5H7.5L12,18.5V5.5L7.5,9.5ZM16,9.5L21,14.5M21,9.5L16,14.5";
    Back line "M15,5L8,12L15,19";
    Down line "M6,9L12,15L18,9";
    Folder line "M3.5,6H10L12,8.5H20.5V19H3.5Z";
    Plus line "M12,5V19M5,12H19";
    Check line "M5,12.5L10,17.5L19,7";
    Full line "M4,9V4H9M15,4H20V9M20,15V20H15M9,20H4V15";
    Small line "M9,4V9H4M20,9H15V4M15,20V15H20M4,15H9V20";
    Pin line "M8,4H20V13H8ZM4,10V20H15";
    Close line "M6,6L18,18M18,6L6,18";
    Max line "M6,6H18V18H6Z";
    Min line "M6,12H18";
    Grid line "M4,4H10V10H4ZM14,4H20V10H14ZM4,14H10V20H4ZM14,14H20V20H14Z";
    List line "M4,6H20M4,12H20M4,18H20";
    Texts line "M3.5,5.5H20.5V18.5H3.5ZM7,12H11M14,12H17M7,15H14";
    Cloud line "M7,18.5A4,4 0 0,1 6.8,10.5A5.5,5.5 0 0,1 17.3,9.6A4.5,4.5 0 0,1 17,18.5Z";
    Live line "M12,10.5A1.5,1.5 0 1,0 12,13.5A1.5,1.5 0 1,0 12,10.5M8,16A5.7,5.7 0 0,1 8,8M16,8A5.7,5.7 0 0,1 16,16M5,19A10,10 0 0,1 5,5M19,5A10,10 0 0,1 19,19";
    Picture line "M4,5H20V19H4ZM4,16L9.5,11L13,14.5L15.5,12.5L20,16.5";
    Settings line "M4,7H13M19,7H20M16,4.5A2.5,2.5 0 1,0 16,9.5A2.5,2.5 0 1,0 16,4.5M4,17H5M11,17H20M8,14.5A2.5,2.5 0 1,0 8,19.5A2.5,2.5 0 1,0 8,14.5";
    Arrival line "M12,4V15M7,10.5L12,15.5L17,10.5M5,20H19";
    Keys line "M3.5,6.5H20.5V17.5H3.5ZM7,10H7.1M10.3,10H10.4M13.6,10H13.7M17,10H17.1M8,14H16";
}

pub fn icon(ui: &Ui, icon: Icon, center: Pos2, size: f32, color: Color32) {
    let (uri, bytes) = icon.svg();
    egui::Image::from_bytes(uri, bytes).tint(color).paint_at(ui, Rect::from_center_size(center, Vec2::splat(size)));
}

/// Der Stecker aus dem Logo von Scart.
pub fn plug(ui: &Ui, rect: Rect) {
    const LOGO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-3 -3 246 106" fill="none" stroke="#fff" stroke-linejoin="round"><path stroke-width="5" d="M2,2H204L238,36V98H2Z"/><g transform="translate(15.6 -9.4) scale(.66)"><path stroke-width="10" d="M76,66h-18a12,12 0,0 0,0 24h6a12,12 0,0 1,0 24h-18M126,66h-10a24,24 0,0 0,0 48h10M196,118.5v-52.5h16a13,13 0,0 1,0 26h-16M238,66h36M256,66v52.5"/><path stroke="none" fill="#fff" fill-rule="evenodd" d="M137,118.5L155.5,61.5h9L183,118.5h-9.6l-4.2,-13h-18.4l-4.2,13zM153.7,96.5h12.6L160,77.2zM206,94h10.5L233,118.5h-10.5z"/></g></svg>"##;
    egui::Image::from_bytes("bytes://plug.svg", LOGO.as_bytes()).tint(PAPER).paint_at(ui, rect);
}

pub fn shadow(p: &Painter, rect: Rect, radius: u8, blur: u8, alpha: f32) {
    p.add(Shadow { offset: [0, blur as i8 / 4], blur, spread: 0, color: black(alpha) }.as_shape(rect, CornerRadius::same(radius)));
}

/// Fuellt [rect] mit dem Bild, ohne es zu verzerren. Was uebersteht, faellt gleichmaessig weg.
pub fn cover(p: &Painter, tex: &egui::TextureHandle, rect: Rect, radius: impl Into<CornerRadius>, tint: Color32) {
    let [w, h] = tex.resolution().map(|v| v as f32);
    let (have, want) = (w / h, rect.width() / rect.height());
    let uv = if have > want { let c = want / have / 2.0; Rect::from_min_max(pos2(0.5 - c, 0.0), pos2(0.5 + c, 1.0)) } else { let c = have / want / 2.0; Rect::from_min_max(pos2(0.0, 0.5 - c), pos2(1.0, 0.5 + c)) };
    p.add(RectShape::filled(rect, radius, tint).with_texture(tex.id(), uv));
}

pub fn bar(p: &Painter, rect: Rect, fraction: f32) {
    p.rect_filled(rect, 2.0, white(0.28));
    let mut done = rect;
    done.set_width((rect.width() * fraction.clamp(0.0, 1.0)).max(3.0));
    p.rect_filled(done, 2.0, PAPER);
}

/// Laeuft weich von 0 nach 1 und zurueck. Schnell da, etwas langsamer weg stoert beim Ueberfahren weniger.
pub fn ease(ui: &Ui, id: Id, on: bool, seconds: f32) -> f32 {
    ui.ctx().animate_bool_with_time_and_easing(id, on, seconds, egui::emath::easing::cubic_out)
}

/// Rahmen fuer alle, die mit Tab statt mit der Maus unterwegs sind.
fn ring(ui: &Ui, r: &Response, radius: f32) {
    if r.has_focus() { ui.painter().rect_stroke(r.rect, radius, Stroke::new(2.0, PAPER), StrokeKind::Outside); }
}

fn hint(r: Response, label: &str, keys: &str) -> Response {
    if label.is_empty() {
        return r;
    }
    r.on_hover_ui(|ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(label).font(font(12.5, Regular)).color(PAPER));
            if !keys.is_empty() { ui.label(egui::RichText::new(keys).font(font(12.5, Regular)).color(DIM)); }
        });
    })
}

/// Knopf mit Text.
pub fn button(ui: &mut Ui, at: Pos2, label: &str, ic: Option<Icon>, main: bool) -> Response {
    let w = width(ui.painter(), label, 14.0, Medium) + if ic.is_some() { 54.0 } else { 34.0 };
    let r = ui.interact(Rect::from_min_size(at, vec2(w, 36.0)), ui.scope_id().with(("knopf", label)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let rect = if r.is_pointer_button_down_on() { r.rect.shrink(1.0) } else { r.rect };
    let (bg, fg) = if main { (if r.hovered() { Color32::WHITE } else { Color32::from_rgb(0xE4, 0xE4, 0xE7) }, INK) } else { (white(if r.hovered() { 0.19 } else { 0.11 }), PAPER) };
    ui.painter().rect_filled(rect, 18.0, bg);
    let mut x = rect.left() + 17.0;
    if let Some(i) = ic {
        icon(ui, i, pos2(x + 5.0, rect.center().y), 16.0, fg);
        x += 20.0;
    }
    text(ui.painter(), pos2(x, rect.center().y), Align2::LEFT_CENTER, label, 14.0, Medium, fg, w);
    ring(ui, &r, 18.0);
    r
}

/// Rundes Symbol, dessen Name beim Stehenbleiben erscheint.
pub fn round(ui: &mut Ui, center: Pos2, size: f32, ic: Icon, color: Color32, on: bool, label: &str, keys: &str) -> Response {
    let r = ui.interact(Rect::from_center_size(center, Vec2::splat(size)), ui.scope_id().with(("rund", ic as u32, label)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let press = if r.is_pointer_button_down_on() { 0.94 } else { 1.0 };
    if on || r.hovered() { ui.painter().circle_filled(center, size / 2.0 * press, white(if on { 0.17 } else { 0.1 })); }
    icon(ui, ic, center, size * 0.5 * press, if on || r.hovered() { PAPER } else { color });
    ring(ui, &r, size / 2.0);
    hint(r, label, keys)
}

/// Heller Abspielknopf, der sich auf Bildern zeigt.
pub fn play_dot(ui: &mut Ui, id: Id, center: Pos2, size: f32, shown: bool) -> bool {
    let a = ease(ui, id.with("da"), shown, 0.12);
    if a <= 0.0 {
        return false;
    }
    let r = ui.interact(Rect::from_center_size(center, Vec2::splat(size)), id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let s = size * (0.9 + 0.1 * a) * if r.is_pointer_button_down_on() { 0.94 } else { 1.0 };
    ui.painter().circle_filled(center, s / 2.0, if r.hovered() { Color32::WHITE } else { PAPER }.gamma_multiply(a));
    icon(ui, Icon::Play, center + vec2(s * 0.02, 0.0), s * 0.42, INK.gamma_multiply(a));
    r.clicked()
}

/// Reiter nebeneinander, einer davon gewaehlt. Gibt den neuen zurueck, wenn sich etwas aendert.
pub fn tabs(ui: &mut Ui, at: Pos2, names: &[String], chosen: usize) -> (Option<usize>, f32) {
    let mut x = at.x + 3.0;
    let widths: Vec<f32> = names.iter().map(|n| width(ui.painter(), n, 13.0, Medium) + 24.0).collect();
    let all = widths.iter().sum::<f32>() + 6.0;
    ui.painter().rect_filled(Rect::from_min_size(at, vec2(all, 34.0)), 9.0, white(0.06));
    let mut new = None;
    for (i, (n, w)) in names.iter().zip(widths).enumerate() {
        let rect = Rect::from_min_size(pos2(x, at.y + 3.0), vec2(w, 28.0));
        let r = ui.interact(rect, ui.scope_id().with(("reiter", n)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        if i == chosen || r.hovered() { ui.painter().rect_filled(rect, 7.0, white(if i == chosen { 0.15 } else { 0.06 })); }
        text(ui.painter(), rect.center(), Align2::CENTER_CENTER, n, 13.0, Medium, if i == chosen { PAPER } else { DIM }, w);
        if r.clicked() { new = Some(i) }
        x += w;
    }
    (new, all)
}

/// Eintrag in einem Menue. Rechts stehen, wenn es sie gibt, Taste oder Haken.
pub fn entry(ui: &mut Ui, label: &str, right: &str, on: bool) -> bool {
    let w = (width(ui.painter(), label, 13.5, Regular) + width(ui.painter(), right, 12.0, Regular) + 60.0).max(ui.available_width());
    let (rect, r) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
    if r.hovered() || r.has_focus() { ui.painter().rect_filled(rect, 6.0, white(0.09)); }
    text(ui.painter(), rect.left_center() + vec2(11.0, 0.0), Align2::LEFT_CENTER, label, 13.5, Regular, if r.hovered() || on { PAPER } else { SOFT }, w);
    if on { icon(ui, Icon::Check, rect.right_center() - vec2(17.0, 0.0), 14.0, PAPER) } else { text(ui.painter(), rect.right_center() - vec2(11.0, 0.0), Align2::RIGHT_CENTER, right, 12.0, Regular, FADED, w); }
    if r.clicked() { ui.close() }
    r.clicked()
}

/// Kleine Ueberschrift in einem Menue.
pub fn heading(ui: &mut Ui, label: &str) {
    let r = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover()).0;
    text(ui.painter(), r.left_center() + vec2(11.0, 2.0), Align2::LEFT_CENTER, label, 12.5, Medium, FADED, r.width() - 20.0);
}

pub fn menu_frame() -> egui::Frame {
    egui::Frame::new().fill(RAISED).corner_radius(10).stroke(Stroke::new(1.0, white(0.08))).inner_margin(5).shadow(Shadow { offset: [0, 8], blur: 28, spread: 0, color: black(0.55) })
}

/// Menue zum Rechtsklick.
pub fn context(r: &Response, add: impl FnOnce(&mut Ui)) {
    egui::Popup::context_menu(r).frame(menu_frame()).show(|ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.set_width(270.0);
        add(ui);
    });
}

/// Menue unter einem Knopf.
pub fn dropdown(r: &Response, add: impl FnOnce(&mut Ui)) {
    egui::Popup::menu(r).frame(menu_frame()).gap(6.0).show(|ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.set_width(220.0);
        add(ui);
    });
}

pub fn line(p: &Painter, a: Pos2, b: Pos2) {
    p.add(Shape::line_segment([a, b], Stroke::new(1.0, white(0.07))));
}
