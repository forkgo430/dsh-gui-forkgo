use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub mod control;
pub mod input;
pub mod isolated;
pub mod programs;
pub mod scrape;
pub mod screen;
pub mod script;
pub mod system;
pub mod vdesk;
pub mod window;

pub type ToolResult = Result<Value, String>;

pub fn args_obj(args: &Value) -> Map<String, Value> {
    args.as_object().cloned().unwrap_or_default()
}

pub fn arg_val(a: &Map<String, Value>, key: &str) -> Option<Value> {
    a.get(key).filter(|v| !v.is_null()).cloned()
}

pub fn arg_str(a: &Map<String, Value>, key: &str) -> Option<String> {
    match a.get(key) {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        Some(Value::Bool(b)) => Some(b.to_string()),
        _ => None,
    }
}

pub fn arg_string(a: &Map<String, Value>, key: &str, default: &str) -> String {
    arg_str(a, key).unwrap_or_else(|| default.to_string())
}

pub fn arg_bool(a: &Map<String, Value>, key: &str, default: bool) -> bool {
    match a.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) != 0.0,
        Some(Value::String(s)) => match s.trim().to_lowercase().as_str() {
            "false" | "0" | "no" | "off" | "" => false,
            "true" | "1" | "yes" | "on" => true,
            _ => default,
        },
        _ => default,
    }
}

pub fn arg_i64(a: &Map<String, Value>, key: &str, default: i64) -> i64 {
    match a.get(key) {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(default),
        Some(Value::String(s)) => s.trim().parse::<i64>().or_else(|_| s.trim().parse::<f64>().map(|f| f as i64)).unwrap_or(default),
        Some(Value::Bool(b)) => if *b { 1 } else { 0 },
        _ => default,
    }
}

pub fn arg_f64(a: &Map<String, Value>, key: &str, default: f64) -> f64 {
    match a.get(key) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(default),
        Some(Value::String(s)) => s.trim().parse::<f64>().unwrap_or(default),
        _ => default,
    }
}

pub fn arg_opt_i64(a: &Map<String, Value>, key: &str) -> Option<i64> {
    match a.get(key) {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Some(Value::String(s)) => s.trim().parse::<i64>().or_else(|_| s.trim().parse::<f64>().map(|f| f as i64)).ok(),
        _ => None,
    }
}

pub fn parse_i32_list_value(v: &Value) -> Option<Vec<i32>> {
    match v {
        Value::Array(arr) => Some(arr.iter().filter_map(|x| x.as_i64().or_else(|| x.as_f64().map(|f| f as i64)).or_else(|| x.as_str().and_then(|s| s.trim().parse::<i64>().ok())).map(|n| n as i32)).collect()),
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                return Some(vec![]);
            }
            if let Ok(arr) = serde_json::from_str::<Value>(t) {
                if let Value::Array(_) = arr {
                    return parse_i32_list_value(&arr);
                }
            }
            let parts: Vec<i32> = t.split(|c| c == ',' || c == ' ').filter(|p| !p.trim().is_empty()).filter_map(|p| p.trim().parse::<f64>().ok().map(|f| f as i32)).collect();
            if parts.is_empty() { None } else { Some(parts) }
        }
        Value::Number(n) => Some(vec![n.as_f64().unwrap_or(0.0) as i32]),
        _ => None,
    }
}

pub fn arg_i32_list(a: &Map<String, Value>, key: &str) -> Option<Vec<i32>> {
    a.get(key).and_then(parse_i32_list_value)
}

pub fn parse_str_list(v: &Value) -> Vec<String> {
    match v {
        Value::Array(arr) => arr.iter().filter_map(|x| match x {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        }).collect(),
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                return vec![];
            }
            if let Ok(arr) = serde_json::from_str::<Value>(t) {
                if let Value::Array(_) = arr {
                    return parse_str_list(&arr);
                }
            }
            // Split on whitespace, respecting simple quotes
            let mut out = Vec::new();
            let mut cur = String::new();
            let mut quote: Option<char> = None;
            for ch in t.chars() {
                match ch {
                    '"' | '\'' => {
                        if quote == Some(ch) { quote = None; } else if quote.is_none() { quote = Some(ch); } else { cur.push(ch); }
                    }
                    c if c.is_whitespace() && quote.is_none() => {
                        if !cur.is_empty() { out.push(std::mem::take(&mut cur)); }
                    }
                    c => cur.push(c),
                }
            }
            if !cur.is_empty() { out.push(cur); }
            out
        }
        _ => vec![],
    }
}

pub fn arg_str_list(a: &Map<String, Value>, key: &str) -> Option<Vec<String>> {
    a.get(key).map(parse_str_list)
}

pub fn desktop_dir() -> PathBuf {
    unsafe {
        let mut buf = [0u16; 512];
        // CSIDL_DESKTOPDIRECTORY = 0x0010, SHGFP_TYPE_CURRENT = 0
        if crate::win::SHGetFolderPathW(0, 0x0010, 0, 0, buf.as_mut_ptr()) == 0 {
            let s = crate::win::from_wide_buf(&buf);
            if !s.is_empty() {
                return PathBuf::from(s);
            }
        }
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        return Path::new(&profile).join("Desktop");
    }
    PathBuf::from(".")
}

pub fn expand_env_vars(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%' {
            if let Some(end) = chars[i + 1..].iter().position(|&c| c == '%') {
                let name: String = chars[i + 1..i + 1 + end].iter().collect();
                if let Ok(val) = std::env::var(&name) {
                    out.push_str(&val);
                    i = i + 1 + end + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

pub fn resolve_path(path: &str) -> PathBuf {
    let expanded = expand_env_vars(path.trim());
    let p = if expanded == "~" || expanded.starts_with("~/") || expanded.starts_with("~\\") {
        let rest = expanded.trim_start_matches('~').trim_start_matches(['/', '\\']);
        let home = std::env::var("USERPROFILE").unwrap_or_default();
        Path::new(&home).join(rest)
    } else {
        PathBuf::from(&expanded)
    };
    if p.is_absolute() {
        p
    } else {
        desktop_dir().join(p)
    }
}

pub fn ok_text(s: impl Into<String>) -> Value {
    json!({ "content": [{ "type": "text", "text": s.into() }] })
}

pub fn ok_json(v: Value) -> Value {
    // MCP CallToolResult for structured data: content text + structuredContent when object
    let text = serde_json::to_string(&v).unwrap_or_else(|_| "null".to_string());
    let mut obj = serde_json::Map::new();
    obj.insert("content".to_string(), json!([{ "type": "text", "text": text }]));
    if v.is_object() {
        obj.insert("structuredContent".to_string(), v);
    }
    Value::Object(obj)
}

pub fn truncate_middle(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars || max_chars < 64 {
        return s.to_string();
    }
    let head = max_chars * 2 / 5;
    let tail = max_chars * 3 / 5;
    let mut out: String = chars[..head].iter().collect();
    out.push_str(&format!("\n... [中间截断，原长度 {} 字符] ...\n", chars.len()));
    out.extend(chars[chars.len() - tail..].iter());
    out
}

pub fn run_capture_command(exe: &str, args: &[String], timeout: Option<std::time::Duration>) -> (String, Option<i32>, bool) {
    use std::process::{Command, Stdio};
    use std::io::Read;
    let mut cmd = Command::new(exe);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return (format!("启动失败: {e}"), None, false),
    };
    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();
    let out_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(ref mut p) = stdout_pipe {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    });
    let err_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(ref mut p) = stderr_pipe {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    });
    let mut timed_out = false;
    let status = match timeout {
        Some(dur) => {
            let start = std::time::Instant::now();
            loop {
                match child.try_wait() {
                    Ok(Some(s)) => break Some(s),
                    Ok(None) => {
                        if start.elapsed() >= dur {
                            let _ = child.kill();
                            timed_out = true;
                            let _ = child.wait();
                            break Some(std::process::ExitStatus::default());
                        }
                        std::thread::sleep(std::time::Duration::from_millis(30));
                    }
                    Err(_) => break None,
                }
            }
        }
        None => child.wait().ok(),
    };
    let out_bytes = out_handle.join().unwrap_or_default();
    let err_bytes = err_handle.join().unwrap_or_default();
    let mut text = String::from_utf8_lossy(&out_bytes).to_string();
    let err_text = String::from_utf8_lossy(&err_bytes).to_string();
    if !err_text.trim().is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&err_text);
    }
    (text, status.and_then(|s| s.code()), timed_out)
}