use super::*;
use crate::win;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

pub fn run(args: &Value) -> ToolResult {
    let a = args_obj(args);
    let mode = arg_string(&a, "mode", "list").trim().to_lowercase();
    match mode.as_str() {
        "list" => list_procs(&a),
        "launch" => launch(&a),
        "launch_executable" => launch_executable(&a),
        "resize" => resize(&a),
        "switch" => switch(&a),
        "kill" => kill(&a),
        _ => Err(format!("未知 mode {mode:?}。可用：launch / launch_executable / resize / switch / list / kill")),
    }
}

fn list_procs(a: &Map<String, Value>) -> ToolResult {
    let sort_by = arg_string(a, "sort_by", "memory").to_lowercase();
    let limit = arg_i64(a, "limit", 20);
    if limit < 1 {
        return Err(format!("limit 必须至少为 1，收到 {limit}"));
    }
    let name_filter = arg_str(a, "name").map(|s| s.to_lowercase());

    let p1 = win::enumerate_processes();
    let mut t1: HashMap<u32, (u64, u64)> = HashMap::new();
    for p in &p1 {
        if let Some(t) = win::process_times(p.th32_process_id) {
            t1.insert(p.th32_process_id, t);
        }
    }
    let start = Instant::now();
    std::thread::sleep(Duration::from_millis(250));
    let elapsed_ms = start.elapsed().as_millis().max(1) as f64;
    let ncpu = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
    let p2 = win::enumerate_processes();
    let mut rows: Vec<(u32, String, f64, f64)> = Vec::new();
    for p in &p2 {
        let pid = p.th32_process_id;
        if pid == 0 {
            continue;
        }
        let pname = win::from_wide_buf(&p.sz_exe_file);
        if let Some(ref f) = name_filter {
            if !pname.to_lowercase().contains(f) {
                continue;
            }
        }
        let mem_mb = win::process_memory(pid) as f64 / (1024.0 * 1024.0);
        let mut cpu = 0.0;
        if let (Some((k1, u1)), Some((k2, u2))) = (t1.get(&pid), win::process_times(pid)) {
            let delta = (k2 + u2).saturating_sub(*k1 + *u1) as f64; // 100ns units
            cpu = (delta / 10_000.0) / elapsed_ms * 100.0 / ncpu;
        }
        rows.push((pid, if pname.is_empty() { "Unknown".to_string() } else { pname }, cpu.max(0.0), mem_mb));
    }
    rows.sort_by(|a, b| match sort_by.as_str() {
        "cpu" => b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal),
        "name" => a.1.to_lowercase().cmp(&b.1.to_lowercase()),
        _ => b.3.partial_cmp(&a.3).unwrap_or(std::cmp::Ordering::Equal),
    });
    rows.truncate(limit as usize);
    if rows.is_empty() {
        return Ok(ok_text(format!("No processes found{}.", name_filter.map(|f| format!(" matching {f}")).unwrap_or_default())));
    }
    let mut out = format!("Processes ({} shown):\n{:<8} {:<28} {:>7} {:>12}\n", rows.len(), "PID", "Name", "CPU%", "Memory");
    out.push_str(&"-".repeat(60));
    out.push('\n');
    for (pid, name, cpu, mem) in &rows {
        out.push_str(&format!("{:<8} {:<28} {:>6.1}% {:>9.1} MB\n", pid, name, cpu, mem));
    }
    Ok(ok_text(out))
}

fn launch(a: &Map<String, Value>) -> ToolResult {
    let name = arg_str(a, "name").ok_or_else(|| "mode=\"launch\" 需要 name".to_string())?;
    let args_list = arg_str_list(a, "args").unwrap_or_default();
    let params = args_list.iter().map(|x| win::quote_arg(x)).collect::<Vec<_>>().join(" ");
    let cwd = arg_str(a, "cwd");
    win::shell_execute(&name, &params, cwd.as_deref())?;
    Ok(ok_text(format!("Launched {name}")))
}

fn launch_executable(a: &Map<String, Value>) -> ToolResult {
    let executable = arg_str(a, "executable").ok_or_else(|| "mode=\"launch_executable\" 需要 executable".to_string())?;
    let args_list = arg_str_list(a, "args").unwrap_or_default();
    let cwd = arg_str(a, "cwd");
    let pid = win::spawn_process(&executable, &args_list, cwd.as_deref())?;
    Ok(ok_json(json!({
        "pid": pid,
        "executable": executable,
        "args": args_list,
        "cwd": cwd.unwrap_or_default()
    })))
}

fn resize(a: &Map<String, Value>) -> ToolResult {
    let name = arg_str(a, "name").unwrap_or_default();
    let loc = arg_i32_list(a, "window_loc").ok_or_else(|| "mode=\"resize\" 需要 window_loc=[x,y]".to_string())?;
    let size = arg_i32_list(a, "window_size").ok_or_else(|| "mode=\"resize\" 需要 window_size=[w,h]".to_string())?;
    if loc.len() < 2 || size.len() < 2 {
        return Err("window_loc 和 window_size 都需要两个整数".to_string());
    }
    let win_info = if name.trim().is_empty() {
        win::focused_window().ok_or_else(|| "没有前台窗口".to_string())?
    } else {
        win::find_window(&name).ok_or_else(|| format!("找不到窗口：{name}"))?
    };
    unsafe {
        let ok = win::MoveWindow(win_info.hwnd, loc[0], loc[1], size[0].max(1), size[1].max(1), 1);
        if ok == 0 {
            return Err("调整窗口大小失败".to_string());
        }
    }
    Ok(ok_text(format!("Resized {} to {}x{} at ({}, {})", win_info.title, size[0], size[1], loc[0], loc[1])))
}

fn switch(a: &Map<String, Value>) -> ToolResult {
    let name = arg_str(a, "name").ok_or_else(|| "mode=\"switch\" 需要 name".to_string())?;
    let win_info = win::find_window(&name).ok_or_else(|| format!("找不到窗口：{name}"))?;
    let ok = win::activate_window(win_info.hwnd);
    Ok(ok_text(format!("{} 窗口：{} ({})", if ok { "已切换到" } else { "尝试切换" }, win_info.title, win_info.exe)))
}

const PROTECTED_STEMS: &[&str] = &[
    "smss", "csrss", "wininit", "winlogon", "services", "lsass", "lsaiso", "svchost", "fontdrvhost", "memory compression",
];

fn kill(a: &Map<String, Value>) -> ToolResult {
    let pid_opt = arg_opt_i64(a, "pid").map(|v| v as u32);
    let name = arg_str(a, "name");
    let procs = win::enumerate_processes();
    let target: (u32, String) = if let Some(pid) = pid_opt {
        let p = procs.iter().find(|p| p.th32_process_id == pid)
            .ok_or_else(|| format!("找不到进程 PID {pid}"))?;
        (pid, win::from_wide_buf(&p.sz_exe_file))
    } else if let Some(ref wanted) = name {
        let w = wanted.to_lowercase();
        let w_stem = w.trim_end_matches(".exe");
        let hits: Vec<&win::PROCESSENTRY32W> = procs.iter().filter(|p| {
            let pn = win::from_wide_buf(&p.sz_exe_file).to_lowercase();
            pn == w || pn.trim_end_matches(".exe") == w_stem
        }).collect();
        if hits.is_empty() {
            return Err(format!("找不到进程：{wanted}"));
        }
        if hits.len() > 1 {
            let list = hits.iter().map(|p| format!("{} ({})", p.th32_process_id, win::from_wide_buf(&p.sz_exe_file))).collect::<Vec<_>>().join(", ");
            return Err(format!("名称 {} 匹配了多个进程，请用 pid 指定：{}", wanted, list));
        }
        (hits[0].th32_process_id, win::from_wide_buf(&hits[0].sz_exe_file))
    } else {
        return Err("mode=\"kill\" 需要 pid 或 name".to_string());
    };
    let (pid, pname) = target;
    if pid <= 4 {
        return Err("PID 0/4 是系统伪进程，不能结束。".to_string());
    }
    let stem = pname.to_lowercase().trim_end_matches(".exe").to_string();
    if PROTECTED_STEMS.contains(&stem.as_str()) {
        return Err(format!("{} 是关键 Windows 进程，结束它会导致系统或桌面崩溃。", pname));
    }
    // protect self and ancestors
    unsafe {
        let self_pid = win::GetCurrentProcessId();
        let mut parent_map: HashMap<u32, u32> = HashMap::new();
        for p in &procs {
            parent_map.insert(p.th32_process_id, p.th32_parent_process_id);
        }
        let mut cur = self_pid;
        let mut ancestors = HashSet::new();
        for _ in 0..64 {
            ancestors.insert(cur);
            if let Some(&pp) = parent_map.get(&cur) {
                if pp == 0 || pp == cur || ancestors.contains(&pp) {
                    break;
                }
                cur = pp;
            } else {
                break;
            }
        }
        if ancestors.contains(&pid) {
            return Err("不能结束本服务、宿主或它们的祖先进程。".to_string());
        }
        let h = win::OpenProcess(0x0001, 0, pid); // PROCESS_TERMINATE
        if h == 0 {
            return Err(format!("无法打开进程 {}（PID {}）：权限不足或进程已退出", pname, pid));
        }
        let ok = win::TerminateProcess(h, 1);
        win::CloseHandle(h);
        if ok == 0 {
            return Err(format!("结束进程失败：{} (PID {})", pname, pid));
        }
    }
    Ok(ok_text(format!("Killed {} (PID {})", pname, pid)))
}