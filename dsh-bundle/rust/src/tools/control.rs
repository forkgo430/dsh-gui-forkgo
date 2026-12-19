use super::*;
use crate::state;
use crate::win;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const CONSENT_TTL_MS: u64 = 60 * 60 * 1000;
pub const CONSENT_TIMEOUT_MS: u64 = 25_000;

fn consent_path() -> PathBuf {
    if let Ok(p) = std::env::var("DSH_GUI_CONTROL_CONSENT_FILE") {
        if !p.trim().is_empty() {
            return PathBuf::from(p);
        }
    }
    let base = std::env::var("LOCALAPPDATA")
        .unwrap_or_else(|_| std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string()));
    PathBuf::from(base).join("dsh-gui").join("control-consent.json")
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn load_persisted_consent() -> bool {
    let path = consent_path();
    let Ok(text) = std::fs::read_to_string(&path) else { return false; };
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        let _ = std::fs::remove_file(&path);
        return false;
    };
    let trusted = v.get("trusted").and_then(|x| x.as_bool()).unwrap_or(false);
    let expires = v.get("expires_at_ms").and_then(|x| x.as_u64()).unwrap_or(0);
    if trusted && expires > now_ms() {
        true
    } else {
        let _ = std::fs::remove_file(&path);
        false
    }
}

fn save_persisted_consent() {
    let path = consent_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let body = json!({
        "trusted": true,
        "expires_at_ms": now_ms().saturating_add(CONSENT_TTL_MS),
        "ttl_minutes": 60
    });
    let _ = std::fs::write(&path, body.to_string());
}

fn clear_persisted_consent() {
    let _ = std::fs::remove_file(consent_path());
}

struct ControlState {
    enabled: bool,
    consent_trusted: bool,
    policy: String,
    last_release: bool,
    gesture_count: u64,
    mode: String,
}

impl ControlState {
    fn mark_consented(&mut self) {
        self.consent_trusted = true;
        self.last_release = false;
        self.mode = "active".to_string();
    }
    fn mark_released(&mut self) {
        self.consent_trusted = false;
        self.mode = "released".to_string();
        self.gesture_count += 1;
    }
}

fn control_state() -> &'static Mutex<ControlState> {
    static S: OnceLock<Mutex<ControlState>> = OnceLock::new();
    S.get_or_init(|| {
        let persisted = load_persisted_consent();
        Mutex::new(ControlState {
            enabled: true,
            consent_trusted: persisted,
            policy: "relaxed".to_string(),
            last_release: false,
            gesture_count: 0,
            mode: if persisted { "active".to_string() } else { "idle".to_string() },
        })
    })
}

pub fn is_enabled() -> bool {
    control_state().lock().map(|s| s.enabled).unwrap_or(true)
}

/// 用户动了真实鼠标键盘：立刻收回控制权，下次输入前重新确认。
pub fn user_took_over() -> bool {
    if !win::take_physical_release() {
        return false;
    }
    if let Ok(mut st) = control_state().lock() {
        st.mark_released();
    }
    clear_persisted_consent();
    true
}

/// 真实键鼠输入前的确认门：首次确认后按 TTL 记住，弹框放独立线程并带超时，不阻塞整个通道。
pub fn ensure_control() -> Result<(), String> {
    let _ = user_took_over();
    let (enabled, trusted) = {
        let st = control_state().lock().map_err(|_| "控制状态不可用".to_string())?;
        (st.enabled, st.consent_trusted)
    };
    if !enabled {
        return Err("控制权已交还；如需继续，请等用户重新发起操作。".to_string());
    }
    if !trusted {
        win::clear_physical_release();
        let choice = win::message_box_yes_no_timeout(
            "GUI 插件请求接管键鼠",
            "agent 即将控制这台电脑的鼠标和键盘。\n\n允许接管吗？同意后会在本机记住 60 分钟，期间重启插件仍然有效；你动一下鼠标或键盘，或调用 ControlStatus(release=true) 交还，会立刻失效。",
            Duration::from_millis(CONSENT_TIMEOUT_MS),
        );
        let mut st = control_state().lock().map_err(|_| "控制状态不可用".to_string())?;
        match choice {
            win::YesNoResult::Yes => {
                st.mark_consented();
                drop(st);
                save_persisted_consent();
                win::ensure_input_hooks();
                win::clear_physical_release();
                return Ok(());
            }
            win::YesNoResult::No => {
                st.mode = "released".to_string();
                return Err("用户没有允许接管鼠标键盘；本次输入未发送。".to_string());
            }
            win::YesNoResult::Timeout => {
                st.mode = "released".to_string();
                return Err(format!("接管确认超时（{} 秒内没有选择）；本次输入未发送。", CONSENT_TIMEOUT_MS / 1000));
            }
        }
    }
    win::ensure_input_hooks();
    let mut st = control_state().lock().map_err(|_| "控制状态不可用".to_string())?;
    st.last_release = false;
    st.mode = "active".to_string();
    Ok(())
}

pub fn run(args: &Value) -> ToolResult {
    let a = args_obj(args);
    let release = arg_bool(&a, "release", false);
    let user_released = user_took_over();
    let mut st = control_state().lock().map_err(|_| "控制状态不可用".to_string())?;
    if release {
        st.last_release = true;
        st.mark_released();
        clear_persisted_consent();
    }
    let caps = state::capture_stats();
    let out = json!({
        "available": true,
        "platform": "windows",
        "enabled": st.enabled,
        "consent_trusted": st.consent_trusted,
        "policy": st.policy,
        "mode": st.mode,
        "ui_busy": false,
        "uia_worker": "idle",
        "idle_timeout_seconds": 60,
        "idle_remaining_seconds": if st.mode == "active" { 60 } else { 0 },
        "glow_release_pending": false,
        "user_takeover_detected": user_released,
        "release_handled": release,
        "released_this_call": release,
        "control_release_count": st.gesture_count,
        "hotkey": "Ctrl+Alt+Shift+Backspace",
        "capture": {
            "frame_cache": caps.get("frame_cache").cloned().unwrap_or(Value::Null),
            "warm_worker": "idle",
            "display_watcher": "on_demand",
        },
        "note": if user_released {
            "检测到你动了鼠标或键盘，控制权已立刻收回；下一次输入前会重新确认。"
        } else if release {
            "已交还控制权；下一次键盘或鼠标输入前会重新弹框确认。"
        } else if !st.consent_trusted {
            "尚未授权接管；第一次真实键盘或鼠标输入会先弹确认框。"
        } else if st.mode == "active" {
            "控制状态正常；动一下鼠标或键盘即可立刻收回控制权。"
        } else {
            "当前处于交还状态。"
        },
    });
    Ok(ok_json(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_takeover_drops_consent_and_marks_released() {
        let mut st = ControlState {
            enabled: true,
            consent_trusted: false,
            policy: "relaxed".to_string(),
            last_release: false,
            gesture_count: 0,
            mode: "idle".to_string(),
        };
        st.mark_consented();
        assert!(st.consent_trusted);
        assert_eq!(st.mode, "active");
        st.mark_released();
        assert!(!st.consent_trusted);
        assert_eq!(st.mode, "released");
        assert_eq!(st.gesture_count, 1);
        let again = st.gesture_count;
        st.mark_released();
        assert_eq!(st.gesture_count, again + 1);
    }

    #[test]
    fn injected_flags_are_not_physical_input() {
        assert!(win::keyboard_is_physical(0));
        assert!(!win::keyboard_is_physical(0x10));
        assert!(win::mouse_is_physical(0));
        assert!(!win::mouse_is_physical(0x01));
    }

    #[test]
    fn persisted_consent_roundtrip_and_expiry() {
        let path = std::env::temp_dir().join(format!("dsh-gui-consent-test-{}.json", std::process::id()));
        let old = std::env::var("DSH_GUI_CONTROL_CONSENT_FILE").ok();
        std::env::set_var("DSH_GUI_CONTROL_CONSENT_FILE", &path);
        let _ = std::fs::remove_file(&path);
        assert!(!load_persisted_consent());
        save_persisted_consent();
        assert!(load_persisted_consent());
        let expired = json!({"trusted": true, "expires_at_ms": now_ms().saturating_sub(1)});
        std::fs::write(&path, expired.to_string()).unwrap();
        assert!(!load_persisted_consent());
        assert!(!path.exists());
        save_persisted_consent();
        clear_persisted_consent();
        assert!(!path.exists());
        match old {
            Some(v) => std::env::set_var("DSH_GUI_CONTROL_CONSENT_FILE", v),
            None => std::env::remove_var("DSH_GUI_CONTROL_CONSENT_FILE"),
        }
        let _ = std::fs::remove_file(&path);
    }
}