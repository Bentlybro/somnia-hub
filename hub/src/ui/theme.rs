//! Design tokens (one neutral scale, one teal accent, semantic colours; no violet) and font setup.
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, Theme, TextStyle};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub panel2: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_text: Color32,
    pub accent_soft: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub err: Color32,
    pub ok_soft: Color32,
    pub warn_soft: Color32,
    pub err_soft: Color32,
}

const fn c(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub const DARK: Palette = Palette {
    bg: c(0x15, 0x18, 0x1b),
    panel: c(0x1d, 0x21, 0x25),
    panel2: c(0x26, 0x2b, 0x30),
    line: c(0x34, 0x3a, 0x40),
    text: c(0xe8, 0xea, 0xec),
    muted: c(0xa2, 0xaa, 0xb2),
    accent: c(0x3f, 0xb8, 0xaf),
    accent_hover: c(0x5f, 0xcb, 0xc3),
    accent_text: c(0x08, 0x20, 0x1e),
    accent_soft: c(0x17, 0x33, 0x2f),
    ok: c(0x5e, 0xc0, 0x7f),
    warn: c(0xe0, 0xa8, 0x4a),
    err: c(0xf0, 0x82, 0x7a),
    ok_soft: c(0x17, 0x34, 0x24),
    warn_soft: c(0x3a, 0x2d, 0x12),
    err_soft: c(0x3d, 0x1d, 0x1b),
};

pub const LIGHT: Palette = Palette {
    bg: c(0xf4, 0xf5, 0xf6),
    panel: c(0xff, 0xff, 0xff),
    panel2: c(0xec, 0xee, 0xf0),
    line: c(0xd9, 0xdc, 0xdf),
    text: c(0x1b, 0x1f, 0x23),
    muted: c(0x5a, 0x62, 0x6b),
    accent: c(0x0b, 0x7f, 0x78),
    accent_hover: c(0x09, 0x66, 0x5f),
    accent_text: c(0xff, 0xff, 0xff),
    accent_soft: c(0xd8, 0xef, 0xed),
    ok: c(0x1f, 0x7a, 0x3d),
    warn: c(0x9a, 0x5b, 0x00),
    err: c(0xb3, 0x26, 0x1e),
    ok_soft: c(0xdc, 0xf0, 0xe2),
    warn_soft: c(0xf8, 0xe8, 0xcc),
    err_soft: c(0xf7, 0xdc, 0xda),
};

pub fn palette(ctx: &egui::Context) -> Palette {
    if ctx.theme() == Theme::Dark { DARK } else { LIGHT }
}

fn visuals(p: Palette, dark: bool) -> egui::Visuals {
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.panel2;
    v.faint_bg_color = p.panel;
    v.window_stroke = egui::Stroke::new(1.0, p.line);
    v.window_corner_radius = egui::CornerRadius::same(8);
    v.menu_corner_radius = egui::CornerRadius::same(6);
    v.selection.bg_fill = p.accent_soft;
    v.selection.stroke = egui::Stroke::new(1.0, p.accent);
    v.hyperlink_color = p.accent;
    v.override_text_color = Some(p.text);
    let r = egui::CornerRadius::same(6);
    for (w, fill) in [(&mut v.widgets.inactive, p.panel), (&mut v.widgets.hovered, p.panel2), (&mut v.widgets.active, p.panel2)] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = egui::Stroke::new(1.0, p.line);
        w.fg_stroke = egui::Stroke::new(1.0, p.text);
        w.corner_radius = r;
    }
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, p.muted);
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, p.line);
    v.widgets.noninteractive.corner_radius = r;
    v.widgets.open.corner_radius = r;
    v
}

pub fn apply(ctx: &egui::Context, theme: &str) {
    ctx.set_visuals_of(Theme::Dark, visuals(DARK, true));
    ctx.set_visuals_of(Theme::Light, visuals(LIGHT, false));
    ctx.set_theme(match theme {
        "dark" => egui::ThemePreference::Dark,
        "light" => egui::ThemePreference::Light,
        _ => egui::ThemePreference::System,
    });
    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (TextStyle::Heading, FontId::new(20.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(13.5, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(13.5, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace)),
        ]
        .into();
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.interact_size.y = 30.0;
    });
}

/// Latin text uses Segoe UI, Japanese falls back to Yu Gothic; both are read from the Windows font folder at runtime
/// (nothing is bundled, so no font licence is redistributed).
pub fn install_fonts(ctx: &egui::Context) {
    let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
    let mut fonts = FontDefinitions::default();
    let mut load = |name: &str, files: &[&str]| -> bool {
        for f in files {
            if let Ok(bytes) = std::fs::read(dir.join(f)) {
                fonts.font_data.insert(name.to_string(), Arc::new(FontData::from_owned(bytes)));
                return true;
            }
        }
        false
    };
    let latin = load("segoe", &["segoeui.ttf"]);
    let cjk = load("cjk", &["YuGothM.ttc", "YuGothR.ttc", "meiryo.ttc", "msgothic.ttc"]);
    let mono = load("mono", &["consola.ttf"]);
    let sym = load("symbols", &["seguisym.ttf"]); // geometric / arrow glyphs used as icons
    let prop = fonts.families.entry(FontFamily::Proportional).or_default();
    if cjk {
        prop.insert(0, "cjk".into());
    }
    if latin {
        prop.insert(0, "segoe".into());
    }
    let m = fonts.families.entry(FontFamily::Monospace).or_default();
    if cjk {
        m.insert(0, "cjk".into());
    }
    if mono {
        m.insert(0, "mono".into());
    }
    if sym {
        for fam in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.entry(fam).or_default().push("symbols".into());
        }
    }
    ctx.set_fonts(fonts);
}
