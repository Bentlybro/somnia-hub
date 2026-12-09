use super::dialogs::{Dialog, OpMode};
use super::theme::palette;
use super::widgets::*;
use super::{App, Page, ToastKind};
use crate::service::{self, ProjectView};
use eframe::egui::{self, RichText, Sense, UiBuilder};

pub const KINDS: [&str; 5] = ["avatar", "world", "wearable", "general", "unknown"];

impl App {
    pub fn try_<T>(&mut self, r: crate::error::Result<T>) -> Option<T> {
        match r {
            Ok(v) => Some(v),
            Err(e) => {
                self.fail(e);
                None
            }
        }
    }

    pub fn projects_screen(&mut self, ui: &mut egui::Ui) {
        self.handle_dropped_files(ui.ctx());
        let pal = palette(ui.ctx());
        ui.horizontal(|ui| {
            page_title(ui, &self.t("projects.title"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, &format!("＋ {}", self.t("projects.new"))).clicked() {
                    self.open_dialog(Dialog::new_project(&self.settings()));
                }
            });
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            let hint = self.t("projects.search");
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(hint.clone()).desired_width(220.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &hint));
            let labels = [self.t("projects.all"), self.t("projects.favorites")];
            if let Some(i) = seg(ui, &labels, self.only_fav as usize) {
                self.only_fav = i == 1;
            }
            if ui.button(format!("＋ {}", self.t("projects.add"))).clicked() {
                self.add_folder();
            }
            if ui.button(self.t("projects.scan")).clicked() {
                self.scan_folder_dialog();
            }
        });
        ui.add_space(8.0);

        let Some(items) = &self.projects else { return };
        if items.is_empty() {
            empty(ui, &self.t("projects.empty.title"), Some(&self.t("projects.empty.body")));
            return;
        }
        let q = self.search.trim().to_lowercase();
        let shown: Vec<ProjectView> = items
            .iter()
            .filter(|p| (!self.only_fav || p.row.favorite) && (q.is_empty() || p.row.name.to_lowercase().contains(&q) || p.row.path.to_lowercase().contains(&q) || p.row.tags.iter().any(|t| t.to_lowercase().contains(&q))))
            .cloned()
            .collect();
        if shown.is_empty() {
            empty(ui, &self.t("projects.noresult"), None);
            return;
        }

        let w = ui.available_width();
        let show_sdk = w > 900.0;
        let (c_type, c_unity, c_sdk, c_open, c_act) = (96.0, 150.0, if show_sdk { 140.0 } else { 0.0 }, 130.0, 104.0);
        let c_name = (w - c_type - c_unity - c_sdk - c_open - c_act - 16.0).max(160.0);
        // header
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (wd, key) in [(c_name, "projects.col.name"), (c_type, "projects.col.type"), (c_unity, "projects.col.unity"), (c_sdk, "projects.col.sdk"), (c_open, "projects.col.opened")] {
                if wd > 0.0 {
                    ui.allocate_ui_with_layout(egui::vec2(wd, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_min_size(egui::vec2(wd, 22.0));
                        ui.label(RichText::new(self.t(key)).color(pal.muted).size(12.0));
                    });
                }
            }
        });
        ui.separator();
        let row_h = 58.0;
        let lang = self.lang;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for p in &shown {
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h - 2.0), Sense::click());
                let (mut launch, mut fav, mut manage) = (false, false, false);
                ui.scope_builder(UiBuilder::new().max_rect(rect), |row| {
                row.set_min_size(rect.size());
                if resp.hovered() {
                    row.painter().rect_filled(rect, 6.0, pal.panel2);
                }
                let mut x = rect.left();
                let mut col = |w: f32| {
                    let r = egui::Rect::from_min_size(egui::pos2(x, rect.top() + 4.0), egui::vec2(w - 8.0, rect.height() - 8.0));
                    x += w;
                    r
                };
                // name
                let r = col(c_name);
                row.scope_builder(UiBuilder::new().max_rect(r), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.allocate_ui_with_layout(egui::vec2(r.width(), 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        if p.row.favorite {
                            ui.label(RichText::new("★").color(pal.warn));
                        }
                        ui.add(egui::Label::new(RichText::new(&p.row.name).strong()).truncate());
                    });
                    ui.add(egui::Label::new(RichText::new(&p.row.path).color(pal.muted).size(12.0)).truncate());
                });
                // type
                let r = col(c_type);
                row.scope_builder(UiBuilder::new().max_rect(r), |ui| {
                    ui.allocate_ui_with_layout(egui::vec2(r.width(), 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        if p.row.kind == "unknown" {
                            ui.label(RichText::new("–").color(pal.muted)); // an unreadable type is not worth a badge
                        } else {
                            badge(ui, &lang.t(&format!("kind.{}", p.row.kind)), Tone::Accent);
                        }
                    });
                });
                // unity
                let r = col(c_unity);
                row.scope_builder(UiBuilder::new().max_rect(r), |ui| {
                    if !p.path_exists {
                        badge(ui, &lang.t("projects.missingPath"), Tone::Err);
                    } else if p.open_state == "open" {
                        badge(ui, &lang.t("projects.openElsewhere"), Tone::Accent);
                    } else {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.allocate_ui_with_layout(egui::vec2(r.width(), 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| ui.label(mono(p.required_unity.as_deref().unwrap_or("–"))));
                        if let Some(v) = &p.required_unity
                            && !p.editor_installed
                        {
                            badge(ui, &lang.tf("projects.editorMissing", &[("v", v)]), Tone::Warn);
                        }
                    }
                });
                if show_sdk {
                    let r = col(c_sdk);
                    row.scope_builder(UiBuilder::new().max_rect(r), |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.allocate_ui_with_layout(egui::vec2(r.width(), 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            if let Some(rel) = &p.sdk_release_resolved {
                                badge(ui, &format!("SDK {rel}"), Tone::Ok);
                            } else if p.inspect.is_sdk_project {
                                badge(ui, &lang.t("projects.sdkUnknown"), Tone::Neutral);
                            } else {
                                muted(ui, "–");
                            }
                        });
                        if let Some(n) = p.inspect.direct_packages {
                            ui.label(RichText::new(lang.tf("projects.packages", &[("n", &n.to_string())])).color(pal.muted).size(12.0));
                        }
                    });
                }
                let r = col(c_open);
                row.scope_builder(UiBuilder::new().max_rect(r), |ui| {
                    ui.allocate_ui_with_layout(egui::vec2(r.width(), 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| muted(ui, &ago(p.row.last_opened_at, lang)));
                });
                // actions
                let r = col(c_act);
                row.scope_builder(UiBuilder::new().max_rect(r), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let star = if p.row.favorite { "★" } else { "☆" };
                        fav |= icon_button(ui, star, &lang.t(if p.row.favorite { "projects.unfav" } else { "projects.fav" })).clicked();
                        ui.add_enabled_ui(p.path_exists, |ui| launch |= icon_button(ui, "▶", &lang.t("projects.open")).clicked());
                        ui.add_enabled_ui(p.path_exists && p.inspect.is_unity_project, |ui| manage |= icon_button(ui, "▤", &lang.t("mp.manage")).clicked());
                        ui.menu_button("⋯", |ui| self.project_menu(ui, p)).response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "More"));
                    });
                });
                });
                if fav {
                    let r = service::set_project_favorite(&self.st, p.row.id.clone(), !p.row.favorite);
                    if self.try_(r).is_some() {
                        self.load_projects();
                    }
                }
                if manage {
                    self.manage_project(p.row.id.clone());
                } else if launch || resp.double_clicked() {
                    self.launch(p.row.id.clone());
                }
                resp.context_menu(|ui| self.project_menu(ui, p));
            }
        });
    }

    pub(super) fn project_menu(&mut self, ui: &mut egui::Ui, p: &ProjectView) {
        let id = p.row.id.clone();
        let name = p.row.name.clone();
        let t = |k: &str| self.lang.t(k);
        let mut act: Option<super::Action> = None;
        macro_rules! item {
            ($label:expr, $body:expr) => {
                if ui.button($label).clicked() {
                    act = Some(Box::new($body));
                    ui.close();
                }
            };
        }
        {
            let id = id.clone();
            item!(t("mp.manage"), move |a: &mut App| a.manage_project(id));
        }
        {
            let id = id.clone();
            item!(t("projects.open"), move |a: &mut App| a.launch(id));
        }
        {
            let id = id.clone();
            item!(t("projects.reveal"), move |a: &mut App| {
                let r = service::reveal_project(&a.st, id);
                a.try_(r);
            });
        }
        {
            let (id, fav) = (id.clone(), p.row.favorite);
            item!(t(if fav { "projects.unfav" } else { "projects.fav" }), move |a: &mut App| {
                let r = service::set_project_favorite(&a.st, id, !fav);
                if a.try_(r).is_some() {
                    a.load_projects();
                }
            });
        }
        {
            let (id, name, open) = (id.clone(), name.clone(), p.open_state == "open");
            item!(t("backups.now"), move |a: &mut App| {
                let go = move |a: &mut App| {
                    let r = service::backup_project(&a.st, id, None);
                    if a.try_(r).is_some() {
                        let m = a.tf("backups.started", &[("name", &name)]);
                        a.toast(ToastKind::Info, m);
                        a.go(Page::Downloads);
                    }
                };
                if open {
                    let (m, l) = (a.t("backups.openWarn"), a.t("backups.now"));
                    a.confirm(m, l, go);
                } else {
                    go(a);
                }
            });
        }
        if p.inspect.is_sdk_project {
            let (id, name) = (id.clone(), name.clone());
            item!(t("sdkup.menu"), move |a: &mut App| {
                let (m, l) = (a.tf("sdkup.confirm", &[("name", &name)]), a.t("sdkup.menu").replace('…', ""));
                a.confirm(m, l, move |a: &mut App| {
                    let st = a.st.clone();
                    let nm = name.clone();
                    a.run(async move { service::update_sdk(&st, id).await }, move |a, _| {
                        let m = a.tf("sdkup.started", &[("name", &nm)]);
                        a.toast(ToastKind::Info, m);
                        a.go(Page::Downloads);
                    });
                });
            });
        }
        {
            let p = p.clone();
            item!(t("diag.menu"), move |a: &mut App| {
                let d = Dialog::diag(a, p);
                a.open_dialog(d);
            });
        }
        {
            let p = p.clone();
            item!(t("projects.props"), move |a: &mut App| a.open_dialog(Dialog::props(p)));
        }
        for (mode, key) in [(OpMode::Copy, "ops.copy"), (OpMode::Move, "ops.move"), (OpMode::Rename, "ops.rename")] {
            let p = p.clone();
            item!(t(key), move |a: &mut App| a.open_dialog(Dialog::ops(mode, p, &a.settings())));
        }
        ui.separator();
        {
            let (id, name) = (id.clone(), name.clone());
            item!(t("ops.delete"), move |a: &mut App| {
                let (m, l) = (a.tf("ops.confirmDelete", &[("name", &name)]), a.t("ops.delete").replace('…', ""));
                a.confirm(m, l, move |a: &mut App| {
                    let st = a.st.clone();
                    a.run(async move { service::delete_project(&st, id, true).await }, |a, _| a.load_projects());
                });
            });
        }
        {
            let (id, name) = (id.clone(), name.clone());
            item!(t("projects.unregister"), move |a: &mut App| {
                let (m, l) = (a.tf("projects.confirmRemove", &[("name", &name)]), a.t("common.remove"));
                a.confirm(m, l, move |a: &mut App| {
                    let r = service::remove_project(&a.st, id);
                    if a.try_(r).is_some() {
                        a.load_projects();
                    }
                });
            });
        }
        if let Some(f) = act {
            f(self);
        }
    }

    pub fn launch(&mut self, id: String) {
        let st = self.st.clone();
        self.run(async move { service::launch_project(&st, id).await }, |a, _| {
            a.load_projects();
            // Unity takes a few seconds to create its lock; refresh once more (no polling).
            let st = a.st.clone();
            a.run(async move {
                tokio::time::sleep(std::time::Duration::from_secs(6)).await;
                service::list_projects(&st).await
            }, |a, v| a.projects = Some(v));
        });
    }

    fn add_folder(&mut self) {
        let Some(p) = pick_folder("") else { return };
        self.add_or_scan(p);
    }

    fn scan_folder_dialog(&mut self) {
        if let Some(p) = pick_folder("") {
            self.scan_path(p);
        }
    }

    fn add_or_scan(&mut self, p: String) {
        match service::add_project(&self.st, p.clone()) {
            Ok(_) => {
                let m = self.tf("projects.added", &[("n", "1")]);
                self.toast(ToastKind::Ok, m);
                self.load_projects();
            }
            Err(crate::error::AppError::Other(m)) if m == "not_a_unity_project" => self.scan_path(p),
            Err(e) => self.fail(e),
        }
    }

    fn scan_path(&mut self, p: String) {
        self.run(async move { service::scan_folder(p).await }, |a, found| {
            if found.is_empty() {
                let m = a.t("projects.noneFound");
                a.toast(ToastKind::Info, m);
                return;
            }
            let mut n = 0;
            for f in found {
                if service::add_project(&a.st, f.to_string_lossy().to_string()).is_ok() {
                    n += 1;
                }
            }
            let m = a.tf("projects.added", &[("n", &n.to_string())]);
            a.toast(ToastKind::Ok, m);
            a.load_projects();
        });
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<_> = ctx.input(|i| i.raw.dropped_files.clone());
        for f in dropped {
            let p = f.path().to_path_buf();
            if p.is_dir() {
                self.add_or_scan(dunce::simplified(&p).to_string_lossy().to_string());
            }
        }
    }
}
