use crate::tasks::TaskState;
use super::dialogs::Dialog;
use super::widgets::*;
use super::{App, ToastKind};
use crate::assetstore;
use crate::pkgmgr::{self, Cat, Op, ProjectPackages, Row, State, Target};
use crate::service::{self, Candidate, Latest, ProjectView, RegistryStatus};
use crate::settings::RegistryEntry;
use crate::upm::{self, Detail, PackageInfo, Scoped};
use eframe::egui::{self, RichText};
use std::collections::{BTreeSet, HashMap};

const UNITY: &str = upm::UNITY_REGISTRY;

#[derive(Default, Clone, Copy, PartialEq)]
pub enum Tab {
    #[default]
    Installed,
    Add,
    Registries,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum InstFilter {
    #[default]
    All,
    Direct,
    Indirect,
    Updatable,
    Pending,
    GitLocal,
    Unity,
    Third,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum BrowseFilter {
    #[default]
    All,
    NotInstalled,
    Installed,
    Updatable,
    Somnium,
    Editor,
    Shader,
    Avatar,
    World,
    Unity,
    Third,
    Uncat,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum AddMode {
    #[default]
    Registry,
    Source,
    AssetStore,
}

#[derive(Default)]
pub struct PackagesState {
    pub projects: Vec<(String, String)>,
    pub pid: String,
    pub tab: Tab,
    pub pk: Option<ProjectPackages>,
    latest: HashMap<String, Option<Latest>>,
    latest_pid: String,
    scrolled_to: String,
    checking: bool,
    pins: Vec<String>,
    issues: Option<(String, Vec<crate::diagnostics::Finding>)>,
    q: String,
    f: InstFilter,
    show_builtin: bool,
    show_pre: bool,
    sel: BTreeSet<String>,
    selected: Option<String>,
    detail: Option<(String, Detail)>,
    changelog: Option<(String, Option<String>)>,
    // add
    assets: Vec<service::AssetState>,
    /// What the account said it has bought, once asked (kept for this run of the app).
    owned: HashMap<&'static str, bool>,
    owned_busy: bool,
    mode: AddMode,
    reg: String,
    text: String,
    results: Option<Vec<PackageInfo>>,
    searchable: Option<bool>,
    bf: BrowseFilter,
    info: Option<Detail>,
    ver: String,
    src: String,
    src_name: String,
    need_name: bool,
    cand: Option<Candidate>,
    cand_busy: bool,
    pending_source: Option<std::sync::Arc<std::sync::Mutex<Option<crate::error::Result<Candidate>>>>>,
    // registries
    r_name: String,
    r_url: String,
    r_scopes: String,
    r_edit: Option<String>,
    reg_status: HashMap<String, RegistryStatus>,
    auth: Vec<crate::upmauth::AuthEntry>,
    auth_loaded: bool,
    a_url: String,
    a_basic: bool,
    a_token: String,
    a_user: String,
    a_pass: String,
}

fn safe_link(u: &str) -> Option<String> {
    let u = u.trim().trim_start_matches("git+");
    let u = u.strip_suffix(".git").unwrap_or(u);
    u.starts_with("https://").then(|| u.to_string())
}

impl App {
    pub fn load_package_projects(&mut self) {
        let st = self.st.clone();
        self.run(async move { service::list_projects(&st).await }, |a, v| {
            a.pk.projects = v.iter().filter(|p| p.inspect.is_unity_project && p.path_exists).map(|p| (p.row.id.clone(), p.row.name.clone())).collect();
            if !a.pk.projects.iter().any(|(id, _)| *id == a.pk.pid) {
                a.pk.pid = a.pk.projects.first().map(|p| p.0.clone()).unwrap_or_default();
            }
            a.projects = Some(v);
            a.load_manifest();
            // developer aid for screenshots (see ui/shot.rs)
            if let Ok(t) = std::env::var("SOMNIA_PK_TAB") {
                a.pk.tab = match t.as_str() {
                    "add" => Tab::Add,
                    "registries" => Tab::Registries,
                    _ => Tab::Installed,
                };
                if t == "assets" {
                    (a.pk.tab, a.pk.mode) = (Tab::Add, AddMode::AssetStore);
                }
            }
            if let Ok(n) = std::env::var("SOMNIA_PK_SELECT") && a.pk.selected.is_none() {
                a.pk.selected = Some(n.clone());
                let (st, id) = (a.st.clone(), a.pk.pid.clone());
                a.run(async move { service::pk_detail(&st, id, n.clone()).await.map(|d| (n, d)) }, |a, (n, d)| a.pk.detail = Some((n, d)));
            }
        });
    }

    /// Re-read manifest.json + packages-lock.json of the selected project (UI state such as filters,
    /// selection and scroll position is kept).
    pub fn load_manifest(&mut self) {
        if self.pk.pid.is_empty() {
            self.pk.pk = None;
            return;
        }
        match service::pk_load(&self.st, self.pk.pid.clone()) {
            Ok(m) => {
                self.pk.pins = service::pk_pins(&self.st, &self.pk.pid);
                self.pk.assets = service::asset_states(&self.st, &self.pk.pid).unwrap_or_default();
                let unchecked = self.pk.latest_pid == self.pk.pid && m.rows.iter().any(|r| r.direct && r.source == "registry" && !self.pk.latest.contains_key(&r.name));
                self.pk.pk = Some(m);
                if unchecked {
                    self.pk_check_updates();
                }
                if self.pk.latest_pid != self.pk.pid {
                    self.pk.latest_pid = self.pk.pid.clone();
                    self.pk.latest.clear();
                    self.pk.sel.clear();
                    self.pk.selected = None;
                    self.pk.detail = None;
                    self.pk_check_updates();
                    let (st, id) = (self.st.clone(), self.pk.pid.clone());
                    self.run(async move { service::diagnose_project(&st, id.clone()).await.map(|f| (id, f)) }, |a, r| {
                        if a.pk.pid == r.0 {
                            a.pk.issues = Some(r);
                        }
                    });
                }
            }
            Err(e) => {
                self.pk.pk = None;
                self.fail(e);
            }
        }
    }

    fn pk_check_updates(&mut self) {
        if self.pk.checking || self.pk.pid.is_empty() {
            return;
        }
        self.pk.checking = true;
        let (st, id) = (self.st.clone(), self.pk.pid.clone());
        let id2 = id.clone();
        self.run(async move { service::pk_latest(&st, id).await }, move |a, m| {
            a.pk.checking = false;
            if a.pk.pid == id2 {
                a.pk.latest = m;
            }
        });
    }

    /// "Manage project": open the per-project screen for `id`.
    pub fn manage_project(&mut self, id: String) {
        if self.pk.pid != id {
            self.pk.pid = id;
            self.pk.latest_pid.clear();
            self.pk.results = None;
            self.pk.info = None;
            self.pk.issues = None;
        }
        self.pk.tab = Tab::Installed;
        self.go(super::Page::Packages);
    }

    fn pk_project(&self) -> Option<&ProjectView> {
        self.projects.as_ref()?.iter().find(|p| p.row.id == self.pk.pid)
    }

    /// Build the change plan, then show the confirmation dialog. Nothing is written before the user confirms.
    fn pk_review(&mut self, ops: Vec<(Op, Option<Target>)>) {
        if ops.is_empty() {
            return;
        }
        let (st, id) = (self.st.clone(), self.pk.pid.clone());
        let can_resolve = self.pk_project().is_some_and(|p| p.editor_installed);
        self.run(async move { service::pk_plan(&st, id.clone(), ops).await.map(|(pk, plan)| (id, pk, plan)) }, move |a, (id, pk, plan)| {
            a.open_dialog(Dialog::PkPlan { id, hash: pk.manifest_hash.clone(), plan, prereqs: true, ack: false, resolve: can_resolve, can_resolve });
        });
    }

    /// The same confirmation for a project that is not on screen (tests, screenshots).
    pub fn pk_review_in(&mut self, project: String, ops: Vec<(Op, Option<Target>)>) {
        self.pk.pid = project;
        self.pk_review(ops);
    }

    pub fn pk_apply_now(&mut self, id: String, ops: Vec<Op>, hash: String, resolve: bool) {
        let st = self.st.clone();
        let st2 = st.clone();
        self.run(async move { service::pk_apply(&st, id, ops, hash, resolve).await }, move |a, _task| {
            let _ = &st2;
            let m = a.t("pkg.applying");
            a.toast(ToastKind::Info, m);
            a.load_manifest();
        });
    }

    fn pk_edit<Fut>(&mut self, fut: Fut)
    where
        Fut: std::future::Future<Output = crate::error::Result<()>> + Send + 'static,
    {
        self.run(fut, |a, _| {
            a.load_manifest();
            let m = a.t("pkg.changed");
            a.toast(ToastKind::Info, m);
        });
    }

    pub fn packages_screen(&mut self, ui: &mut egui::Ui) {
        self.pk_poll_source();
        ui.horizontal_wrapped(|ui| {
            page_title(ui, &self.t("pkg.title"));
            ui.add_space(8.0);
            muted(ui, &self.t("pkg.project"));
            let cur = self.pk.projects.iter().find(|p| p.0 == self.pk.pid).map(|p| p.1.clone()).unwrap_or_default();
            let mut chosen = None;
            egui::ComboBox::from_id_salt("pk_proj").selected_text(cur).show_ui(ui, |ui| {
                for (id, name) in &self.pk.projects {
                    if ui.selectable_label(*id == self.pk.pid, name).clicked() {
                        chosen = Some(id.clone());
                    }
                }
            });
            if let Some(id) = chosen {
                self.pk.pid = id;
                self.pk.results = None;
                self.pk.info = None;
                self.load_manifest();
            }
            if ui.add_enabled(!self.pk.pid.is_empty(), egui::Button::new(self.t("pkg.refresh"))).clicked() {
                self.load_package_projects();
                self.pk_check_updates();
            }
            if ui.add_enabled(!self.pk.pid.is_empty(), egui::Button::new(self.t("pkg.history"))).clicked() {
                let d = Dialog::history(self);
                self.open_dialog(d);
            }
            let labels = [self.t("pkg.tab.installed"), self.t("pkg.tab.add"), self.t("pkg.tab.registries")];
            let cur = match self.pk.tab {
                Tab::Installed => 0,
                Tab::Add => 1,
                Tab::Registries => 2,
            };
            if let Some(i) = seg(ui, &labels, cur) {
                self.pk.tab = [Tab::Installed, Tab::Add, Tab::Registries][i];
            }
        });
        ui.add_space(8.0);
        if self.pk.projects.is_empty() {
            // this page's list fills in only after a reload, so ask the app's list whether there is anything at all
            match &self.projects {
                Some(all) if !all.iter().any(|p| p.inspect.is_unity_project && p.path_exists) => empty(ui, &self.t("pkg.noProjects"), None),
                _ => {
                    ui.spinner();
                }
            }
            return;
        }
        let Some(pk) = self.pk.pk.clone() else { return };
        self.pk_header(ui, &pk);
        self.pk_banners(ui, &pk);
        match self.pk.tab {
            Tab::Installed => self.pk_installed(ui, &pk),
            Tab::Add => egui::ScrollArea::vertical().id_salt("pk_add").auto_shrink([false, false]).show(ui, |ui| self.pk_add(ui, &pk)).inner,
            Tab::Registries => egui::ScrollArea::vertical().id_salt("pk_regs").auto_shrink([false, false]).show(ui, |ui| self.pk_registries(ui, &pk)).inner,
        }
    }

    /// Project summary card: where it is, which Unity/SDK, package/registry/issue counts and the main actions.
    fn pk_header(&mut self, ui: &mut egui::Ui, pk: &ProjectPackages) {
        let Some(p) = self.pk_project().cloned() else { return };
        let pal = super::theme::palette(ui.ctx());
        let updates = self.pk_updates(pk).len();
        let pending = pk.rows.iter().filter(|r| r.state == State::Pending).count();
        let direct = pk.rows.iter().filter(|r| r.direct && !r.name.starts_with("com.unity.modules.")).count();
        let sdk_state = self.sdk.as_ref().map(|s| s.update.clone());
        if self.sdk.is_none() && p.inspect.is_sdk_project {
            self.load_sdk();
        }
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&p.row.name).strong().size(16.0));
                if p.row.kind != "unknown" {
                    badge(ui, &self.t(&format!("kind.{}", p.row.kind)), Tone::Neutral);
                }
            });
            ui.horizontal_wrapped(|ui| {
                {
                    if primary_button_enabled(ui, p.open_state != "open", &self.t("mp.open")).clicked() {
                        self.launch(p.row.id.clone());
                    }
                    if ui.button(self.t("mp.reveal")).clicked() {
                        let r = service::reveal_project(&self.st, p.row.id.clone());
                        self.try_(r);
                    }
                    if ui.button(self.t("mp.backup")).clicked() {
                        let r = service::backup_project(&self.st, p.row.id.clone(), None);
                        if self.try_(r).is_some() {
                            let m = self.tf("backups.started", &[("name", &p.row.name)]);
                            self.toast(ToastKind::Info, m);
                        }
                    }
                    if ui.button(self.t("mp.refresh")).clicked() {
                        self.pk.latest_pid.clear();
                        self.pk.issues = None;
                        self.load_package_projects();
                    }
                    ui.menu_button("⋯", |ui| self.project_menu(ui, &p)).response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "More"));
                }
            });
            ui.label(mono(&p.row.path));
            ui.add_space(4.0);
            let state = match p.open_state {
                "open" => ("mp.stateOpen", Tone::Warn),
                "stale_lock" => ("mp.stateStale", Tone::Neutral),
                _ => ("mp.stateClosed", Tone::Ok),
            };
            let open_default = ui.available_height() >= 640.0; // small windows: keep the package table on screen
            egui::CollapsingHeader::new(RichText::new(self.t("mp.details")).color(pal.muted).size(12.0)).id_salt("pk_head_details").default_open(open_default).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    if ui.available_size_before_wrap().x < 160.0 {
                        ui.end_row();
                    }
                    ui.vertical(|ui| {
                        ui.set_min_width(150.0);
                        muted(ui, &self.t("mp.unity"));
                        ui.label(mono(p.required_unity.as_deref().unwrap_or("–")));
                        badge(ui, &self.t(if p.editor_installed { "mp.unityInstalled" } else { "mp.unityMissing" }), if p.editor_installed { Tone::Ok } else { Tone::Warn });
                    });
                    if ui.available_size_before_wrap().x < 160.0 {
                        ui.end_row();
                    }
                    ui.vertical(|ui| {
                        ui.set_min_width(150.0);
                        muted(ui, &self.t("mp.sdk"));
                        match (&p.sdk_release_resolved, p.inspect.is_sdk_project) {
                            (Some(r), _) => ui.label(mono(r)),
                            (None, true) => ui.label(self.t("projects.sdkUnknown")),
                            _ => ui.label(RichText::new(self.t("mp.sdkNone")).color(pal.muted)),
                        };
                        if p.inspect.is_sdk_project {
                            match sdk_state {
                                Some(crate::sdk::UpdateState::Changed) => badge(ui, &self.t("sdk.update.Changed"), Tone::Warn),
                                Some(crate::sdk::UpdateState::UpToDate) => badge(ui, &self.t("sdk.update.UpToDate"), Tone::Ok),
                                _ => badge(ui, &self.t("sdk.update.Unknown"), Tone::Neutral),
                            };
                        }
                    });
                    if ui.available_size_before_wrap().x < 160.0 {
                        ui.end_row();
                    }
                    ui.vertical(|ui| {
                        ui.set_min_width(150.0);
                        muted(ui, &self.t("mp.packages"));
                        ui.label(self.tf("mp.pkgSummary", &[("n", &direct.to_string()), ("u", &updates.to_string()), ("p", &pending.to_string())]));
                        muted(ui, &self.t("mp.registries"));
                        ui.label(self.tf("mp.regSummary", &[("n", &pk.scoped.len().to_string())]));
                    });
                    if ui.available_size_before_wrap().x < 160.0 {
                        ui.end_row();
                    }
                    ui.vertical(|ui| {
                        ui.set_min_width(150.0);
                        muted(ui, &self.t("mp.issues"));
                        match &self.pk.issues {
                            None => {
                                ui.label("…");
                            }
                            Some((_, f)) => {
                                let n = f.iter().filter(|x| x.severity != "info").count();
                                if n == 0 {
                                    ui.label(RichText::new(self.t("mp.issuesNone")).color(pal.ok));
                                } else if ui.link(RichText::new(self.tf("mp.issuesN", &[("n", &n.to_string())])).color(pal.warn)).clicked() {
                                    let d = Dialog::diag(self, p.clone());
                                    self.open_dialog(d);
                                }
                            }
                        }
                        muted(ui, &self.t("mp.editorState"));
                        badge(ui, &self.t(state.0), state.1);
                    });
                });
            });
        });
        ui.add_space(6.0);
    }

    /// Package actions are off while Unity has the project open, or while a package task for it is still running
    /// (otherwise a double click on Apply lands on the next row button underneath and opens a second plan).
    fn pk_locked(&self) -> bool {
        let Some(p) = self.pk_project() else { return false };
        p.open_state == "open"
            || self.st.tasks.snapshot().iter().any(|t| t.state == TaskState::Running && t.kind.starts_with("pkg_") && t.title == p.row.name)
    }

    fn pk_banners(&mut self, ui: &mut egui::Ui, pk: &ProjectPackages) {
        let pal = super::theme::palette(ui.ctx());
        let (open, need_editor) = match self.pk_project() {
            Some(p) => (p.open_state == "open", (!p.editor_installed).then(|| p.required_unity.clone().unwrap_or_default())),
            None => (false, None),
        };
        if open {
            ui.label(RichText::new(self.t("pkg.openBanner")).color(pal.warn));
        }
        if let Some(v) = need_editor {
            ui.label(RichText::new(self.tf("pkg.noEditorBanner", &[("v", &v)])).color(pal.muted));
        }
        let pending = pk.rows.iter().filter(|r| r.state == State::Pending).count();
        if pending > 0 {
            ui.horizontal_wrapped(|ui| {
                badge(ui, &self.tf("pkg.pendingBanner", &[("n", &pending.to_string())]), super::widgets::Tone::Warn);
                let can = !open && self.pk_project().is_some_and(|p| p.editor_installed);
                if ui.add_enabled(can, egui::Button::new(self.t("pkg.resolveNow"))).on_hover_text(self.t("pkg.resolveHelp")).clicked() {
                    let (st, id) = (self.st.clone(), self.pk.pid.clone());
                    self.run(async move { service::pk_resolve(&st, id).await }, |a, _| {
                        let m = a.t("pkg.resolveStarted");
                        a.toast(ToastKind::Info, m);
                    });
                }
            });
        }
        ui.add_space(4.0);
    }

    // ---------------------------------------------------------------- installed

    fn pk_updates(&self, pk: &ProjectPackages) -> Vec<(String, String, String)> {
        pk.rows
            .iter()
            .filter(|r| r.direct && r.source == "registry" && !self.pk.pins.contains(&r.name))
            .filter_map(|r| {
                let cur = r.requested.as_deref()?;
                let l = self.pk.latest.get(&r.name)?.as_ref()?;
                pkgmgr::newer(cur, &l.versions, self.pk.show_pre).map(|to| (r.name.clone(), cur.to_string(), to))
            })
            .collect()
    }

    fn pk_installed(&mut self, ui: &mut egui::Ui, pk: &ProjectPackages) {
        let pal = super::theme::palette(ui.ctx());
        let locked = self.pk_locked();
        let updates = self.pk_updates(pk);
        let upd_names: BTreeSet<&str> = updates.iter().map(|u| u.0.as_str()).collect();
        // toolbar
        ui.horizontal_wrapped(|ui| {
            let hint = self.t("pkg.search");
            ui.add(egui::TextEdit::singleline(&mut self.pk.q).hint_text(hint.clone()).desired_width(220.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &hint));
            let fl = [
                (InstFilter::All, "pkg.f.all"),
                (InstFilter::Direct, "pkg.f.direct"),
                (InstFilter::Indirect, "pkg.f.indirect"),
                (InstFilter::Updatable, "pkg.f.updatable"),
                (InstFilter::Pending, "pkg.f.pending"),
                (InstFilter::GitLocal, "pkg.f.gitlocal"),
                (InstFilter::Unity, "pkg.f.unity"),
                (InstFilter::Third, "pkg.f.third"),
            ];
            let labels: Vec<String> = fl.iter().map(|f| self.t(f.1)).collect();
            let cur = fl.iter().position(|f| f.0 == self.pk.f).unwrap_or(0);
            if let Some(i) = seg(ui, &labels, cur) {
                self.pk.f = fl[i].0;
            }
        });
        ui.horizontal_wrapped(|ui| {
            let (a, b, c) = (self.t("pkg.showBuiltin"), self.t("pkg.showPre"), self.t("pkg.checkUpdates"));
            ui.checkbox(&mut self.pk.show_builtin, a);
            ui.checkbox(&mut self.pk.show_pre, b);
            if self.pk.checking {
                muted(ui, &self.t("pkg.checking"));
            } else if ui.button(c).clicked() {
                self.pk_check_updates();
            }
            let failed = self.pk.latest.values().filter(|v| v.is_none()).count();
            if failed > 0 && !self.pk.checking {
                ui.label(RichText::new(self.tf("pkg.updatesFailed", &[("n", &failed.to_string())])).color(pal.muted).size(12.0));
            }
            if ui.available_size_before_wrap().x < 340.0 {
                ui.end_row();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let sel: Vec<(String, String, String)> = updates.iter().filter(|u| self.pk.sel.contains(&u.0)).cloned().collect();
                let all_label = self.tf("pkg.updateAll", &[("n", &updates.len().to_string())]);
                if primary_button_enabled(ui, !updates.is_empty() && !locked, &all_label).clicked() {
                    self.pk_review_updates(&updates);
                }
                let sel_label = self.tf("pkg.updateSel", &[("n", &sel.len().to_string())]);
                if ui.add_enabled(!sel.is_empty() && !locked, egui::Button::new(sel_label)).clicked() {
                    self.pk_review_updates(&sel);
                }
            });
        });
        ui.add_space(6.0);

        let q = self.pk.q.trim().to_ascii_lowercase();
        let rows: Vec<&Row> = pk
            .rows
            .iter()
            .filter(|r| self.pk.show_builtin || !r.name.starts_with("com.unity.modules."))
            .filter(|r| q.is_empty() || r.name.contains(&q))
            .filter(|r| match self.pk.f {
                InstFilter::All => r.direct,
                InstFilter::Direct => r.direct,
                InstFilter::Indirect => !r.direct,
                InstFilter::Updatable => upd_names.contains(r.name.as_str()),
                InstFilter::Pending => r.state == State::Pending,
                InstFilter::GitLocal => matches!(r.source.as_str(), "git" | "local" | "local-tarball" | "embedded"),
                InstFilter::Unity => pkgmgr::is_unity_official(&r.name),
                InstFilter::Third => !pkgmgr::is_unity_official(&r.name),
            })
            .collect();
        if rows.is_empty() {
            empty(ui, &self.t("pkg.empty"), None);
            return;
        }
        let total = ui.available_width();
        let detail_w = if self.pk.selected.is_some() { 340.0 } else { 0.0 };
        let mut act = RowAct::default();
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(total - detail_w - if detail_w > 0.0 { 12.0 } else { 0.0 }, ui.available_height()), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                egui::ScrollArea::both().id_salt("pk_table").auto_shrink([false, false]).show(ui, |ui| {
                    let compact = self.pk.selected.is_some();
                    let (skey, extra) = super::widgets::stretch_begin(ui, "deps");
                    let grid = egui::Grid::new("deps").num_columns(if compact { 7 } else { 8 }).spacing([16.0, 8.0]).striped(true).show(ui, |ui| {
                        ui.label("");
                        for k in ["pkg.col.name", "pkg.col.installed", "pkg.col.latest", "pkg.col.source", "pkg.col.state", "pkg.col.actions"] {
                            if compact && k == "pkg.col.source" {
                                continue;
                            }
                            ui.label(RichText::new(self.t(k)).color(pal.muted).size(12.0));
                        }
                        ui.allocate_exact_size(egui::vec2(extra, 0.0), egui::Sense::hover());
                        ui.end_row();
                        for r in &rows {
                            self.pk_row(ui, r, &upd_names, &updates, RowView { locked, compact }, &mut act);
                            ui.end_row();
                        }
                    });
                    super::widgets::stretch_finish(ui, skey, grid.response.rect.width(), extra);
                });
            });
            if let Some(name) = self.pk.selected.clone() {
                ui.separator();
                ui.allocate_ui_with_layout(egui::vec2(detail_w, ui.available_height()), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    egui::ScrollArea::vertical().id_salt("pk_detail").auto_shrink([false, false]).show(ui, |ui| self.pk_detail_panel(ui, pk, &name, locked, &mut act));
                });
            }
        });
        self.pk_run_act(act, pk);
    }

    fn pk_review_updates(&mut self, ups: &[(String, String, String)]) {
        let ops = ups.iter().map(|(n, _, to)| (Op::Set { name: n.clone(), version: to.clone() }, None)).collect();
        self.pk_review(ops);
    }

    fn pk_row(&mut self, ui: &mut egui::Ui, r: &Row, upd: &BTreeSet<&str>, updates: &[(String, String, String)], view: RowView, act: &mut RowAct) {
        let RowView { locked, compact } = view;
        let pal = super::theme::palette(ui.ctx());
        let has_upd = upd.contains(r.name.as_str());
        if has_upd {
            let mut on = self.pk.sel.contains(&r.name);
            if ui.checkbox(&mut on, "").on_hover_text(self.t("pkg.updateSel").replace(" ({n})", "")).changed() {
                if on {
                    self.pk.sel.insert(r.name.clone());
                } else {
                    self.pk.sel.remove(&r.name);
                }
            }
        } else {
            ui.label("");
        }
        let selected = self.pk.selected.as_deref() == Some(r.name.as_str());
        if ui.add(egui::Button::selectable(selected, mono(&r.name)).frame(false)).clicked() {
            act.select = Some(r.name.clone());
        }
        // installed
        ui.horizontal(|ui| {
            {
                // Git/file specs can be 80+ characters and would push the status and action columns out of view.
                let full = r.shown_version();
                let short: String = match full.rsplit_once('#') {
                    Some((_, rev)) if full.contains("://") => format!("#{rev}"),
                    _ if full.chars().count() > 14 => full.chars().take(13).collect::<String>() + "…",
                    _ => full.to_string(),
                };
                let resp = ui.add(egui::Label::new(mono(&short)).wrap_mode(egui::TextWrapMode::Truncate));
                if short != full {
                    resp.on_hover_text(full);
                }
            }
            if r.state == State::Pending
                && let Some(req) = &r.requested
                && Some(req.as_str()) != r.resolved.as_deref()
                && r.resolved.is_some()
            {
                muted(ui, &format!("→ {req}"));
            }
        });
        // latest
        let latest_txt = match (r.source.as_str(), self.pk.latest.get(&r.name)) {
            ("registry", Some(Some(l))) => {
                let pre = self.pk.show_pre || r.requested.as_deref().is_some_and(pkgmgr::is_prerelease);
                RichText::new(if pre { l.latest_any.clone() } else { l.latest_stable.clone() }.unwrap_or_else(|| "—".into())).monospace().color(if has_upd { pal.accent } else { pal.text })
            }
            ("registry", Some(None)) => RichText::new(self.t("pkg.unknownLatest")).color(pal.muted).size(12.0),
            ("registry", None) if r.direct => RichText::new("…").color(pal.muted),
            _ => RichText::new("—").color(pal.muted),
        };
        ui.label(latest_txt);
        // source (hidden while the detail panel is open: it is repeated there)
        if !compact {
            // one treatment for every source (a pill each), so rows keep one height
            let tone = if r.source == "registry" { Tone::Neutral } else { Tone::Accent };
            badge(ui, &self.t(&format!("pkg.src.{}", r.source)), tone);
        }
        // status
        ui.horizontal(|ui| {
            if r.state == State::Pending {
                badge(ui, &self.t("pkg.st.pending"), Tone::Warn).on_hover_text(self.t("pkg.st.pendingTip"));
            } else if !r.direct {
                muted(ui, &self.t("pkg.st.indirect"));
            } else if r.source == "builtin" {
                ui.label(RichText::new(format!("✓ {}", self.t("pkg.st.builtin"))).color(pal.ok).size(12.0));
            } else {
                ui.label(RichText::new(format!("✓ {}", self.t("pkg.st.resolved"))).color(pal.ok).size(12.0));
            }
            if self.pk.pins.contains(&r.name) {
                badge(ui, &self.t("pkg.pinned"), Tone::Neutral);
            }
        });
        // actions
        ui.horizontal(|ui| {
            if !r.direct || locked {
                return;
            }
            if let Some((_, _, to)) = updates.iter().find(|u| u.0 == r.name)
                && ui.add(egui::Button::new(self.tf("pkg.updateTo", &[("v", to)])).min_size(egui::vec2(120.0, 0.0))).clicked()
            {
                act.set = Some((r.name.clone(), to.clone()));
            }
            // everything but the one obvious action sits in one row menu: version picker and remove
            let can_pick = r.source == "registry" && self.pk.latest.get(&r.name).is_some_and(Option::is_some);
            let can_remove = !r.name.starts_with("com.unity.modules.") && r.requested.is_some();
            if can_pick || can_remove {
                let pal = super::theme::palette(ui.ctx());
                let cur = r.requested.clone().unwrap_or_default();
                let mut pick = None;
                let more = self.t("pkg.rowMore");
                ui.menu_button("⋯", |ui| {
                    if can_pick && let Some(Some(l)) = self.pk.latest.get(&r.name) {
                        ui.menu_button(self.t("pkg.version"), |ui| {
                            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                                for v in l.versions.iter().filter(|v| self.pk.show_pre || !pkgmgr::is_prerelease(v) || **v == cur) {
                                    if ui.selectable_label(*v == cur, v).clicked() && *v != cur {
                                        pick = Some(v.clone());
                                        ui.close();
                                    }
                                }
                            });
                        });
                    }
                    if can_remove && ui.button(RichText::new(self.t("pkg.remove")).color(pal.err)).clicked() {
                        act.remove = Some(r.name.clone());
                        ui.close();
                    }
                })
                .response
                .on_hover_text(&more)
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &more));
                if let Some(v) = pick {
                    act.set = Some((r.name.clone(), v));
                }
            }
        });
    }

    fn pk_run_act(&mut self, act: RowAct, _pk: &ProjectPackages) {
        if let Some(n) = act.select {
            if self.pk.selected.as_deref() == Some(n.as_str()) {
                self.pk.selected = None;
            } else {
                self.pk.selected = Some(n.clone());
                self.pk.detail = None;
                self.pk.changelog = None;
                let (st, id, n2) = (self.st.clone(), self.pk.pid.clone(), n.clone());
                self.run(async move { service::pk_detail(&st, id, n2.clone()).await.map(|d| (n2, d)) }, |a, (n, d)| {
                    if a.pk.selected.as_deref() == Some(n.as_str()) {
                        a.pk.detail = Some((n, d));
                    }
                });
            }
        }
        if let Some((n, v)) = act.set {
            self.pk_review(vec![(Op::Set { name: n, version: v }, None)]);
        }
        if let Some(n) = act.remove {
            self.pk_review(vec![(Op::Remove { name: n }, None)]);
        }
        if let Some((n, pinned)) = act.pin {
            match service::pk_set_pin(&self.st, &self.pk.pid, &n, pinned) {
                Ok(()) => self.pk.pins = service::pk_pins(&self.st, &self.pk.pid),
                Err(e) => self.fail(e),
            }
        }
        if let Some(n) = act.reinstall {
            let (st, id) = (self.st.clone(), self.pk.pid.clone());
            self.run(async move { service::pk_reinstall(&st, id, n).await }, |a, _| {
                let m = a.t("pkg.applying");
                a.toast(ToastKind::Info, m);
            });
        }
        if let Some(repo) = act.changelog {
            let name = self.pk.selected.clone().unwrap_or_default();
            self.run(async move { service::pk_changelog(repo).await }, move |a, c| a.pk.changelog = Some((name, c)));
        }
    }

    fn pk_detail_panel(&mut self, ui: &mut egui::Ui, pk: &ProjectPackages, name: &str, locked: bool, act: &mut RowAct) {
        let Some(r) = pk.rows.iter().find(|r| r.name == name) else {
            self.pk.selected = None;
            return;
        };
        let pal = super::theme::palette(ui.ctx());
        let det = self.pk.detail.as_ref().filter(|d| d.0 == name).map(|d| d.1.clone());
        let na = self.t("pkg.na");
        ui.horizontal(|ui| {
            ui.label(RichText::new(det.as_ref().and_then(|d| d.info.as_ref()).and_then(|i| i.display_name.clone()).unwrap_or_else(|| r.name.clone())).strong().size(15.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, "✕", &self.lang.t("common.close")).clicked() {
                    act.select = Some(name.to_string());
                }
            });
        });
        ui.label(mono(&r.name));
        if let Some(d) = det.as_ref().and_then(|d| d.info.as_ref()).and_then(|i| i.description.clone()) {
            ui.add_space(4.0);
            ui.label(d);
        }
        ui.add_space(6.0);
        let cur_meta = det.as_ref().and_then(|d| d.versions.iter().find(|v| Some(v.version.as_str()) == r.requested.as_deref().or(r.resolved.as_deref())));
        let rows = vec![
            (self.t("pkg.col.installed"), RichText::new(if r.shown_version().is_empty() { na.clone() } else { r.shown_version().to_string() }).monospace()),
            (self.t("pkg.col.source"), RichText::new(self.t(&format!("pkg.src.{}", r.source)))),
            (self.t("pkg.d.unity"), RichText::new(cur_meta.and_then(|m| m.unity.clone()).unwrap_or_else(|| na.clone()))),
            (self.t("pkg.d.author"), RichText::new(det.as_ref().and_then(|d| d.author.clone()).unwrap_or_else(|| na.clone()))),
            (self.t("pkg.d.license"), RichText::new(det.as_ref().and_then(|d| d.license.clone()).unwrap_or_else(|| na.clone()))),
        ];
        kv(ui, &rows);
        let repo = det.as_ref().and_then(|d| d.repository.clone()).and_then(|u| safe_link(&u));
        let home = det.as_ref().and_then(|d| d.homepage.clone()).and_then(|u| safe_link(&u));
        ui.horizontal_wrapped(|ui| {
            muted(ui, &self.t("pkg.d.repo"));
            match &repo {
                Some(u) => {
                    ui.hyperlink_to(u.trim_start_matches("https://"), u);
                }
                None => muted(ui, &na),
            }
        });
        ui.horizontal_wrapped(|ui| {
            muted(ui, &self.t("pkg.d.home"));
            match &home {
                Some(u) => {
                    ui.hyperlink_to(u.trim_start_matches("https://"), u);
                }
                None => muted(ui, &na),
            }
        });
        ui.add_space(6.0);
        ui.label(RichText::new(self.t("pkg.d.changelog")).color(pal.muted).size(12.0));
        match (&self.pk.changelog, &repo) {
            (Some((n, Some(t))), _) if n == name => {
                egui::ScrollArea::vertical().id_salt("pk_cl").max_height(160.0).show(ui, |ui| ui.label(RichText::new(t).monospace().size(11.0)));
            }
            (Some((n, None)), _) if n == name => muted(ui, &self.t("pkg.d.noChangelog")),
            (_, Some(u)) => {
                if ui.button(self.t("pkg.d.changelogBtn")).clicked() {
                    act.changelog = Some(u.clone());
                }
            }
            _ => muted(ui, &na),
        }
        ui.add_space(6.0);
        ui.label(RichText::new(self.t("pkg.d.depends")).color(pal.muted).size(12.0));
        if r.deps.is_empty() {
            muted(ui, &self.t("pkg.d.noneLock"));
        }
        for (n, v) in &r.deps {
            ui.label(mono(&format!("{n}  {v}")));
        }
        ui.add_space(4.0);
        ui.label(RichText::new(self.t("pkg.d.requiredBy")).color(pal.muted).size(12.0));
        if r.required_by.is_empty() {
            muted(ui, &self.t("pkg.d.noneLock"));
        }
        for n in &r.required_by {
            ui.label(mono(n));
        }
        if r.direct && r.requested.is_some() {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                let pinned = self.pk.pins.contains(&r.name);
                if ui.button(self.t(if pinned { "pkg.unpin" } else { "pkg.pin" })).clicked() {
                    act.pin = Some((r.name.clone(), !pinned));
                }
                let can = !locked && r.state == State::Resolved && self.pk_project().is_some_and(|p| p.editor_installed);
                if ui.add_enabled(can, egui::Button::new(self.t("pkg.reinstall"))).on_hover_text(self.t("pkg.resolveHelp")).clicked() {
                    act.reinstall = Some(r.name.clone());
                }
            });
        }
    }

    // ---------------------------------------------------------------- add

    fn pk_add(&mut self, ui: &mut egui::Ui, pk: &ProjectPackages) {
        ui.set_max_width(ui.available_width().min(820.0));
        const MODES: [AddMode; 3] = [AddMode::Registry, AddMode::Source, AddMode::AssetStore];
        let labels = [self.t("pkg.add.fromRegistry"), self.t("pkg.add.fromSource"), self.t("pkg.add.fromStore")];
        let cur = MODES.iter().position(|m| *m == self.pk.mode).unwrap_or(0);
        if let Some(i) = seg(ui, &labels, cur) {
            self.pk.mode = MODES[i];
        }
        ui.add_space(8.0);
        match self.pk.mode {
            AddMode::Registry => self.pk_add_registry(ui, pk),
            AddMode::Source => self.pk_add_source(ui, pk),
            AddMode::AssetStore => self.pk_add_assets(ui),
        }
    }

    fn pk_add_assets(&mut self, ui: &mut egui::Ui) {
        let Some(p) = self.pk_project() else { return };
        let (editor, version) = (p.editor_installed, p.required_unity.clone().unwrap_or_default());
        let locked = self.pk_locked();
        let pal = super::theme::palette(ui.ctx());
        muted(ui, &self.t("asset.intro"));
        if !editor {
            ui.label(RichText::new(self.tf("asset.needEditor", &[("v", &version)])).color(pal.warn));
        }
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(editor && !self.pk.owned_busy, egui::Button::new(self.t("asset.check"))).clicked() {
                self.pk_asset_check();
            }
            if self.pk.owned_busy {
                ui.spinner();
                muted(ui, &self.t("asset.checking"));
            } else {
                muted(ui, &self.t("asset.checkHint"));
            }
        });
        ui.add_space(4.0);
        for st in self.pk.assets.clone() {
            let Some(a) = assetstore::asset(st.id) else { continue };
            card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(a.name).strong());
                    match (&st.download, st.installed) {
                        (_, true) => badge(ui, &self.t("asset.installed"), Tone::Ok),
                        (Some(d), false) => badge(ui, &self.tf("asset.downloaded", &[("v", &d.version)]), Tone::Accent),
                        (None, false) => match self.pk.owned.get(a.id) {
                            Some(true) => badge(ui, &self.t("asset.bought"), Tone::Accent),
                            Some(false) => badge(ui, &self.t("asset.notBought"), Tone::Warn),
                            None => badge(ui, &self.t("asset.notDownloaded"), Tone::Neutral),
                        },
                    };
                });
                muted(ui, a.publisher);
                ui.horizontal_wrapped(|ui| {
                    if !st.installed && primary_button_enabled(ui, !locked && (editor || st.download.is_none()), &self.tf("asset.add", &[("name", a.name)])).clicked() {
                        self.pk_asset_add(ui.ctx(), a);
                    }
                    ui.hyperlink_to(self.t("asset.storePage"), assetstore::store_url(a));
                });
            });
        }
        ui.add_space(4.0);
        muted(ui, &self.t("asset.howDetected"));
    }

    /// Looks again at click time: the user may have bought or downloaded it since the screen was drawn.
    fn pk_asset_add(&mut self, ctx: &egui::Context, a: &'static assetstore::Asset) {
        let project = self.pk.pid.clone();
        let name = self.pk_project().map(|p| p.row.name.clone()).unwrap_or_default();
        match assetstore::cache_root().and_then(|r| assetstore::find(&r, a)) {
            Some(d) => {
                let message = self.tf("asset.confirm", &[("name", a.name), ("v", &d.version), ("project", &name)]);
                let label = self.tf("asset.add", &[("name", a.name)]);
                self.open_dialog(Dialog::Confirm { message, label, on_yes: Some(Box::new(move |app| app.asset_import_now(project, a, d.path))) });
            }
            None => {
                let owned = self.pk.owned.get(a.id) == Some(&true);
                if !owned {
                    ctx.open_url(egui::OpenUrl::new_tab(assetstore::store_url(a)));
                }
                self.open_dialog(Dialog::AssetMissing { project, id: a.id, owned });
            }
        }
    }

    fn pk_asset_check(&mut self) {
        self.pk.owned_busy = true;
        let (st, id) = (self.st.clone(), self.pk.pid.clone());
        // wrapped in Ok so a failure also ends the busy state
        self.run(async move { Ok(service::asset_owned(&st, id).await) }, |a, r| {
            a.pk.owned_busy = false;
            match r {
                Ok(v) => a.pk.owned = v.into_iter().collect(),
                Err(e) => a.fail(e),
            }
        });
    }

    pub fn asset_import_now(&mut self, project: String, a: &'static assetstore::Asset, file: std::path::PathBuf) {
        let st = self.st.clone();
        self.run(async move { service::asset_import(&st, project, a, file).await }, |app, _task| {
            let m = app.t("asset.started");
            app.toast(ToastKind::Info, m);
        });
    }

    /// (display name, url, is it already in this project's scopedRegistries, scopes of an app registry)
    fn pk_registry_choices(&self, pk: &ProjectPackages) -> Vec<(String, String)> {
        let mut v = vec![(self.t("pkg.unity"), UNITY.to_string())];
        for r in &pk.scoped {
            v.push((r.name.clone(), r.url.clone()));
        }
        for r in service::registries_list(&self.st).into_iter().filter(|r| r.enabled) {
            if !v.iter().any(|x| x.1.trim_end_matches('/') == r.url.trim_end_matches('/')) {
                v.push((format!("{} ({})", r.name, self.lang.t("pkg.reg.app")), r.url));
            }
        }
        v
    }

    fn pk_add_registry(&mut self, ui: &mut egui::Ui, pk: &ProjectPackages) {
        if self.pk.reg.is_empty() {
            self.pk.reg = UNITY.to_string();
        }
        let regs = self.pk_registry_choices(pk);
        let mut do_search = false;
        ui.horizontal(|ui| {
            let cur = regs.iter().find(|r| r.1 == self.pk.reg).map(|r| r.0.clone()).unwrap_or_default();
            egui::ComboBox::from_id_salt("pk_reg").selected_text(cur).show_ui(ui, |ui| {
                for (n, u) in &regs {
                    if ui.selectable_label(*u == self.pk.reg, n).clicked() {
                        self.pk.reg = u.clone();
                        self.pk.results = None;
                        self.pk.searchable = None;
                        self.pk.info = None;
                    }
                }
            });
            let hint = self.t(if self.pk.reg == UNITY { "pkg.exactPh" } else { "pkg.searchPh" });
            let te = ui.add(egui::TextEdit::singleline(&mut self.pk.text).hint_text(hint.clone()).desired_width(340.0));
            te.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &hint));
            let btn = self.t("pkg.searchBtn");
            if ui.button(btn).clicked() || (te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                do_search = true;
            }
        });
        if self.pk.reg == UNITY {
            muted(ui, &self.t("pkg.add.unityNoSearch"));
        } else if self.pk.searchable == Some(false) {
            muted(ui, &self.t("pkg.noSearch"));
        }
        if do_search {
            self.pk_search();
        }
        // filters
        if self.pk.results.as_ref().is_some_and(|r| !r.is_empty()) {
            let fl = [
                (BrowseFilter::All, "pkg.f.all"),
                (BrowseFilter::NotInstalled, "pkg.f.notInstalled"),
                (BrowseFilter::Installed, "pkg.f.installed"),
                (BrowseFilter::Updatable, "pkg.f.updatable"),
                (BrowseFilter::Somnium, "pkg.f.somnium"),
                (BrowseFilter::Editor, "pkg.f.editor"),
                (BrowseFilter::Shader, "pkg.f.shader"),
                (BrowseFilter::Avatar, "pkg.f.avatar"),
                (BrowseFilter::World, "pkg.f.world"),
                (BrowseFilter::Unity, "pkg.f.unity"),
                (BrowseFilter::Third, "pkg.f.third"),
                (BrowseFilter::Uncat, "pkg.f.uncat"),
            ];
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for (f, k) in fl {
                    if ui.selectable_label(self.pk.bf == f, self.t(k)).clicked() {
                        self.pk.bf = f;
                    }
                }
            });
            muted(ui, &self.t("pkg.catHint"));
        }
        let mut open: Option<String> = None;
        if let Some(rs) = &self.pk.results {
            if rs.is_empty() {
                muted(ui, &self.t("pkg.noResults"));
            }
            let shown: Vec<&PackageInfo> = rs.iter().filter(|p| browse_match(self.pk.bf, p, pk, self.pk.show_pre)).collect();
            if !rs.is_empty() {
                card(ui, |ui| {
                    for p in shown {
                        let inst = pk.rows.iter().find(|r| r.name == p.name).and_then(|r| r.requested.clone());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(p.display_name.clone().unwrap_or_else(|| p.name.clone())).strong());
                                ui.label(mono(&p.name));
                                if let Some(d) = &p.description {
                                    ui.label(RichText::new(d.chars().take(140).collect::<String>()).size(12.0));
                                }
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button(self.t("pkg.add.viewDetails")).clicked() {
                                    open = Some(p.name.clone());
                                }
                                if let Some(v) = &inst {
                                    muted(ui, &self.tf("pkg.add.installedAlready", &[("v", v)]));
                                } else if let Some(l) = &p.latest {
                                    muted(ui, l);
                                }
                            });
                        });
                        ui.separator();
                    }
                });
            }
        }
        if let Some(n) = open {
            self.pk_lookup(n);
        }
        if let Some(d) = self.pk.info.clone()
            && let Some(info) = d.info.clone()
        {
            let current = pk.rows.iter().find(|r| r.name == info.name).and_then(|r| r.requested.clone());
            if self.pk.scrolled_to != info.name {
                // the card sits below a long result list: bring it into view when it first shows up
                self.pk.scrolled_to = info.name.clone();
                ui.scroll_to_cursor(Some(egui::Align::TOP));
            }
            card(ui, |ui| {
                ui.label(RichText::new(info.display_name.clone().unwrap_or_else(|| info.name.clone())).strong());
                ui.label(mono(&info.name));
                if let Some(t) = &info.description {
                    ui.label(t);
                }
                let na = self.t("pkg.na");
                let meta = d.versions.iter().find(|v| v.version == self.pk.ver);
                kv(ui, &[(self.t("pkg.d.author"), RichText::new(d.author.clone().unwrap_or_else(|| na.clone()))), (self.t("pkg.d.unity"), RichText::new(meta.and_then(|m| m.unity.clone()).unwrap_or_else(|| na.clone()))), (self.t("pkg.d.license"), RichText::new(d.license.clone().unwrap_or(na.clone())))]);
                ui.horizontal(|ui| {
                    muted(ui, &self.t("pkg.versionToAdd"));
                    egui::ComboBox::from_id_salt("pk_ver").selected_text(self.pk.ver.clone()).show_ui(ui, |ui| {
                        let (sp, cv) = (self.pk.show_pre, self.pk.ver.clone());
                        for v in info.versions.iter().filter(|v| sp || !pkgmgr::is_prerelease(v) || **v == cv) {
                            let label = if Some(v) == info.latest.as_ref() { format!("{v} ({})", self.lang.t("pkg.latest")) } else { v.clone() };
                            ui.selectable_value(&mut self.pk.ver, v.clone(), label);
                        }
                    });
                    let b = self.t("pkg.showPre");
                    ui.checkbox(&mut self.pk.show_pre, b);
                    let label = match &current {
                        Some(_) => self.tf("pkg.update", &[("v", &self.pk.ver)]),
                        None => self.t("pkg.add.toProject"),
                    };
                    let enabled = !self.pk.ver.is_empty() && current.as_deref() != Some(self.pk.ver.as_str()) && !self.pk_locked();
                    if primary_button_enabled(ui, enabled, &label).clicked() {
                        self.pk_add_from_registry(pk, &info.name, &self.pk.ver.clone());
                    }
                    if let Some(c) = &current {
                        muted(ui, &self.tf("pkg.current", &[("v", c)]));
                    }
                });
                // say it here too, not only in the review dialog
                let have = self.pk_project().and_then(|p| p.required_unity.clone());
                if let Some(need) = meta.and_then(|m| m.unity.as_deref())
                    && pkgmgr::unity_ok(have.as_deref(), need) == Some(false)
                {
                    let msg = self.tf("pkg.n.unity_too_old", &[("need", need), ("have", have.as_deref().unwrap_or("?"))]);
                    ui.label(RichText::new(msg).color(super::theme::palette(ui.ctx()).warn));
                }
            });
        }
    }

    /// Review adding `name@version` from the selected registry, also adding the registry to this project when it
    /// is an app-level one that the project does not have yet.
    fn pk_add_from_registry(&mut self, pk: &ProjectPackages, name: &str, version: &str) {
        let mut ops: Vec<(Op, Option<Target>)> = vec![];
        let reg = self.pk.reg.clone();
        if reg != UNITY {
            let app = service::registries_list(&self.st).into_iter().find(|r| crate::upm::same_registry(&r.url, &reg));
            if let Some(s) = pkgmgr::registry_op(&reg, name, &pk.scoped, app.as_ref().map(|a| (a.name.as_str(), a.scopes.as_slice()))) {
                ops.push((Op::Registry(s), None));
            }
        }
        ops.push((Op::Set { name: name.to_string(), version: version.to_string() }, None));
        self.pk_review(ops);
    }

    fn pk_lookup(&mut self, name: String) {
        self.pk.scrolled_to.clear(); // scroll the detail card into view again for this lookup
        let (st, id) = (self.st.clone(), self.pk.pid.clone());
        let reg = self.pk.reg.clone();
        let auth = crate::upmauth::default_path().and_then(|p| crate::upmauth::header_for(&p, &reg));
        let _ = (st, id);
        self.run(async move { upm::lookup_detail(&crate::download::build_client()?, &reg, name.trim(), auth.as_deref()).await }, |a, d| {
            a.pk.ver = d.info.as_ref().and_then(|i| i.latest.clone().or_else(|| i.versions.first().cloned())).unwrap_or_default();
            a.pk.info = Some(d);
        });
    }

    fn pk_search(&mut self) {
        self.pk.info = None;
        let q = self.pk.text.trim().to_string();
        if q.is_empty() {
            return;
        }
        let (st, id, reg) = (self.st.clone(), self.pk.pid.clone(), self.pk.reg.clone());
        self.run(async move { service::pk_search(&st, id, reg, q).await }, move |a, r| {
            a.pk.searchable = Some(r.supported);
            a.pk.results = Some(r.items);
        });
    }

    fn pk_add_source(&mut self, ui: &mut egui::Ui, pk: &ProjectPackages) {
        card(ui, |ui| {
            let h = self.t("pkg.add.gitOrLocal");
            let ph = self.t("pkg.gitPh");
            ui.add(egui::TextEdit::singleline(&mut self.pk.src).hint_text(ph).desired_width(ui.available_width()).font(egui::TextStyle::Monospace)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &h));
            ui.horizontal_wrapped(|ui| {
                if ui.button(self.t("pkg.add.pickFolder")).clicked()
                    && let Some(p) = pick_folder(&self.pk.src)
                {
                    self.pk.src = p;
                    self.pk.cand = None;
                }
                if ui.button(self.t("pkg.add.pickFile")).clicked()
                    && let Some(p) = rfd::FileDialog::new().add_filter("tgz", &["tgz", "gz"]).pick_file()
                {
                    self.pk.src = p.to_string_lossy().to_string();
                    self.pk.cand = None;
                }
            });
            if self.pk.need_name {
                muted(ui, &self.t("pkg.add.unverified"));
                let h = self.t("pkg.add.nameLabel");
                ui.add(egui::TextEdit::singleline(&mut self.pk.src_name).hint_text(h.clone()).desired_width(ui.available_width()).font(egui::TextStyle::Monospace)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &h));
            }
            muted(ui, &self.t("pkg.add.sub"));
            let busy = self.pk.cand_busy;
            let label = self.t(if busy { "pkg.add.checking" } else { "pkg.add.check" });
            if ui.add_enabled(!busy && !self.pk.src.trim().is_empty(), egui::Button::new(label)).clicked() {
                self.pk.cand = None;
                self.pk.cand_busy = true;
                let src = self.pk.src.trim().to_string();
                let local = !(src.contains("://") || src.starts_with("git@") || (src.matches('/').count() == 1 && !src.contains('\\') && !src.contains(':') && !std::path::Path::new(&src).exists()));
                let name = Some(self.pk.src_name.clone()).filter(|n| !n.trim().is_empty());
                let result = std::sync::Arc::new(std::sync::Mutex::new(None));
                let r2 = result.clone();
                let ctx = self.ctx.clone();
                self.st.rt.spawn(async move {
                    *r2.lock().unwrap() = Some(service::pk_inspect_source(src, local, name).await);
                    ctx.request_repaint();
                });
                self.pk.pending_source = Some(result);
            }
        });
        if let Some(c) = self.pk.cand.clone() {
            card(ui, |ui| {
                ui.label(RichText::new(c.manifest.display_name.clone().unwrap_or_else(|| c.manifest.name.clone())).strong());
                ui.label(mono(&c.manifest.name));
                if c.verified {
                    ui.label(self.tf("pkg.add.verified", &[("name", &c.manifest.name), ("ver", &c.manifest.version)]));
                }
                if let Some(d) = &c.manifest.description {
                    ui.label(d);
                }
                ui.label(mono(&c.spec));
                let installed = pk.rows.iter().find(|r| r.name == c.manifest.name).and_then(|r| r.requested.clone());
                if let Some(v) = &installed {
                    muted(ui, &self.tf("pkg.add.installedAlready", &[("v", v)]));
                }
                if primary_button_enabled(ui, installed.as_deref() != Some(c.spec.as_str()) && !self.pk_locked(), &self.t("pkg.add.toProject")).clicked() {
                    let t = Target { unity: c.manifest.unity.clone(), deps: c.manifest.deps.clone(), verified: c.verified, prerelease: false, missing: false };
                    self.pk_review(vec![(Op::Set { name: c.manifest.name.clone(), version: c.spec.clone() }, Some(t))]);
                }
            });
        }
    }

    /// Collect the result of the async source check (if finished).
    pub fn pk_poll_source(&mut self) {
        let Some(slot) = &self.pk.pending_source else { return };
        let Some(r) = slot.lock().unwrap().take() else { return };
        self.pk.pending_source = None;
        self.pk.cand_busy = false;
        match r {
            Ok(c) => {
                self.pk.need_name = !c.verified;
                self.pk.cand = Some(c);
            }
            Err(crate::error::AppError::Other(m)) if m == "git_name_required" || m == "git_private_or_missing" => {
                self.pk.need_name = true;
                self.fail(crate::error::AppError::Other(m));
            }
            Err(e) => self.fail(e),
        }
    }

    // ---------------------------------------------------------------- registries

    fn pk_registries(&mut self, ui: &mut egui::Ui, pk: &ProjectPackages) {
        ui.set_max_width(ui.available_width().min(820.0));
        if !self.pk.auth_loaded {
            self.pk.auth_loaded = true;
            self.pk_auth_reload();
        }
        // --- app-wide registries
        ui.label(RichText::new(self.t("pkg.reg.appTitle")).strong());
        muted(ui, &self.t("pkg.reg.appHint"));
        let apps = service::registries_list(&self.st);
        let mut remove = None;
        let mut test = None;
        let mut toggle = None;
        let mut edit = None;
        let mut use_in = None;
        for r in &apps {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&r.name).strong());
                            if !r.enabled {
                                badge(ui, &self.t("pkg.reg.disabled"), Tone::Neutral);
                            }
                            let stored = self.pk.auth.iter().any(|a| a.url.eq_ignore_ascii_case(r.url.trim_end_matches('/')));
                            if stored {
                                badge(ui, &self.t("pkg.auth.stored"), Tone::Accent);
                            }
                            let (txt, tone) = match (self.pk.reg_status.get(&r.url), r.last_ok) {
                                (Some(s), _) if s.auth_required => (self.t("pkg.reg.needAuth"), Tone::Warn),
                                (Some(s), _) if s.reachable => (self.t("pkg.reg.ok"), Tone::Ok),
                                (Some(_), _) => (self.t("pkg.reg.unreachable"), Tone::Err),
                                (None, Some(true)) => (self.t("pkg.reg.ok"), Tone::Ok),
                                (None, Some(false)) => (self.t("pkg.reg.unreachable"), Tone::Err),
                                _ => (self.t("pkg.reg.unchecked"), Tone::Neutral),
                            };
                            badge(ui, &txt, tone);
                            if let Some(s) = self.pk.reg_status.get(&r.url) {
                                muted(ui, &if s.searchable { self.t("pkg.reg.searchable") } else { self.t("pkg.reg.noSearchApi") });
                            }
                        });
                        ui.label(mono(&r.url));
                        ui.label(mono(&r.scopes.join(", ")));
                        muted(ui, &format!("{} {}", self.t("pkg.reg.lastChecked"), if r.last_checked.is_some() { ago(r.last_checked, self.lang) } else { "—".into() }));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(ui, "🗑", &self.lang.t("pkg.remove")).clicked() {
                            remove = Some(r.url.clone());
                        }
                        if ui.button(self.t("pkg.reg.edit")).clicked() {
                            edit = Some(r.clone());
                        }
                        if ui.button(self.t(if r.enabled { "pkg.reg.disable" } else { "pkg.reg.enable" })).clicked() {
                            toggle = Some(r.clone());
                        }
                        if ui.button(self.t("pkg.reg.test")).clicked() {
                            test = Some(r.url.clone());
                        }
                        if ui.add_enabled(!self.pk_locked(), egui::Button::new(self.t("pkg.reg.useHere"))).on_hover_text(self.t("pkg.reg.useHereTip")).clicked() {
                            use_in = Some(r.clone());
                        }
                    });
                });
            });
        }
        if apps.is_empty() {
            muted(ui, &self.t("pkg.reg.appEmpty"));
        }
        if let Some(u) = remove {
            match service::registry_remove(&self.st, &u) {
                Ok(()) => {}
                Err(e) => self.fail(e),
            }
        }
        if let Some(r) = toggle {
            let mut n = r.clone();
            n.enabled = !n.enabled;
            if let Err(e) = service::registry_save(&self.st, n, Some(r.url)) {
                self.fail(e);
            }
        }
        if let Some(r) = edit {
            self.pk.r_name = r.name.clone();
            self.pk.r_url = r.url.clone();
            self.pk.r_scopes = r.scopes.join(", ");
            self.pk.r_edit = Some(r.url);
        }
        if let Some(u) = test {
            let (st, u2) = (self.st.clone(), u.clone());
            self.run(async move { service::registry_test(&st, u2).await }, move |a, s| {
                a.pk.reg_status.insert(u, s);
            });
        }
        if let Some(r) = use_in {
            self.pk_review(vec![(Op::Registry(Scoped { name: r.name, url: r.url, scopes: r.scopes }), None)]);
        }
        ui.add_space(6.0);
        card(ui, |ui| {
            if self.pk.r_url.is_empty() {
                self.pk.r_url = "https://".into();
            }
            ui.label(RichText::new(self.t(if self.pk.r_edit.is_some() { "pkg.reg.editing" } else { "pkg.reg.addApp" })).strong());
            ui.label(self.t("pkg.reg.name"));
            ui.text_edit_singleline(&mut self.pk.r_name);
            ui.label(self.t("pkg.reg.url"));
            ui.add(egui::TextEdit::singleline(&mut self.pk.r_url).font(egui::TextStyle::Monospace).desired_width(ui.available_width()));
            ui.label(self.t("pkg.reg.scopes"));
            ui.add(egui::TextEdit::singleline(&mut self.pk.r_scopes).font(egui::TextStyle::Monospace).desired_width(ui.available_width()));
            let scopes: Vec<String> = self.pk.r_scopes.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
            ui.horizontal(|ui| {
                if primary_button_enabled(ui, !self.pk.r_name.trim().is_empty() && !scopes.is_empty(), &self.t("pkg.reg.saveApp")).clicked() {
                    let prev = self.pk.r_edit.clone().and_then(|u| apps.iter().find(|a| a.url == u).cloned());
                    let entry = RegistryEntry { name: self.pk.r_name.trim().to_string(), url: self.pk.r_url.trim().to_string(), scopes, ..prev.unwrap_or_default() };
                    match service::registry_save(&self.st, entry, self.pk.r_edit.clone()) {
                        Ok(()) => {
                            self.pk.r_name.clear();
                            self.pk.r_scopes.clear();
                            self.pk.r_url.clear();
                            self.pk.r_edit = None;
                        }
                        Err(e) => self.fail(e),
                    }
                }
                if self.pk.r_edit.is_some() && ui.button(self.t("common.cancel")).clicked() {
                    self.pk.r_edit = None;
                    self.pk.r_name.clear();
                    self.pk.r_scopes.clear();
                    self.pk.r_url.clear();
                }
                if ui.button(self.t("pkg.reg.openupm")).clicked() {
                    self.pk.r_name = "OpenUPM".into();
                    self.pk.r_url = "https://package.openupm.com".into();
                    self.pk.r_scopes = "com.openupm".into();
                    self.pk.r_edit = None;
                }
            });
        });
        // --- this project's scopedRegistries
        ui.add_space(14.0);
        ui.label(RichText::new(self.t("pkg.reg.projTitle")).strong());
        muted(ui, &self.t("pkg.reg.hint"));
        if pk.scoped.is_empty() {
            muted(ui, &self.t("pkg.reg.empty"));
        }
        let mut remove = None;
        let mut use_auth: Option<String> = None;
        for r in &pk.scoped {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&r.name).strong());
                        ui.label(mono(&r.url));
                        ui.label(mono(&r.scopes.join(", ")));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add_enabled(!self.pk_locked(), egui::Button::new("🗑")).on_hover_text(self.lang.t("pkg.remove")).clicked() {
                            remove = Some(r.name.clone());
                        }
                        let stored = self.pk.auth.iter().any(|a| a.url.eq_ignore_ascii_case(r.url.trim_end_matches('/')));
                        let label = self.t(if stored { "pkg.auth.stored" } else { "pkg.auth.set" });
                        if ui.button(label).clicked() {
                            use_auth = Some(r.url.clone());
                        }
                    });
                });
            });
        }
        if let Some(n) = remove {
            // same rule as every other manifest change: show what happens and ask first
            let reg = pk.scoped.iter().find(|r| r.name == n).cloned();
            let affected = reg.as_ref().map_or(0, |r| pk.rows.iter().filter(|row| row.source == "registry" && r.scopes.iter().any(|sc| row.name == *sc || row.name.starts_with(&format!("{sc}.")))).count());
            let url = reg.map(|r| r.url).unwrap_or_default();
            let msg = self.tf("pkg.reg.removeConfirm", &[("name", &n), ("url", &url), ("n", &affected.to_string())]);
            let label = self.t("pkg.remove");
            self.confirm(msg, label, move |a: &mut App| {
                let (st, id) = (a.st.clone(), a.pk.pid.clone());
                a.pk_edit(async move { service::upm_remove_registry(&st, id, n).await });
            });
        }
        if let Some(u) = use_auth {
            self.pk.a_url = u;
        }
        self.pk_auth_card(ui);
    }

    fn pk_auth_reload(&mut self) {
        match service::upm_auth_list() {
            Ok(v) => self.pk.auth = v,
            Err(e) => self.fail(e),
        }
    }

    fn pk_auth_card(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        card(ui, |ui| {
            ui.label(RichText::new(self.t("pkg.auth.title")).strong());
            muted(ui, &self.t("pkg.auth.hint"));
            let mut remove = None;
            for a in &self.pk.auth {
                ui.horizontal(|ui| {
                    ui.label(mono(&a.url));
                    muted(ui, &self.lang.t(if a.kind == "token" { "pkg.auth.token" } else { "pkg.auth.basic" }));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(ui, "🗑", &self.lang.t("pkg.auth.remove")).clicked() {
                            remove = Some(a.url.clone());
                        }
                    });
                });
            }
            if let Some(u) = remove {
                match service::upm_auth_remove(u) {
                    Ok(()) => {
                        self.pk_auth_reload();
                        let m = self.t("pkg.auth.removed");
                        self.toast(ToastKind::Info, m);
                    }
                    Err(e) => self.fail(e),
                }
            }
            ui.add_space(6.0);
            let url_l = self.t("pkg.reg.url");
            ui.label(&url_l);
            ui.add(egui::TextEdit::singleline(&mut self.pk.a_url).font(egui::TextStyle::Monospace).desired_width(ui.available_width()).hint_text("https://")).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &url_l));
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.pk.a_basic, false, self.lang.t("pkg.auth.token"));
                ui.selectable_value(&mut self.pk.a_basic, true, self.lang.t("pkg.auth.basic"));
            });
            let ok = if self.pk.a_basic {
                let (ul, pl) = (self.t("pkg.auth.user"), self.t("pkg.auth.pass"));
                ui.add(egui::TextEdit::singleline(&mut self.pk.a_user).hint_text(ul.clone()).desired_width(ui.available_width())).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &ul));
                ui.add(egui::TextEdit::singleline(&mut self.pk.a_pass).password(true).hint_text(pl.clone()).desired_width(ui.available_width())).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &pl));
                !self.pk.a_user.is_empty() && !self.pk.a_pass.is_empty()
            } else {
                let tl = self.t("pkg.auth.token");
                ui.add(egui::TextEdit::singleline(&mut self.pk.a_token).password(true).hint_text(tl.clone()).desired_width(ui.available_width())).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &tl));
                !self.pk.a_token.trim().is_empty()
            };
            if primary_button_enabled(ui, ok && !self.pk.a_url.trim().is_empty(), &self.t("pkg.auth.save")).clicked() {
                let cred = if self.pk.a_basic { crate::upmauth::Credential::Basic { user: self.pk.a_user.clone(), password: self.pk.a_pass.clone() } } else { crate::upmauth::Credential::Token(self.pk.a_token.clone()) };
                match service::upm_auth_set(self.pk.a_url.trim().to_string(), cred) {
                    Ok(()) => {
                        self.pk.a_token.clear();
                        self.pk.a_user.clear();
                        self.pk.a_pass.clear();
                        self.pk_auth_reload();
                        let m = self.t("pkg.auth.saved");
                        self.toast(ToastKind::Info, m);
                    }
                    Err(e) => self.fail(e),
                }
            }
        });
    }
}

#[derive(Clone, Copy)]
struct RowView {
    locked: bool,
    compact: bool,
}

#[derive(Default)]
struct RowAct {
    select: Option<String>,
    set: Option<(String, String)>,
    remove: Option<String>,
    pin: Option<(String, bool)>,
    reinstall: Option<String>,
    changelog: Option<String>,
}

fn browse_match(f: BrowseFilter, p: &PackageInfo, pk: &ProjectPackages, pre: bool) -> bool {
    let inst = pk.rows.iter().find(|r| r.name == p.name);
    let cats = pkgmgr::categories(&p.name, p.display_name.as_deref(), p.description.as_deref(), &p.keywords);
    match f {
        BrowseFilter::All => true,
        BrowseFilter::NotInstalled => inst.is_none_or(|r| r.requested.is_none()),
        BrowseFilter::Installed => inst.is_some_and(|r| r.requested.is_some()),
        BrowseFilter::Updatable => inst.and_then(|r| r.requested.as_deref()).is_some_and(|c| pkgmgr::newer(c, &p.versions, pre).is_some()),
        BrowseFilter::Somnium => cats.contains(&Cat::Somnium),
        BrowseFilter::Editor => cats.contains(&Cat::Editor),
        BrowseFilter::Shader => cats.contains(&Cat::Shader),
        BrowseFilter::Avatar => cats.contains(&Cat::Avatar),
        BrowseFilter::World => cats.contains(&Cat::World),
        BrowseFilter::Unity => pkgmgr::is_unity_official(&p.name),
        BrowseFilter::Third => !pkgmgr::is_unity_official(&p.name),
        BrowseFilter::Uncat => cats.is_empty(),
    }
}
