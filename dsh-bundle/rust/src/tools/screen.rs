use super::*;
use crate::state;
use crate::win;
use base64::Engine;
use serde_json::{json, Value};
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

fn rect_json(r: &win::RECT) -> Value {
    json!({
        "left": r.left, "top": r.top, "right": r.right, "bottom": r.bottom,
        "width": r.width(), "height": r.height()
    })
}

fn display_rows() -> Value {
    let monitors = win::list_monitors();
    let rows: Vec<Value> = monitors.iter().map(|m| {
        let scale = m.dpi as f64 / 96.0;
        json!({
            "index": m.index,
            "device": m.device,
            "primary": m.primary,
            "bounds": rect_json(&m.rect),
            "work_area": rect_json(&m.work),
            "resolution": format!("{}x{}", m.rect.width(), m.rect.height()),
            "orientation": if m.rect.width() >= m.rect.height() { "landscape" } else { "portrait" },
            "effective_dpi": m.dpi,
            "scale": (scale * 100.0).round() / 100.0
        })
    }).collect();
    Value::Array(rows)
}

fn hash_bytes(data: &[u8]) -> String {
    let mut h = DefaultHasher::new();
    data.hash(&mut h);
    format!("{:016x}", h.finish())
}

pub fn run(args: &Value) -> ToolResult {
    let a = args_obj(args);
    let mode = arg_string(&a, "mode", "full").trim().to_lowercase();
    if mode == "displays" {
        return Ok(ok_json(display_rows()));
    }
    if mode != "full" && mode != "fast" {
        return Err(format!("未知 mode {mode:?}。可用：full（控件树+图） / fast（只出图） / displays（显示器信息）"));
    }
    let fast = mode == "fast";
    let use_vision = fast || arg_bool(&a, "use_vision", false) || arg_str(&a, "save_path").map(|s| !s.is_empty()).unwrap_or(false);
    let use_annotation = a.get("use_annotation").map(|v| match v {
        Value::Null => !fast,
        Value::Bool(b) => *b,
        Value::String(s) => !matches!(s.trim().to_lowercase().as_str(), "false" | "0" | "no" | "off"),
        Value::Number(n) => n.as_i64().unwrap_or(1) != 0,
        _ => !fast,
    }).unwrap_or(!fast);
    let use_ui_tree = if fast { false } else { arg_bool(&a, "use_ui_tree", true) };
    let force_image = arg_bool(&a, "force_image", false);
    let save_path = arg_str(&a, "save_path");
    let display_sel = arg_i32_list(&a, "display");
    let region = arg_i32_list(&a, "region");
    let grid_w = arg_opt_i64(&a, "width_reference_line").map(|v| v as i32).filter(|v| *v > 0);
    let grid_h = arg_opt_i64(&a, "height_reference_line").map(|v| v as i32).filter(|v| *v > 0);
    let grid = match (grid_w, grid_h) {
        (Some(w), Some(h)) => Some((w, h)),
        _ => None,
    };

    let monitors = win::list_monitors();
    let virt = win::virtual_screen_rect();
    let cap_rect = if let Some(mut r) = region.clone() {
        if r.len() < 4 {
            return Err("region 需要 [left, top, right, bottom] 四个整数".to_string());
        }
        let rr = win::RECT { left: r[0], top: r[1], right: r[2], bottom: r[3] };
        if rr.right <= rr.left || rr.bottom <= rr.top {
            return Err("region 的 right/bottom 必须大于 left/top".to_string());
        }
        if rr.left < virt.left || rr.top < virt.top || rr.right > virt.right || rr.bottom > virt.bottom {
            return Err(format!(
                "region 超出虚拟桌面范围：region=({},{},{},{})，桌面=({},{},{},{})",
                rr.left, rr.top, rr.right, rr.bottom, virt.left, virt.top, virt.right, virt.bottom
            ));
        }
        rr
    } else if let Some(sel) = display_sel.clone() {
        if sel.is_empty() {
            win::RECT { left: virt.left, top: virt.top, right: virt.right, bottom: virt.bottom }
        } else {
            let mut chosen: Vec<&win::MonitorInfo> = Vec::new();
            for idx in &sel {
                if *idx < 0 || *idx as usize >= monitors.len() {
                    return Err(format!("display index {idx} 不存在（共 {} 个显示器）", monitors.len()));
                }
                chosen.push(&monitors[*idx as usize]);
            }
            let mut r = chosen[0].rect;
            for m in chosen.iter().skip(1) {
                r.left = r.left.min(m.rect.left);
                r.top = r.top.min(m.rect.top);
                r.right = r.right.max(m.rect.right);
                r.bottom = r.bottom.max(m.rect.bottom);
            }
            r
        }
    } else {
        win::RECT { left: virt.left, top: virt.top, right: virt.right, bottom: virt.bottom }
    };

    let captured = win::capture_region(cap_rect)?;
    let raw_hash = hash_bytes(&captured.rgba);
    let orig_w = captured.width;
    let orig_h = captured.height;

    // scale down to fit 1920x1080
    let max_w = 1920u32;
    let max_h = 1080u32;
    let scale = if orig_w > max_w || orig_h > max_h {
        (max_w as f64 / orig_w as f64).min(max_h as f64 / orig_h as f64)
    } else {
        1.0
    };
    let del_w = ((orig_w as f64 * scale).round() as u32).max(1);
    let del_h = ((orig_h as f64 * scale).round() as u32).max(1);
    let mut img = if scale < 1.0 {
        win::resize_rgba(&captured, del_w, del_h)
    } else {
        win::CapturedImage { width: orig_w, height: orig_h, rgba: captured.rgba.clone() }
    };

    // Windows & elements
    let windows = win::visible_windows();
    let focused = win::focused_window();

    let mut elements: Vec<window::ElementInfo> = Vec::new();
    let ui_tree_text = if use_ui_tree {
        let target_hwnd = focused.as_ref().map(|w| w.hwnd).or_else(|| windows.first().map(|w| w.hwnd));
        if let Some(hwnd) = target_hwnd {
            elements = window::collect_elements(hwnd, 120, 8).unwrap_or_default();
        }
        if elements.is_empty() {
            "UI Tree: （当前窗口没有可枚举的 UIA 元素）".to_string()
        } else {
            let mut s = String::from("UI Tree (active window):\n");
            for e in elements.iter().take(120) {
                s.push_str(&format!("  [{}] {} \"{}\" ({},{},{},{}){}\n",
                    e.id, e.control_type, e.name, e.rect.left, e.rect.top, e.rect.width(), e.rect.height(),
                    if e.enabled { "" } else { " [disabled]" }));
            }
            s
        }
    } else {
        String::new()
    };

    // Annotation & labels
    let mut render_labels: std::collections::HashMap<i32, (i32, i32)> = std::collections::HashMap::new();
    let mut label = 1i32;
    if use_annotation {
        let mut used_boxes: Vec<(i32, i32, i32, i32)> = Vec::new();
        for w in windows.iter().take(24) {
            let sx = (w.rect.left - cap_rect.left) as f64 * scale;
            let sy = (w.rect.top - cap_rect.top) as f64 * scale;
            let sw = w.rect.width() as f64 * scale;
            let sh = w.rect.height() as f64 * scale;
            let (bx, by, bw, bh) = (sx.round() as i32, sy.round() as i32, sw.round() as i32, sh.round() as i32);
            if bw < 4 || bh < 4 || bx >= img.width as i32 || by >= img.height as i32 || bx + bw <= 0 || by + bh <= 0 {
                continue;
            }
            let color = [
                (80 + (label * 53) % 150) as u8,
                (120 + (label * 97) % 110) as u8,
                (160 + (label * 31) % 90) as u8,
                255,
            ];
            win::draw_rect(&mut img, bx, by, bw, bh, color, 2);
            let cx = cap_rect.left + (w.rect.left + w.rect.width() / 2);
            let cy = cap_rect.top + (w.rect.top + w.rect.height() / 2);
            render_labels.insert(label, (cx, cy));
            used_boxes.push((bx, by, bw, bh));
            label += 1;
        }
        for e in elements.iter().take(60) {
            if !e.enabled || e.rect.width() <= 1 || e.rect.height() <= 1 {
                continue;
            }
            let sx = (e.rect.left - cap_rect.left) as f64 * scale;
            let sy = (e.rect.top - cap_rect.top) as f64 * scale;
            let sw = e.rect.width() as f64 * scale;
            let sh = e.rect.height() as f64 * scale;
            let (bx, by, bw, bh) = (sx.round() as i32, sy.round() as i32, sw.round() as i32, sh.round() as i32);
            if bw < 4 || bh < 4 || bx >= img.width as i32 || by >= img.height as i32 || bx + bw <= 0 || by + bh <= 0 {
                continue;
            }
            if used_boxes.iter().any(|b| b.0 == bx && b.1 == by) {
                continue;
            }
            let color = [
                (120 + (label * 41) % 120) as u8,
                (90 + (label * 73) % 140) as u8,
                (100 + (label * 111) % 130) as u8,
                255,
            ];
            win::draw_rect(&mut img, bx, by, bw, bh, color, 1);
            let cx = cap_rect.left + (e.rect.left + e.rect.width() / 2);
            let cy = cap_rect.top + (e.rect.top + e.rect.height() / 2);
            render_labels.insert(label, (cx, cy));
            label += 1;
            if label > 256 {
                break;
            }
        }
    } else {
        for (i, w) in windows.iter().take(64).enumerate() {
            render_labels.insert((i + 1) as i32, (w.rect.left + w.rect.width() / 2, w.rect.top + w.rect.height() / 2));
        }
    }
    if let Ok(mut guard) = state::labels().lock() {
        *guard = render_labels;
    }

    if let Some((gw, gh)) = grid {
        let gx = ((gw as f64 * scale).round() as i32).max(1);
        let gy = ((gh as f64 * scale).round() as i32).max(1);
        let color = [255, 80, 60, 130];
        let mut x = gx;
        while x < img.width as i32 {
            win::draw_line_v(&mut img, x, color);
            x += gx;
        }
        let mut y = gy;
        while y < img.height as i32 {
            win::draw_line_h(&mut img, y, color);
            y += gy;
        }
    }

    let png_bytes = win::encode_png(&img)?;

    // save_path never overwrites
    let mut saved_to: Option<String> = None;
    if let Some(sp) = save_path {
        let mut p = resolve_path(&sp);
        if p.exists() && p.is_dir() {
            p = p.join(format!("screenshot_{}.png", win::now_stamp()));
        }
        if p.exists() {
            return Err(format!("文件已存在，截图绝不覆盖已有文件：{}", p.display()));
        }
        if let Some(parent) = p.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| format!("创建截图目录失败: {e}"))?;
            }
        }
        fs::write(&p, &png_bytes).map_err(|e| format!("保存截图失败: {e}"))?;
        saved_to = Some(p.to_string_lossy().to_string());
    }

    // Frame dedupe bookkeeping
    let key = format!("{:?}|{:?}|{}|{:?}|{}", display_sel, region, use_annotation, grid, fast);
    let mut unchanged = false;
    let mut prev_attached = false;
    if let Ok(mut fs_map) = state::frame_state().lock() {
        if let Some(prev) = fs_map.get(&key) {
            unchanged = prev.digest == raw_hash;
            prev_attached = prev.attached;
        }
        if fs_map.len() >= 256 {
            if let Some(k) = fs_map.keys().next().cloned() {
                fs_map.remove(&k);
            }
        }
        fs_map.insert(key.clone(), state::FrameEntry { digest: raw_hash.clone(), attached: true });
    }
    let _ = prev_attached;

    let should_attach = use_vision && (!unchanged || force_image);

    let cursor = unsafe {
        let mut pt = win::POINT::default();
        win::GetCursorPos(&mut pt);
        pt
    };
    let mut text = String::new();
    text.push_str(&format!("Cursor Position: ({}, {})\n", cursor.x, cursor.y));
    text.push_str(&format!("Screenshot Size: {}x{}\n", orig_w, orig_h));
    text.push_str(&format!("Screenshot Origin: ({}, {})\n", cap_rect.left, cap_rect.top));
    if scale < 1.0 {
        text.push_str(&format!("Screenshot Coordinate Scale: {} (image is downscaled)\n", (1.0 / scale * 1_000_000.0).round() / 1_000_000.0));
        text.push_str(&format!("Coordinate Mapping: screen = origin + image_pixel / {}; UI tree coordinates are already screen coordinates.\n", (scale * 1_000_000.0).round() / 1_000_000.0));
    } else if cap_rect.left != 0 || cap_rect.top != 0 {
        text.push_str("Coordinate Mapping: screen = origin + image_pixel; UI tree coordinates are already screen coordinates.\n");
    } else {
        text.push_str("Coordinate Mapping: image pixel = screen pixel; UI tree coordinates are already screen coordinates.\n");
    }
    let vis: Vec<String> = monitors.iter().map(|m| {
        format!("{}:{} ({},{},{},{}){}", m.index, m.device, m.rect.left, m.rect.top, m.rect.right, m.rect.bottom, if m.primary { " primary" } else { "" })
    }).collect();
    text.push_str(&format!("Visible Displays: {}\n", vis.join(" | ")));
    if let Some(sel) = &display_sel {
        text.push_str(&format!("Selected Displays: {:?}\n", sel));
    }
    text.push_str(&format!("Screenshot Region: ({}, {}, {}, {})\n", cap_rect.left, cap_rect.top, cap_rect.right, cap_rect.bottom));
    text.push_str("Screenshot Backend: GDI\n");
    if let Some(p) = &saved_to {
        text.push_str(&format!("Saved To: {}\n", p));
    }
    if let Some(f) = &focused {
        text.push_str(&format!("Focused Window: 0x{:X} \"{}\" ({})\n", f.hwnd, f.title, f.exe));
    }
    if fast {
        text.push_str("Opened Windows: Not listed: mode=\"fast\" skips window enumeration. Use Screen with mode=\"full\" for windows.\n");
    } else {
        text.push_str(&format!("Opened Windows ({}):\n", windows.len()));
        for (i, w) in windows.iter().take(40).enumerate() {
            text.push_str(&format!("  [{}] 0x{:X} pid={} \"{}\" {} ({},{},{},{}){}\n",
                i + 1, w.hwnd, w.pid, w.title, win::process_base_name(w.pid),
                w.rect.left, w.rect.top, w.rect.right, w.rect.bottom,
                if w.minimized { " [minimized]" } else { "" }));
        }
    }
    if !ui_tree_text.is_empty() {
        text.push_str(&ui_tree_text);
    }
    text.push_str(&format!("Frame Hash: {}\n", raw_hash));
    text.push_str(&format!("Frame Unchanged: {}\n", unchanged));
    text.push_str(&format!("Image Attached: {}\n", should_attach));
    if unchanged && should_attach {
        text.push_str("Frame Unchanged Note: 这一帧与上一次相同；本次因 force_image=true 仍附上了图。\n");
    } else if unchanged && !should_attach {
        text.push_str("Frame Unchanged Note: 这一帧和本进程上一次拍同一块截图范围的结果像素完全一致，所以按去重规则没有重复附图（Image Attached: false）。如果手上没有上一帧图像，请带 force_image=true 再调一次。\n");
    }
    if should_attach {
        text.push_str("Coordinate Contract: 交付尺寸与截图尺寸一致时 image pixel = screen pixel；发生缩放时按上面的 Coordinate Mapping 换算。\n");
    } else if use_vision && !force_image && unchanged {
        text.push_str("Coordinate Contract: 本次没有附图；坐标换算参考上一帧。\n");
    } else {
        text.push_str("Coordinate Contract: 本次调用没有出图，没有图像坐标可换算；要看图请开 use_vision=true 或使用 mode=\"fast\"。\n");
    }

    let mut content = vec![json!({ "type": "text", "text": text })];
    if should_attach {
        let b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
        content.push(json!({ "type": "image", "data": b64, "mimeType": "image/png" }));
    }
    Ok(json!({ "content": content }))
}