use super::*;
use crate::win;
use base64::Engine;
use serde_json::{json, Value};
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr;
use std::time::{Duration, Instant};

#[repr(C)]
struct CREDUI_INFOW {
    cb_size: u32,
    hwnd_parent: isize,
    message_text: *const u16,
    caption_text: *const u16,
    banner: isize,
}

#[repr(C)]
struct DATA_BLOB {
    cb_data: u32,
    pb_data: *mut u8,
}

#[link(name = "credui")]
extern "system" {
    fn CredUIPromptForWindowsCredentialsW(
        info: *const CREDUI_INFOW,
        auth_error: u32,
        auth_package: *mut u32,
        in_buf: *const c_void,
        in_size: u32,
        out_buf: *mut *mut c_void,
        out_size: *mut u32,
        save: *mut i32,
        flags: u32,
    ) -> u32;
    fn CredUnPackAuthenticationBufferW(
        flags: u32,
        auth_buf: *const c_void,
        auth_size: u32,
        user_name: *mut u16,
        user_name_len: *mut u32,
        domain_name: *mut u16,
        domain_name_len: *mut u32,
        password: *mut u16,
        password_len: *mut u32,
    ) -> i32;
}

#[link(name = "crypt32")]
extern "system" {
    fn CryptProtectData(
        data_in: *const DATA_BLOB,
        description: *const u16,
        entropy: *const DATA_BLOB,
        reserved: *const c_void,
        prompt: *const c_void,
        flags: u32,
        data_out: *mut DATA_BLOB,
    ) -> i32;
    fn CryptUnprotectData(
        data_in: *const DATA_BLOB,
        description: *mut *const u16,
        entropy: *const DATA_BLOB,
        reserved: *const c_void,
        prompt: *const c_void,
        flags: u32,
        data_out: *mut DATA_BLOB,
    ) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    fn LogonUserW(user: *const u16, domain: *const u16, password: *const u16, logon_type: u32, provider: u32, token: *mut isize) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    fn CoTaskMemFree(p: *const c_void);
}

#[link(name = "kernel32")]
extern "system" {
    fn LocalFree(p: *mut c_void) -> *mut c_void;
    fn CloseHandle(h: isize) -> i32;
}

#[derive(Clone)]
struct Credential {
    user: String,
    domain: String,
    password: String,
    kind: String,
}

fn local_appdata() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string())))
}

fn cred_path() -> PathBuf {
    local_appdata().join("dsh-gui").join("session-cred.dat")
}

fn temp_dir() -> PathBuf {
    PathBuf::from(std::env::var("TEMP").unwrap_or_else(|_| ".".to_string()))
}

fn host_pid_path() -> PathBuf {
    temp_dir().join("dsh-gui-host.pid")
}

fn host_ready_path() -> PathBuf {
    temp_dir().join("dsh-gui-host-ready.txt")
}

fn host_stop_path() -> PathBuf {
    temp_dir().join("dsh-gui-host-stop.txt")
}

fn guard_dir() -> PathBuf {
    temp_dir().join("dsh-guard")
}

fn guard_script_path() -> PathBuf {
    guard_dir().join("guard_in_session.ps1")
}

fn guard_config_path() -> PathBuf {
    guard_dir().join("guard.json")
}

unsafe fn protect(plain: &[u8]) -> Option<Vec<u8>> {
    let mut input = DATA_BLOB { cb_data: plain.len() as u32, pb_data: plain.as_ptr() as *mut u8 };
    let mut out = DATA_BLOB { cb_data: 0, pb_data: ptr::null_mut() };
    let ok = CryptProtectData(&mut input, ptr::null(), ptr::null(), ptr::null(), ptr::null(), 0, &mut out);
    if ok == 0 || out.pb_data.is_null() { return None; }
    let v = std::slice::from_raw_parts(out.pb_data, out.cb_data as usize).to_vec();
    LocalFree(out.pb_data as *mut c_void);
    Some(v)
}

unsafe fn unprotect(cipher: &[u8]) -> Option<Vec<u8>> {
    let mut input = DATA_BLOB { cb_data: cipher.len() as u32, pb_data: cipher.as_ptr() as *mut u8 };
    let mut out = DATA_BLOB { cb_data: 0, pb_data: ptr::null_mut() };
    let ok = CryptUnprotectData(&mut input, ptr::null_mut(), ptr::null(), ptr::null(), ptr::null(), 0, &mut out);
    if ok == 0 || out.pb_data.is_null() { return None; }
    let v = std::slice::from_raw_parts(out.pb_data, out.cb_data as usize).to_vec();
    LocalFree(out.pb_data as *mut c_void);
    Some(v)
}

fn save_credential(c: &Credential) -> Result<(), String> {
    let plain = serde_json::to_string(&json!({
        "user": c.user, "domain": c.domain, "password": c.password, "kind": c.kind
    })).map_err(|e| e.to_string())?;
    let cipher = unsafe { protect(plain.as_bytes()) }.ok_or_else(|| "DPAPI 加密失败".to_string())?;
    let path = cred_path();
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
    std::fs::write(&path, cipher).map_err(|e| e.to_string())
}

fn load_credential() -> Option<Credential> {
    let cipher = std::fs::read(cred_path()).ok()?;
    let plain = unsafe { unprotect(&cipher) }?;
    let v: Value = serde_json::from_slice(&plain).ok()?;
    Some(Credential {
        user: v.get("user")?.as_str()?.to_string(),
        domain: v.get("domain").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        password: v.get("password")?.as_str()?.to_string(),
        kind: v.get("kind").and_then(|x| x.as_str()).unwrap_or("local").to_string(),
    })
}

fn account_identity() -> (String, String, String) {
    let user = std::env::var("USERNAME").unwrap_or_default();
    let domain = std::env::var("USERDOMAIN").unwrap_or_default();
    let computer = std::env::var("COMPUTERNAME").unwrap_or_default();
    let kind = if !domain.is_empty() && domain.eq_ignore_ascii_case(&computer) {
        "local".to_string()
    } else if domain.to_lowercase().contains("azuread") || domain.to_lowercase().contains("windows") && user.contains('@') {
        "entra".to_string()
    } else if domain.is_empty() || domain.eq_ignore_ascii_case("MicrosoftAccount") {
        "microsoft".to_string()
    } else {
        "ad".to_string()
    };
    (user, domain, kind)
}

fn account_kind_of(c: &Credential) -> String {
    if !c.kind.is_empty() { c.kind.clone() } else { "local".to_string() }
}

fn verify_credential(c: &Credential) -> (bool, u32) {
    let user = win::wide(&c.user);
    let domain = win::wide(&c.domain);
    let pass = win::wide(&c.password);
    let mut token: isize = 0;
    let ok = unsafe { LogonUserW(user.as_ptr(), if c.domain.is_empty() { ptr::null() } else { domain.as_ptr() }, pass.as_ptr(), 2, 0, &mut token) };
    if ok != 0 {
        if token != 0 { unsafe { CloseHandle(token); } }
        (true, 0)
    } else {
        (false, unsafe { win::GetLastError() })
    }
}

fn prompt_credential() -> Option<(String, String, String)> {
    let msg = win::wide("请输入当前 Windows 账户密码，用于创建隔离桌面会话。");
    let cap = win::wide("DSH 隔离会话");
    let info = CREDUI_INFOW {
        cb_size: std::mem::size_of::<CREDUI_INFOW>() as u32,
        hwnd_parent: 0,
        message_text: msg.as_ptr(),
        caption_text: cap.as_ptr(),
        banner: 0,
    };
    let mut auth_pkg: u32 = 0;
    let mut out_buf: *mut c_void = ptr::null_mut();
    let mut out_size: u32 = 0;
    let mut save: i32 = 0;
    let r = unsafe { CredUIPromptForWindowsCredentialsW(&info, 0, &mut auth_pkg, ptr::null(), 0, &mut out_buf, &mut out_size, &mut save, 0x1) };
    if r != 0 || out_buf.is_null() {
        return None;
    }
    let mut user_buf = [0u16; 256];
    let mut domain_buf = [0u16; 256];
    let mut pass_buf = [0u16; 256];
    let mut ul = 256u32;
    let mut dl = 256u32;
    let mut pl = 256u32;
    let ok = unsafe {
        CredUnPackAuthenticationBufferW(0, out_buf, out_size, user_buf.as_mut_ptr(), &mut ul, domain_buf.as_mut_ptr(), &mut dl, pass_buf.as_mut_ptr(), &mut pl)
    };
    unsafe { CoTaskMemFree(out_buf); }
    if ok == 0 {
        return None;
    }
    let user = win::from_wide_buf(&user_buf[..ul.saturating_sub(1) as usize]);
    let domain = win::from_wide_buf(&domain_buf[..dl.saturating_sub(1) as usize]);
    let pass = win::from_wide_buf(&pass_buf[..pl.saturating_sub(1) as usize]);
    Some((user, domain, pass))
}

fn run_key_value() -> Option<String> {
    win::registry_read_string(win::HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Run", "DshGuiGuard").filter(|s| !s.trim().is_empty())
}

fn set_run_key(value: Option<&str>) -> Result<(), String> {
    if let Some(v) = value {
        win::reg_write_value("HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run\\DshGuiGuard", v, "String")
    } else {
        match win::reg_delete_value("HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run\\DshGuiGuard") {
            Ok(_) => Ok(()),
            Err(e) if e.contains("2") || e.to_lowercase().contains("not") => Ok(()),
            Err(e) => Err(e),
        }
    }
}

fn guard_status() -> Value {
    let run = run_key_value();
    let state_path = guard_dir().join("state.json");
    let state = std::fs::read_to_string(&state_path).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok());
    json!({
        "installed": run.is_some(),
        "run_value": run,
        "config": guard_config_path().to_string_lossy(),
        "state_file": state_path.to_string_lossy(),
        "state": state,
    })
}

fn install_guard(enable: bool, close_dialogs: bool, keep_titles: &str) -> Result<Value, String> {
    let dir = guard_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let script = dir.join("guard_in_session.ps1");
    if enable {
        std::fs::write(&script, include_str!("../../assets/guard_in_session.ps1")).map_err(|e| e.to_string())?;
        let cfg = json!({
            "state_file": dir.join("state.json").to_string_lossy(),
            "interval_ms": 1500,
            "close_dialogs": close_dialogs,
            "all_dialogs": false,
            "keep_titles": keep_titles,
        });
        std::fs::write(guard_config_path(), serde_json::to_string_pretty(&cfg).unwrap_or_default()).map_err(|e| e.to_string())?;
        let cmd = format!("powershell.exe -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File \"{}\" -Config \"{}\"", script.display(), guard_config_path().display());
        set_run_key(Some(&cmd))?;
    } else {
        set_run_key(None)?;
    }
    Ok(json!({ "action": "guard", "enabled": enable, "guard": guard_status() }))
}

fn host_running() -> Option<u32> {
    let s = std::fs::read_to_string(host_pid_path()).ok()?;
    let pid: u32 = s.trim().parse().ok()?;
    if pid > 0 && win::process_times(pid).is_some() {
        Some(pid)
    } else {
        None
    }
}

fn platform_info() -> Value {
    let (build, ubr) = {
        let key = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
        let b = win::registry_read_string(win::HKEY_LOCAL_MACHINE, key, "CurrentBuildNumber").and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
        let u = win::registry_read_typed(win::HKEY_LOCAL_MACHINE, key, "UBR").and_then(|(ty, d)| if ty == 4 && d.len() >= 4 { Some(u32::from_le_bytes([d[0], d[1], d[2], d[3]])) } else { None });
        (b, u)
    };
    json!({
        "os": "windows",
        "build": build,
        "ubr": ubr,
        "processor_architecture": std::env::var("PROCESSOR_ARCHITECTURE").unwrap_or_default(),
        "session_id": current_session_id(),
    })
}

#[repr(C)]
struct MODULEENTRY32W {
    dw_size: u32,
    th32_module_id: u32,
    th32_process_id: u32,
    glblcnt_usage: u32,
    proccnt_usage: u32,
    mod_base_addr: *mut u8,
    mod_base_size: u32,
    hmodule: isize,
    sz_module: [u16; 256],
    sz_exe_path: [u16; 260],
}
impl Default for MODULEENTRY32W {
    fn default() -> Self { unsafe { std::mem::zeroed() } }
}

#[link(name = "kernel32")]
extern "system" {
    fn ProcessIdToSessionId(pid: u32, sid: *mut u32) -> win::BOOL;
    fn VirtualAllocEx(h: win::HANDLE, addr: *mut c_void, size: usize, alloc_type: u32, protect: u32) -> *mut c_void;
    fn WriteProcessMemory(h: win::HANDLE, base: *mut c_void, buf: *const c_void, size: usize, written: *mut usize) -> win::BOOL;
    fn VirtualFreeEx(h: win::HANDLE, addr: *mut c_void, size: usize, free_type: u32) -> win::BOOL;
    fn CreateRemoteThread(
        h: win::HANDLE,
        attrs: *mut c_void,
        stack: usize,
        start: Option<unsafe extern "system" fn(*mut c_void) -> u32>,
        param: *mut c_void,
        flags: u32,
        tid: *mut u32,
    ) -> win::HANDLE;
    fn WaitForSingleObject(h: win::HANDLE, ms: u32) -> u32;
    fn GetExitCodeThread(h: win::HANDLE, code: *mut u32) -> win::BOOL;
    fn Module32FirstW(snap: win::HANDLE, entry: *mut MODULEENTRY32W) -> win::BOOL;
    fn Module32NextW(snap: win::HANDLE, entry: *mut MODULEENTRY32W) -> win::BOOL;
}

fn wide_string(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// 找出子会话（与当前进程不同的 Session、非 0）里的 explorer.exe。
fn find_child_explorer() -> Option<(u32, u32)> {
    unsafe {
        let mut my_sid = 0u32;
        if ProcessIdToSessionId(win::GetCurrentProcessId(), &mut my_sid) == 0 {
            my_sid = 1;
        }
        let snap = win::CreateToolhelp32Snapshot(0x00000002, 0);
        if snap == 0 || snap == -1 {
            return None;
        }
        let mut entry = win::PROCESSENTRY32W::default();
        entry.dw_size = std::mem::size_of::<win::PROCESSENTRY32W>() as u32;
        let mut found: Option<(u32, u32)> = None;
        if win::Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let name = wide_to_string(&entry.sz_exe_file);
                if name.eq_ignore_ascii_case("explorer.exe") {
                    let pid = entry.th32_process_id;
                    let mut sid = 0u32;
                    if ProcessIdToSessionId(pid, &mut sid) != 0 && sid != 0 && sid != my_sid {
                        found = Some((sid, pid));
                        break;
                    }
                }
                if win::Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        win::CloseHandle(snap);
        found
    }
}

/// 跨会话注入：OpenProcess → VirtualAllocEx → WriteProcessMemory → CreateRemoteThread(LoadLibraryW)。
fn inject_dll(pid: u32, dll_path: &str) -> (bool, String) {
    let path = match std::fs::canonicalize(dll_path) {
        Ok(p) => p,
        Err(e) => return (false, format!("DLL 路径不可用：{e}")),
    };
    if !path.is_file() {
        return (false, format!("DLL 不存在：{}", path.display()));
    }
    let wide = wide_string(&path.to_string_lossy());
    let bytes = wide.len() * 2;
    unsafe {
        let mut h = win::OpenProcess(0x1F0FFF, 0, pid);
        if h == 0 {
            h = win::OpenProcess(0x043A, 0, pid);
        }
        if h == 0 {
            return (false, format!("OpenProcess({pid}) 失败 err={}", std::io::Error::last_os_error().raw_os_error().unwrap_or(0)));
        }
        let remote = VirtualAllocEx(h, ptr::null_mut(), bytes, 0x3000, 0x04);
        if remote.is_null() {
            let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
            win::CloseHandle(h);
            return (false, format!("VirtualAllocEx 失败 err={err}"));
        }
        let mut written = 0usize;
        if WriteProcessMemory(h, remote, wide.as_ptr() as *const c_void, bytes, &mut written) == 0 || written != bytes {
            let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
            VirtualFreeEx(h, remote, 0, 0x8000);
            win::CloseHandle(h);
            return (false, format!("WriteProcessMemory 失败 err={err}"));
        }
        let k32 = win::GetModuleHandleW(wide_string("kernel32.dll").as_ptr());
        let load_lib = if k32 != 0 {
            win::GetProcAddress(k32, b"LoadLibraryW\0".as_ptr())
        } else {
            ptr::null()
        };
        if load_lib.is_null() {
            VirtualFreeEx(h, remote, 0, 0x8000);
            win::CloseHandle(h);
            return (false, "取 LoadLibraryW 地址失败".to_string());
        }
        let start: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(load_lib);
        let mut tid = 0u32;
        let th = CreateRemoteThread(h, ptr::null_mut(), 0, Some(start), remote, 0, &mut tid);
        if th == 0 {
            let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
            VirtualFreeEx(h, remote, 0, 0x8000);
            win::CloseHandle(h);
            return (false, format!("CreateRemoteThread 失败 err={err}"));
        }
        WaitForSingleObject(th, 15000);
        let mut code = 0u32;
        GetExitCodeThread(th, &mut code);
        win::CloseHandle(th);
        VirtualFreeEx(h, remote, 0, 0x8000);
        win::CloseHandle(h);
        if code != 0 {
            (true, format!("注入成功（模块句柄 0x{code:X}）"))
        } else {
            (false, "LoadLibrary 返回 0".to_string())
        }
    }
}

fn module_loaded(pid: u32, name: &str) -> bool {
    unsafe {
        let snap = win::CreateToolhelp32Snapshot(0x00000008 | 0x00000010, pid);
        if snap == 0 || snap == -1 {
            return false;
        }
        let mut entry = MODULEENTRY32W::default();
        entry.dw_size = std::mem::size_of::<MODULEENTRY32W>() as u32;
        let mut loaded = false;
        if Module32FirstW(snap, &mut entry) != 0 {
            loop {
                if wide_to_string(&entry.sz_module).eq_ignore_ascii_case(name) {
                    loaded = true;
                    break;
                }
                if Module32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        win::CloseHandle(snap);
        loaded
    }
}

fn current_session_id() -> u32 {
    #[link(name = "kernel32")]
    extern "system" {
        fn WTSGetActiveConsoleSessionId() -> u32;
    }
    // fallback info: process id / session is not critical here
    unsafe { WTSGetActiveConsoleSessionId() }
}

pub fn run(args: &Value) -> ToolResult {
    let a = args_obj(args);
    let action = arg_string(&a, "action", "status").trim().to_lowercase();
    match action.as_str() {
        "status" => {
            let cred = load_credential();
            let host_pid = host_running();
            let ready_exists = host_ready_path().exists();
            let ready_text = std::fs::read_to_string(host_ready_path()).unwrap_or_default();
            let session_detail = if host_pid.is_some() {
                json!({
                    "host_pid": host_pid,
                    "ready_file": host_ready_path().to_string_lossy(),
                    "ready": ready_text,
                    "state": if ready_exists { "ready" } else { "starting" },
                    "user": cred.as_ref().map(|c| c.user.clone()),
                    "domain": cred.as_ref().map(|c| c.domain.clone()),
                    "protocol": "rdp",
                    "is_remote": false,
                })
            } else { Value::Null };
            let hint = if host_pid.is_none() {
                if cred.is_none() {
                    "没有活动的子会话。建会话需要先 setup 存密码，然后由一个常驻的 RDP 宿主进程发起连接——子会话的存活依赖那个宿主。"
                } else {
                    "已存密码，但还没有宿主进程建会话。"
                }
            } else {
                "子会话宿主正在运行。"
            };
            let (user, domain, _) = account_identity();
            let child = find_child_explorer();
            let caps = json!({
                "action": "status",
                "platform": platform_info(),
                "credential_account_kind": cred.as_ref().map(account_kind_of),
                "guard": guard_status(),
                "session_detail": session_detail,
                "hint": hint,
                "child_sessions_enabled": true,
                "child_session_id": child.map(|(sid, _)| sid),
                "child_explorer": child.map(|(_, pid)| pid),
                "can_inject": child.is_some(),
                "credential_saved": cred.is_some(),
                "credential_user": cred.as_ref().map(|c| if c.domain.is_empty() { c.user.clone() } else { format!("{}\\{}", c.domain, c.user) }),
                "current_account": format!("{}\\{}", domain, user),
                "script_runtimes": ["powershell"],
                "can_create_session": cred.is_some(),
                "host_running": host_pid.is_some(),
            });
            Ok(ok_json(caps))
        }
        "setup" => {
            let (mut user, mut domain, mut kind) = account_identity();
            let raw = arg_string(&a, "account", "");
            if !raw.trim().is_empty() {
                if let Some((d, u)) = raw.split_once('\\') {
                    user = u.trim().to_string();
                    domain = d.trim().to_string();
                    kind = if domain.eq_ignore_ascii_case(&std::env::var("COMPUTERNAME").unwrap_or_default()) { "local".into() } else if domain.to_lowercase().contains("azuread") { "entra".into() } else if domain.eq_ignore_ascii_case("MicrosoftAccount") { "microsoft".into() } else { "ad".into() };
                } else {
                    user = raw.trim().to_string();
                    domain.clear();
                    kind = if user.contains('@') { "entra".into() } else { "local".into() };
                }
            }
            if user.is_empty() {
                return Ok(ok_json(json!({ "action": "setup", "saved": false, "verified": false, "message": "取不到当前账户名（USERNAME 为空），setup 中止。" })));
            }
            if let Some(existing) = load_credential() {
                let check = Credential { user: user.clone(), domain: domain.clone(), password: existing.password.clone(), kind: existing.kind.clone() };
                let (ok, err) = verify_credential(&check);
                if ok {
                    return Ok(ok_json(json!({
                        "action": "setup", "already_saved": true, "verified": true,
                        "credential": format!("{}:{}", if domain.is_empty() { user.clone() } else { format!("{}\\{}", domain, user) }, existing.kind),
                        "account": if domain.is_empty() { user.clone() } else { format!("{}\\{}", domain, user) },
                        "account_kind": kind,
                        "message": "凭据已存在且验证通过，不用重复设置。",
                    })));
                }
                if err == 1909 {
                    return Ok(ok_json(json!({ "action": "setup", "saved": false, "verified": false, "error_code": err, "locked_out": true, "message": "账户当前被锁定，任何新登录（包括子会话）都会失败。等锁定窗口过去再试，期间不要继续输密码。" })));
                }
            }
            let Some((typed_user, _, password)) = prompt_credential() else {
                return Ok(ok_json(json!({ "action": "setup", "cancelled": true, "message": "用户取消了凭据输入。" })));
            };
            let cred = Credential { user: user.clone(), domain: domain.clone(), password, kind: kind.clone() };
            let (ok, err) = verify_credential(&cred);
            if !ok {
                let msg = match err {
                    1326 => format!("密码不对（按 {} 校验）。", if domain.is_empty() { user.clone() } else { format!("{}\\{}", domain, user) }),
                    1909 => "账户当前被锁定，等一会儿再试。".to_string(),
                    1330 => "密码已过期。".to_string(),
                    _ => format!("Windows 拒绝了这个凭据（错误码 {}）。", err),
                };
                return Ok(ok_json(json!({ "action": "setup", "saved": false, "verified": false, "error_code": err, "message": msg })));
            }
            if let Err(e) = save_credential(&cred) {
                return Ok(ok_json(json!({ "action": "setup", "saved": false, "verified": true, "message": format!("验证通过但保存凭据失败：{e}") })));
            }
            Ok(ok_json(json!({
                "action": "setup", "saved": true, "verified": true,
                "account": if domain.is_empty() { user.clone() } else { format!("{}\\{}", domain, user) },
                "account_kind": kind,
                "message": "凭据已验证并保存（DPAPI 加密），之后 start 不再询问。",
            })))
        }
        "forget" => {
            let path = cred_path();
            let removed = std::fs::remove_file(&path).is_ok();
            Ok(ok_json(json!({ "action": "forget", "removed": removed, "message": if removed { "已删除保存的凭据。" } else { "没有保存的凭据。" } })))
        }
        "guard" => {
            let enable = arg_bool(&a, "enable", true);
            let close_dialogs = arg_bool(&a, "close_dialogs", true);
            let keep_titles = arg_string(&a, "keep_titles", "");
            let v = install_guard(enable, close_dialogs, &keep_titles)?;
            Ok(ok_json(v))
        }
        "start" => {
            let Some(cred) = load_credential() else {
                return Ok(ok_json(json!({ "action": "start", "ok": false, "message": "还没有保存凭据；先 action=\"setup\" 存一次 Windows 密码。" })));
            };
            if host_running().is_some() {
                return Ok(ok_json(json!({ "action": "start", "ok": true, "already_running": true, "host_pid": host_running(), "message": "宿主已经在跑。" })));
            }
            let width = arg_i64(&a, "width", 1280).clamp(640, 3840);
            let height = arg_i64(&a, "height", 720).clamp(480, 2160);
            let visible = arg_bool(&a, "visible", true);
            let left = arg_i64(&a, "left", -1);
            let top = arg_i64(&a, "top", -1);
            let enable_guard = arg_bool(&a, "enable", true);
            let close_dialogs = arg_bool(&a, "close_dialogs", true);
            let keep_titles = arg_string(&a, "keep_titles", "");
            if enable_guard {
                let _ = install_guard(true, close_dialogs, &keep_titles);
            }
            let dir = temp_dir().join("dsh-gui-host");
            if let Err(e) = std::fs::create_dir_all(&dir) {
                return Ok(ok_json(json!({ "action": "start", "ok": false, "message": format!("创建宿主机目录失败：{e}") })));
            }
            let script = dir.join("host_rdp.ps1");
            if let Err(e) = std::fs::write(&script, include_str!("../../assets/host_rdp.ps1")) {
                return Ok(ok_json(json!({ "action": "start", "ok": false, "message": format!("写入宿主脚本失败：{e}") })));
            }
            let ready = host_ready_path();
            let stop = host_stop_path();
            let _ = std::fs::remove_file(&ready);
            let _ = std::fs::remove_file(&stop);
            let args = vec![
                "-NoProfile".to_string(),
                "-WindowStyle".to_string(), "Hidden".to_string(),
                "-ExecutionPolicy".to_string(), "Bypass".to_string(),
                "-File".to_string(), script.to_string_lossy().to_string(),
                "-ReadyFile".to_string(), ready.to_string_lossy().to_string(),
                "-StopFile".to_string(), stop.to_string_lossy().to_string(),
                "-Width".to_string(), width.to_string(),
                "-Height".to_string(), height.to_string(),
                "-Visible".to_string(), if visible { "true".to_string() } else { "false".to_string() },
                "-Left".to_string(), left.to_string(),
                "-Top".to_string(), top.to_string(),
            ];
            let mut secret = base64::engine::general_purpose::STANDARD.encode(cred.password.as_bytes());
            secret.push('\n');
            let pid = match win::spawn_process_with_stdin("powershell.exe", &args, secret.as_bytes(), Some(&dir.to_string_lossy()), true) {
                Ok(p) => p,
                Err(e) => return Ok(ok_json(json!({ "action": "start", "ok": false, "message": format!("启动宿主失败：{e}") }))),
            };
            let _ = std::fs::write(host_pid_path(), pid.to_string());
            let start = Instant::now();
            let mut ready_now = false;
            while start.elapsed() < Duration::from_secs(35) {
                if ready.exists() { ready_now = true; break; }
                if win::process_times(pid).is_none() { break; }
                std::thread::sleep(Duration::from_millis(400));
            }
            Ok(ok_json(json!({
                "action": "start",
                "ok": ready_now,
                "host_pid": pid,
                "ready": ready_now,
                "ready_file": ready.to_string_lossy(),
                "stop_file": stop.to_string_lossy(),
                "message": if ready_now {
                    "子会话宿主已就绪。宿主是独立进程，插件重载不影响它；Screen 截的是主桌面，要看子会话请看预览窗。"
                } else if win::process_times(pid).is_some() {
                    "宿主进程已启动，但 35 秒内还没写出就绪文件；稍后用 status 再看一次。"
                } else {
                    "宿主进程提前退出了，没建起子会话；检查账户密码/远程桌面组件后重试。"
                },
            })))
        }
        "stop" => {
            let _ = std::fs::write(host_stop_path(), "stop");
            let pid = host_running();
            if let Some(p) = pid {
                let start = Instant::now();
                while start.elapsed() < Duration::from_secs(6) && win::process_times(p).is_some() {
                    std::thread::sleep(Duration::from_millis(250));
                }
                if win::process_times(p).is_some() {
                    unsafe {
                        let h = win::OpenProcess(0x0001, 0, p);
                        if h != 0 {
                            let _ = win::TerminateProcess(h, 1);
                            CloseHandle(h);
                        }
                    }
                }
            }
            let _ = std::fs::remove_file(host_pid_path());
            let _ = set_run_key(None);
            Ok(ok_json(json!({ "action": "stop", "stopped": true, "host_pid": pid, "guard": guard_status(), "message": "已发出断开请求并撤下会话内守护。" })))
        }
        "inject" => {
            let dll = arg_string(&a, "dll_path", "");
            if dll.trim().is_empty() {
                return Ok(ok_json(json!({ "action": "inject", "ok": false, "message": "inject 需要 dll_path。" })));
            }
            let Some((sid, pid)) = find_child_explorer() else {
                return Ok(ok_json(json!({ "action": "inject", "ok": false, "message": "没有活动的子会话（找不到 explorer.exe）。" })));
            };
            let (ok, msg) = inject_dll(pid, &dll);
            let name = std::path::Path::new(&dll)
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| dll.clone());
            let present = if ok { module_loaded(pid, &name) } else { false };
            Ok(ok_json(json!({
                "action": "inject",
                "ok": ok,
                "session_id": sid,
                "target_pid": pid,
                "dll": name,
                "module_present": present,
                "message": msg,
            })))
        }
        _ => Err(format!("未知 action：{action}。可用 status / setup / inject / start / guard / stop / forget")),
    }
}