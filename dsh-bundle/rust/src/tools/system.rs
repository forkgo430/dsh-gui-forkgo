use super::*;
use crate::win;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn run(args: &Value) -> ToolResult {
    let a = args_obj(args);
    let mode = arg_string(&a, "mode", "").trim().to_lowercase();
    match mode.as_str() {
        "shell" => shell(&a),
        "reg_get" | "reg_set" | "reg_delete" | "reg_list" => registry(&a, &mode),
        "read" | "write" | "copy" | "move" | "delete" | "list" | "search" | "info" => fs_mode(&a, &mode),
        _ => Err(format!("未知 mode {mode:?}。可用：read / write / copy / move / delete / list / search / info / reg_get / reg_set / reg_delete / reg_list / shell")),
    }
}

fn registry(a: &Map<String, Value>, mode: &str) -> ToolResult {
    let path = arg_str(a, "path").ok_or_else(|| format!("mode={mode:?} 需要 path（注册表键路径，例如 HKCU:\\Software\\MyApp）"))?;
    let name = arg_str(a, "name");
    let value = arg_str(a, "value");
    let full = match &name {
        Some(n) if !n.trim().is_empty() => format!("{}\\{}", path.trim_end_matches('\\'), n.trim()),
        _ => path.clone(),
    };
    match mode {
        "reg_get" => {
            let n = name.ok_or_else(|| "mode=\"reg_get\" 需要 name（要读取的值名）".to_string())?;
            match win::reg_read_str(&full) {
                Ok(v) => Ok(ok_text(format!("{} = {}", n, v))),
                Err(e) => Err(e),
            }
        }
        "reg_set" => {
            let n = name.ok_or_else(|| "mode=\"reg_set\" 需要 name（要写入的值名）".to_string())?;
            let v = value.ok_or_else(|| "mode=\"reg_set\" 需要 value".to_string())?;
            let ty = arg_string(a, "type", "String");
            win::reg_write_value(&full, &v, &ty)?;
            Ok(ok_text(format!("已写入 {} ({}) = {}", n, ty, v)))
        }
        "reg_delete" => {
            if name.is_none() || name.as_deref().unwrap_or("").trim().is_empty() {
                win::reg_delete_value(&path)?;
                Ok(ok_text(format!("已删除注册表键 {}", path)))
            } else {
                win::reg_delete_value(&full)?;
                Ok(ok_text(format!("已删除注册表值 {}", full)))
            }
        }
        "reg_list" => {
            let text = win::reg_list(&path)?;
            Ok(ok_text(text))
        }
        _ => unreachable!(),
    }
}

fn decode_text(bytes: &[u8], encoding: &str) -> Result<String, String> {
    let enc = encoding.trim().to_lowercase();
    if enc.is_empty() || enc == "utf-8" || enc == "utf8" {
        return Ok(String::from_utf8_lossy(bytes).to_string());
    }
    if enc == "utf-16" || enc == "utf-16le" || enc == "utf16" || enc == "unicode" {
        let mut units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        if units.first() == Some(&0xFEFF) {
            units.remove(0);
        }
        return Ok(String::from_utf16_lossy(&units));
    }
    if enc == "utf-16be" {
        let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        return Ok(String::from_utf16_lossy(&units));
    }
    let cp: u32 = match enc.as_str() {
        "gbk" | "gb2312" | "gb18030" | "cp936" | "936" => 936,
        "ansi" | "mbcs" | "system" => 0,
        "big5" | "cp950" => 950,
        "shift-jis" | "shift_jis" | "sjis" | "cp932" => 932,
        "latin1" | "iso-8859-1" => 28591,
        _ => 65001,
    };
    unsafe {
        let n = win::MultiByteToWideChar(cp, 0, bytes.as_ptr(), bytes.len() as i32, std::ptr::null_mut(), 0);
        if n <= 0 {
            return Ok(String::from_utf8_lossy(bytes).to_string());
        }
        let mut buf = vec![0u16; n as usize];
        win::MultiByteToWideChar(cp, 0, bytes.as_ptr(), bytes.len() as i32, buf.as_mut_ptr(), n);
        Ok(String::from_utf16_lossy(&buf))
    }
}

fn encode_text(text: &str, encoding: &str) -> Result<Vec<u8>, String> {
    let enc = encoding.trim().to_lowercase();
    if enc.is_empty() || enc == "utf-8" || enc == "utf8" {
        return Ok(text.as_bytes().to_vec());
    }
    if enc == "utf-16" || enc == "utf-16le" || enc == "utf16" || enc == "unicode" {
        return Ok(text.encode_utf16().flat_map(|u| u.to_le_bytes()).collect());
    }
    let cp: u32 = match enc.as_str() {
        "gbk" | "gb2312" | "gb18030" | "cp936" | "936" => 936,
        "ansi" | "mbcs" | "system" => 0,
        "big5" | "cp950" => 950,
        "shift-jis" | "shift_jis" | "sjis" | "cp932" => 932,
        "latin1" | "iso-8859-1" => 28591,
        _ => 65001,
    };
    let units: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        let n = win::WideCharToMultiByte(cp, 0, units.as_ptr(), units.len() as i32, std::ptr::null_mut(), 0, std::ptr::null(), std::ptr::null_mut());
        if n <= 0 {
            return Ok(text.as_bytes().to_vec());
        }
        let mut buf = vec![0u8; n as usize];
        win::WideCharToMultiByte(cp, 0, units.as_ptr(), units.len() as i32, buf.as_mut_ptr(), n, std::ptr::null(), std::ptr::null_mut());
        Ok(buf)
    }
}

fn wildcard_match(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let n: Vec<char> = name.to_lowercase().chars().collect();
    let (mut pi, mut ni) = (0usize, 0usize);
    let (mut star, mut mark) = (usize::MAX, 0usize);
    while ni < n.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == n[ni]) {
            pi += 1;
            ni += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = pi;
            mark = ni;
            pi += 1;
        } else if star != usize::MAX {
            pi = star + 1;
            mark += 1;
            ni = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn walk_dir(dir: &Path, recursive: bool, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = fs::read_dir(dir) {
        for ent in rd.flatten() {
            let p = ent.path();
            out.push(p.clone());
            if recursive {
                if let Ok(ft) = ent.file_type() {
                    if ft.is_dir() {
                        walk_dir(&p, true, out);
                    }
                }
            }
        }
    }
}

fn fs_mode(a: &Map<String, Value>, mode: &str) -> ToolResult {
    let path_s = arg_str(a, "path").ok_or_else(|| format!("mode={mode:?} 需要 path（文件或目录路径；相对路径从桌面解析）"))?;
    let path = resolve_path(&path_s);
    let encoding = arg_string(a, "encoding", "utf-8");
    let recursive = arg_bool(a, "recursive", false);
    let append = arg_bool(a, "append", false);
    let overwrite = arg_bool(a, "overwrite", false);
    let show_hidden = arg_bool(a, "show_hidden", false);

    match mode {
        "read" => {
            let bytes = fs::read(&path).map_err(|e| format!("读取失败 {}: {e}", path.display()))?;
            let offset = arg_opt_i64(a, "offset").unwrap_or(0).max(0) as usize;
            let limit = arg_opt_i64(a, "limit").map(|n| n.max(0) as usize);
            // offset/limit interpreted as characters for text friendliness
            let text = decode_text(&bytes, &encoding)?;
            let chars: Vec<char> = text.chars().collect();
            let start = offset.min(chars.len());
            let end = match limit {
                Some(l) => (start + l).min(chars.len()),
                None => chars.len(),
            };
            Ok(ok_text(chars[start..end].iter().collect::<String>()))
        }
        "write" => {
            let content = arg_str(a, "content").ok_or_else(|| "mode=\"write\" 需要 content".to_string())?;
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() && !parent.exists() {
                    fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
                }
            }
            let bytes = encode_text(&content, &encoding)?;
            use std::io::Write;
            let mut f = fs::OpenOptions::new();
            f.create(true).write(true);
            if append {
                f.append(true);
            } else {
                f.truncate(true);
            }
            let mut file = f.open(&path).map_err(|e| format!("写入失败 {}: {e}", path.display()))?;
            file.write_all(&bytes).map_err(|e| format!("写入失败: {e}"))?;
            Ok(ok_text(format!("已{} {}（{} 字节）", if append { "追加" } else { "写入" }, path.display(), bytes.len())))
        }
        "copy" => {
            let dest_s = arg_str(a, "destination").ok_or_else(|| "mode=\"copy\" 需要 destination".to_string())?;
            let mut dest = resolve_path(&dest_s);
            if !path.exists() {
                return Err(format!("源路径不存在：{}", path.display()));
            }
            if dest.is_dir() {
                if let Some(name) = path.file_name() {
                    dest = dest.join(name);
                }
            }
            if dest.exists() && !overwrite {
                return Err(format!("目标已存在：{}（overwrite=true 才覆盖）", dest.display()));
            }
            if path.is_dir() {
                copy_dir(&path, &dest)?;
            } else {
                if let Some(parent) = dest.parent() {
                    fs::create_dir_all(parent).ok();
                }
                fs::copy(&path, &dest).map_err(|e| format!("复制失败: {e}"))?;
            }
            Ok(ok_text(format!("已复制 {} -> {}", path.display(), dest.display())))
        }
        "move" => {
            let dest_s = arg_str(a, "destination").ok_or_else(|| "mode=\"move\" 需要 destination".to_string())?;
            let mut dest = resolve_path(&dest_s);
            if !path.exists() {
                return Err(format!("源路径不存在：{}", path.display()));
            }
            if dest.is_dir() {
                if let Some(name) = path.file_name() {
                    dest = dest.join(name);
                }
            }
            if dest.exists() {
                if !overwrite {
                    return Err(format!("目标已存在：{}（overwrite=true 才覆盖）", dest.display()));
                }
                let _ = if dest.is_dir() { fs::remove_dir_all(&dest) } else { fs::remove_file(&dest) };
            }
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent).ok();
            }
            fs::rename(&path, &dest).or_else(|_| {
                if path.is_dir() {
                    copy_dir(&path, &dest).and_then(|_| fs::remove_dir_all(&path).map_err(|e| format!("{e}")))
                } else {
                    match fs::copy(&path, &dest) {
                        Ok(_) => fs::remove_file(&path).map(|_| ()).map_err(|e| format!("{e}")),
                        Err(e) => Err(format!("{e}")),
                    }
                }
            })?;
            Ok(ok_text(format!("已移动 {} -> {}", path.display(), dest.display())))
        }
        "delete" => {
            if !path.exists() && fs::symlink_metadata(&path).is_err() {
                return Err(format!("路径不存在：{}", path.display()));
            }
            let permanent = arg_bool(a, "permanent", false);
            if permanent {
                if path.is_dir() {
                    if recursive {
                        fs::remove_dir_all(&path).map_err(|e| format!("删除失败: {e}"))?;
                    } else {
                        fs::remove_dir(&path).map_err(|e| format!("删除失败（非空目录需要 recursive=true）: {e}"))?;
                    }
                } else {
                    fs::remove_file(&path).map_err(|e| format!("删除失败: {e}"))?;
                }
                Ok(ok_text(format!("已永久删除 {}", path.display())))
            } else {
                // Move to Recycle Bin via SHFileOperationW
                unsafe {
                    let mut from = win::os_wide(&path);
                    from.push(0); // double-null terminated
                    let mut op: win::SHFILEOPSTRUCTW = std::mem::zeroed();
                    op.w_func = 0x0003; // FO_DELETE
                    op.p_from = from.as_ptr();
                    op.f_flags = 0x0040 | 0x0010 | 0x0004 | 0x0002; // ALLOWUNDO | NOCONFIRMATION | SILENT | NOERRORUI
                    let rc = win::SHFileOperationW(&mut op);
                    if rc != 0 || op.f_any_operations_aborted != 0 {
                        return Err(format!("移到回收站失败（code {}）；可尝试 permanent=true", rc));
                    }
                }
                Ok(ok_text(format!("已移到回收站 {}", path.display())))
            }
        }
        "list" => {
            let pattern = arg_str(a, "pattern");
            let mut entries = Vec::new();
            walk_dir(&path, recursive, &mut entries);
            let mut rows: Vec<String> = Vec::new();
            for p in entries {
                let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                if !show_hidden && name.starts_with('.') {
                    continue;
                }
                if let Some(ref pat) = pattern {
                    if !wildcard_match(pat, &name) {
                        continue;
                    }
                }
                if let Ok(md) = fs::metadata(&p) {
                    let kind = if md.is_dir() { "DIR " } else { "FILE" };
                    let size = if md.is_dir() { 0 } else { md.len() };
                    let parent = if recursive {
                        p.parent().and_then(|x| x.strip_prefix(&path).ok()).map(|x| x.to_string_lossy().to_string()).unwrap_or_default()
                    } else {
                        String::new()
                    };
                    if recursive && !parent.is_empty() {
                        rows.push(format!("{} {:>10} {}\\{}", kind, size, parent, name));
                    } else {
                        rows.push(format!("{} {:>10} {}", kind, size, name));
                    }
                }
            }
            Ok(ok_text(format!("目录：{}\n{}", path.display(), rows.join("\n"))))
        }
        "search" => {
            let pattern = arg_str(a, "pattern").ok_or_else(|| "mode=\"search\" 需要 pattern".to_string())?;
            let mut entries = Vec::new();
            walk_dir(&path, recursive, &mut entries);
            let mut rows = Vec::new();
            for p in entries {
                let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                if wildcard_match(&pattern, &name) {
                    rows.push(p.to_string_lossy().to_string());
                }
            }
            let text = if rows.is_empty() {
                format!("未找到匹配 {} 的文件（目录 {}）", pattern, path.display())
            } else {
                format!("找到 {} 项：\n{}", rows.len(), rows.join("\n"))
            };
            Ok(ok_text(text))
        }
        "info" => {
            let md = fs::metadata(&path).map_err(|e| format!("读取信息失败 {}: {e}", path.display()))?;
            let modified = md.modified().ok().map(|t| {
                t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
            }).unwrap_or(0);
            let created = md.created().ok().map(|t| {
                t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
            }).unwrap_or(0);
            let text = format!(
                "路径: {}\n类型: {}\n大小: {} 字节\n只读: {}\n修改时间(unix): {}\n创建时间(unix): {}",
                path.display(),
                if md.is_dir() { "目录" } else { "文件" },
                md.len(),
                md.permissions().readonly(),
                modified,
                created
            );
            Ok(ok_text(text))
        }
        _ => Err(format!("未知 mode {mode:?}")),
    }
}

fn copy_dir(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("创建目录失败: {e}"))?;
    for ent in fs::read_dir(src).map_err(|e| format!("读取目录失败: {e}"))?.flatten() {
        let p = ent.path();
        let target = dst.join(ent.file_name());
        if p.is_dir() {
            copy_dir(&p, &target)?;
        } else {
            fs::copy(&p, &target).map_err(|e| format!("复制失败: {e}"))?;
        }
    }
    Ok(())
}

fn shell(a: &Map<String, Value>) -> ToolResult {
    let command = arg_str(a, "command").ok_or_else(|| "mode=\"shell\" 需要 command".to_string())?;
    let timeout = arg_i64(a, "timeout", 30).max(1) as u64;
    let max_output = arg_i64(a, "max_output", 20000).max(100) as usize;
    let (text, code, timed_out) = run_capture_command(
        "powershell.exe",
        &["-NoProfile".to_string(), "-NonInteractive".to_string(), "-Command".to_string(), command],
        Some(Duration::from_secs(timeout)),
    );
    let status_text = if timed_out {
        "timed out".to_string()
    } else {
        code.map(|c| c.to_string()).unwrap_or_else(|| "unknown".to_string())
    };
    Ok(ok_text(format!("Response: {}\nStatus Code: {}", truncate_middle(&text, max_output), status_text)))
}