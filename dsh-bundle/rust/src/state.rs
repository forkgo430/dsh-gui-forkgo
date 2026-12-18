use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

pub struct FrameEntry {
    pub digest: String,
    pub attached: bool,
}

pub fn frame_state() -> &'static Mutex<HashMap<String, FrameEntry>> {
    static S: OnceLock<Mutex<HashMap<String, FrameEntry>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn labels() -> &'static Mutex<HashMap<i32, (i32, i32)>> {
    static S: OnceLock<Mutex<HashMap<i32, (i32, i32)>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn capture_stats() -> serde_json::Value {
    let n = frame_state().lock().map(|m| m.len()).unwrap_or(0);
    serde_json::json!({
        "frame_cache": { "entries": n, "max_entries": 256 },
        "warm_worker": { "warmups": 0 },
        "display_watcher": { "changes": 0 }
    })
}