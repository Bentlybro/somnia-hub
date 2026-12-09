//! Task manager: long operations run as cancellable tasks reporting `task:update` events to the UI.
use crate::error::AppError;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize)]
pub struct TaskEvent {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub state: &'static str, // running | done | failed | cancelled
    pub pct: Option<f64>,
    pub detail: Option<String>,
    pub bytes_per_sec: Option<f64>,
    pub eta_secs: Option<u64>,
    pub error: Option<serde_json::Value>,
}

#[derive(Default)]
pub struct Tasks {
    map: Mutex<HashMap<String, CancellationToken>>,
}

impl Tasks {
    pub fn register(&self, id: &str) -> CancellationToken {
        let t = CancellationToken::new();
        self.map.lock().unwrap().insert(id.to_string(), t.clone());
        t
    }
    pub fn finish(&self, id: &str) {
        self.map.lock().unwrap().remove(id);
    }
    pub fn cancel(&self, id: &str) -> bool {
        self.map.lock().unwrap().get(id).map(|t| t.cancel()).is_some()
    }
}

#[derive(Clone)]
pub struct TaskCtx {
    pub app: AppHandle,
    pub id: String,
    pub kind: String,
    pub title: String,
    pub cancel: CancellationToken,
}

impl TaskCtx {
    fn base(&self, state: &'static str) -> TaskEvent {
        TaskEvent { id: self.id.clone(), kind: self.kind.clone(), title: self.title.clone(), state, pct: None, detail: None, bytes_per_sec: None, eta_secs: None, error: None }
    }
    pub fn progress(&self, pct: Option<f64>, detail: Option<String>, bps: Option<f64>, eta: Option<u64>) {
        let mut e = self.base("running");
        (e.pct, e.detail, e.bytes_per_sec, e.eta_secs) = (pct, detail, bps, eta);
        let _ = self.app.emit("task:update", e);
    }
    pub fn finish(&self, r: &Result<(), AppError>) {
        let e = match r {
            Ok(()) => self.base("done"),
            Err(AppError::Cancelled) => self.base("cancelled"),
            Err(err) => {
                let mut e = self.base("failed");
                e.error = serde_json::to_value(err).ok();
                e
            }
        };
        let _ = self.app.emit("task:update", e);
    }
}
