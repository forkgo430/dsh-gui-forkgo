use super::*;
use crate::state;
use crate::win;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

fn held_keys() -> &'static Mutex<HashSet<u16>> {
    static S: OnceLock<Mutex<HashSet<u16>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(HashSet::new()))
}

fn resolve_point(a: &Map<String, Value>, prefix: &str) -> Result<(i32, i32), String> {
    let loc_key = format!("{prefix}loc");
    let label_key = format!("{prefix}label");
    if let Some(loc_val) = a.get(&loc_key).filter(|v| !v.is_null()) {
        let list = parse_i32_list_value(loc_val).ok_or_else(|| "loc 需要 [x, y]".to_string())?;
        if list.len() < 2 {
            return Err("loc 需要 [x, y]".to_string());
        }
        return Ok((list[0], list[1]));
    }
    if let Some(l) = arg_opt_i64(a, &label_key) {
        let map = state::labels().lock().map_err(|_| "label 状态不可用".to_string())?;
        if let Some(pt) = map.get(&(l as i32)) {
            return Ok(*pt);
        }
        return Err("这个 label 不存在：label 依赖最近一次 Screen(mode=\"full\") 生成的标注，请先调用 Screen(mode=\"full\")".to_string());
    }
    Err("需要 loc=[x,y] 或 label".to_string())
}

pub fn run(args: &Value) -> ToolResult {
    let a = args_obj(args);
    let action = arg_string(&a, "action", "").trim().to_lowercase();
    if !matches!(action.as_str(), "wait" | "wait_for" | "held") {
        super::control::ensure_control()?;
    }
    dispatch_action(&a, &action, 0)
}

fn dispatch_action(a: &Map<String, Value>, action: &str, depth: usize) -> ToolResult {
    match action {
        "click" => {
            let (x, y) = resolve_point(a, "")?;
            let button = arg_string(a, "button", "left");
            let clicks = arg_i64(a, "clicks", 1) as i32;
            let hold = arg_i64(a, "hold_ms", 0).max(0) as u64;
            win::mouse_click(x, y, &button, clicks, hold);
            Ok(ok_text(format!("Clicked {} at ({}, {}) x{}", button, x, y, clicks)))
        }
        "type" => action_type(a),
        "scroll" => {
            if a.get("loc").is_some() || a.get("label").is_some() {
                if let Ok((x, y)) = resolve_point(a, "") {
                    win::mouse_move_smooth(x, y);
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
            let direction = arg_string(a, "direction", "down").to_lowercase();
            let amount = arg_i64(a, "amount", 3) as i32;
            let times = arg_i64(a, "wheel_times", 1).max(1) as i32;
            let horizontal = matches!(direction.as_str(), "left" | "right" | "horizontal");
            let sign = if horizontal {
                if direction == "left" || direction == "right" { if direction == "right" { 1 } else { -1 } } else { 1 }
            } else if matches!(direction.as_str(), "up" | "top") { 1 } else { -1 };
            let delta = amount.abs().max(1) * 120 * times * sign;
            let flag = if horizontal { win::MOUSEEVENTF_HWHEEL } else { win::MOUSEEVENTF_WHEEL };
            win::send_mouse_event(flag, 0, 0, delta as u32);
            Ok(ok_text(format!("Scrolled {} x{} (amount {})", direction, times, amount)))
        }
        "move" => action_move(a),
        "shortcut" => {
            let sc = arg_string(a, "shortcut", "");
            if sc.trim().is_empty() {
                return Err("action=\"shortcut\" 需要 shortcut，例如 ctrl+c / win+r".to_string());
            }
            win::send_shortcut(&sc)?;
            Ok(ok_text(format!("Pressed shortcut {}", sc)))
        }
        "wait" => {
            let secs = if let Some(d) = a.get("duration") {
                match d {
                    Value::Number(n) => n.as_f64().unwrap_or(1.0),
                    Value::String(s) => s.trim().parse::<f64>().unwrap_or(1.0),
                    _ => 1.0,
                }
            } else {
                1.0
            };
            std::thread::sleep(Duration::from_secs_f64(secs.max(0.0).min(120.0)));
            Ok(ok_text(format!("Waited {:.2}s", secs.max(0.0))))
        }
        "wait_for" => action_wait_for(a),
        "multi_select" => action_multi_select(a),
        "multi_edit" => action_multi_edit(a),
        "mouse_down" | "mouse_up" => {
            let (x, y) = resolve_point(a, "").unwrap_or_else(|_| unsafe {
                let mut pt = win::POINT::default();
                win::GetCursorPos(&mut pt);
                (pt.x, pt.y)
            });
            win::mouse_move_smooth(x, y);
            if a.get("loc").is_some() || a.get("label").is_some() {
                std::thread::sleep(Duration::from_millis(20));
            }
            let button = arg_string(a, "button", "left");
            let down = action == "mouse_down";
            win::send_mouse_event(win::mouse_button_flags(&button, down), 0, 0, 0);
            Ok(ok_text(format!("{} {}", if down { "Mouse down" } else { "Mouse up" }, button)))
        }
        "key_down" | "key_up" => {
            let key = arg_string(a, "key", "");
            let vk = win::key_name_to_vk(&key).ok_or_else(|| format!("无法识别按键：{key}"))?;
            let down = action == "key_down";
            win::send_key_vk(vk, down);
            if let Ok(mut set) = held_keys().lock() {
                if down { set.insert(vk); } else { set.remove(&vk); }
            }
            Ok(ok_text(format!("{} {}", if down { "Key down" } else { "Key up" }, key)))
        }
        "held" => {
            let set = held_keys().lock().map_err(|_| "状态不可用".to_string())?;
            let arr: Vec<String> = set.iter().map(|v| format!("0x{:02X}", v)).collect();
            Ok(ok_text(format!("Held keys: [{}]", arr.join(", "))))
        }
        "release_all" => {
            let mut set = held_keys().lock().map_err(|_| "状态不可用".to_string())?;
            for vk in set.iter() {
                win::send_key_vk(*vk, false);
            }
            set.clear();
            // also release mouse buttons
            for flag in [win::MOUSEEVENTF_LEFTUP, win::MOUSEEVENTF_RIGHTUP, win::MOUSEEVENTF_MIDDLEUP] {
                win::send_mouse_event(flag, 0, 0, 0);
            }
            Ok(ok_text("Released all held keys and mouse buttons"))
        }
        "clipboard_get" => match win::clipboard_read() {
            win::ClipboardRead::Text(s) => Ok(ok_text(s)),
            win::ClipboardRead::Empty => Ok(ok_text("")),
            win::ClipboardRead::NonText => Err("剪贴板里没有纯文本可读（可能是图片、HTML 或文件）".to_string()),
            win::ClipboardRead::Unavailable(e) => Err(format!("读取剪贴板失败：{e}")),
        },
        "clipboard_set" => {
            let text = arg_string(a, "text", "");
            win::clipboard_set(&text)?;
            Ok(ok_text("Clipboard updated"))
        }
        "sequence" => action_sequence(a, depth),
        _ => Err(format!("未知 action {action:?}。可用：click / type / scroll / move / shortcut / wait / wait_for / multi_select / multi_edit / mouse_down / mouse_up / key_down / key_up / held / release_all / clipboard_get / clipboard_set / sequence")),
    }
}

fn action_type(a: &Map<String, Value>) -> ToolResult {
    if a.get("loc").is_some() || a.get("label").is_some() {
        let (x, y) = resolve_point(a, "")?;
        win::mouse_click(x, y, "left", 1, 0);
        std::thread::sleep(Duration::from_millis(40));
    }
    let clear = arg_bool(a, "clear", false);
    let text = arg_string(a, "text", "");
    let caret = arg_string(a, "caret_position", "idle").to_lowercase();
    if clear {
        let _ = win::send_shortcut("ctrl+a");
        std::thread::sleep(Duration::from_millis(30));
        win::send_key_vk(0x2E, true);
        win::send_key_vk(0x2E, false);
    } else if caret == "start" {
        let _ = win::send_shortcut("ctrl+home");
    } else if caret == "end" {
        let _ = win::send_shortcut("ctrl+end");
    }
    let mut note = String::new();
    if !text.is_empty() {
        if let Some(warn) = win::paste_text(&text).map_err(|e| format!("输入文字失败：{e}"))? {
            note = format!("（{warn}）");
        }
    }
    if arg_bool(a, "press_enter", false) {
        win::send_key_vk(0x0D, true);
        win::send_key_vk(0x0D, false);
    }
    Ok(ok_text(format!("Typed {} characters{}", text.chars().count(), note)))
}

fn action_move(a: &Map<String, Value>) -> ToolResult {
    let (x, y) = resolve_point(a, "")?;
    let to_x = arg_i64(a, "to_x", 0) as i32;
    let to_y = arg_i64(a, "to_y", 0) as i32;
    let drag = arg_bool(a, "drag", false) || to_x != 0 || to_y != 0;
    let duration = match a.get("duration") {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.3),
        Some(Value::String(s)) => s.trim().parse::<f64>().unwrap_or(0.3),
        _ => 0.3,
    }.max(0.0);
    let steps = arg_opt_i64(a, "drag_steps").map(|v| v.max(1) as i32).unwrap_or(20);
    win::mouse_move_smooth(x, y);
    if drag {
        let tx = if to_x != 0 { to_x } else { x };
        let ty = if to_y != 0 { to_y } else { y };
        std::thread::sleep(Duration::from_millis(40));
        win::send_mouse_event(win::MOUSEEVENTF_LEFTDOWN, 0, 0, 0);
        win::mouse_drag_path(x, y, tx, ty, steps, duration);
        win::send_mouse_event(win::MOUSEEVENTF_LEFTUP, 0, 0, 0);
        Ok(ok_text(format!("Dragged ({}, {}) -> ({}, {})", x, y, tx, ty)))
    } else {
        Ok(ok_text(format!("Moved cursor to ({}, {})", x, y)))
    }
}

fn collect_child_text(hwnd: win::HWND, out: &mut Vec<String>, limit: usize) {
    extern "system" fn cb(h: win::HWND, lp: win::LPARAM) -> win::BOOL {
        unsafe {
            let out = &mut *(lp as *mut (Vec<String>, usize));
            if out.0.len() < out.1 {
                let t = win::get_window_title(h);
                if !t.trim().is_empty() {
                    out.0.push(t);
                }
            }
        }
        1
    }
    let mut pair = (Vec::new(), limit);
    unsafe {
        win::EnumChildWindows(hwnd, cb, &mut pair as *mut _ as win::LPARAM);
    }
    for t in pair.0 {
        out.push(t);
    }
}

fn wait_window_title_exists(needle: &str) -> bool {
    let needle = needle.trim().to_lowercase();
    if needle.is_empty() {
        return false;
    }
    win::visible_windows()
        .iter()
        .take(200)
        .any(|w| w.title.to_lowercase().contains(&needle))
}

fn wait_text_exists(needle: &str, scope: Option<&str>) -> bool {
    let needle = needle.trim().to_lowercase();
    if needle.is_empty() {
        return false;
    }
    let scope = scope.map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty());
    for w in win::visible_windows().iter().take(200) {
        if let Some(ref scope) = scope {
            if !w.title.to_lowercase().contains(scope) {
                continue;
            }
        }
        if w.title.to_lowercase().contains(&needle) {
            return true;
        }
        let mut child_texts = Vec::new();
        collect_child_text(w.hwnd, &mut child_texts, 120);
        if child_texts.iter().any(|t| t.to_lowercase().contains(&needle)) {
            return true;
        }
    }
    false
}

fn wait_process_exists(spec: &str) -> bool {
    let spec = spec.trim().to_lowercase();
    if spec.is_empty() {
        return false;
    }
    if let Ok(pid) = spec.parse::<u32>() {
        return win::enumerate_processes().iter().any(|p| p.th32_process_id == pid);
    }
    let stem = spec.trim_end_matches(".exe");
    win::enumerate_processes().iter().any(|p| {
        let name = win::from_wide_buf(&p.sz_exe_file).to_lowercase();
        name == spec || name.trim_end_matches(".exe") == stem
    })
}

fn action_wait_for(a: &Map<String, Value>) -> ToolResult {
    let condition = arg_string(a, "condition", "").trim().to_lowercase();
    let text = arg_string(a, "text", "");
    let window_name = arg_string(a, "window_name", "");
    let process = arg_string(a, "process", "");
    let timeout = arg_f64(a, "timeout", 10.0).clamp(0.0, 120.0);
    let interval = match a.get("interval") {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.5),
        Some(Value::String(s)) => s.trim().parse::<f64>().unwrap_or(0.5),
        _ => 0.5,
    }.clamp(0.05, 5.0);
    if condition.is_empty() {
        return Err("action=\"wait_for\" 需要 condition：text_exists / active_window / element_exists / element_enabled / focused_element / window_closed / element_gone / process_exited".to_string());
    }
    if condition == "window_closed" && window_name.trim().is_empty() && text.trim().is_empty() {
        return Err("condition=\"window_closed\" 需要 window_name（或 text）".to_string());
    }
    if condition == "element_gone" && text.trim().is_empty() {
        return Err("condition=\"element_gone\" 需要 text：要等待消失的文字或控件文本".to_string());
    }
    if condition == "process_exited" && process.trim().is_empty() {
        return Err("condition=\"process_exited\" 需要 process：进程名或 PID".to_string());
    }
    let start = Instant::now();
    loop {
        let met = match condition.as_str() {
            "active_window" => {
                if window_name.is_empty() { false } else {
                    win::focused_window().map(|w| w.title.to_lowercase().contains(&window_name.to_lowercase())).unwrap_or(false)
                }
            }
            "text_exists" => {
                if text.is_empty() { false } else {
                    let needle = text.to_lowercase();
                    let windows = win::visible_windows();
                    let mut found = false;
                    for w in windows.iter().take(80) {
                        if w.title.to_lowercase().contains(&needle) {
                            found = true;
                            break;
                        }
                        let mut child_texts = Vec::new();
                        collect_child_text(w.hwnd, &mut child_texts, 80);
                        if child_texts.iter().any(|t| t.to_lowercase().contains(&needle)) {
                            found = true;
                            break;
                        }
                    }
                    found
                }
            }
            "focused_element" => {
                let f = win::focused_window();
                if let Some(w) = f {
                    if text.is_empty() { true } else if w.title.to_lowercase().contains(&text.to_lowercase()) { true } else {
                        let mut child_texts = Vec::new();
                        collect_child_text(w.hwnd, &mut child_texts, 120);
                        child_texts.iter().any(|t| t.to_lowercase().contains(&text.to_lowercase()))
                    }
                } else { false }
            }
            "element_exists" | "element_enabled" => {
                let target = if !window_name.is_empty() { window_name.as_str() } else { text.as_str() };
                if target.is_empty() { false } else {
                    let needle = target.to_lowercase();
                    let mut found = false;
                    for w in win::visible_windows().iter().take(80) {
                        if w.title.to_lowercase().contains(&needle) && (condition == "element_exists" || unsafe { win::IsWindowEnabled(w.hwnd) != 0 }) {
                            found = true;
                            break;
                        }
                        let mut child_texts = Vec::new();
                        collect_child_text(w.hwnd, &mut child_texts, 80);
                        if child_texts.iter().any(|t| t.to_lowercase().contains(&needle)) {
                            found = true;
                            break;
                        }
                    }
                    if condition == "element_enabled" && found && !text.is_empty() {
                        // If we matched a disabled window, IsWindowEnabled covers it; child matches approximated.
                    }
                    found
                }
            }
            "window_closed" => {
                let target = if !window_name.trim().is_empty() { window_name.as_str() } else { text.as_str() };
                !wait_window_title_exists(target)
            }
            "element_gone" => {
                let scope = if window_name.trim().is_empty() { None } else { Some(window_name.as_str()) };
                !wait_text_exists(&text, scope)
            }
            "process_exited" => !wait_process_exists(&process),
            _ => return Err(format!("不支持的 wait_for condition：{condition}")),
        };
        if met {
            return Ok(ok_text(format!("wait_for 条件满足：{}（{:.2}s）", condition, start.elapsed().as_secs_f64())));
        }
        if start.elapsed().as_secs_f64() >= timeout {
            return Ok(ok_text(format!("wait_for 超时（{:.1}s）：{}", timeout, condition)));
        }
        std::thread::sleep(Duration::from_secs_f64(interval));
    }
}

fn action_multi_select(a: &Map<String, Value>) -> ToolResult {
    let locs = a.get("locs").and_then(parse_i32_list_value);
    let labels: Vec<i64> = match a.get("labels") {
        Some(Value::Array(arr)) => arr.iter().filter_map(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))).collect(),
        Some(Value::String(s)) => s.split(|c| c == ',' || c == ' ').filter_map(|p| p.trim().parse().ok()).collect(),
        _ => vec![],
    };
    let press_ctrl = arg_bool(a, "press_ctrl", true);
    let mut points = Vec::new();
    if let Some(l) = locs {
        if l.len() >= 2 && l.len() % 2 == 0 {
            for i in (0..l.len()).step_by(2) { points.push((l[i], l[i + 1])); }
        } else if !l.is_empty() {
            return Err("locs 需要 [x1,y1,x2,y2,...]".to_string());
        }
    }
    if !labels.is_empty() {
        let map = state::labels().lock().map_err(|_| "label 状态不可用".to_string())?;
        for l in labels {
            if let Some(pt) = map.get(&(l as i32)) {
                points.push(*pt);
            } else {
                return Err(format!("label {} 不存在，请先 Screen(mode=\"full\")", l));
            }
        }
    }
    if points.is_empty() {
        return Err("multi_select 需要 locs 或 labels".to_string());
    }
    for (i, (x, y)) in points.iter().enumerate() {
        if i > 0 && press_ctrl {
            win::send_key_vk(0x11, true);
            std::thread::sleep(Duration::from_millis(20));
        }
        win::mouse_click(*x, *y, "left", 1, 0);
        if i > 0 && press_ctrl {
            win::send_key_vk(0x11, false);
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    Ok(ok_text(format!("Selected {} points", points.len())))
}

fn action_multi_edit(a: &Map<String, Value>) -> ToolResult {
    let text = arg_string(a, "text", "");
    let locs = a.get("locs").and_then(parse_i32_list_value);
    let labels: Vec<i64> = match a.get("labels") {
        Some(Value::Array(arr)) => arr.iter().filter_map(|v| v.as_i64()).collect(),
        Some(Value::String(s)) => s.split(|c| c == ',' || c == ' ').filter_map(|p| p.trim().parse().ok()).collect(),
        _ => vec![],
    };
    let mut points = Vec::new();
    if let Some(l) = locs {
        if l.len() >= 2 && l.len() % 2 == 0 {
            for i in (0..l.len()).step_by(2) { points.push((l[i], l[i + 1])); }
        }
    }
    if !labels.is_empty() {
        let map = state::labels().lock().map_err(|_| "label 状态不可用".to_string())?;
        for l in labels {
            if let Some(pt) = map.get(&(l as i32)) { points.push(*pt); }
        }
    }
    if points.is_empty() {
        return Err("multi_edit 需要 locs 或 labels".to_string());
    }
    let parts: Vec<&str> = text.split('\n').collect();
    for (i, (x, y)) in points.iter().enumerate() {
        win::mouse_click(*x, *y, "left", 1, 0);
        std::thread::sleep(Duration::from_millis(40));
        let _ = win::send_shortcut("ctrl+a");
        win::send_key_vk(0x2E, true);
        win::send_key_vk(0x2E, false);
        let val = parts.get(i).copied().unwrap_or("");
        if !val.is_empty() {
            win::paste_text(val)?;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    Ok(ok_text(format!("Edited {} fields", points.len())))
}

fn action_sequence(a: &Map<String, Value>, depth: usize) -> ToolResult {
    if depth > 2 {
        return Err("sequence 嵌套过深".to_string());
    }
    let steps_val = a.get("steps").ok_or_else(|| "action=\"sequence\" 需要 steps".to_string())?;
    let steps: Vec<Value> = match steps_val {
        Value::Array(arr) => arr.clone(),
        Value::String(s) => serde_json::from_str::<Value>(s).ok().and_then(|v| v.as_array().cloned()).ok_or_else(|| "steps 需要对象数组".to_string())?,
        _ => return Err("steps 需要对象数组".to_string()),
    };
    if steps.is_empty() {
        return Err("steps 不能为空".to_string());
    }
    if steps.len() > 24 {
        return Err(format!("sequence 最多 24 步，收到 {} 步", steps.len()));
    }
    let interval_ms = arg_i64(a, "interval", 120).max(0) as u64;
    // validate all first
    for (i, st) in steps.iter().enumerate() {
        let obj = st.as_object().ok_or_else(|| format!("第 {} 步不是对象", i + 1))?;
        let act = arg_string(obj, "action", "").trim().to_lowercase();
        if act.is_empty() {
            return Err(format!("第 {} 步缺 action", i + 1));
        }
        if !matches!(act.as_str(), "click" | "type" | "scroll" | "move" | "shortcut" | "wait" | "wait_for" | "mouse_down" | "mouse_up" | "key_down" | "key_up" | "release_all" | "clipboard_get" | "clipboard_set") {
            return Err(format!("第 {} 步的 action={:?} 不能放进 sequence", i + 1, act));
        }
    }
    let mut completed = 0usize;
    for (i, st) in steps.iter().enumerate() {
        if super::control::user_took_over() {
            return Ok(ok_text(format!(
                "sequence 在第 {} 步前停止：检测到用户自己操作了鼠标键盘，控制权已交还；已完成 {} 步，共 {} 步",
                i + 1, completed, steps.len()
            )));
        }
        let mut obj = st.as_object().cloned().unwrap_or_default();
        // inherit top-level defaults where not specified
        if !obj.contains_key("button") { if let Some(v) = a.get("button") { obj.insert("button".into(), v.clone()); } }
        if !obj.contains_key("duration") { if let Some(v) = a.get("duration") { obj.insert("duration".into(), v.clone()); } }
        let act = arg_string(&obj, "action", "").trim().to_lowercase();
        match dispatch_action(&obj, &act, depth + 1) {
            Ok(_) => {
                completed += 1;
                if i + 1 < steps.len() && interval_ms > 0 {
                    std::thread::sleep(Duration::from_millis(interval_ms));
                }
            }
            Err(e) => {
                return Err(format!("sequence 第 {} 步（{}）失败：{}；已完成 {} 步，共 {} 步", i + 1, act, e, completed, steps.len()));
            }
        }
    }
    Ok(ok_text(format!("sequence 完成：{}/{} 步", completed, steps.len())))
}