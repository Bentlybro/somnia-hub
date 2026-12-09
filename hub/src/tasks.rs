//! Task hub: long operations run as cancellable tasks; the UI reads a snapshot every frame.
use crate::error::AppError;
use crate::service::AppState;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskState {
    Running,
    Done,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone)]
pub struct TaskInfo {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub state: TaskState,
    pub pct: Option<f64>,
    pub detail: Option<String>,
    pub bytes_per_sec: Option<f64>,
    pub eta_secs: Option<u64>,
    /// Error text key/message for failed tasks (shown localized by the UI when it knows the code).
    pub error: Option<AppErrorInfo>,
    /// (message code, detail) for a task that succeeded but needs the user's attention.
    pub warning: Option<(&'static str, String)>,
}

#[derive(Debug, Clone)]
pub struct AppErrorInfo {
    pub code: String,
    pub message: String,
}

#[derive(Default)]
pub struct TaskHub {
    tasks: Mutex<Vec<TaskInfo>>,
    tokens: Mutex<HashMap<String, CancellationToken>>,
    repaint: Mutex<Option<eframe::egui::Context>>,
}

impl TaskHub {
    pub fn set_repaint(&self, ctx: eframe::egui::Context) {
        *self.repaint.lock().unwrap() = Some(ctx);
    }
    fn wake(&self) {
        if let Some(c) = self.repaint.lock().unwrap().as_ref() {
            c.request_repaint();
        }
    }
    pub fn register(&self, id: &str, kind: &str, title: &str) -> CancellationToken {
        let t = CancellationToken::new();
        self.tokens.lock().unwrap().insert(id.to_string(), t.clone());
        self.tasks.lock().unwrap().push(TaskInfo {
            id: id.into(),
            kind: kind.into(),
            title: title.into(),
            state: TaskState::Running,
            pct: None,
            detail: None,
            bytes_per_sec: None,
            eta_secs: None,
            error: None,
            warning: None,
        });
        self.wake();
        t
    }
    fn update(&self, id: &str, f: impl FnOnce(&mut TaskInfo)) {
        if let Some(t) = self.tasks.lock().unwrap().iter_mut().find(|t| t.id == id) {
            f(t);
        }
        self.wake();
    }
    pub fn cancel(&self, id: &str) -> bool {
        self.tokens.lock().unwrap().get(id).map(|t| t.cancel()).is_some()
    }
    pub fn snapshot(&self) -> Vec<TaskInfo> {
        self.tasks.lock().unwrap().clone()
    }
    pub fn running_count(&self) -> usize {
        self.tasks.lock().unwrap().iter().filter(|t| t.state == TaskState::Running).count()
    }
    pub fn clear_finished(&self) {
        self.tasks.lock().unwrap().retain(|t| t.state == TaskState::Running);
    }
}

#[derive(Clone)]
pub struct TaskCtx {
    pub app: Arc<AppState>,
    pub id: String,
    pub kind: String,
    pub title: String,
    pub cancel: CancellationToken,
}

impl TaskCtx {
    pub fn progress(&self, pct: Option<f64>, detail: Option<String>, bps: Option<f64>, eta: Option<u64>) {
        self.app.tasks.update(&self.id, |t| (t.pct, t.detail, t.bytes_per_sec, t.eta_secs) = (pct, detail, bps, eta));
    }
    pub fn warn(&self, code: &'static str, detail: String) {
        self.app.tasks.update(&self.id, |t| t.warning = Some((code, detail)));
    }
    pub fn finish(&self, r: &Result<(), AppError>) {
        self.app.tasks.tokens.lock().unwrap().remove(&self.id);
        self.app.tasks.update(&self.id, |t| match r {
            Ok(()) => {
                t.state = TaskState::Done;
                t.pct = Some(100.0);
                t.detail = None;
            }
            Err(AppError::Cancelled) => t.state = TaskState::Cancelled,
            Err(e) => {
                t.state = TaskState::Failed;
                let v = serde_json::to_value(e).unwrap_or_default();
                t.error = Some(AppErrorInfo { code: v["code"].as_str().unwrap_or("other").into(), message: v["message"].as_str().unwrap_or("").into() });
            }
        });
    }
}
