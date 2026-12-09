use super::dialogs::Dialog;
use super::theme::palette;
use super::widgets::*;
use super::App;
use crate::tasks::TaskState;
use eframe::egui::{self, RichText};

impl App {
    pub fn sdk_screen(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            page_title(ui, &self.t("sdk.title"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, &format!("＋ {}", self.t("sdk.create"))).clicked() {
                    self.open_dialog(Dialog::new_project(&self.settings()));
                }
                if ui.button(format!("⟳ {}", self.t("common.refresh"))).clicked() {
                    self.load_sdk();
                }
            });
        });
        ui.add_space(8.0);
        let st = self.sdk.clone();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(self.t("sdk.official")).strong());
                    if let Some(s) = &st {
                        let (key, tone) = match s.update {
                            crate::sdk::UpdateState::Changed => ("sdk.update.Changed", Tone::Warn),
                            crate::sdk::UpdateState::UpToDate => ("sdk.update.UpToDate", Tone::Ok),
                            crate::sdk::UpdateState::Unknown => ("sdk.update.Unknown", Tone::Neutral),
                        };
                        badge(ui, &self.t(key), tone);
                    }
                });
                if let Some(e) = st.as_ref().and_then(|s| s.error.as_ref()) {
                    badge(ui, &self.tf("sdk.offline", &[("m", e)]), Tone::Err);
                }
                let remote = st.as_ref().and_then(|s| s.remote.clone());
                let dash = || "–".to_string();
                kv(ui, &[
                    (self.t("sdk.url"), mono(st.as_ref().map(|s| s.url).unwrap_or("–"))),
                    (self.t("sdk.size"), RichText::new(bytes(remote.as_ref().and_then(|r| r.size)))),
                    (self.t("sdk.modified"), RichText::new(remote.as_ref().and_then(|r| r.last_modified.clone()).unwrap_or_else(dash))),
                    (self.t("sdk.etag"), mono(&remote.as_ref().and_then(|r| r.etag.clone()).unwrap_or_else(dash))),
                    (self.t("sdk.resume"), RichText::new(match &remote { Some(r) => self.t(if r.accepts_ranges { "sdk.yes" } else { "sdk.no" }), None => dash() })),
                    (self.t("sdk.cachedRelease"), RichText::new(match st.as_ref().and_then(|s| s.cached_release.clone()) { Some(r) => format!("SDK {r}"), None => self.t("sdk.none") })),
                ]);
            });
            ui.add_space(8.0);
            muted(ui, &self.t("sdk.note"));
        });
    }

    pub fn downloads_screen(&mut self, ui: &mut egui::Ui) {
        let pal = palette(ui.ctx());
        ui.horizontal(|ui| {
            page_title(ui, &self.t("downloads.title"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(self.t("downloads.clear")).clicked() {
                    self.st.tasks.clear_finished();
                }
            });
        });
        ui.add_space(8.0);
        let tasks: Vec<_> = self.st.tasks.snapshot().into_iter().rev().collect();
        if tasks.is_empty() {
            empty(ui, &self.t("downloads.empty"), None);
            return;
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for k in tasks {
                card(ui, |ui| {
                    let running = k.state == TaskState::Running;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&k.title).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if running && icon_button(ui, "✕", &self.t("common.cancel")).clicked() {
                                self.st.tasks.cancel(&k.id);
                            }
                            let (key, tone) = match k.state {
                                TaskState::Running => ("task.state.running", Tone::Accent),
                                TaskState::Done => ("task.state.done", Tone::Ok),
                                TaskState::Failed => ("task.state.failed", Tone::Err),
                                TaskState::Cancelled => ("task.state.cancelled", Tone::Warn),
                            };
                            badge(ui, &self.t(key), tone);
                        });
                    });
                    let mut line = self.t(&format!("task.{}", k.kind));
                    if running && let Some(d) = &k.detail {
                        line.push_str(&format!(" · {}", self.t(&format!("task.phase.{d}"))));
                    }
                    if running && let Some(b) = k.bytes_per_sec {
                        line.push_str(&format!(" · {}/s · {}", bytes(Some(b as u64)), eta(k.eta_secs)));
                    }
                    muted(ui, &line);
                    if running {
                        progress(ui, k.pct);
                    }
                    if let Some((code, detail)) = &k.warning {
                        ui.label(RichText::new(self.tf(&format!("task.warn.{code}"), &[("list", detail)])).color(pal.warn));
                    }
                    if let Some(e) = &k.error {
                        let bare = e.message.strip_prefix("conflict: ").unwrap_or(&e.message).to_string();
                        ui.label(RichText::new(self.fail_text(&e.code, &e.message, &bare)).color(pal.err));
                    }
                });
                ui.add_space(6.0);
            }
        });
    }

    pub fn settings_screen(&mut self, ui: &mut egui::Ui) {
        page_title(ui, &self.t("settings.title"));
        ui.add_space(8.0);
        let mut s = self.settings();
        let before = s.clone();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(720.0));
            card(ui, |ui| {
                ui.label(self.t("settings.language"));
                let langs = [self.t("settings.auto"), "日本語".to_string(), "English".to_string()];
                let cur = ["auto", "ja", "en"].iter().position(|x| *x == s.language).unwrap_or(0);
                if let Some(i) = seg(ui, &langs, cur) {
                    s.language = ["auto", "ja", "en"][i].to_string();
                }
                ui.add_space(8.0);
                ui.label(self.t("settings.theme"));
                let themes = [self.t("settings.system"), self.t("settings.light"), self.t("settings.dark")];
                let cur = ["system", "light", "dark"].iter().position(|x| *x == s.theme).unwrap_or(0);
                if let Some(i) = seg(ui, &themes, cur) {
                    s.theme = ["system", "light", "dark"][i].to_string();
                }
                ui.add_space(8.0);
                for (label_key, field) in [("settings.projectDir", 0), ("settings.backupDir", 1)] {
                    ui.label(self.t(label_key));
                    ui.horizontal(|ui| {
                        let cur = if field == 0 { &mut s.default_project_dir } else { &mut s.backup_dir };
                        let text = cur.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| self.lang.t("settings.unset"));
                        if cur.is_some() {
                            ui.add(egui::Label::new(mono(&text)).truncate()); // monospace is for paths
                        } else {
                            muted(ui, &text);
                        }
                        if ui.button(self.lang.t("common.browse")).clicked()
                            && let Some(p) = pick_folder(&text)
                        {
                            *cur = Some(p.into());
                        }
                    });
                    ui.add_space(4.0);
                }
                ui.label(self.t("settings.backupKeep"));
                let mut keep = s.backup_keep_count;
                let lbl = self.t("settings.backupKeep");
                ui.add(egui::DragValue::new(&mut keep).range(1..=99)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, &lbl));
                s.backup_keep_count = keep;
                ui.add_space(4.0);
                ui.checkbox(&mut s.backup_exclude_library, self.t("settings.backupLibrary"));
            });
            ui.add_space(12.0);
            card(ui, |ui| {
                ui.label(RichText::new(self.t("settings.unitySection")).strong());
                ui.add_space(4.0);
                ui.label(self.t("settings.unityCli"));
                ui.horizontal(|ui| {
                    match &s.unity_cli_path {
                        Some(p) => {
                            let bad = !p.is_file();
                            ui.add(egui::Label::new(mono(&p.to_string_lossy())).truncate());
                            if bad {
                                badge(ui, &self.t("settings.unityCliMissing"), Tone::Warn);
                            }
                        }
                        None => muted(ui, &self.t("settings.unityCliAuto")),
                    }
                    if ui.button(self.t("common.browse")).clicked()
                        && let Some(p) = rfd::FileDialog::new().add_filter("unity", &["exe"]).pick_file()
                    {
                        s.unity_cli_path = Some(dunce::simplified(&p).to_path_buf());
                    }
                    if s.unity_cli_path.is_some() && ui.button(self.t("settings.reset")).clicked() {
                        s.unity_cli_path = None;
                    }
                });
                ui.add_space(8.0);
                ui.label(self.t("settings.editorDirs"));
                let mut remove = None;
                for (i, d) in s.extra_editor_dirs.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.add(egui::Label::new(mono(&d.to_string_lossy())).truncate());
                        if !d.is_dir() {
                            badge(ui, &self.t("settings.dirMissing"), Tone::Warn);
                        }
                        if ui.button(self.t("common.remove")).clicked() {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    s.extra_editor_dirs.remove(i);
                }
                if s.extra_editor_dirs.is_empty() {
                    muted(ui, &self.t("settings.editorDirsNone"));
                }
                if ui.button(self.t("settings.editorDirsAdd")).clicked()
                    && let Some(p) = pick_folder("")
                {
                    let p = std::path::PathBuf::from(p);
                    if !s.extra_editor_dirs.contains(&p) {
                        s.extra_editor_dirs.push(p);
                    }
                }
                ui.add_space(4.0);
                muted(ui, &self.t("settings.unityHint"));
            });
        });
        if s != before {
            let unity_changed = s.unity_cli_path != before.unity_cli_path || s.extra_editor_dirs != before.extra_editor_dirs;
            self.save_settings(s);
            if unity_changed {
                self.load_editors();
            }
        }
    }
}
