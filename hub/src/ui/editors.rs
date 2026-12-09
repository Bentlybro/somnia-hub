use super::dialogs::Dialog;
use super::widgets::*;
use super::{App, Page};
use eframe::egui::{self, RichText};

impl App {
    pub fn editors_screen(&mut self, ui: &mut egui::Ui) {
        let pal = super::theme::palette(ui.ctx());
        ui.horizontal(|ui| {
            page_title(ui, &self.t("editors.title"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(format!("⟳ {}", self.t("common.refresh"))).clicked() {
                    self.load_editors();
                    self.load_projects();
                }
                if primary_button(ui, &self.t("ed.install")).clicked() {
                    let d = Dialog::install(self);
                    self.open_dialog(d);
                }
            });
        });
        ui.add_space(8.0);
        let Some(view) = self.editors.clone() else { return };
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(self.t("editors.cli")).strong());
                match &view.cli_path {
                    Some(p) => {
                        ui.label(mono(&p.to_string_lossy()));
                    }
                    None => {
                        badge(ui, &self.t("editors.cliMissing"), Tone::Warn);
                    }
                }
            });
        });
        ui.add_space(8.0);
        if view.editors.is_empty() {
            empty(ui, &self.t("editors.empty"), None);
            return;
        }
        let used = |ver: &str| self.projects.as_ref().map(|p| p.iter().filter(|x| x.required_unity.as_deref() == Some(ver)).count()).unwrap_or(0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let (skey, extra) = super::widgets::stretch_begin(ui, "editors");
            let grid = egui::Grid::new("editors").num_columns(6).spacing([20.0, 10.0]).striped(true).show(ui, |ui| {
                for k in ["editors.col.version", "editors.col.path", "editors.col.modules", "editors.col.source", "editors.col.used"] {
                    ui.label(RichText::new(self.t(k)).color(pal.muted).size(12.0));
                }
                ui.allocate_exact_size(egui::vec2(extra, 0.0), egui::Sense::hover());
                ui.end_row();
                for e in &view.editors {
                    ui.label(mono(&e.version));
                    ui.add(egui::Label::new(mono(&e.path.to_string_lossy())).wrap_mode(egui::TextWrapMode::Extend));
                    ui.label(if e.modules.is_empty() { "–".to_string() } else { e.modules.join(", ") });
                    let src = match e.source {
                        crate::unity::EditorSource::UnityCli => "editors.source.unity_cli",
                        crate::unity::EditorSource::DiskScan => "editors.source.disk_scan",
                        _ => "editors.source.manual",
                    };
                    ui.label(self.t(src));
                    ui.label(used(&e.version).to_string());
                    ui.end_row();
                }
            });
            super::widgets::stretch_finish(ui, skey, grid.response.rect.width(), extra);
        });
        let _ = Page::Editors;
    }
}
