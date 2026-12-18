use super::*;
use crate::win;
use serde_json::{json, Value};
use std::ffi::c_void;
use std::mem;
use std::ptr;

const CLSID_VIRTUAL_DESKTOP_MANAGER: win::GUID = win::GUID::new(0xAA50_9086, 0x5CA9, 0x4C25, [0x8F, 0x95, 0x58, 0x9D, 0x3C, 0x07, 0xB4, 0x8A]);
const IID_IVIRTUAL_DESKTOP_MANAGER: win::GUID = win::GUID::new(0xA5CD_92FF, 0x29BE, 0x454C, [0x8D, 0x04, 0xD8, 0x28, 0x79, 0xFB, 0x3F, 0x1B]);
const CLSID_IMMERSIVE_SHELL: win::GUID = win::GUID::new(0xC2F0_3A33, 0x21F5, 0x47FA, [0xB4, 0xBB, 0x15, 0x63, 0x62, 0xA2, 0xF2, 0x39]);
const IID_ISERVICE_PROVIDER: win::GUID = win::GUID::new(0x6D51_40C1, 0x7436, 0x11CE, [0x80, 0x34, 0x00, 0xAA, 0x00, 0x60, 0x09, 0xFA]);
const CLSID_VIRTUAL_DESKTOP_MANAGER_INTERNAL: win::GUID = win::GUID::new(0xC5E0_CDCA, 0x7B6E, 0x41B2, [0x9F, 0xC4, 0xD9, 0x39, 0x75, 0xCC, 0x46, 0x7B]);

struct Variant {
    key: &'static str,
    manager_iid: win::GUID,
    desktop_iid: win::GUID,
    hmon: bool,
    naming: bool,
    create_slot: usize,
    remove_slot: usize,
    find_slot: usize,
    setname_slot: Option<usize>,
    move_desktop_slot: Option<usize>,
    include_slot: Option<usize>,
}

fn variant_def(key: &str) -> Variant {
    match key {
        "19041" => Variant {
            key: "19041",
            manager_iid: win::GUID::new(0xF315_74D6, 0xB682, 0x4CDC, [0xBD, 0x56, 0x18, 0x27, 0x86, 0x0A, 0xBE, 0xC6]),
            desktop_iid: win::GUID::new(0xFF72_FFDD, 0xBE7E, 0x43FC, [0x9C, 0x03, 0xAD, 0x81, 0x68, 0x1E, 0x88, 0xE4]),
            hmon: false, naming: false,
            create_slot: 10, remove_slot: 11, find_slot: 12,
            setname_slot: None, move_desktop_slot: None, include_slot: None,
        },
        "20348" => Variant {
            key: "20348",
            manager_iid: win::GUID::new(0x094A_FE11, 0x44F2, 0x4BA0, [0x97, 0x6F, 0x29, 0xA9, 0x7E, 0x26, 0x3E, 0xE0]),
            desktop_iid: win::GUID::new(0x62FD_F88B, 0x11CA, 0x4AFB, [0x8B, 0xD8, 0x22, 0x96, 0xDF, 0xAE, 0x49, 0xE2]),
            hmon: true, naming: true,
            create_slot: 10, remove_slot: 12, find_slot: 13,
            setname_slot: Some(15), move_desktop_slot: Some(11), include_slot: Some(14),
        },
        "22000" => Variant { key: "22000", ..variant_def("20348") },
        "22483" => Variant {
            key: "22483",
            manager_iid: win::GUID::new(0xB2F9_25B9, 0x5A0F, 0x4D2E, [0x9F, 0x4D, 0x2B, 0x15, 0x07, 0x59, 0x3C, 0x10]),
            desktop_iid: win::GUID::new(0x536D_3495, 0xB208, 0x4CC9, [0xAE, 0x26, 0xDE, 0x81, 0x11, 0x27, 0x5B, 0xF8]),
            hmon: true, naming: true,
            create_slot: 10, remove_slot: 12, find_slot: 13,
            setname_slot: Some(15), move_desktop_slot: Some(11), include_slot: Some(14),
        },
        "22621" => Variant {
            key: "22621",
            manager_iid: win::GUID::new(0xA317_5F2D, 0x239C, 0x4BD2, [0x8A, 0xA0, 0xEE, 0xBA, 0x8B, 0x0B, 0x13, 0x8E]),
            desktop_iid: win::GUID::new(0x3F07_F4BE, 0xB107, 0x441A, [0xAF, 0x0F, 0x39, 0xD8, 0x25, 0x29, 0x07, 0x2C]),
            hmon: false, naming: true,
            create_slot: 10, remove_slot: 12, find_slot: 13,
            setname_slot: Some(15), move_desktop_slot: Some(11), include_slot: Some(14),
        },
        "22631" => Variant {
            key: "22631",
            manager_iid: win::GUID::new(0x4970_BA3D, 0xFD4E, 0x4647, [0xBE, 0xA3, 0xD8, 0x90, 0x76, 0xEF, 0x4B, 0x9C]),
            ..variant_def("22621")
        },
        "23085" => Variant {
            key: "23085",
            manager_iid: win::GUID::new(0x53F5_CA0B, 0x158F, 0x4124, [0x90, 0x0C, 0x05, 0x71, 0x58, 0x06, 0x0B, 0x27]),
            ..variant_def("22631")
        },
        "26100" => Variant {
            key: "26100",
            manager_iid: win::GUID::new(0x53F5_CA0B, 0x158F, 0x4124, [0x90, 0x0C, 0x05, 0x71, 0x58, 0x06, 0x0B, 0x27]),
            desktop_iid: win::GUID::new(0x3F07_F4BE, 0xB107, 0x441A, [0xAF, 0x0F, 0x39, 0xD8, 0x25, 0x29, 0x07, 0x2C]),
            hmon: false, naming: true,
            create_slot: 11, remove_slot: 13, find_slot: 14,
            setname_slot: Some(16), move_desktop_slot: Some(12), include_slot: Some(15),
        },
        _ => variant_def("19041"),
    }
}

fn build_info() -> (u32, Option<u32>) {
    let key = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
    let build = win::registry_read_string(win::HKEY_LOCAL_MACHINE, key, "CurrentBuildNumber")
        .and_then(|s| s.trim().parse::<u32>().ok())
        .unwrap_or(0);
    let ubr = win::registry_read_typed(win::HKEY_LOCAL_MACHINE, key, "UBR").and_then(|(ty, data)| {
        if ty == 4 && data.len() >= 4 {
            Some(u32::from_le_bytes([data[0], data[1], data[2], data[3]]))
        } else { None }
    });
    (build, ubr)
}

fn candidate_keys(build: u32, ubr: Option<u32>) -> Vec<&'static str> {
    if build >= 26100 { return vec!["26100", "23085", "22631"]; }
    if build >= 22631 {
        return match ubr {
            Some(r) if r >= 3085 => vec!["23085", "22631", "22621"],
            _ => vec!["22631", "23085", "22621"],
        };
    }
    if build >= 22621 { return vec!["22621", "22483"]; }
    if build >= 22449 { return vec!["22483", "22621"]; }
    if build >= 22000 { return vec!["22000", "22483"]; }
    if build >= 20348 { return vec!["20348", "22000"]; }
    vec!["19041"]
}

fn guid_id(g: &win::GUID) -> String {
    format!("{{{}}}", g.to_string_upper())
}

unsafe fn create_internal(v: &Variant) -> Result<*mut c_void, String> {
    win::co_init();
    let shell = win::co_create(&CLSID_IMMERSIVE_SHELL, 0x17, &IID_ISERVICE_PROVIDER)?;
    let vt = win::com_vtable_ptr(shell);
    let query: unsafe extern "system" fn(*mut c_void, *const win::GUID, *const win::GUID, *mut *mut c_void) -> win::HRESULT = mem::transmute(*vt.add(3));
    let mut out: *mut c_void = ptr::null_mut();
    let hr = query(shell, &CLSID_VIRTUAL_DESKTOP_MANAGER_INTERNAL, &v.manager_iid, &mut out);
    win::com_release(shell);
    if hr < 0 || out.is_null() {
        Err(format!("0x{:08X}", hr as u32))
    } else {
        Ok(out)
    }
}

fn connect() -> Result<(Variant, *mut c_void, u32, Option<u32>), String> {
    let (build, ubr) = build_info();
    let keys = candidate_keys(build, ubr);
    let mut last_err = String::new();
    for k in keys {
        let v = variant_def(k);
        match unsafe { create_internal(&v) } {
            Ok(mgr) => return Ok((v, mgr, build, ubr)),
            Err(e) => last_err = format!("{}: {}", k, e),
        }
    }
    Err(format!("连不上虚拟桌面内部接口（build {}）：{}", build, last_err))
}

unsafe fn get_count(mgr: *mut c_void, hmon: bool) -> Result<u32, String> {
    let vt = win::com_vtable_ptr(mgr);
    let mut count: u32 = 0;
    let hr = if hmon {
        let f: unsafe extern "system" fn(*mut c_void, isize, *mut u32) -> win::HRESULT = mem::transmute(*vt.add(3));
        f(mgr, 0, &mut count)
    } else {
        let f: unsafe extern "system" fn(*mut c_void, *mut u32) -> win::HRESULT = mem::transmute(*vt.add(3));
        f(mgr, &mut count)
    };
    if hr < 0 { Err(format!("GetCount 失败：0x{:08X}", hr as u32)) } else { Ok(count) }
}

unsafe fn get_current_desktop(mgr: *mut c_void, hmon: bool) -> Result<*mut c_void, String> {
    let vt = win::com_vtable_ptr(mgr);
    let mut out: *mut c_void = ptr::null_mut();
    let hr = if hmon {
        let f: unsafe extern "system" fn(*mut c_void, isize, *mut *mut c_void) -> win::HRESULT = mem::transmute(*vt.add(6));
        f(mgr, 0, &mut out)
    } else {
        let f: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> win::HRESULT = mem::transmute(*vt.add(6));
        f(mgr, &mut out)
    };
    if hr < 0 || out.is_null() { Err(format!("GetCurrentDesktop 失败：0x{:08X}", hr as u32)) } else { Ok(out) }
}

unsafe fn desktop_guid(desktop: *mut c_void) -> Result<win::GUID, String> {
    let vt = win::com_vtable_ptr(desktop);
    let f: unsafe extern "system" fn(*mut c_void, *mut win::GUID) -> win::HRESULT = mem::transmute(*vt.add(4));
    let mut g = win::GUID::default();
    let hr = f(desktop, &mut g);
    if hr < 0 { Err(format!("GetID 失败：0x{:08X}", hr as u32)) } else { Ok(g) }
}

unsafe fn get_desktop_array(mgr: *mut c_void, hmon: bool) -> Result<*mut c_void, String> {
    let vt = win::com_vtable_ptr(mgr);
    let mut out: *mut c_void = ptr::null_mut();
    let hr = if hmon {
        let f: unsafe extern "system" fn(*mut c_void, isize, *mut *mut c_void) -> win::HRESULT = mem::transmute(*vt.add(7));
        f(mgr, 0, &mut out)
    } else {
        let f: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> win::HRESULT = mem::transmute(*vt.add(7));
        f(mgr, &mut out)
    };
    if hr < 0 || out.is_null() { Err(format!("GetDesktops 失败：0x{:08X}", hr as u32)) } else { Ok(out) }
}

unsafe fn array_get(desktop_iid: &win::GUID, arr: *mut c_void, idx: u32) -> Result<*mut c_void, String> {
    let vt = win::com_vtable_ptr(arr);
    let f: unsafe extern "system" fn(*mut c_void, u32, *const win::GUID, *mut *mut c_void) -> win::HRESULT = mem::transmute(*vt.add(4));
    let mut out: *mut c_void = ptr::null_mut();
    let hr = f(arr, idx, desktop_iid, &mut out);
    if hr < 0 || out.is_null() { Err(format!("IObjectArray.GetAt 失败：0x{:08X}", hr as u32)) } else { Ok(out) }
}

struct DesktopEntry {
    guid: win::GUID,
    index: usize,
    name: String,
    current: bool,
    obj: *mut c_void,
}
#[derive(Clone)]
struct DesktopRow {
    guid: win::GUID,
    index: usize,
    name: String,
    current: bool,
}

fn desktop_name(guid: &win::GUID, index: usize) -> String {
    let key = format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops\\Desktops\\{:08X}{:04X}{:04X}{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
        guid.data1, guid.data2, guid.data3, guid.data4[0], guid.data4[1], guid.data4[2], guid.data4[3], guid.data4[4], guid.data4[5], guid.data4[6], guid.data4[7]
    );
    win::registry_read_string(win::HKEY_CURRENT_USER, &key, "Name")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("Desktop {}", index))
}

fn read_desktops(v: &Variant, mgr: *mut c_void) -> Result<(Vec<DesktopEntry>, win::GUID), String> {
    unsafe {
        let cur_obj = get_current_desktop(mgr, v.hmon)?;
        let current_guid = desktop_guid(cur_obj)?;
        win::com_release(cur_obj);
        let arr = get_desktop_array(mgr, v.hmon)?;
        let avt = win::com_vtable_ptr(arr);
        let len_fn: unsafe extern "system" fn(*mut c_void, *mut u32) -> win::HRESULT = mem::transmute(*avt.add(3));
        let mut count = 0u32;
        let _ = len_fn(arr, &mut count);
        let mut out = Vec::new();
        for i in 0..count {
            let obj = array_get(&v.desktop_iid, arr, i)?;
            let guid = match desktop_guid(obj) {
                Ok(g) => g,
                Err(e) => { win::com_release(obj); win::com_release(arr); return Err(e); }
            };
            let name = desktop_name(&guid, i as usize + 1);
            out.push(DesktopEntry { guid, index: i as usize + 1, name, current: guid == current_guid, obj });
        }
        win::com_release(arr);
        Ok((out, current_guid))
    }
}

fn release_entries(entries: &[DesktopEntry]) {
    for e in entries {
        unsafe { win::com_release(e.obj); }
    }
}

fn rows_from(entries: &[DesktopEntry]) -> Vec<DesktopRow> {
    entries.iter().map(|e| DesktopRow { guid: e.guid, index: e.index, name: e.name.clone(), current: e.current }).collect()
}

fn row_json(r: &DesktopRow) -> Value {
    json!({
        "index": r.index,
        "desktop_id": guid_id(&r.guid),
        "name": r.name,
        "current": r.current,
    })
}

fn parse_target(a: &Map<String, Value>) -> Option<Value> {
    a.get("target").cloned()
}

fn find_entry<'a>(entries: &'a [DesktopEntry], target: &Value) -> Result<&'a DesktopEntry, String> {
    let match_index = |idx: i64| entries.iter().find(|e| e.index as i64 == idx);
    match target {
        Value::Number(n) => if let Some(i) = n.as_i64() {
            match_index(i).ok_or_else(|| format!("没有第 {} 个桌面（共 {} 个）", i, entries.len()))
        } else { Err("target 无效".to_string()) },
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() || t.eq_ignore_ascii_case("current") {
                return entries.iter().find(|e| e.current).ok_or_else(|| "系统没有报告当前桌面".to_string());
            }
            if let Ok(i) = t.parse::<i64>() {
                if let Some(e) = match_index(i) { return Ok(e); }
            }
            let norm = |x: &str| x.trim().trim_matches(|c| c == '{' || c == '}' || c == '-').to_lowercase();
            if let Some(e) = entries.iter().find(|e| guid_id(&e.guid).eq_ignore_ascii_case(t) || norm(&guid_id(&e.guid)) == norm(t)) {
                return Ok(e);
            }
            entries.iter().find(|e| e.name.eq_ignore_ascii_case(t))
                .ok_or_else(|| format!("找不到桌面「{}」；先用 action=\"list\" 看看", t))
        }
        _ => Err("缺少 target（桌面编号、名称或 desktop_id）".to_string()),
    }
}

unsafe fn create_desktop(v: &Variant, mgr: *mut c_void) -> Result<*mut c_void, String> {
    let vt = win::com_vtable_ptr(mgr);
    let f: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> win::HRESULT = mem::transmute(*vt.add(v.create_slot));
    let mut out: *mut c_void = ptr::null_mut();
    let hr = f(mgr, &mut out);
    if hr < 0 || out.is_null() { Err(format!("CreateDesktopW 失败：0x{:08X}", hr as u32)) } else { Ok(out) }
}

unsafe fn switch_desktop(mgr: *mut c_void, desktop: *mut c_void) -> Result<(), String> {
    let vt = win::com_vtable_ptr(mgr);
    let f: unsafe extern "system" fn(*mut c_void, *mut c_void) -> win::HRESULT = mem::transmute(*vt.add(9));
    let hr = f(mgr, desktop);
    if hr < 0 { Err(format!("SwitchDesktop 失败：0x{:08X}", hr as u32)) } else { Ok(()) }
}

unsafe fn remove_desktop(v: &Variant, mgr: *mut c_void, destroy: *mut c_void, fallback: *mut c_void) -> Result<(), String> {
    let vt = win::com_vtable_ptr(mgr);
    let f: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> win::HRESULT = mem::transmute(*vt.add(v.remove_slot));
    let hr = f(mgr, destroy, fallback);
    if hr < 0 { Err(format!("RemoveDesktop 失败：0x{:08X}", hr as u32)) } else { Ok(()) }
}

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> isize;
    fn GetProcAddress(module: isize, name: *const u8) -> *const c_void;
    fn FreeLibrary(module: isize) -> i32;
    fn GetCurrentProcessId() -> u32;
}

unsafe fn create_hstring(s: &str) -> Option<*mut c_void> {
    let lib = LoadLibraryW(win::wide("combase.dll").as_ptr());
    if lib == 0 { return None; }
    let f = GetProcAddress(lib, b"WindowsCreateString\0".as_ptr());
    if f.is_null() { FreeLibrary(lib); return None; }
    let create: unsafe extern "system" fn(*const u16, u32, *mut *mut c_void) -> win::HRESULT = mem::transmute(f);
    let units: Vec<u16> = s.encode_utf16().collect();
    let mut out: *mut c_void = ptr::null_mut();
    let hr = create(units.as_ptr(), units.len() as u32, &mut out);
    FreeLibrary(lib);
    if hr >= 0 && !out.is_null() { Some(out) } else { None }
}

unsafe fn delete_hstring(h: *mut c_void) {
    let lib = LoadLibraryW(win::wide("combase.dll").as_ptr());
    if lib == 0 { return; }
    let f = GetProcAddress(lib, b"WindowsDeleteString\0".as_ptr());
    if !f.is_null() {
        let del: unsafe extern "system" fn(*mut c_void) -> win::HRESULT = mem::transmute(f);
        let _ = del(h);
    }
    FreeLibrary(lib);
}

fn manager() -> Result<*mut c_void, String> {
    unsafe { win::co_create(&CLSID_VIRTUAL_DESKTOP_MANAGER, 1, &IID_IVIRTUAL_DESKTOP_MANAGER) }
}

unsafe fn manager_window_desktop(mgr: *mut c_void, hwnd: win::HWND) -> Result<win::GUID, String> {
    let vt = win::com_vtable_ptr(mgr);
    let f: unsafe extern "system" fn(*mut c_void, win::HWND, *mut win::GUID) -> win::HRESULT = mem::transmute(*vt.add(4));
    let mut g = win::GUID::default();
    let hr = f(mgr, hwnd, &mut g);
    if hr < 0 { Err(format!("GetWindowDesktopId 失败：0x{:08X}", hr as u32)) } else { Ok(g) }
}

pub fn run(args: &Value) -> ToolResult {
    let a = args_obj(args);
    let action = arg_string(&a, "action", "list").trim().to_lowercase();
    let (v, mgr, build, ubr) = connect()?;
    let res = match action.as_str() {
        "list" => {
            let (entries, _) = match read_desktops(&v, mgr) { Ok(x) => x, Err(e) => { unsafe { win::com_release(mgr); } return Err(e); } };
            let rows = rows_from(&entries);
            release_entries(&entries);
            let naming = v.naming;
            let note = if naming {
                "桌面名称从注册表读取；新桌面默认叫 Desktop N，可用 action=\"rename\" 改名。"
            } else {
                "当前 Windows 版本没有桌面改名接口，name 只是按位置生成的 Desktop N；要稳定引用请用 desktop_id。"
            };
            Ok(ok_json(json!({
                "build": build,
                "ubr": ubr,
                "count": rows.len(),
                "desktops": rows.iter().map(row_json).collect::<Vec<_>>(),
                "naming": naming,
                "note": note,
            })))
        }
        "current" => {
            let (entries, _) = match read_desktops(&v, mgr) { Ok(x) => x, Err(e) => { unsafe { win::com_release(mgr); } return Err(e); } };
            let rows = rows_from(&entries);
            release_entries(&entries);
            let cur = rows.iter().find(|r| r.current).map(row_json).ok_or_else(|| "系统没有报告当前桌面".to_string())?;
            Ok(ok_json(json!({ "current": cur, "build": build })))
        }
        "windows" => {
            let mgr2 = match manager() { Ok(m) => m, Err(e) => { unsafe { win::com_release(mgr); } return Err(e); } };
            let (entries, _) = match read_desktops(&v, mgr) { Ok(x) => x, Err(e) => { unsafe { win::com_release(mgr); win::com_release(mgr2); } return Err(e); } };
            let rows = rows_from(&entries);
            let mut out_rows = Vec::new();
            for w in win::visible_windows() {
                if w.title.trim().is_empty() { continue; }
                let g = match unsafe { manager_window_desktop(mgr2, w.hwnd) } { Ok(g) => g, Err(_) => continue };
                let d = rows.iter().find(|r| r.guid == g);
                out_rows.push(json!({
                    "handle": format!("0x{:X}", w.hwnd),
                    "title": w.title,
                    "process_id": w.pid,
                    "desktop_id": guid_id(&g),
                    "desktop_index": d.map(|x| x.index),
                    "desktop_name": d.map(|x| x.name.clone()),
                }));
            }
            release_entries(&entries);
            unsafe { win::com_release(mgr2); }
            Ok(ok_json(json!({ "windows": out_rows, "count": out_rows.len() })))
        }
        "create" => {
            let name = arg_string(&a, "name", "");
            if !name.trim().is_empty() && !v.naming {
                unsafe { win::com_release(mgr); }
                return Err("当前 Windows 版本没有桌面改名接口，不能创建带名字的桌面；去掉 name 再创建，或创建后用 desktop_id 引用。".to_string());
            }
            let (before, _) = match read_desktops(&v, mgr) { Ok(x) => x, Err(e) => { unsafe { win::com_release(mgr); } return Err(e); } };
            let before_rows = rows_from(&before);
            release_entries(&before);
            let created_obj = match unsafe { create_desktop(&v, mgr) } {
                Ok(o) => o,
                Err(e) => { unsafe { win::com_release(mgr); } return Err(e); }
            };
            let created_guid = match unsafe { desktop_guid(created_obj) } { Ok(g) => g, Err(e) => { unsafe { win::com_release(created_obj); win::com_release(mgr); } return Err(e); } };
            if !name.trim().is_empty() {
                if let Some(slot) = v.setname_slot {
                    let hs = unsafe { create_hstring(name.trim()) };
                    if let Some(h) = hs {
                        let vt = unsafe { win::com_vtable_ptr(mgr) };
                        let f: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> win::HRESULT = unsafe { mem::transmute(*vt.add(slot)) };
                        let _ = unsafe { f(mgr, created_obj, h) };
                        unsafe { delete_hstring(h); }
                    }
                }
            }
            unsafe { win::com_release(created_obj); }
            let (after, _) = match read_desktops(&v, mgr) { Ok(x) => x, Err(e) => { unsafe { win::com_release(mgr); } return Err(e); } };
            let after_rows = rows_from(&after);
            release_entries(&after);
            let created = after_rows.iter().find(|r| r.guid == created_guid).cloned();
            let Some(created) = created else {
                unsafe { win::com_release(mgr); }
                return Err("系统接受了 CreateDesktopW，但新建的桌面没有出现在 GetDesktops() 里；没有任何改动生效。".to_string());
            };
            let appeared = after_rows.len() as i64 - before_rows.len() as i64;
            let switched = created.current;
            Ok(ok_json(json!({
                "created": row_json(&created),
                "desktops": after_rows.iter().map(row_json).collect::<Vec<_>>(),
                "appeared": appeared,
                "switched": switched,
                "note": if switched { "新桌面已经变成当前桌面。" } else { "新桌面建好了，但系统仍停在原来那个上；需要切过去的话再调 action='switch'。" },
            })))
        }
        "switch" | "remove" | "rename" | "move_window" => {
            let target = parse_target(&a).unwrap_or(Value::Null);
            let (entries, _) = match read_desktops(&v, mgr) { Ok(x) => x, Err(e) => { unsafe { win::com_release(mgr); } return Err(e); } };
            match action.as_str() {
                "switch" => {
                    let entry = match find_entry(&entries, &target) { Ok(e) => e, Err(e) => { release_entries(&entries); unsafe { win::com_release(mgr); } return Err(e); } };
                    if entry.current {
                        let row = row_json(&DesktopRow { guid: entry.guid, index: entry.index, name: entry.name.clone(), current: true });
                        release_entries(&entries);
                        Ok(ok_json(json!({ "current": row, "changed": false, "note": "已经在这个桌面上了，无需切换。" })))
                    } else {
                        let wanted_guid = entry.guid;
                        if let Err(e) = unsafe { switch_desktop(mgr, entry.obj) } {
                            release_entries(&entries);
                            unsafe { win::com_release(mgr); }
                            return Err(e);
                        }
                        release_entries(&entries);
                        let (after, _) = match read_desktops(&v, mgr) { Ok(x) => x, Err(e) => { unsafe { win::com_release(mgr); } return Err(e); } };
                        let row = after.iter().find(|e| e.guid == wanted_guid).map(|e| DesktopRow { guid: e.guid, index: e.index, name: e.name.clone(), current: e.current });
                        let rows = rows_from(&after);
                        release_entries(&after);
                        match row {
                            Some(r) if r.current => Ok(ok_json(json!({ "current": row_json(&r), "changed": true }))),
                            Some(r) => Ok(ok_json(json!({ "current": row_json(&r), "changed": false, "note": format!("SwitchDesktop 没有报错，但当前桌面仍然是 {}", r.name) }))),
                            None => Err("切换后读不到目标桌面".to_string()),
                        }
                    }
                }
                "remove" => {
                    if entries.len() <= 1 {
                        release_entries(&entries);
                        unsafe { win::com_release(mgr); }
                        return Err("不能删除唯一的一个桌面；Windows 至少要求保留一个。".to_string());
                    }
                    let idx = match find_entry(&entries, &target) {
                        Ok(e) => e.index - 1,
                        Err(e) => { release_entries(&entries); unsafe { win::com_release(mgr); } return Err(e); }
                    };
                    let was_current = entries[idx].current;
                    let fallback_idx = if entries.len() > 1 {
                        if idx == entries.len() - 1 { idx - 1 } else { idx + 1 }
                    } else { usize::MAX };
                    if fallback_idx == usize::MAX || fallback_idx >= entries.len() {
                        release_entries(&entries);
                        unsafe { win::com_release(mgr); }
                        return Err("找不到可回退的桌面".to_string());
                    }
                    if was_current {
                        if let Err(e) = unsafe { switch_desktop(mgr, entries[fallback_idx].obj) } {
                            release_entries(&entries);
                            unsafe { win::com_release(mgr); }
                            return Err(e);
                        }
                    }
                    if let Err(e) = unsafe { remove_desktop(&v, mgr, entries[idx].obj, entries[fallback_idx].obj) } {
                        release_entries(&entries);
                        unsafe { win::com_release(mgr); }
                        return Err(e);
                    }
                    let removed_row = DesktopRow { guid: entries[idx].guid, index: entries[idx].index, name: entries[idx].name.clone(), current: was_current };
                    release_entries(&entries);
                    let (after, _) = match read_desktops(&v, mgr) { Ok(x) => x, Err(e) => { unsafe { win::com_release(mgr); } return Err(e); } };
                    let after_rows = rows_from(&after);
                    release_entries(&after);
                    let current = after_rows.iter().find(|r| r.current).map(row_json);
                    Ok(ok_json(json!({
                        "removed": row_json(&removed_row),
                        "was_current": was_current,
                        "current": current,
                        "desktops": after_rows.iter().map(row_json).collect::<Vec<_>>(),
                        "note": "系统把这个桌面上的窗口收拢到了另一个桌面，不是合并过去的。",
                    })))
                }
                "rename" => {
                    let name = arg_string(&a, "name", "");
                    if name.trim().is_empty() {
                        release_entries(&entries);
                        unsafe { win::com_release(mgr); }
                        return Err("name 不能为空。".to_string());
                    }
                    let Some(setname_slot) = v.setname_slot else {
                        release_entries(&entries);
                        unsafe { win::com_release(mgr); }
                        return Err("当前 Windows 版本没有桌面改名接口（Win10 的虚拟桌面 COM 接口不带 SetName）。".to_string());
                    };
                    let entry = match find_entry(&entries, &target) { Ok(e) => e, Err(e) => { release_entries(&entries); unsafe { win::com_release(mgr); } return Err(e); } };
                    let guid = entry.guid;
                    let obj = entry.obj;
                    let hs = unsafe { create_hstring(name.trim()) }.ok_or_else(|| "创建 HSTRING 失败".to_string())?;
                    let hr = unsafe {
                        let vt = win::com_vtable_ptr(mgr);
                        let f: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> win::HRESULT = mem::transmute(*vt.add(setname_slot));
                        f(mgr, obj, hs)
                    };
                    unsafe { delete_hstring(hs); }
                    release_entries(&entries);
                    if hr < 0 {
                        unsafe { win::com_release(mgr); }
                        return Err(format!("SetName 失败：0x{:08X}", hr as u32));
                    }
                    let (after, _) = match read_desktops(&v, mgr) { Ok(x) => x, Err(e) => { unsafe { win::com_release(mgr); } return Err(e); } };
                    let row = after.iter().find(|e| e.guid == guid).map(|e| DesktopRow { guid: e.guid, index: e.index, name: e.name.clone(), current: e.current });
                    let rows = rows_from(&after);
                    release_entries(&after);
                    let Some(row) = row else { unsafe { win::com_release(mgr); } return Err("改名后找不到桌面".to_string()); };
                    if row.name != name.trim() {
                        Ok(ok_json(json!({ "desktop": row_json(&row), "desktops": rows.iter().map(row_json).collect::<Vec<_>>(), "note": format!("SetName 没有报错，但桌面读回来仍然是「{}」；本机这个 Windows 版本不会保存桌面名称。", row.name) })))
                    } else {
                        Ok(ok_json(json!({ "desktop": row_json(&row), "desktops": rows.iter().map(row_json).collect::<Vec<_>>() })))
                    }
                }
                "move_window" => {
                    let entry = match find_entry(&entries, &target) { Ok(e) => e, Err(e) => { release_entries(&entries); unsafe { win::com_release(mgr); } return Err(e); } };
                    let wanted_guid = entry.guid;
                    let desktop_row = row_json(&DesktopRow { guid: entry.guid, index: entry.index, name: entry.name.clone(), current: entry.current });
                    release_entries(&entries);
                    // pick window
                    let hwnd: win::HWND;
                    if let Some(hv) = a.get("handle").filter(|v| !v.is_null()) {
                        let parsed = match hv {
                            Value::Number(n) => n.as_i64().map(|x| x as isize),
                            Value::String(s) => {
                                let t = s.trim();
                                if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
                                    isize::from_str_radix(hex, 16).ok()
                                } else { t.parse::<isize>().ok() }
                            }
                            _ => None,
                        };
                        let Some(h) = parsed else { unsafe { win::com_release(mgr); } return Err("handle 格式无效".to_string()); };
                        if unsafe { win::IsWindow(h) } == 0 {
                            unsafe { win::com_release(mgr); }
                            return Err(format!("{:?} 不是一个有效的窗口句柄。", hv));
                        }
                        hwnd = h;
                    } else if let Some(t) = a.get("title").and_then(|v| v.as_str()) {
                        let needle = t.to_lowercase();
                        let wins = win::visible_windows();
                        match wins.iter().find(|w| w.title.to_lowercase().contains(&needle)) {
                            Some(w) => hwnd = w.hwnd,
                            None => { unsafe { win::com_release(mgr); } return Err(format!("找不到标题包含「{}」的窗口。", t)); }
                        }
                    } else if let Some(w) = win::focused_window() {
                        hwnd = w.hwnd;
                    } else {
                        unsafe { win::com_release(mgr); }
                        return Err("没有指定窗口，也拿不到前台窗口。".to_string());
                    }
                    let mgr2 = match manager() { Ok(m) => m, Err(e) => { unsafe { win::com_release(mgr); } return Err(e); } };
                    let before = match unsafe { manager_window_desktop(mgr2, hwnd) } { Ok(g) => g, Err(e) => { unsafe { win::com_release(mgr2); win::com_release(mgr); } return Err(e); } };
                    let wtitle = win::get_window_title(hwnd);
                    let wpid = win::window_pid(hwnd);
                    if before == wanted_guid {
                        unsafe { win::com_release(mgr2); win::com_release(mgr); }
                        return Ok(ok_json(json!({
                            "window": { "handle": format!("0x{:X}", hwnd), "title": wtitle, "process_id": wpid },
                            "desktop": desktop_row,
                            "changed": false,
                            "note": "这个窗口已经在该桌面上了。",
                        })));
                    }
                    let hr = unsafe {
                        let vt = win::com_vtable_ptr(mgr2);
                        let f: unsafe extern "system" fn(*mut c_void, win::HWND, *const win::GUID) -> win::HRESULT = mem::transmute(*vt.add(5));
                        f(mgr2, hwnd, &wanted_guid)
                    };
                    if hr < 0 {
                        unsafe { win::com_release(mgr2); win::com_release(mgr); }
                        return Err(format!("MoveWindowToDesktop 失败：0x{:08X}", hr as u32));
                    }
                    let after = match unsafe { manager_window_desktop(mgr2, hwnd) } { Ok(g) => g, Err(e) => { unsafe { win::com_release(mgr2); win::com_release(mgr); } return Err(e); } };
                    unsafe { win::com_release(mgr2); }
                    if after != wanted_guid {
                        return Ok(ok_json(json!({
                            "window": { "handle": format!("0x{:X}", hwnd), "title": wtitle, "process_id": wpid },
                            "desktop": desktop_row,
                            "changed": false,
                            "previous_desktop_id": guid_id(&before),
                            "note": format!("MoveWindowToDesktop 没有报错，但窗口现在在 {}，不是期望的 {}。", guid_id(&after), guid_id(&wanted_guid)),
                        })));
                    }
                    Ok(ok_json(json!({
                        "window": { "handle": format!("0x{:X}", hwnd), "title": wtitle, "process_id": wpid },
                        "desktop": desktop_row,
                        "changed": true,
                        "previous_desktop_id": guid_id(&before),
                    })))
                }
                _ => unreachable!(),
            }
        }
        _ => Err(format!("未知 action：{action}。可用 list / current / windows / create / switch / rename / remove / move_window")),
    };
    unsafe { win::com_release(mgr); }
    res
}