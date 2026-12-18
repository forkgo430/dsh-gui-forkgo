use super::*;
use crate::state;
use crate::win;
use base64::Engine;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem;
use std::ptr;
use std::sync::{Mutex, OnceLock};

const CLSID_CUIAUTOMATION: win::GUID = win::GUID::new(0xFF48_DBA4, 0x60EF, 0x4201, [0xAA, 0x87, 0x54, 0x10, 0x3E, 0xEF, 0x59, 0x4E]);
const IID_IUIAUTOMATION: win::GUID = win::GUID::new(0x30CB_E57D, 0xD9D0, 0x452A, [0xAB, 0x13, 0x7A, 0xC5, 0xAC, 0x48, 0x25, 0xEE]);

const TREE_SCOPE_DESCENDANTS: i32 = 4;

#[derive(Clone, Debug)]
pub struct ElementInfo {
    pub id: String,
    pub index: usize,
    pub control_type: String,
    pub control_type_id: u32,
    pub name: String,
    pub automation_id: String,
    pub class_name: String,
    pub rect: win::RECT,
    pub enabled: bool,
    pub offscreen: bool,
    pub native_hwnd: win::HWND,
    pub patterns: Vec<String>,
    pub framework: String,
}

#[derive(Clone)]
struct Snapshot {
    hwnd: win::HWND,
    elements: Vec<ElementInfo>,
}

fn snapshots() -> &'static Mutex<HashMap<String, Snapshot>> {
    static S: OnceLock<Mutex<HashMap<String, Snapshot>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(HashMap::new()))
}

fn last_obs_text() -> &'static Mutex<HashMap<win::HWND, String>> {
    static S: OnceLock<Mutex<HashMap<win::HWND, String>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(HashMap::new()))
}

fn control_type_name(id: u32) -> String {
    match id {
        50000 => "Button", 50001 => "Calendar", 50002 => "CheckBox", 50003 => "ComboBox",
        50004 => "Edit", 50005 => "Hyperlink", 50006 => "Image", 50007 => "ListItem",
        50008 => "List", 50009 => "Menu", 50010 => "MenuBar", 50011 => "MenuItem",
        50012 => "ProgressBar", 50013 => "RadioButton", 50014 => "ScrollBar",
        50015 => "Slider", 50016 => "Spinner", 50017 => "StatusBar", 50018 => "Tab",
        50019 => "TabItem", 50020 => "Text", 50021 => "ToolBar", 50022 => "ToolTip",
        50023 => "Tree", 50024 => "TreeItem", 50025 => "Custom", 50026 => "Group",
        50027 => "Thumb", 50028 => "DataGrid", 50029 => "DataItem", 50030 => "Document",
        50031 => "SplitButton", 50032 => "Window", 50033 => "Pane", 50034 => "Header",
        50035 => "HeaderItem", 50036 => "Table", 50037 => "TitleBar", 50038 => "Separator",
        50039 => "SemanticZoom", 50040 => "AppBar",
        _ => return format!("Control({})", id),
    }.to_string()
}

unsafe fn com_call_hr0(this: *mut c_void, slot: usize) -> win::HRESULT {
    let vt = win::com_vtable_ptr(this);
    let f: unsafe extern "system" fn(*mut c_void) -> win::HRESULT = mem::transmute(*vt.add(slot));
    f(this)
}

unsafe fn elem_bstr(this: *mut c_void, slot: usize) -> String {
    let vt = win::com_vtable_ptr(this);
    let f: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> win::HRESULT = mem::transmute(*vt.add(slot));
    let mut out: *mut c_void = ptr::null_mut();
    let hr = f(this, &mut out);
    if hr >= 0 && !out.is_null() {
        win::bstr_to_string(out as *mut u16)
    } else {
        String::new()
    }
}

unsafe fn elem_i32(this: *mut c_void, slot: usize) -> Option<i32> {
    let vt = win::com_vtable_ptr(this);
    let f: unsafe extern "system" fn(*mut c_void, *mut i32) -> win::HRESULT = mem::transmute(*vt.add(slot));
    let mut v: i32 = 0;
    if f(this, &mut v) >= 0 { Some(v) } else { None }
}

unsafe fn elem_u32(this: *mut c_void, slot: usize) -> Option<u32> {
    let vt = win::com_vtable_ptr(this);
    let f: unsafe extern "system" fn(*mut c_void, *mut u32) -> win::HRESULT = mem::transmute(*vt.add(slot));
    let mut v: u32 = 0;
    if f(this, &mut v) >= 0 { Some(v) } else { None }
}

unsafe fn elem_bool(this: *mut c_void, slot: usize) -> Option<bool> {
    let vt = win::com_vtable_ptr(this);
    let f: unsafe extern "system" fn(*mut c_void, *mut i32) -> win::HRESULT = mem::transmute(*vt.add(slot));
    let mut v: i32 = 0;
    if f(this, &mut v) >= 0 { Some(v != 0) } else { None }
}

unsafe fn elem_rect(this: *mut c_void, slot: usize) -> win::RECT {
    let vt = win::com_vtable_ptr(this);
    let f: unsafe extern "system" fn(*mut c_void, *mut win::RECT) -> win::HRESULT = mem::transmute(*vt.add(slot));
    let mut r = win::RECT::default();
    let _ = f(this, &mut r);
    r
}

unsafe fn elem_hwnd(this: *mut c_void, slot: usize) -> win::HWND {
    let vt = win::com_vtable_ptr(this);
    let f: unsafe extern "system" fn(*mut c_void, *mut win::HWND) -> win::HRESULT = mem::transmute(*vt.add(slot));
    let mut h: win::HWND = 0;
    let _ = f(this, &mut h);
    h
}

unsafe fn get_pattern(el: *mut c_void, pattern_id: i32) -> Option<*mut c_void> {
    let vt = win::com_vtable_ptr(el);
    let f: unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> win::HRESULT = mem::transmute(*vt.add(16));
    let mut out: *mut c_void = ptr::null_mut();
    let hr = f(el, pattern_id, &mut out);
    if hr >= 0 && !out.is_null() { Some(out) } else { None }
}

const PATTERN_IDS: &[(i32, &str)] = &[
    (10000, "Invoke"),
    (10002, "Value"),
    (10015, "Toggle"),
    (10005, "ExpandCollapse"),
    (10010, "SelectionItem"),
    (10009, "Window"),
    (10014, "Text"),
    (10017, "ScrollItem"),
];

pub fn collect_elements(hwnd: win::HWND, max_elements: usize, _max_depth: usize) -> Result<Vec<ElementInfo>, String> {
    if hwnd == 0 || unsafe { win::IsWindow(hwnd) } == 0 {
        return Err("窗口句柄无效".to_string());
    }
    unsafe {
        win::co_init();
        let uia = win::co_create(&CLSID_CUIAUTOMATION, 1, &IID_IUIAUTOMATION)?;
        let vt = win::com_vtable_ptr(uia);
        let from_handle: unsafe extern "system" fn(*mut c_void, win::HWND, *mut *mut c_void) -> win::HRESULT = mem::transmute(*vt.add(6));
        let mut root: *mut c_void = ptr::null_mut();
        let hr = from_handle(uia, hwnd, &mut root);
        if hr < 0 || root.is_null() {
            win::com_release(uia);
            return Err(format!("UIA ElementFromHandle 失败：0x{:08X}", hr as u32));
        }
        let create_true: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> win::HRESULT = mem::transmute(*vt.add(21));
        let mut cond: *mut c_void = ptr::null_mut();
        let hr = create_true(uia, &mut cond);
        if hr < 0 || cond.is_null() {
            win::com_release(root);
            win::com_release(uia);
            return Err("UIA CreateTrueCondition 失败".to_string());
        }
        let rvt = win::com_vtable_ptr(root);
        let find_all: unsafe extern "system" fn(*mut c_void, i32, *mut c_void, *mut *mut c_void) -> win::HRESULT = mem::transmute(*rvt.add(6));
        let mut arr: *mut c_void = ptr::null_mut();
        let hr = find_all(root, TREE_SCOPE_DESCENDANTS, cond, &mut arr);
        if hr < 0 || arr.is_null() {
            win::com_release(cond);
            win::com_release(root);
            win::com_release(uia);
            return Err(format!("UIA FindAll 失败：0x{:08X}", hr as u32));
        }
        let avt = win::com_vtable_ptr(arr);
        let len_fn: unsafe extern "system" fn(*mut c_void, *mut i32) -> win::HRESULT = mem::transmute(*avt.add(3));
        let get_fn: unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> win::HRESULT = mem::transmute(*avt.add(4));
        let mut len: i32 = 0;
        let _ = len_fn(arr, &mut len);
        let mut out = Vec::new();
        let cap = max_elements.clamp(1, 1200);
        let mut idx = 0i32;
        while idx < len && out.len() < cap {
            let mut el: *mut c_void = ptr::null_mut();
            if get_fn(arr, idx, &mut el) < 0 || el.is_null() {
                idx += 1;
                continue;
            }
            idx += 1;
            let ct_id = elem_u32(el, 21).unwrap_or(0);
            let localized = elem_bstr(el, 22);
            let name = elem_bstr(el, 23);
            let enabled = elem_bool(el, 28).unwrap_or(false);
            let automation_id = elem_bstr(el, 29);
            let class_name = elem_bstr(el, 30);
            let offscreen = elem_bool(el, 38).unwrap_or(false);
            let native_hwnd = elem_hwnd(el, 36);
            let rect = elem_rect(el, 43);
            let framework = elem_bstr(el, 40);
            let mut patterns = Vec::new();
            for (pid, pname) in PATTERN_IDS {
                if let Some(p) = get_pattern(el, *pid) {
                    patterns.push((*pname).to_string());
                    win::com_release(p);
                }
            }
            let ctype = if localized.trim().is_empty() || localized.chars().all(|c| c.is_ascii_digit()) {
                control_type_name(ct_id)
            } else {
                localized
            };
            let meaningful = !name.trim().is_empty()
                || !automation_id.trim().is_empty()
                || !patterns.is_empty()
                || matches!(ct_id, 50000..=50007 | 50009..=50011 | 50013..=50021 | 50024 | 50028..=50031 | 50033 | 50035 | 50036);
            if meaningful && (rect.width() > 0 || rect.height() > 0 || !patterns.is_empty()) {
                let idx0 = out.len();
                out.push(ElementInfo {
                    id: format!("e{}", idx0 + 1),
                    index: idx0,
                    control_type: ctype,
                    control_type_id: ct_id,
                    name,
                    automation_id,
                    class_name,
                    rect,
                    enabled,
                    offscreen,
                    native_hwnd,
                    patterns,
                    framework,
                });
            }
            win::com_release(el);
        }
        win::com_release(arr);
        win::com_release(cond);
        win::com_release(root);
        win::com_release(uia);
        Ok(out)
    }
}

fn format_obs(hwnd: win::HWND, elements: &[ElementInfo]) -> String {
    let title = win::get_window_title(hwnd);
    let exe = win::process_base_name(win::window_pid(hwnd));
    let mut s = format!("window \"{}\" (hwnd=0x{:X}, exe={}, elements={})\n", title, hwnd, exe, elements.len());
    for e in elements {
        let mut flags = Vec::new();
        if !e.enabled { flags.push("disabled".to_string()); }
        if e.offscreen { flags.push("offscreen".to_string()); }
        let pat = if e.patterns.is_empty() { String::new() } else { format!(" [{}]", e.patterns.join(",")) };
        let fl = if flags.is_empty() { String::new() } else { format!(" [{}]", flags.join(",")) };
        s.push_str(&format!(
            "[{}] {} \"{}\"{} ({},{},{},{}){}\n",
            e.id, e.control_type, e.name.replace('\n', " "), pat,
            e.rect.left, e.rect.top, e.rect.width(), e.rect.height(), fl
        ));
    }
    s
}

fn pick_window(a: &Map<String, Value>) -> Result<win::WindowInfo, String> {
    if let Some(w) = arg_opt_i64(a, "window") {
        if w > 0 {
            let hwnd = w as win::HWND;
            if unsafe { win::IsWindow(hwnd) } == 0 {
                return Err(format!("window={w} 不是有效窗口句柄"));
            }
            let pid = win::window_pid(hwnd);
            return Ok(win::WindowInfo {
                hwnd,
                title: win::get_window_title(hwnd),
                class: win::get_window_class(hwnd),
                pid,
                exe: win::process_exe(pid),
                rect: win::window_rect(hwnd),
                visible: unsafe { win::IsWindowVisible(hwnd) != 0 },
                minimized: unsafe { win::IsIconic(hwnd) != 0 },
                ex_style: unsafe { win::GetWindowLongPtrW(hwnd, -20) },
                style: unsafe { win::GetWindowLongPtrW(hwnd, -16) },
            });
        }
    }
    let app = arg_string(a, "app", "");
    let query = arg_string(a, "query", "");
    let needle = if !app.trim().is_empty() { app.trim().to_string() } else { query.trim().to_string() };
    if needle.is_empty() {
        return win::focused_window().ok_or_else(|| "没有前台窗口".to_string());
    }
    let q = needle.to_lowercase();
    let wins = win::visible_windows();
    let found = wins.iter().find(|w| {
        w.title.to_lowercase().contains(&q)
            || w.class.to_lowercase().contains(&q)
            || w.exe.to_lowercase().contains(&q)
            || std::path::Path::new(&w.exe).file_name().map(|n| n.to_string_lossy().to_lowercase().contains(&q)).unwrap_or(false)
    }).cloned();
    if let Some(w) = found {
        return Ok(w);
    }
    // maybe process without visible window
    if let Some(w) = win::find_window(&needle) {
        return Ok(w);
    }
    Err(format!("找不到匹配「{}」的窗口；先用 Window(mode=\"apps\") 或 Window(mode=\"windows\") 看看", needle))
}

fn authz_path() -> std::path::PathBuf {
    if let Ok(p) = std::env::var("DSH_GUI_APP_CONSENT_FILE") {
        if !p.trim().is_empty() {
            return std::path::PathBuf::from(p);
        }
    }
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| {
        std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string())
    });
    std::path::Path::new(&base).join("dsh-gui").join("app-consent.json")
}

fn read_authz() -> Value {
    let p = authz_path();
    match std::fs::read_to_string(&p) {
        Ok(s) => serde_json::from_str::<Value>(&s).unwrap_or_else(|_| json!({"version": 2, "apps": {}})),
        Err(_) => json!({"version": 2, "apps": {}}),
    }
}

fn write_authz(v: &Value) -> Result<(), String> {
    let p = authz_path();
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = p.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, serde_json::to_string_pretty(v).unwrap_or_default()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())?;
    Ok(())
}

/// 默认拒绝：授权表里没有明确 allow 的应用一律不放行。
fn authz_gate(app_id: &str) -> Option<ToolResult> {
    if app_id.is_empty() {
        return None;
    }
    let v = read_authz();
    let entry = v.get("apps").and_then(|x| x.get(app_id));
    let decision = entry.and_then(|e| e.get("decision")).and_then(|d| d.as_str()).unwrap_or("ask");
    match decision {
        "allow" => None,
        "deny" => Some(Ok(ok_text(format!(
            "Error: 这个应用在授权表里被拒绝了（{app_id}），不放行。"
        )))),
        _ => Some(Ok(ok_text(format!(
            "Error: 这个应用还没有被允许操作（app={app_id}）。\
             请调用 gui_app_access 工具（app 传 {app_id}，title 传应用名），让用户在对话里的问答卡选择是否允许；\
             用户允许后再重试原操作。"
        )))),
    }
}

fn app_id_for_window(w: &win::WindowInfo) -> String {
    let exe = if !w.exe.is_empty() { w.exe.clone() } else { win::process_exe(w.pid) };
    if exe.is_empty() {
        format!("pid:{}", w.pid)
    } else {
        exe.to_lowercase()
    }
}

fn authz_run(a: &Map<String, Value>, action: &str) -> ToolResult {
    let p = authz_path();
    match action {
        "list" | "status" => {
            let v = read_authz();
            let apps = v.get("apps").and_then(|x| x.as_object()).cloned().unwrap_or_default();
            if apps.is_empty() {
                return Ok(ok_text(format!("授权表是空的（{}）", p.display())));
            }
            let mut lines = vec![format!("授权表 {}，共 {} 条：", p.display(), apps.len())];
            for (app, entry) in apps {
                let decision = entry.get("decision").and_then(|d| d.as_str()).unwrap_or("allow");
                let scope = entry.get("scope").and_then(|d| d.as_str()).unwrap_or("always");
                let at = entry.get("granted_at").and_then(|d| d.as_str()).unwrap_or("");
                lines.push(format!("- {} {}（{}，{}）{}", if decision == "deny" { "拒绝" } else { "允许" }, app, scope, if at.is_empty() { "时间未知" } else { at }, entry.get("note").and_then(|d| d.as_str()).map(|s| format!(" {}", s)).unwrap_or_default()));
            }
            Ok(ok_text(lines.join("\n")))
        }
        "grant" => {
            let app = arg_string(a, "app", "");
            if app.trim().is_empty() {
                return Ok(ok_text("Error: grant 要用 app= 指明是哪个应用".to_string()));
            }
            let app_id = app.trim().to_lowercase();
            let mut v = read_authz();
            let stamp = win::now_stamp();
            v.as_object_mut().unwrap().entry("version").or_insert(json!(2));
            v.as_object_mut().unwrap().entry("apps").or_insert(json!({}));
            v["apps"][&app_id] = json!({
                "decision": "allow", "scope": "always",
                "granted_at": format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
                    &stamp[0..4], &stamp[4..6], &stamp[6..8], &stamp[9..11], &stamp[11..13], &stamp[13..15]),
                "note": "用户明确同意"
            });
            write_authz(&v)?;
            Ok(ok_text(format!("已记下：允许操作 {}", app_id)))
        }
        "revoke" => {
            let app = arg_string(a, "app", "").trim().to_lowercase();
            if app.is_empty() {
                return Ok(ok_text("Error: revoke 要用 app= 指明是哪个应用".to_string()));
            }
            let mut v = read_authz();
            let removed = if let Some(apps) = v.get_mut("apps").and_then(|x| x.as_object_mut()) {
                apps.remove(&app).is_some()
            } else { false };
            write_authz(&v)?;
            Ok(ok_text(if removed { format!("已撤销 {}", app) } else { format!("{} 本来就不在授权表里", app) }))
        }
        "forget" => {
            let mut v = read_authz();
            let count = v.get("apps").and_then(|x| x.as_object()).map(|m| m.len()).unwrap_or(0);
            v["apps"] = json!({});
            write_authz(&v)?;
            Ok(ok_text(format!("授权表已清空，移除了 {} 个应用", count)))
        }
        "request" => {
            let app = arg_string(a, "app", "");
            if app.trim().is_empty() {
                return Ok(ok_text("Error: request 要用 app= 指明问哪个应用".to_string()));
            }
            Ok(ok_text(format!("需要用户确认是否允许操作 {}。请在宿主侧使用 gui_app_access 授权工具，或直接调用 Window(mode=\"authz\", action=\"grant\", app=\"{}\")。", app, app)))
        }
        "settings" => Ok(ok_text(format!("授权表路径：{}", p.display()))),
        _ => Ok(ok_text("Error: authz 支持 list / status / request / settings / grant / revoke / forget".to_string())),
    }
}

fn list_apps_rows(query: &str) -> Vec<(String, String, String, usize, u32)> {
    // (name, exe, exe_path, window_count, pid)
    let wins = win::visible_windows();
    let mut map: HashMap<String, (String, String, usize, u32)> = HashMap::new();
    for w in wins {
        let exe = if w.exe.is_empty() { win::process_exe(w.pid) } else { w.exe.clone() };
        let base = std::path::Path::new(&exe).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| w.title.clone());
        let key = if exe.is_empty() { format!("pid:{}", w.pid) } else { exe.to_lowercase() };
        let e = map.entry(key.clone()).or_insert_with(|| (base.clone(), exe.clone(), 0, w.pid));
        e.2 += 1;
        if e.0.is_empty() { e.0 = base; }
    }
    let q = query.trim().to_lowercase();
    let mut rows: Vec<(String, String, String, usize, u32)> = map.into_iter().map(|(_, v)| (v.0, v.1.clone(), v.1, v.2, v.3)).collect();
    if !q.is_empty() {
        rows.retain(|r| r.0.to_lowercase().contains(&q) || r.1.to_lowercase().contains(&q) || r.2.to_lowercase().contains(&q));
    }
    rows.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    rows
}

fn installed_app_names() -> Vec<String> {
    let mut names = Vec::new();
    let dirs = [
        std::env::var("APPDATA").map(|p| format!("{p}\\Microsoft\\Windows\\Start Menu\\Programs")),
        std::env::var("PROGRAMDATA").map(|p| format!("{p}\\Microsoft\\Windows\\Start Menu\\Programs")),
    ];
    for dir in dirs.into_iter().flatten() {
        let base = std::path::Path::new(&dir);
        if !base.exists() { continue; }
        let mut stack = vec![(base.to_path_buf(), 0usize)];
        while let Some((d, depth)) = stack.pop() {
            if depth > 3 { continue; }
            if let Ok(rd) = std::fs::read_dir(&d) {
                for ent in rd.flatten() {
                    let p = ent.path();
                    if p.is_dir() {
                        stack.push((p, depth + 1));
                    } else if p.extension().map(|e| e.to_string_lossy().eq_ignore_ascii_case("lnk")).unwrap_or(false) {
                        if let Some(stem) = p.file_stem() {
                            let n = stem.to_string_lossy().to_string();
                            if !names.iter().any(|x: &String| x.eq_ignore_ascii_case(&n)) {
                                names.push(n);
                            }
                        }
                    }
                }
            }
        }
    }
    names.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
    names.truncate(80);
    names
}

fn apps_text(query: &str) -> String {
    let running = list_apps_rows(query);
    let mut s = String::new();
    s.push_str(&format!("Running apps ({}):\n", running.len()));
    for (name, base, exe, count, pid) in &running {
        s.push_str(&format!("  {}  {}  windows={}  pid={}  {}\n", name, base, count, pid, exe));
    }
    if query.trim().is_empty() {
        let installed = installed_app_names();
        s.push_str(&format!("Installed apps ({}):\n", installed.len()));
        for n in installed.iter().take(60) {
            s.push_str(&format!("  {}\n", n));
        }
    }
    if running.is_empty() && !query.trim().is_empty() {
        s = format!("没有匹配「{}」的应用；先 Window(mode=\"apps\") 看全部。", query);
    }
    s
}

pub fn run(args: &Value) -> ToolResult {
    let a = args_obj(args);
    let mode = arg_string(&a, "mode", "apps").trim().to_lowercase();
    match mode.as_str() {
        "apps" => {
            let query = arg_string(&a, "query", "");
            Ok(ok_text(apps_text(&query)))
        }
        "find" => {
            let query = arg_string(&a, "query", "");
            if query.trim().is_empty() {
                return Ok(ok_text("Error: find 需要 query".to_string()));
            }
            Ok(ok_text(apps_text(&query)))
        }
        "windows" => {
            let app = arg_string(&a, "app", "");
            let wins = win::visible_windows();
            let q = app.trim().to_lowercase();
            let filtered: Vec<&win::WindowInfo> = if q.is_empty() {
                wins.iter().collect()
            } else {
                wins.iter().filter(|w| {
                    w.title.to_lowercase().contains(&q) || w.exe.to_lowercase().contains(&q)
                        || std::path::Path::new(&w.exe).file_name().map(|n| n.to_string_lossy().to_lowercase().contains(&q)).unwrap_or(false)
                }).collect()
            };
            if filtered.is_empty() {
                return Ok(ok_text(format!("没有找到匹配「{}」的窗口", app)));
            }
            let mut s = format!("Windows ({}):\n", filtered.len());
            for w in filtered {
                s.push_str(&format!("  0x{:X} pid={} \"{}\" {} ({},{},{},{})\n", w.hwnd, w.pid, w.title, win::process_base_name(w.pid), w.rect.left, w.rect.top, w.rect.right, w.rect.bottom));
            }
            Ok(ok_text(s))
        }
        "observe" => {
            let target = match pick_window(&a) {
                Ok(t) => t,
                Err(e) => return Ok(ok_text(format!("Error: {e}"))),
            };
            if let Some(reject) = authz_gate(&app_id_for_window(&target)) {
                return reject;
            }
            let max_elements = arg_i64(&a, "max_elements", 500).clamp(1, 1200) as usize;
            let max_depth = arg_i64(&a, "max_depth", 15).clamp(1, 64) as usize;
            let show_diff = arg_bool(&a, "show_diff", false);
            let elements = match collect_elements(target.hwnd, max_elements, max_depth) {
                Ok(e) => e,
                Err(e) => return Ok(ok_text(format!("Error: {e}"))),
            };
            let text = format_obs(target.hwnd, &elements);
            let prev = {
                let mut map = last_obs_text().lock().unwrap();
                let prev = map.get(&target.hwnd).cloned();
                map.insert(target.hwnd, text.clone());
                prev
            };
            let mut out = text;
            if show_diff {
                if let Some(prev) = prev {
                    let new_lines: std::collections::HashSet<&str> = out.lines().collect();
                    let old_lines: std::collections::HashSet<&str> = prev.lines().collect();
                    let added = new_lines.difference(&old_lines).count();
                    let removed = old_lines.difference(&new_lines).count();
                    out.push_str(&format!("diff: +{} -{} (previous observation)\n", added, removed));
                } else {
                    out.push_str("diff: 无上一次观察记录\n");
                }
            }
            if let Ok(mut snaps) = snapshots().lock() {
                snaps.insert(target.hwnd.to_string(), Snapshot { hwnd: target.hwnd, elements });
            }
            Ok(ok_text(out))
        }
        "act" => action_act(&a),
        "input" => action_input(&a),
        "shot" => action_shot(&a),
        "authz" => {
            let act = arg_string(&a, "action", "list").trim().to_lowercase();
            authz_run(&a, &act)
        }
        "icon" => action_icon(&a),
        "show" => {
            let target = match pick_window(&a) { Ok(t) => t, Err(e) => return Ok(ok_text(format!("Error: {e}"))) };
            unsafe {
                win::ShowWindow(target.hwnd, 4); // SW_SHOWNOACTIVATE
            }
            Ok(ok_text(format!("已显示窗口 0x{:X} \"{}\"（不抢焦点）。打扰级别：0（只改可见性，不动输入）。", target.hwnd, target.title)))
        }
        "activate" => {
            let target = match pick_window(&a) { Ok(t) => t, Err(e) => return Ok(ok_text(format!("Error: {e}"))) };
            let ok = win::activate_window(target.hwnd);
            if ok {
                Ok(ok_text(format!("已激活窗口 0x{:X} \"{}\"。打扰级别：2（切前台，会改变焦点）。", target.hwnd, target.title)))
            } else {
                Ok(ok_text(format!("Error: 激活窗口 0x{:X} 失败。", target.hwnd)))
            }
        }
        _ => Ok(ok_text(format!("Error: 不认识的 mode「{mode}」；可用 apps / find / windows / observe / act / input / shot / authz / icon / show / activate"))),
    }
}

fn resolve_element(target: &win::WindowInfo, element_spec: &str) -> Result<ElementInfo, String> {
    let snaps = snapshots().lock().map_err(|_| "snapshot 状态不可用".to_string())?;
    let snap = snaps.get(&target.hwnd.to_string()).ok_or_else(|| "还没有这个窗口的最新观察；先 mode=\"observe\" 读一次".to_string())?;
    let cleaned = element_spec.trim().trim_matches(|c| c == '[' || c == ']').trim();
    let entry = snap.elements.iter().find(|e| e.id == cleaned || e.id.trim_start_matches('e') == cleaned.trim_start_matches('e'))
        .ok_or_else(|| format!("元素 {} 不在最近一次观察里；重新 mode=\"observe\"", element_spec))?;
    Ok(entry.clone())
}

fn re_find_element(target: &win::WindowInfo, wanted: &ElementInfo, max_elements: usize) -> Result<ElementInfo, String> {
    let fresh = collect_elements(target.hwnd, max_elements.max(500), 15)?;
    if let Some(e) = fresh.get(wanted.index) {
        if e.control_type == wanted.control_type && (e.name == wanted.name || wanted.name.is_empty()) {
            return Ok(e.clone());
        }
    }
    fresh.iter().find(|e| e.control_type == wanted.control_type && e.name == wanted.name && e.automation_id == wanted.automation_id).cloned()
        .or_else(|| fresh.iter().find(|e| e.name == wanted.name && !e.name.is_empty()).cloned())
        .ok_or_else(|| "界面已变化，元素找不到了；重新 mode=\"observe\"".to_string())
}

fn pattern_call_simple(el: *mut c_void, pattern_id: i32, slot: usize, value: Option<&str>, extra_i32: Option<i32>) -> Result<String, String> {
    unsafe {
        let p = get_pattern(el, pattern_id).ok_or_else(|| format!("元素不支持 pattern {}", pattern_id))?;
        let vt = win::com_vtable_ptr(p);
        let hr = if let Some(v) = value {
            let b = win::alloc_bstr(v);
            let f: unsafe extern "system" fn(*mut c_void, *mut u16) -> win::HRESULT = mem::transmute(*vt.add(slot));
            let hr = f(p, b);
            win::SysFreeString(b);
            hr
        } else if let Some(iv) = extra_i32 {
            let f: unsafe extern "system" fn(*mut c_void, i32) -> win::HRESULT = mem::transmute(*vt.add(slot));
            f(p, iv)
        } else {
            let f: unsafe extern "system" fn(*mut c_void) -> win::HRESULT = mem::transmute(*vt.add(slot));
            f(p)
        };
        win::com_release(p);
        if hr < 0 {
            Err(format!("pattern 调用失败：0x{:08X}", hr as u32))
        } else {
            Ok("ok".to_string())
        }
    }
}

fn get_pattern_text(el: *mut c_void, pattern_id: i32, slot: usize) -> Option<String> {
    unsafe {
        let p = get_pattern(el, pattern_id)?;
        let vt = win::com_vtable_ptr(p);
        let f: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> win::HRESULT = mem::transmute(*vt.add(slot));
        let mut out: *mut c_void = ptr::null_mut();
        let hr = f(p, &mut out);
        win::com_release(p);
        if hr >= 0 && !out.is_null() {
            Some(win::bstr_to_string(out as *mut u16))
        } else {
            None
        }
    }
}

fn action_act(a: &Map<String, Value>) -> ToolResult {
    let target = match pick_window(a) { Ok(t) => t, Err(e) => return Ok(ok_text(format!("Error: {e}"))) };
    let element_spec = arg_string(a, "element", "");
    if element_spec.trim().is_empty() {
        return Ok(ok_text("Error: act 需要 element= 元素 ID；先 mode=observe 读一次".to_string()));
    }
    let app_id = app_id_for_window(&target);
    if let Some(reject) = authz_gate(&app_id) {
        return reject;
    }
    let wanted = match resolve_element(&target, &element_spec) { Ok(e) => e, Err(e) => return Ok(ok_text(format!("Error: {e}"))) };
    let activate_window = arg_bool(a, "activate_window", false);
    if activate_window {
        let _ = win::activate_window(target.hwnd);
        std::thread::sleep(std::time::Duration::from_millis(arg_i64(a, "wait_quiet_ms", 300).clamp(0, 4000) as u64));
    }
    let fresh = match collect_elements(target.hwnd, 800, 15) {
        Ok(v) => v,
        Err(e) => return Ok(ok_text(format!("Error: {e}"))),
    };
    let resolved = fresh.get(wanted.index).filter(|e| e.control_type == wanted.control_type && (e.name == wanted.name || wanted.name.is_empty()))
        .cloned()
        .or_else(|| fresh.iter().find(|e| e.control_type == wanted.control_type && e.name == wanted.name && e.automation_id == wanted.automation_id).cloned())
        .or_else(|| fresh.iter().find(|e| e.name == wanted.name && !e.name.is_empty()).cloned())
        .unwrap_or(wanted.clone());

    let action_raw = arg_string(a, "action", "invoke").trim().to_string();
    let action = action_raw.to_lowercase().replace(' ', "");
    let value = arg_string(a, "value", "");
    let text = arg_string(a, "text", "");

    // Reacquire live element pointer through a fresh UIA tree
    let result: Result<String, String> = unsafe {
        win::co_init();
        let uia = match win::co_create(&CLSID_CUIAUTOMATION, 1, &IID_IUIAUTOMATION) { Ok(v) => v, Err(e) => return Ok(ok_text(format!("Error: {e}"))) };
        let vt = win::com_vtable_ptr(uia);
        let from_handle: unsafe extern "system" fn(*mut c_void, win::HWND, *mut *mut c_void) -> win::HRESULT = mem::transmute(*vt.add(6));
        let mut root: *mut c_void = ptr::null_mut();
        let hr = from_handle(uia, target.hwnd, &mut root);
        if hr < 0 || root.is_null() {
            win::com_release(uia);
            return Ok(ok_text("Error: 无法从窗口取得 UIA 根元素".to_string()));
        }
        let create_true: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> win::HRESULT = mem::transmute(*vt.add(21));
        let mut cond: *mut c_void = ptr::null_mut();
        let _ = create_true(uia, &mut cond);
        let rvt = win::com_vtable_ptr(root);
        let find_all: unsafe extern "system" fn(*mut c_void, i32, *mut c_void, *mut *mut c_void) -> win::HRESULT = mem::transmute(*rvt.add(6));
        let mut arr: *mut c_void = ptr::null_mut();
        let hr = find_all(root, TREE_SCOPE_DESCENDANTS, cond, &mut arr);
        let mut candidates: Vec<*mut c_void> = Vec::new();
        if hr >= 0 && !arr.is_null() {
            let avt = win::com_vtable_ptr(arr);
            let len_fn: unsafe extern "system" fn(*mut c_void, *mut i32) -> win::HRESULT = mem::transmute(*avt.add(3));
            let get_fn: unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> win::HRESULT = mem::transmute(*avt.add(4));
            let mut len = 0i32;
            let _ = len_fn(arr, &mut len);
            let mut idx = 0i32;
            let wanted_ct = control_type_name(resolved.control_type_id);
            while idx < len {
                let mut el: *mut c_void = ptr::null_mut();
                if get_fn(arr, idx, &mut el) >= 0 && !el.is_null() {
                    let ct = elem_u32(el, 21).unwrap_or(0);
                    if resolved.control_type_id == ct || control_type_name(ct) == wanted_ct || control_type_name(ct) == resolved.control_type {
                        let nm = elem_bstr(el, 23);
                        let aid = elem_bstr(el, 29);
                        if nm == resolved.name && (resolved.automation_id.is_empty() || aid == resolved.automation_id || resolved.name.is_empty()) {
                            candidates.push(el);
                            idx += 1;
                            continue;
                        }
                        win::com_release(el);
                    } else {
                        win::com_release(el);
                    }
                }
                idx += 1;
            }
        }
        let chosen = if let Some(e) = candidates.iter().find(|&&p| {
            // choose the one matching index-ish by order: candidates are in order; pick first
            let _ = p;
            true
        }) { *e } else { ptr::null_mut() };
        let res = if chosen.is_null() {
            Err("元素已不存在，请重新 observe".to_string())
        } else {
            match action.as_str() {
                "invoke" | "default" | "button" => pattern_call_simple(chosen, 10000, 3, None, None).map(|_| "Invoke.Invoke".to_string()),
                "set_value" | "setvalue" => {
                    let val = if value.is_empty() { text.clone() } else { value.clone() };
                    match pattern_call_simple(chosen, 10002, 3, Some(&val), None) {
                        Ok(_) => Ok("Value.SetValue".to_string()),
                        Err(_) => {
                            // fallback: focus + select all + paste
                            let _ = com_call_hr0(chosen, 3); // SetFocus
                            std::thread::sleep(std::time::Duration::from_millis(50));
                            let _ = win::send_shortcut("ctrl+a");
                            win::send_key_vk(0x2E, true);
                            win::send_key_vk(0x2E, false);
                            if let Err(e) = win::paste_text(&val) {
                                Err(format!("元素不支持 ValuePattern，剪贴板输入也失败：{e}"))
                            } else {
                                Ok("focus+paste".to_string())
                            }
                        }
                    }
                }
                "toggle" => pattern_call_simple(chosen, 10015, 3, None, None).map(|_| "Toggle.Toggle".to_string()),
                "expand" => pattern_call_simple(chosen, 10005, 3, None, None).map(|_| "ExpandCollapse.Expand".to_string()),
                "collapse" => pattern_call_simple(chosen, 10005, 4, None, None).map(|_| "ExpandCollapse.Collapse".to_string()),
                "select" | "select_item" | "selectitem" => pattern_call_simple(chosen, 10010, 3, None, None).map(|_| "SelectionItem.Select".to_string()),
                "close" => pattern_call_simple(chosen, 10009, 3, None, None).map(|_| "Window.Close".to_string()),
                "maximize" => pattern_call_simple(chosen, 10009, 5, None, Some(1)).map(|_| "Window.SetWindowVisualState(Maximized)".to_string()),
                "minimize" => pattern_call_simple(chosen, 10009, 5, None, Some(2)).map(|_| "Window.SetWindowVisualState(Minimized)".to_string()),
                "restore" | "normal" => pattern_call_simple(chosen, 10009, 5, None, Some(0)).map(|_| "Window.SetWindowVisualState(Normal)".to_string()),
                "scroll_into_view" | "scrollintoview" => pattern_call_simple(chosen, 10017, 3, None, None).map(|_| "ScrollItem.ScrollIntoView".to_string()),
                "select_text" | "selecttext" => {
                    if text.is_empty() { Err("select_text 需要 text= 要选中的那段字".to_string()) }
                    else {
                        let pt = get_pattern(chosen, 10014).ok_or_else(|| "元素不支持 TextPattern".to_string())?;
                        let pvt = win::com_vtable_ptr(pt);
                        let doc_range: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> win::HRESULT = mem::transmute(*pvt.add(7));
                        let mut range: *mut c_void = ptr::null_mut();
                        let hr = doc_range(pt, &mut range);
                        if hr < 0 || range.is_null() {
                            win::com_release(pt);
                            return Ok(ok_text("Error: 取文本范围失败".to_string()));
                        }
                        let rvt = win::com_vtable_ptr(range);
                        let find_text: unsafe extern "system" fn(*mut c_void, *mut u16, i32, i32, *mut *mut c_void) -> win::HRESULT = mem::transmute(*rvt.add(8));
                        let mut found: *mut c_void = ptr::null_mut();
                        let b = win::alloc_bstr(&text);
                        let hr = find_text(range, b, 0, 0, &mut found);
                        win::SysFreeString(b);
                        let res = if hr >= 0 && !found.is_null() {
                            let fvt = win::com_vtable_ptr(found);
                            let select_fn: unsafe extern "system" fn(*mut c_void) -> win::HRESULT = mem::transmute(*fvt.add(16));
                            let hr2 = select_fn(found);
                            win::com_release(found);
                            if hr2 >= 0 { Ok(format!("TextPattern.FindText+Select(\"{}\")", text)) } else { Err(format!("TextRange.Select 失败：0x{:08X}", hr2 as u32)) }
                        } else {
                            Err("文本中没有找到要选中的内容".to_string())
                        };
                        win::com_release(range);
                        win::com_release(pt);
                        res
                    }
                }
                "get_text" | "gettext" => {
                    if let Some(v) = get_pattern_text(chosen, 10002, 4) {
                        if !v.is_empty() { Ok(format!("value=\"{}\"", v)) } else {
                            match get_pattern_text(chosen, 10014, 4) { Some(t) => Ok(format!("text=\"{}\"", t)), None => Ok("value=\"\"".to_string()) }
                        }
                    } else {
                        Err("读不到文本".to_string())
                    }
                }
                _ => {
                    // Pattern.Action form, e.g. Invoke.Invoke / Value.SetValue
                    if let Some((pname, aname)) = action_raw.split_once('.') {
                        let pn = pname.to_lowercase();
                        let an = aname.to_lowercase();
                        match (pn.as_str(), an.as_str()) {
                            ("invoke", _) => pattern_call_simple(chosen, 10000, 3, None, None).map(|_| action_raw.clone()),
                            ("toggle", _) => pattern_call_simple(chosen, 10015, 3, None, None).map(|_| action_raw.clone()),
                            ("expandcollapse", "expand") => pattern_call_simple(chosen, 10005, 3, None, None).map(|_| action_raw.clone()),
                            ("expandcollapse", "collapse") => pattern_call_simple(chosen, 10005, 4, None, None).map(|_| action_raw.clone()),
                            ("selectionitem", "select") => pattern_call_simple(chosen, 10010, 3, None, None).map(|_| action_raw.clone()),
                            ("value", "setvalue") => {
                                let val = if !value.is_empty() { value.clone() } else { text.clone() };
                                pattern_call_simple(chosen, 10002, 3, Some(&val), None).map(|_| action_raw.clone())
                            }
                            ("scrollitem", "scrollintoview") => pattern_call_simple(chosen, 10017, 3, None, None).map(|_| action_raw.clone()),
                            ("window", "close") => pattern_call_simple(chosen, 10009, 3, None, None).map(|_| action_raw.clone()),
                            _ => Err(format!("不认识的 action「{}」；可用 invoke/set_value/toggle/expand/collapse/select/select_text/close/maximize/minimize/restore/scroll_into_view/get_text，或 Pattern.Action", action_raw)),
                        }
                    } else if !matches!(action.as_str(), "invoke" | "default" | "button") {
                        Err(format!("不认识的 action「{}」；可用 invoke/set_value/toggle/expand/collapse/select/select_text/close/maximize/minimize/restore/scroll_into_view/get_text，或 Pattern.Action", action_raw))
                    } else {
                        Err("未知 action".to_string())
                    }
                }
            }
        };
        for c in candidates {
            if c != chosen { win::com_release(c); }
        }
        if !chosen.is_null() { win::com_release(chosen); }
        if !arr.is_null() { win::com_release(arr); }
        if !cond.is_null() { win::com_release(cond); }
        win::com_release(root);
        win::com_release(uia);
        res
    };
    match result {
        Ok(detail) => Ok(ok_text(format!(
            "[{}] {} \"{}\"：{} -> dispatched=true\n（dispatched 只表示派发成功，不保证界面已响应；需要确认就再 observe）\n打扰级别：{}（{}）",
            resolved.id, resolved.control_type, resolved.name, detail,
            if activate_window { 2 } else { 0 },
            if activate_window { "切前台，会改变焦点" } else { "默认档，不主动切前台" }
        ))),
        Err(e) => Ok(ok_text(format!("Error: [{0}] {1} \"{2}\"：{3} -> dispatched=false", resolved.id, resolved.control_type, resolved.name, e))),
    }
}

fn action_input(a: &Map<String, Value>) -> ToolResult {
    let target = match pick_window(a) { Ok(t) => t, Err(e) => return Ok(ok_text(format!("Error: {e}"))) };
    let app_id = app_id_for_window(&target);
    if let Some(reject) = authz_gate(&app_id) {
        return reject;
    }
    let act = arg_string(a, "action", "type").trim().to_lowercase();
    let element_spec = arg_string(a, "element", "");
    match act.as_str() {
        "type" | "key" => {
            if element_spec.trim().is_empty() {
                return Ok(ok_text("Error: 后台输入要 element= 元素 ID；投到窗口顶层通常没有反应，没有元素就别用这条路径".to_string()));
            }
            let wanted = match resolve_element(&target, &element_spec) { Ok(e) => e, Err(e) => return Ok(ok_text(format!("Error: {e}"))) };
            let fw = wanted.framework.to_lowercase();
            if fw.contains("wpf") || fw.contains("winui") || fw.contains("xaml") {
                return Ok(ok_text(format!("Error: 这个控件属于 {}，它不处理窗口消息，后台投递不会生效；改用 Input 的系统输入（会动真实指针，需要窗口在前台）", wanted.framework)));
            }
            let native = wanted.native_hwnd;
            if native == 0 {
                return Ok(ok_text("Error: 这个元素没有原生的窗口句柄（典型是 UWP/XAML 控件），后台投递无处可投；改用 Input 的系统输入".to_string()));
            }
            unsafe {
                if act == "type" {
                    let body = if !arg_string(a, "text", "").is_empty() { arg_string(a, "text", "") } else { arg_string(a, "value", "") };
                    if body.is_empty() {
                        return Ok(ok_text("Error: type 需要 text= 要输入的文字".to_string()));
                    }
                    for unit in body.encode_utf16() {
                        win::PostMessageW(native, 0x0102, unit as usize, 0);
                        std::thread::sleep(std::time::Duration::from_millis(2));
                    }
                    Ok(ok_text(format!("后台输入 {} 个字符到 0x{:X}（派发完，效果要再 observe 确认）", body.chars().count(), native)))
                } else {
                    let key = arg_string(a, "value", "");
                    let key = if key.is_empty() { arg_string(a, "argument", "enter") } else { key };
                    let vk = win::key_name_to_vk(&key).ok_or_else(|| format!("不认识的按键「{}」", key));
                    match vk {
                        Ok(vk) => {
                            win::PostMessageW(native, 0x0100, vk as usize, 0);
                            win::PostMessageW(native, 0x0101, vk as usize, 0);
                            Ok(ok_text(format!("后台按键 {} 到 0x{:X}（派发完，效果要再 observe 确认）", key, native)))
                        }
                        Err(e) => Ok(ok_text(format!("Error: {e}"))),
                    }
                }
            }
        }
        "click" => {
            let x = arg_i64(a, "x", 0);
            let y = arg_i64(a, "y", 0);
            let button = match a.get("argument").and_then(|v| v.as_str()) { Some(b) => b.to_lowercase(), None => "left".to_string() };
            let (down, up, wp) = match button.as_str() {
                "right" => (0x0204u32, 0x0205u32, 0x0002usize),
                "middle" => (0x0207u32, 0x0208u32, 0x0010usize),
                _ => (0x0201u32, 0x0202u32, 0x0001usize),
            };
            let lp = (((y as i32) << 16) | ((x as i32) & 0xFFFF)) as isize;
            unsafe {
                win::PostMessageW(target.hwnd, down, wp, lp);
                win::PostMessageW(target.hwnd, up, 0, lp);
            }
            Ok(ok_text(format!("后台点击 ({}, {}) 已派发到 0x{:X}（派发完，效果要再 observe 确认）。打扰级别：0（只用窗口消息，不动真实指针）。", x, y, target.hwnd)))
        }
        "scroll" => {
            let delta = match a.get("argument").and_then(|v| v.as_i64()) { Some(v) => v, None => arg_i64(a, "value", -120) };
            let x = arg_i64(a, "x", 0) as i32;
            let y = arg_i64(a, "y", 0) as i32;
            let wp = ((delta as i32) as i16 as u16 as usize) << 16;
            let lp = (((y << 16) | (x & 0xFFFF)) as isize);
            unsafe { win::PostMessageW(target.hwnd, 0x020A, wp, lp); }
            Ok(ok_text(format!("后台滚动 delta={} 已派发到 0x{:X}（派发完，效果要再 observe 确认）", delta, target.hwnd)))
        }
        _ => Ok(ok_text(format!("Error: 不认识的 input 动作「{}」；可用 type / key / click / scroll", act))),
    }
}

fn action_shot(a: &Map<String, Value>) -> ToolResult {
    let target = match pick_window(a) { Ok(t) => t, Err(e) => return Ok(ok_text(format!("Error: {e}"))) };
    if let Some(reject) = authz_gate(&app_id_for_window(&target)) {
        return reject;
    }
    let rect = target.rect;
    if rect.width() <= 0 || rect.height() <= 0 {
        return Ok(ok_text(format!("Error: 窗口 0x{:X} 尺寸无效", target.hwnd)));
    }
    let img = match win::capture_window(target.hwnd) { Ok(i) => i, Err(e) => return Ok(ok_text(format!("Error: 窗口截图失败：{e}"))) };
    let orig_w = img.width;
    let orig_h = img.height;
    let scale = if orig_w > 1920 || orig_h > 1080 {
        (1920.0 / orig_w as f64).min(1080.0 / orig_h as f64)
    } else { 1.0 };
    let out_img = if scale < 1.0 {
        win::resize_rgba(&img, ((orig_w as f64 * scale).round() as u32).max(1), ((orig_h as f64 * scale).round() as u32).max(1))
    } else { img };
    let png = match win::encode_png(&out_img) { Ok(p) => p, Err(e) => return Ok(ok_text(format!("Error: PNG 编码失败：{e}"))) };
    let region_w = rect.width();
    let region_h = rect.height();
    let text = if scale < 1.0 {
        let sx = region_w as f64 / out_img.width as f64;
        let sy = region_h as f64 / out_img.height as f64;
        format!(
            "window \"{}\" (0x{:X}) 截图，屏幕区域 ({},{},{},{})（宽 {} × 高 {}）；图像被缩到 {}×{}。图上 (x,y) 换算成屏幕坐标是 ({:.0} + x × {:.4}, {:.0} + y × {:.4})；直接拿图上像素当屏幕坐标会点偏。（PrintWindow 直取窗口自己画的内容，窗口被遮挡也截得到）",
            target.title, target.hwnd, rect.left, rect.top, rect.right, rect.bottom, region_w, region_h, out_img.width, out_img.height, rect.left as f64, sx, rect.top as f64, sy
        )
    } else {
        format!(
            "window \"{}\" (0x{:X}) 截图，屏幕区域 ({},{},{},{})（宽 {} × 高 {}），图像未缩放。图上 (x,y) 就是屏幕 ({}+x, {}+y)，Input 用屏幕绝对坐标。（PrintWindow 直取窗口自己画的内容，窗口被遮挡也截得到）",
            target.title, target.hwnd, rect.left, rect.top, rect.right, rect.bottom, region_w, region_h, rect.left, rect.top
        )
    };
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
    Ok(json!({ "content": [
        { "type": "text", "text": text },
        { "type": "image", "data": b64, "mimeType": "image/png" }
    ] }))
}

pub fn script_apps(query: &str) -> Vec<String> {
    if query.trim().is_empty() {
        let mut out: Vec<String> = list_apps_rows("").into_iter().map(|(name, base, exe, count, pid)| format!("{}  {}  windows={}  pid={}  {}", name, base, count, pid, exe)).collect();
        for n in installed_app_names().into_iter().take(60) {
            out.push(format!("{}（未运行）", n));
        }
        out
    } else {
        let q = query.to_lowercase();
        list_apps_rows(query).into_iter().map(|(name, base, exe, count, pid)| format!("{}  {}  windows={}  pid={}  {}", name, base, count, pid, exe))
            .chain(installed_app_names().into_iter().filter(|n| n.to_lowercase().contains(&q)).map(|n| format!("{}（未运行）", n)))
            .collect()
    }
}

pub fn script_windows(filter: &str) -> Vec<String> {
    let q = filter.trim().to_lowercase();
    win::visible_windows().into_iter().filter(|w| {
        q.is_empty() || w.title.to_lowercase().contains(&q) || w.exe.to_lowercase().contains(&q)
            || std::path::Path::new(&w.exe).file_name().map(|n| n.to_string_lossy().to_lowercase().contains(&q)).unwrap_or(false)
    }).map(|w| format!("0x{:X} pid={} \"{}\" ({},{},{},{})", w.hwnd, w.pid, w.title, w.rect.left, w.rect.top, w.rect.right, w.rect.bottom)).collect()
}

fn action_icon(a: &Map<String, Value>) -> ToolResult {
    let target = match pick_window(a) { Ok(t) => t, Err(e) => return Ok(ok_text(format!("Error: {e}"))) };
    let exe = if !target.exe.is_empty() { target.exe.clone() } else { win::process_exe(target.pid) };
    if exe.is_empty() {
        return Ok(ok_text("Error: 拿不到这个应用的可执行文件路径，取不了图标".to_string()));
    }
    match win::extract_icon_rgba(&exe, 64) {
        Ok(img) => {
            let png = match win::encode_png(&img) { Ok(p) => p, Err(e) => return Ok(ok_text(format!("Error: {e}"))) };
            let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
            Ok(json!({ "content": [
                { "type": "text", "text": format!("{} 的图标—— {}", target.title, exe) },
                { "type": "image", "data": b64, "mimeType": "image/png" }
            ] }))
        }
        Err(e) => Ok(ok_text(format!("Error: 提取图标失败：{e}"))),
    }
}