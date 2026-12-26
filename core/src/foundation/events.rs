use std::sync::Arc;

#[derive(Debug, Clone)]
pub enum NeoRFEvent {
    Progress {
        downloaded: u64,
        total: u64,
        element: String,
    },
    Check {
        checked: usize,
        total: usize,
        element: String,
    },
    Resolve {
        done: usize,
        total: usize,
    },
    Prepare(String),
    Speed(f64),
    Estimated(f64),
    Extract(String),
    Patch(String),
    Error(String),
}

pub type NeoRFEventHandler = Arc<dyn Fn(NeoRFEvent) + Send + Sync>;

pub fn neorf_noop() -> NeoRFEventHandler {
    Arc::new(|_| {})
}
