use super::dialogs::Dialog;
use super::widgets::*;
use super::{App, Page};
use crate::backup::BackupInfo;
use crate::service;
use eframe::egui::{self, RichText};

impl App {
    pub fn backups_screen(&mut self, ui: &mut egui::Ui) {
        let pal = super::theme::palette(ui.ctx());
        ui.horizontal(|ui| {
            page_title(ui, &self.t("backups.title"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(format!("⟳ {}", self.t("common.refresh"))).clicked() {
                    self.load_backups();
                }
            });
        });
        ui.add_space(8.0);
        let Some(items) = self.backups.clone() else { return };
        if items.is_empty() {
            empty(ui, &self.t("backups.empty"), None);
            return;
        }
        let lang = self.lang;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("backups").num_columns(6).spacing([20.0, 10.0]).striped(true).show(ui, |ui| {
                for k in ["backups.col.project", "backups.col.created", "backups.col.size", "backups.col.files", "backups.col.reason"] {
                    ui.label(RichText::new(lang.t(k)).color(pal.muted).size(12.0));
                }
                ui.label("");
                ui.end_row();
                for b in &items {
                    let m = b.manifest.as_ref();
                    ui.vertical(|ui| {
                        ui.add(egui::Label::new(RichText::new(m.map(|m| m.project_name.as_str()).unwrap_or(&b.file_name)).strong()).wrap_mode(egui::TextWrapMode::Extend));
                        ui.add(egui::Label::new(RichText::new(&b.file_name).color(pal.muted).size(12.0)).wrap_mode(egui::TextWrapMode::Extend));
                    });
                    ui.label(ago(m.map(|m| m.created_at), lang));
                    ui.label(bytes(Some(b.zip_bytes)));
                    ui.label(m.map(|m| m.file_count.to_string()).unwrap_or_else(|| "–".into()));
                    let reason = match m.map(|m| m.reason.as_str()) {
                        Some("manual") => lang.t("backups.reason.manual"),
                        Some(r) => r.to_string(),
                        None => lang.t("backups.noManifest"),
                    };
                    ui.horizontal(|ui| badge(ui, &reason, Tone::Neutral));
                    ui.horizontal(|ui| {
                        if icon_button(ui, "✓", &lang.t("backups.verify")).clicked() {
                            let r = service::verify_backup(&self.st, b.path.to_string_lossy().to_string());
                            if self.try_(r).is_some() {
                                self.go(Page::Downloads);
                            }
                        }
                        if icon_button(ui, "⤺", &lang.t("backups.restore")).clicked() {
                            self.open_dialog(Dialog::restore(b.clone(), &self.settings()));
                        }
                        if icon_button(ui, "🗑", &lang.t("backups.delete")).clicked() {
                            self.delete_backup_confirm(b.clone());
                        }
                    });
                    ui.end_row();
                }
            });
        });
    }

    fn delete_backup_confirm(&mut self, b: BackupInfo) {
        let (m, l) = (self.tf("backups.confirmDelete", &[("name", &b.file_name)]), self.t("backups.delete"));
        self.confirm(m, l, move |a: &mut App| {
            let r = service::delete_backup(&a.st, b.path.to_string_lossy().to_string());
            if a.try_(r).is_some() {
                a.load_backups();
            }
        });
    }
}
