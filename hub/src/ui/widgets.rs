//! Small shared widgets and formatters.
use super::theme::palette;
use crate::i18n::Lang;
use eframe::egui::{self, Color32, RichText, Sense, Ui};

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Neutral,
    Accent,
    Ok,
    Warn,
    Err,
}

pub fn bytes(n: Option<u64>) -> String {
    let Some(n) = n else { return "–".into() };
    let u = ["B", "KB", "MB", "GB", "TB"];
    let (mut i, mut v) = (0, n as f64);
    while v >= 1024.0 && i < u.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if v < 10.0 && i > 0 { format!("{v:.1} {}", u[i]) } else { format!("{:.0} {}", v, u[i]) }
}

pub fn eta(s: Option<u64>) -> String {
    match s {
        None => "–".into(),
        Some(s) if s < 60 => format!("{s}s"),
        Some(s) => format!("{}m {}s", s / 60, s % 60),
    }
}

pub fn ago(ts: Option<i64>, lang: Lang) -> String {
    use chrono::TimeZone;
    let Some(ts) = ts.filter(|t| *t > 0) else { return "–".into() };
    let Some(d) = chrono::Local.timestamp_opt(ts, 0).single() else { return "–".into() };
    match lang {
        Lang::Ja => d.format("%Y/%m/%d %H:%M").to_string(),
        Lang::En => d.format("%b %-d, %Y, %-I:%M %p").to_string(),
    }
}

pub fn tone_colors(ui: &Ui, tone: Tone) -> (Color32, Color32) {
    let p = palette(ui.ctx());
    match tone {
        Tone::Neutral => (p.muted, p.panel2),
        Tone::Accent => (p.accent, p.accent_soft),
        Tone::Ok => (p.ok, p.ok_soft),
        Tone::Warn => (p.warn, p.warn_soft),
        Tone::Err => (p.err, p.err_soft),
    }
}

pub fn badge(ui: &mut Ui, text: &str, tone: Tone) -> egui::Response {
    let (fg, bg) = tone_colors(ui, tone);
    egui::Frame::new().fill(bg).corner_radius(10.0).inner_margin(egui::Margin::symmetric(8, 1)).show(ui, |ui| {
        ui.label(RichText::new(text).color(fg).size(12.0));
    }).response
}

pub fn primary_button(ui: &mut Ui, text: &str) -> egui::Response {
    let p = palette(ui.ctx());
    ui.add(egui::Button::new(RichText::new(text).color(p.accent_text).strong()).fill(p.accent).stroke(egui::Stroke::NONE))
}

pub fn primary_button_enabled(ui: &mut Ui, enabled: bool, text: &str) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| primary_button(ui, text)).inner
}

/// Icon-only button. Known glyphs are drawn as vectors in the same style as the navigation; the tooltip doubles as the
/// accessible name (so screen readers and tests read "Remove", not a symbol).
pub fn icon_button(ui: &mut Ui, glyph: &str, tip: &str) -> egui::Response {
    let name = match glyph {
        "★" => "star_fill",
        "☆" => "star",
        "▶" => "play",
        "▤" => "manage",
        "✓" => "check",
        "⤺" => "restore",
        "🗑" => "trash",
        "✕" => "close",
        _ => "",
    };
    if name.is_empty() {
        return ui.add(egui::Button::new(glyph).frame(false).min_size(egui::vec2(28.0, 28.0))).on_hover_text(tip);
    }
    let p = palette(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), Sense::click());
    if resp.hovered() && ui.is_enabled() {
        ui.painter().rect_filled(rect, 6.0, p.panel2);
    }
    let col = if !ui.is_enabled() {
        p.muted.gamma_multiply(0.5)
    } else if name == "star_fill" {
        p.warn
    } else if resp.hovered() {
        p.text
    } else {
        p.muted
    };
    nav_icon(ui.painter(), name, rect.center(), col);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), tip));
    resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn nav_item(ui: &mut Ui, icon: &str, label: &str, selected: bool, badge_n: Option<usize>) -> egui::Response {
    let p = palette(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 34.0), Sense::click());
    let fill = if selected { p.accent_soft } else if resp.hovered() { p.panel2 } else { Color32::TRANSPARENT };
    ui.painter().rect_filled(rect, 6.0, fill);
    let fg = if selected { p.accent } else { p.text };
    nav_icon(ui.painter(), icon, rect.left_center() + egui::vec2(20.0, 0.0), fg);
    ui.painter().text(rect.left_center() + egui::vec2(36.0, 0.0), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(13.5), fg);
    if let Some(n) = badge_n {
        let c = rect.right_center() - egui::vec2(16.0, 0.0);
        ui.painter().circle_filled(c, 9.0, p.accent);
        ui.painter().text(c, egui::Align2::CENTER_CENTER, n.to_string(), egui::FontId::proportional(11.0), p.accent_text);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Segmented control. Returns the newly selected index.
pub fn seg(ui: &mut Ui, labels: &[String], current: usize) -> Option<usize> {
    let p = palette(ui.ctx());
    let mut out = None;
    // One widget group never wraps by itself: in a wrapping row, start a new row when it would not fit.
    let mut too_wide = false;
    if ui.layout().main_wrap {
        let font = egui::TextStyle::Button.resolve(ui.style());
        let pad = ui.spacing().button_padding.x * 2.0;
        let need: f32 = labels.iter().map(|l| ui.fonts_mut(|f| f.layout_no_wrap(l.clone(), font.clone(), Color32::WHITE).size().x) + pad).sum::<f32>() + 4.0;
        if ui.available_size_before_wrap().x < need {
            ui.end_row();
        }
        too_wide = ui.available_width() < need;
    }
    egui::Frame::new().stroke(egui::Stroke::new(1.0, p.line)).corner_radius(6.0).show(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let body = |ui: &mut Ui| {
            for (i, l) in labels.iter().enumerate() {
                let sel = i == current;
                let b = egui::Button::new(RichText::new(l).color(if sel { p.accent } else { p.text })).fill(if sel { p.accent_soft } else { Color32::TRANSPARENT }).stroke(egui::Stroke::NONE).corner_radius(0.0);
                if ui.add(b).clicked() && !sel {
                    out = Some(i);
                }
            }
        };
        if too_wide {
            ui.horizontal_wrapped(body);
        } else {
            ui.horizontal(body);
        }
    });
    out
}

pub fn progress(ui: &mut Ui, pct: Option<f64>) {
    let p = palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 6.0), Sense::hover());
    ui.painter().rect_filled(rect, 3.0, p.panel2);
    match pct {
        Some(v) => {
            let mut r = rect;
            r.set_width(rect.width() * (v.clamp(0.0, 100.0) / 100.0) as f32);
            ui.painter().rect_filled(r, 3.0, p.accent);
        }
        None => {
            let t = ui.input(|i| i.time) as f32;
            let w = rect.width() * 0.3;
            let x = rect.left() + (rect.width() - w) * ((t * 0.8).sin() * 0.5 + 0.5);
            ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(w, 6.0)), 3.0, p.accent);
            ui.ctx().request_repaint();
        }
    }
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = palette(ui.ctx());
    egui::Frame::new().fill(p.panel).stroke(egui::Stroke::new(1.0, p.line)).corner_radius(8.0).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    }).inner
}

pub fn page_title(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).size(20.0).strong());
}

pub fn empty(ui: &mut Ui, title: &str, body: Option<&str>) {
    ui.add_space(48.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(title).size(16.0).strong());
        if let Some(b) = body {
            ui.label(RichText::new(b).color(palette(ui.ctx()).muted));
        }
    });
}

pub fn muted(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(palette(ui.ctx()).muted));
}

pub fn mono(text: &str) -> RichText {
    RichText::new(text).monospace()
}

/// Key/value rows.
pub fn kv(ui: &mut Ui, rows: &[(String, RichText)]) {
    egui::Grid::new(ui.next_auto_id()).num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
        for (k, v) in rows {
            muted(ui, k);
            ui.label(v.clone());
            ui.end_row();
        }
    });
}

pub fn pick_folder(start: &str) -> Option<String> {
    let mut d = rfd::FileDialog::new();
    if !start.is_empty() && std::path::Path::new(start).is_dir() {
        d = d.set_directory(start);
    }
    d.pick_folder().map(|p| dunce::simplified(&p).to_string_lossy().to_string())
}

pub fn valid_folder_name(n: &str) -> bool {
    !n.trim().is_empty() && !n.chars().any(|c| matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
}

/// Make a striped table reach the page's right edge (equal edges with the toolbar above it).
/// `begin` returns the extra width the table should add this frame; put a spacer cell of that width at the end of
/// the header row (`ui.allocate_exact_size(vec2(extra, 0.0), Sense::hover())`), then call `finish` with the grid's rect.
/// The width is learned from the previous frame, so the first frame is unstretched.
pub fn stretch_begin(ui: &Ui, id: &str) -> (egui::Id, f32) {
    let key = ui.make_persistent_id(("stretch", id));
    let avail = ui.available_width();
    let base = ui.data(|d| d.get_temp::<(f32, f32)>(key)).map(|(w, x)| w - x).unwrap_or(avail);
    (key, (avail - base).max(0.0))
}

pub fn stretch_finish(ui: &Ui, key: egui::Id, grid_width: f32, extra: f32) {
    let prev = ui.data(|d| d.get_temp::<(f32, f32)>(key));
    if prev.is_none_or(|(w, x)| (w - grid_width).abs() > 0.5 || (x - extra).abs() > 0.5) {
        ui.data_mut(|d| d.insert_temp(key, (grid_width, extra)));
        ui.ctx().request_repaint();
    }
}

/// Navigation icons are drawn as vectors (one 16 px box, 1.5 px stroke, same optical size) instead of font glyphs,
/// so they look the same on every machine and never fall back to a different font.
fn nav_icon(p: &egui::Painter, name: &str, c: egui::Pos2, col: Color32) {
    use egui::{pos2, vec2, Rect, Stroke};
    let st = Stroke::new(1.5, col);
    let r = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(pos2(c.x + x0, c.y + y0), pos2(c.x + x1, c.y + y1));
    let line = |a: (f32, f32), b: (f32, f32)| p.line_segment([pos2(c.x + a.0, c.y + a.1), pos2(c.x + b.0, c.y + b.1)], st);
    let sq = |rect: Rect| p.rect_stroke(rect, 1.5, st, egui::StrokeKind::Inside);
    match name {
        "projects" => {
            // 2x2 tiles
            sq(r(-7.0, -7.0, -1.5, -1.5));
            sq(r(1.5, -7.0, 7.0, -1.5));
            sq(r(-7.0, 1.5, -1.5, 7.0));
            sq(r(1.5, 1.5, 7.0, 7.0));
        }
        "editors" => {
            // a play-style editor window: frame with a title bar
            sq(r(-7.0, -6.0, 7.0, 6.0));
            line((-7.0, -2.0), (7.0, -2.0));
            p.circle_filled(pos2(c.x - 4.5, c.y - 4.0), 0.9, col);
        }
        "sdk" => {
            // a cube seen from the front-left: hexagon outline with the inner Y
            let pts: Vec<egui::Pos2> = (0..6).map(|i| {
                let a = std::f32::consts::FRAC_PI_3 * i as f32 - std::f32::consts::FRAC_PI_2;
                pos2(c.x + 7.5 * a.cos(), c.y + 7.5 * a.sin())
            }).collect();
            p.add(egui::Shape::closed_line(pts, st));
            line((0.0, 0.0), (0.0, 7.5));
            line((0.0, 0.0), (-6.5, -3.75));
            line((0.0, 0.0), (6.5, -3.75));
        }
        "packages" => {
            // sliders: three rows each with a knob
            for (y, kx) in [(-5.0, -2.5), (0.0, 3.0), (5.0, -1.0)] {
                line((-7.0, y), (7.0, y));
                p.circle_filled(pos2(c.x + kx, c.y + y), 2.2, col);
            }
        }
        "backups" => {
            // archive box: lid + body
            sq(r(-7.0, -6.5, 7.0, -2.5));
            sq(r(-5.5, -2.5, 5.5, 6.5));
            line((-2.0, 1.0), (2.0, 1.0));
        }
        "downloads" => {
            line((0.0, -7.0), (0.0, 3.0));
            line((-4.0, -1.0), (0.0, 3.0));
            line((4.0, -1.0), (0.0, 3.0));
            line((-7.0, 7.0), (7.0, 7.0));
        }
        "manage" => {
            // a project list: three rows with bullets
            for y in [-5.0, 0.0, 5.0] {
                p.circle_filled(pos2(c.x - 5.5, c.y + y), 1.1, col);
                line((-2.5, y), (7.0, y));
            }
        }
        "play" => {
            p.add(egui::Shape::convex_polygon(vec![pos2(c.x - 4.0, c.y - 6.0), pos2(c.x + 6.0, c.y), pos2(c.x - 4.0, c.y + 6.0)], col, Stroke::NONE));
        }
        "star" | "star_fill" => {
            let pts: Vec<egui::Pos2> = (0..10).map(|i| {
                let a = std::f32::consts::PI / 5.0 * i as f32 - std::f32::consts::FRAC_PI_2;
                let rad = if i % 2 == 0 { 7.5 } else { 3.2 };
                pos2(c.x + rad * a.cos(), c.y + 0.5 + rad * a.sin())
            }).collect();
            if name == "star_fill" {
                p.add(egui::Shape::convex_polygon(pts, col, Stroke::new(1.0, col)));
            } else {
                p.add(egui::Shape::closed_line(pts, st));
            }
        }
        "check" => {
            line((-6.0, 0.5), (-2.0, 5.0));
            line((-2.0, 5.0), (6.5, -5.0));
        }
        "restore" => {
            // a counter-clockwise arrow
            line((-6.0, -2.0), (-6.0, -7.0));
            line((-6.0, -2.0), (-1.0, -2.0));
            p.add(egui::Shape::line(
                (0..=8).map(|i| {
                    let a = std::f32::consts::PI * (0.15 + 1.45 * i as f32 / 8.0) + std::f32::consts::PI;
                    pos2(c.x + 1.0 + 6.5 * a.cos(), c.y + 1.0 + 6.5 * a.sin())
                }).collect(),
                st,
            ));
        }
        "trash" => {
            line((-7.0, -4.5), (7.0, -4.5));
            line((-2.5, -4.5), (-2.5, -7.0));
            line((2.5, -4.5), (2.5, -7.0));
            line((-2.5, -7.0), (2.5, -7.0));
            sq(r(-5.0, -4.5, 5.0, 7.0));
            line((-1.7, -1.5), (-1.7, 4.0));
            line((1.7, -1.5), (1.7, 4.0));
        }
        "close" => {
            line((-5.0, -5.0), (5.0, 5.0));
            line((-5.0, 5.0), (5.0, -5.0));
        }
        "settings" => {
            // gear reduced to a ring with eight teeth
            p.circle_stroke(c, 4.0, st);
            for i in 0..8 {
                let a = std::f32::consts::FRAC_PI_4 * i as f32;
                let d = vec2(a.cos(), a.sin());
                p.line_segment([c + d * 5.5, c + d * 7.5], Stroke::new(2.0, col));
            }
        }
        _ => {}
    }
}
