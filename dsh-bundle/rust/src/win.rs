#![allow(dead_code)]
use std::ffi::c_void;
use std::mem;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr;
use std::sync::atomic::{AtomicU64, Ordering};

pub type HWND = isize;
pub type HDC = isize;
pub type HBITMAP = isize;
pub type HICON = isize;
pub type HMODULE = isize;
pub type HKEY = isize;
pub type HANDLE = isize;
pub type BOOL = i32;
pub type HRESULT = i32;
pub type DWORD = u32;
pub type UINT = u32;
pub type LONG = i32;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;

pub const S_OK: HRESULT = 0;
pub const S_FALSE: HRESULT = 1;

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
impl RECT {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
pub struct GUID {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}
impl GUID {
    pub const fn new(data1: u32, data2: u16, data3: u16, d: [u8; 8]) -> Self {
        GUID {
            data1,
            data2,
            data3,
            data4: d,
        }
    }
    pub fn to_string_upper(&self) -> String {
        format!(
            "{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
            self.data1,
            self.data2,
            self.data3,
            self.data4[0],
            self.data4[1],
            self.data4[2],
            self.data4[3],
            self.data4[4],
            self.data4[5],
            self.data4[6],
            self.data4[7]
        )
    }
}

#[repr(C)]
#[derive(Default)]
pub struct FILETIME {
    pub low: u32,
    pub high: u32,
}
impl FILETIME {
    pub fn as_u64(&self) -> u64 {
        ((self.high as u64) << 32) | self.low as u64
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SYSTEMTIME {
    pub year: u16,
    pub month: u16,
    pub day_of_week: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub milliseconds: u16,
}

#[repr(C)]
struct STARTUPINFOW {
    cb: u32,
    lp_reserved: *mut u16,
    lp_desktop: *mut u16,
    lp_title: *mut u16,
    dw_x: u32,
    dw_y: u32,
    dw_x_size: u32,
    dw_y_size: u32,
    dw_x_count_chars: u32,
    dw_y_count_chars: u32,
    dw_fill_attribute: u32,
    dw_flags: u32,
    w_show_window: u16,
    cb_reserved2: u16,
    lp_reserved2: *mut u8,
    h_std_input: isize,
    h_std_output: isize,
    h_std_error: isize,
}

#[repr(C)]
struct PROCESS_INFORMATION {
    h_process: isize,
    h_thread: isize,
    dw_process_id: u32,
    dw_thread_id: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PROCESSENTRY32W {
    pub dw_size: u32,
    pub cnt_usage: u32,
    pub th32_process_id: u32,
    pub th32_default_heap_id: usize,
    pub th32_module_id: u32,
    pub cnt_threads: u32,
    pub th32_parent_process_id: u32,
    pub pc_pri_class_base: i32,
    pub dw_flags: u32,
    pub sz_exe_file: [u16; 260],
}
impl Default for PROCESSENTRY32W {
    fn default() -> Self { unsafe { mem::zeroed() } }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct PROCESS_MEMORY_COUNTERS {
    pub cb: u32,
    pub page_fault_count: u32,
    pub peak_working_set_size: usize,
    pub working_set_size: usize,
    pub quota_peak_paged_pool_usage: usize,
    pub quota_paged_pool_usage: usize,
    pub quota_peak_non_paged_pool_usage: usize,
    pub quota_non_paged_pool_usage: usize,
    pub pagefile_usage: usize,
    pub peak_pagefile_usage: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MONITORINFOEXW {
    pub cb_size: u32,
    pub rc_monitor: RECT,
    pub rc_work: RECT,
    pub dw_flags: u32,
    pub sz_device: [u16; 32],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct BITMAPINFOHEADER {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_x_pels_per_meter: i32,
    bi_y_pels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
}

#[repr(C)]
struct BITMAP {
    bm_type: i32,
    bm_width: i32,
    bm_height: i32,
    bm_width_bytes: i32,
    bm_planes: u16,
    bm_bits_pixel: u16,
    bm_bits: *mut c_void,
}

#[repr(C)]
struct ICONINFO {
    f_icon: BOOL,
    hbm_mask: isize,
    hbm_color: isize,
    x_hotspot: u32,
    y_hotspot: u32,
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetLastError() -> u32;
    pub fn CloseHandle(h: HANDLE) -> BOOL;
    pub fn GetCurrentProcessId() -> u32;
    pub fn GetCurrentProcess() -> HANDLE;
    pub fn GetModuleHandleW(name: *const u16) -> HMODULE;
    pub fn LoadLibraryW(name: *const u16) -> HMODULE;
    pub fn GetProcAddress(module: HMODULE, name: *const u8) -> *const c_void;
    pub fn GetLocalTime(st: *mut SYSTEMTIME);
    pub fn GlobalAlloc(flags: u32, bytes: usize) -> isize;
    pub fn GlobalLock(h: isize) -> *mut c_void;
    pub fn GlobalUnlock(h: isize) -> BOOL;
    pub fn GlobalFree(h: isize) -> isize;
    pub fn OpenProcess(access: u32, inherit: BOOL, pid: u32) -> HANDLE;
    pub fn QueryFullProcessImageNameW(h: HANDLE, flags: u32, buf: *mut u16, size: *mut u32) -> BOOL;
    pub fn TerminateProcess(h: HANDLE, exit_code: u32) -> BOOL;
    pub fn WaitForSingleObject(h: HANDLE, ms: u32) -> u32;
    pub fn GetExitCodeProcess(h: HANDLE, code: *mut u32) -> BOOL;
    pub fn GetProcessTimes(h: HANDLE, creation: *mut FILETIME, exit: *mut FILETIME, kernel: *mut FILETIME, user: *mut FILETIME) -> BOOL;
    pub fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> HANDLE;
    pub fn Process32FirstW(snap: HANDLE, entry: *mut PROCESSENTRY32W) -> BOOL;
    pub fn Process32NextW(snap: HANDLE, entry: *mut PROCESSENTRY32W) -> BOOL;
    pub fn CreateProcessW(
        app: *const u16,
        cmdline: *mut u16,
        proc_attr: *const c_void,
        thread_attr: *const c_void,
        inherit: BOOL,
        flags: u32,
        env: *const c_void,
        cwd: *const u16,
        startup: *mut STARTUPINFOW,
        info: *mut PROCESS_INFORMATION,
    ) -> BOOL;
    pub fn MultiByteToWideChar(cp: u32, flags: u32, src: *const u8, src_len: i32, dst: *mut u16, dst_len: i32) -> i32;
    pub fn WideCharToMultiByte(cp: u32, flags: u32, src: *const u16, src_len: i32, dst: *mut u8, dst_len: i32, def: *const u8, used: *mut BOOL) -> i32;
    pub fn GetSystemInfo(info: *mut SYSTEM_INFO);
    pub fn CreatePipe(read: *mut HANDLE, write: *mut HANDLE, attr: *const c_void, size: u32) -> BOOL;
    pub fn SetHandleInformation(h: HANDLE, mask: u32, flags: u32) -> BOOL;
    pub fn WriteFile(h: HANDLE, buf: *const u8, n: u32, written: *mut u32, ov: *const c_void) -> BOOL;
    pub fn CreateFileW(name: *const u16, access: u32, share: u32, sec: *const c_void, disp: u32, flags: u32, template: HANDLE) -> HANDLE;
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SYSTEM_INFO {
    pub arch: u16,
    pub reserved: u16,
    pub page_size: u32,
    pub min_app_addr: *mut c_void,
    pub max_app_addr: *mut c_void,
    pub active_processor_mask: usize,
    pub number_of_processors: u32,
    pub processor_type: u32,
    pub allocation_granularity: u32,
    pub processor_level: u16,
    pub processor_revision: u16,
}

#[link(name = "user32")]
extern "system" {
    pub fn SetProcessDPIAware() -> BOOL;
    pub fn SetProcessDpiAwarenessContext(ctx: isize) -> BOOL;
    pub fn GetForegroundWindow() -> HWND;
    pub fn GetDesktopWindow() -> HWND;
    pub fn GetWindowTextW(h: HWND, buf: *mut u16, n: i32) -> i32;
    pub fn GetWindowTextLengthW(h: HWND) -> i32;
    pub fn GetClassNameW(h: HWND, buf: *mut u16, n: i32) -> i32;
    pub fn GetWindowRect(h: HWND, rect: *mut RECT) -> BOOL;
    pub fn GetClientRect(h: HWND, rect: *mut RECT) -> BOOL;
    pub fn ClientToScreen(h: HWND, pt: *mut POINT) -> BOOL;
    pub fn GetWindowThreadProcessId(h: HWND, pid: *mut u32) -> u32;
    pub fn IsWindow(h: HWND) -> BOOL;
    pub fn IsWindowVisible(h: HWND) -> BOOL;
    pub fn IsIconic(h: HWND) -> BOOL;
    pub fn IsZoomed(h: HWND) -> BOOL;
    pub fn IsWindowEnabled(h: HWND) -> BOOL;
    pub fn ShowWindow(h: HWND, cmd: i32) -> BOOL;
    pub fn SetForegroundWindow(h: HWND) -> BOOL;
    pub fn BringWindowToTop(h: HWND) -> BOOL;
    pub fn MoveWindow(h: HWND, x: i32, y: i32, w: i32, hgt: i32, repaint: BOOL) -> BOOL;
    pub fn SetWindowPos(h: HWND, after: HWND, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> BOOL;
    pub fn EnumWindows(cb: extern "system" fn(HWND, LPARAM) -> BOOL, lparam: LPARAM) -> BOOL;
    pub fn EnumChildWindows(h: HWND, cb: extern "system" fn(HWND, LPARAM) -> BOOL, lparam: LPARAM) -> BOOL;
    pub fn GetWindow(h: HWND, cmd: u32) -> HWND;
    pub fn GetParent(h: HWND) -> HWND;
    pub fn GetAncestor(h: HWND, flags: u32) -> HWND;
    pub fn GetWindowLongPtrW(h: HWND, index: i32) -> isize;
    pub fn SetWindowLongPtrW(h: HWND, index: i32, val: isize) -> isize;
    pub fn SetCursorPos(x: i32, y: i32) -> BOOL;
    pub fn GetCursorPos(pt: *mut POINT) -> BOOL;
    pub fn EnumDisplayMonitors(hdc: HDC, clip: *const RECT, cb: extern "system" fn(isize, HDC, *mut RECT, LPARAM) -> BOOL, lparam: LPARAM) -> BOOL;
    pub fn GetMonitorInfoW(hmon: isize, info: *mut MONITORINFOEXW) -> BOOL;
    pub fn GetSystemMetrics(index: i32) -> i32;
    pub fn SendInput(count: u32, inputs: *mut INPUT, size: i32) -> u32;
    pub fn MapVirtualKeyW(code: u32, map_type: u32) -> u32;
    pub fn VkKeyScanW(ch: u16) -> i16;
    pub fn GetAsyncKeyState(vk: i32) -> i16;
    pub fn PostMessageW(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> BOOL;
    pub fn FindWindowW(class_name: *const u16, title: *const u16) -> HWND;
    pub fn SendMessageTimeoutW(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, flags: u32, timeout: u32, result: *mut usize) -> LRESULT;
    pub fn OpenClipboard(h: HWND) -> BOOL;
    pub fn CloseClipboard() -> BOOL;
    pub fn EmptyClipboard() -> BOOL;
    pub fn GetClipboardData(fmt: u32) -> HANDLE;
    pub fn SetClipboardData(fmt: u32, h: HANDLE) -> HANDLE;
    pub fn IsClipboardFormatAvailable(fmt: u32) -> BOOL;
    pub fn EnumClipboardFormats(fmt: u32) -> u32;
    pub fn PrintWindow(h: HWND, hdc: HDC, flags: u32) -> BOOL;
    pub fn GetWindowDC(h: HWND) -> HDC;
    pub fn ExtractIconExW(path: *const u16, index: i32, large: *mut HICON, small: *mut HICON, count: u32) -> u32;
    pub fn PrivateExtractIconsW(path: *const u16, index: i32, cx: i32, cy: i32, icon: *mut HICON, id: *mut u32, count: u32, flags: u32) -> u32;
    pub fn DestroyIcon(icon: HICON) -> BOOL;
    pub fn GetIconInfo(icon: HICON, info: *mut ICONINFO) -> BOOL;
    pub fn MessageBoxW(hwnd: HWND, text: *const u16, caption: *const u16, flags: u32) -> i32;
    pub fn SetWindowsHookExW(idhook: i32, proc_: Option<extern "system" fn(i32, WPARAM, LPARAM) -> LRESULT>, hmod: HMODULE, thread_id: u32) -> isize;
    pub fn UnhookWindowsHookEx(hook: isize) -> BOOL;
    pub fn CallNextHookEx(hook: isize, code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT;
    pub fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: u32, max: u32) -> i32;
    pub fn TranslateMessage(msg: *const MSG) -> BOOL;
    pub fn DispatchMessageW(msg: *const MSG) -> LRESULT;
}

#[repr(C)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: u32,
    pub wparam: WPARAM,
    pub lparam: LPARAM,
    pub time: u32,
    pub pt: POINT,
}

#[repr(C)]
struct KBDLLHOOKSTRUCT {
    vk_code: u32,
    scan_code: u32,
    flags: u32,
    time: u32,
    extra_info: usize,
}

#[repr(C)]
struct MSLLHOOKSTRUCT {
    pt: POINT,
    mouse_data: u32,
    flags: u32,
    time: u32,
    extra_info: usize,
}

static PHYSICAL_INPUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static HOOKS_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn keyboard_is_physical(flags: u32) -> bool {
    // LLKHF_INJECTED = 0x10：只把真实键盘当作用户接管
    flags & 0x10 == 0
}

pub fn mouse_is_physical(flags: u32) -> bool {
    // LLMHF_INJECTED = 0x01：只把真实鼠标动作当作用户接管
    flags & 0x01 == 0
}

extern "system" fn ll_keyboard_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = unsafe { &*(lp as *const KBDLLHOOKSTRUCT) };
        if keyboard_is_physical(info.flags) {
            PHYSICAL_INPUT.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }
    unsafe { CallNextHookEx(0, code, wp, lp) }
}

extern "system" fn ll_mouse_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = unsafe { &*(lp as *const MSLLHOOKSTRUCT) };
        if mouse_is_physical(info.flags) {
            PHYSICAL_INPUT.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }
    unsafe { CallNextHookEx(0, code, wp, lp) }
}

static HOOKS_READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 安装低级键鼠钩子；用户一动真实鼠标键盘就把接管标记置位。
pub fn ensure_input_hooks() {
    if HOOKS_STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(500);
        while !HOOKS_READY.load(std::sync::atomic::Ordering::SeqCst) && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || unsafe {
        let hmod = GetModuleHandleW(ptr::null());
        let kh = SetWindowsHookExW(13, Some(ll_keyboard_proc), hmod, 0);
        let mh = SetWindowsHookExW(14, Some(ll_mouse_proc), hmod, 0);
        HOOKS_READY.store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = tx.send(());
        if kh == 0 && mh == 0 {
            return;
        }
        let mut msg: MSG = mem::zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
    let _ = rx.recv_timeout(std::time::Duration::from_millis(500));
}

pub fn take_physical_release() -> bool {
    PHYSICAL_INPUT.swap(false, std::sync::atomic::Ordering::SeqCst)
}

pub fn physical_release_pending() -> bool {
    PHYSICAL_INPUT.load(std::sync::atomic::Ordering::SeqCst)
}

pub fn clear_physical_release() {
    PHYSICAL_INPUT.store(false, std::sync::atomic::Ordering::SeqCst);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YesNoResult {
    Yes,
    No,
    Timeout,
}

/// WM_COMMAND 里「否」按钮的命令 ID。MB_YESNO 只有「是/否」，
/// 没有 Cancel 按钮，所以只能用 IDNO 关闭（IDCANCEL 会被忽略）。
const IDNO: usize = 7;

/// 在独立 UI 线程弹确认框，最多等 timeout；超时会关掉弹窗并返回 Timeout，不阻塞 MCP 通道。
pub fn message_box_yes_no_timeout(title: &str, text: &str, timeout: std::time::Duration) -> YesNoResult {
    let title_owned = title.to_string();
    let text_owned = text.to_string();
    let (tx, rx) = std::sync::mpsc::channel::<i32>();
    std::thread::spawn(move || {
        let t: Vec<u16> = text_owned_encode(&title_owned);
        let m: Vec<u16> = text_owned_encode(&text_owned);
        // MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SETFOREGROUND | MB_TOPMOST
        let flags = 0x0000_0004 | 0x0000_0030 | 0x0000_0100 | 0x0001_0000 | 0x0004_0000;
        let r = unsafe { MessageBoxW(0, m.as_ptr(), t.as_ptr(), flags) };
        let _ = tx.send(r);
    });
    match rx.recv_timeout(timeout) {
        Ok(6) => YesNoResult::Yes,
        Ok(_) => YesNoResult::No,
        Err(_) => {
            close_message_box(title);
            let _ = rx.recv_timeout(std::time::Duration::from_millis(500));
            YesNoResult::Timeout
        }
    }
}

/// 关掉超时后仍在的确认框。
///
/// 关键：`MessageBoxW` 的 owner 传的是 NULL，owner 为空时它不处理 WM_CLOSE，
/// 只发 WM_CLOSE 会让框永远留在屏幕上（实测：连续两次超时后残留 2 个对话框）。
/// 关闭要发 WM_COMMAND + IDNO(7)：MB_YESNO 只有「是/否」两个按钮，
/// 没有 Cancel，IDCANCEL(2) 是个不存在的按钮 ID，MessageBox 会直接忽略它
/// （实测 IDCANCEL 无效、IDNO 有效）。
///
/// 另外注意：框是 MessageBoxW 在自己线程上开的模态循环，跨线程关闭必须用
/// 同步消息（会切到目标线程执行）；PostMessage 只进消息队列，
/// 框的模态循环不处理它，实测发出去没反应。
fn close_message_box(title: &str) {
    unsafe {
        let class = wide("#32770");
        let title_w = wide(title);
        let mut result: usize = 0;
        for _ in 0..5 {
            let mut hwnd = FindWindowW(class.as_ptr(), title_w.as_ptr());
            if hwnd == 0 {
                return;
            }
            // WM_COMMAND / IDNO：MB_YESNO 没有 Cancel 按钮，只能用「否」关。
            // 用同步消息而不是 PostMessage：跨线程要切到框所在线程执行。
            // 带超时，免得目标线程卡住时把调用方也拖死。
            SendMessageTimeoutW(hwnd, 0x0111, IDNO, 0, 0x0002, 2000, &mut result);
            std::thread::sleep(std::time::Duration::from_millis(80));
            hwnd = FindWindowW(class.as_ptr(), title_w.as_ptr());
            if hwnd != 0 {
                // 兜底：部分情况下 IDNO 会被默认按钮逻辑吞掉，再试一次 WM_CLOSE。
                SendMessageTimeoutW(hwnd, 0x0010, 0, 0, 0x0002, 2000, &mut result);
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
        }
    }
}

fn text_owned_encode(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[link(name = "gdi32")]
extern "system" {
    pub fn GetDC(h: HWND) -> HDC;
    pub fn ReleaseDC(h: HWND, dc: HDC) -> i32;
    pub fn CreateCompatibleDC(dc: HDC) -> HDC;
    pub fn DeleteDC(dc: HDC) -> BOOL;
    pub fn CreateCompatibleBitmap(dc: HDC, w: i32, h: i32) -> HBITMAP;
    pub fn SelectObject(dc: HDC, obj: isize) -> isize;
    pub fn DeleteObject(obj: isize) -> BOOL;
    pub fn BitBlt(dst: HDC, x: i32, y: i32, w: i32, h: i32, src: HDC, sx: i32, sy: i32, rop: u32) -> BOOL;
    pub fn StretchBlt(dst: HDC, x: i32, y: i32, w: i32, h: i32, src: HDC, sx: i32, sy: i32, sw: i32, sh: i32, rop: u32) -> BOOL;
    pub fn SetStretchBltMode(dc: HDC, mode: i32) -> i32;
    pub fn GetDIBits(dc: HDC, bmp: HBITMAP, start: u32, lines: u32, bits: *mut c_void, info: *mut BITMAPINFOHEADER, usage: u32) -> i32;
    pub fn GetDeviceCaps(dc: HDC, index: i32) -> i32;
    pub fn GetObjectW(obj: isize, bytes: i32, out: *mut c_void) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    pub fn ShellExecuteW(hwnd: HWND, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
    pub fn SHGetFolderPathW(hwnd: HWND, csidl: i32, token: isize, flags: u32, path: *mut u16) -> HRESULT;
    pub fn SHFileOperationW(op: *mut SHFILEOPSTRUCTW) -> i32;
    pub fn SHGetFileInfoW(path: *const u16, attrs: u32, info: *mut SHFILEINFOW, size: u32, flags: u32) -> usize;
}

#[repr(C)]
pub struct SHFILEOPSTRUCTW {
    pub hwnd: HWND,
    pub w_func: u32,
    pub p_from: *const u16,
    pub p_to: *const u16,
    pub f_flags: u16,
    pub f_any_operations_aborted: BOOL,
    pub h_name_mappings: isize,
    pub lpsz_progress_title: *const u16,
}

#[repr(C)]
pub struct SHFILEINFOW {
    pub h_icon: HICON,
    pub i_icon: i32,
    pub dw_attributes: u32,
    pub sz_display_name: [u16; 260],
    pub sz_type_name: [u16; 80],
}

#[link(name = "ole32")]
extern "system" {
    pub fn CoInitializeEx(reserved: *const c_void, coinit: u32) -> HRESULT;
    pub fn CoUninitialize();
    pub fn CoCreateInstance(clsid: *const GUID, outer: *const c_void, ctx: u32, riid: *const GUID, out: *mut *mut c_void) -> HRESULT;
}

#[link(name = "oleaut32")]
extern "system" {
    pub fn SysAllocStringLen(src: *const u16, len: u32) -> *mut u16;
    pub fn SysFreeString(bstr: *mut u16);
}

#[link(name = "advapi32")]
extern "system" {
    pub fn RegOpenKeyExW(key: HKEY, subkey: *const u16, options: u32, sam: u32, out: *mut HKEY) -> i32;
    pub fn RegCreateKeyExW(key: HKEY, subkey: *const u16, options: u32, class: *const u16, disposition: u32, sam: u32, sec: *const c_void, out: *mut HKEY, disp: *mut u32) -> i32;
    pub fn RegQueryValueExW(key: HKEY, name: *const u16, reserved: *mut u32, ty: *mut u32, data: *mut u8, size: *mut u32) -> i32;
    pub fn RegSetValueExW(key: HKEY, name: *const u16, reserved: u32, ty: u32, data: *const u8, size: u32) -> i32;
    pub fn RegDeleteValueW(key: HKEY, name: *const u16) -> i32;
    pub fn RegDeleteTreeW(key: HKEY, subkey: *const u16) -> i32;
    pub fn RegEnumValueW(key: HKEY, index: u32, name: *mut u16, name_len: *mut u32, reserved: *mut u32, ty: *mut u32, data: *mut u8, size: *mut u32) -> i32;
    pub fn RegEnumKeyExW(key: HKEY, index: u32, name: *mut u16, name_len: *mut u32, reserved: *mut u32, class: *mut u16, class_len: *mut u32, write_time: *mut FILETIME) -> i32;
    pub fn RegCloseKey(key: HKEY) -> i32;
    pub fn RegQueryInfoKeyW(key: HKEY, class: *mut u16, class_len: *mut u32, reserved: *mut u32, subkeys: *mut u32, max_subkey: *mut u32, max_class: *mut u32, values: *mut u32, max_value_name: *mut u32, max_value: *mut u32, sec: *mut u32, last_write: *mut FILETIME) -> i32;
}

#[link(name = "psapi")]
extern "system" {
    pub fn GetProcessMemoryInfo(h: HANDLE, out: *mut PROCESS_MEMORY_COUNTERS, cb: u32) -> BOOL;
}

#[link(name = "winhttp")]
extern "system" {
    pub fn WinHttpOpen(agent: *const u16, access: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> isize;
    pub fn WinHttpConnect(session: isize, host: *const u16, port: u16, reserved: u32) -> isize;
    pub fn WinHttpOpenRequest(connect: isize, method: *const u16, path: *const u16, version: *const u16, referrer: *const u16, accept_types: *const *const u16, flags: u32) -> isize;
    pub fn WinHttpSendRequest(request: isize, headers: *const u16, headers_len: u32, optional: *const c_void, optional_len: u32, total_len: u32, context: usize) -> BOOL;
    pub fn WinHttpReceiveResponse(request: isize, reserved: *mut c_void) -> BOOL;
    pub fn WinHttpQueryHeaders(request: isize, info_level: u32, name: *const u16, buffer: *mut c_void, buffer_len: *mut u32, index: *mut u32) -> BOOL;
    pub fn WinHttpReadData(request: isize, buffer: *mut c_void, to_read: u32, read: *mut u32) -> BOOL;
    pub fn WinHttpCloseHandle(h: isize) -> BOOL;
    pub fn WinHttpSetTimeouts(h: isize, resolve: i32, connect: i32, send: i32, receive: i32) -> BOOL;
}

// ---------------------------- input structures ----------------------------

#[repr(C)]
#[derive(Clone, Copy)]
struct MOUSEINPUT {
    dx: i32,
    dy: i32,
    mouse_data: u32,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct KEYBDINPUT {
    w_vk: u16,
    w_scan: u16,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
}
#[repr(C)]
#[derive(Clone, Copy)]
union INPUTUNION {
    mi: MOUSEINPUT,
    ki: KEYBDINPUT,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct INPUT {
    r#type: u32,
    u: INPUTUNION,
}

pub const INPUT_MOUSE: u32 = 0;
pub const INPUT_KEYBOARD: u32 = 1;
pub const MOUSEEVENTF_MOVE: u32 = 0x0001;
pub const MOUSEEVENTF_LEFTDOWN: u32 = 0x0002;
pub const MOUSEEVENTF_LEFTUP: u32 = 0x0004;
pub const MOUSEEVENTF_RIGHTDOWN: u32 = 0x0008;
pub const MOUSEEVENTF_RIGHTUP: u32 = 0x0010;
pub const MOUSEEVENTF_MIDDLEDOWN: u32 = 0x0020;
pub const MOUSEEVENTF_MIDDLEUP: u32 = 0x0040;
pub const MOUSEEVENTF_WHEEL: u32 = 0x0800;
pub const MOUSEEVENTF_HWHEEL: u32 = 0x0100;
pub const MOUSEEVENTF_ABSOLUTE: u32 = 0x8000;
pub const MOUSEEVENTF_VIRTUALDESK: u32 = 0x4000;
pub const KEYEVENTF_KEYUP: u32 = 0x0002;
pub const KEYEVENTF_UNICODE: u32 = 0x0004;

// ---------------------------- helpers ----------------------------

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_wide_buf(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub unsafe fn from_wide_ptr(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut n = 0usize;
    while *p.add(n) != 0 && n < 65536 {
        n += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
}

pub unsafe fn bstr_to_string(ptr: *mut u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    // BSTR 长度前缀记录的是字节数，不是 UTF-16 码元数
    let byte_len = *((ptr as *const u32).offset(-1)) as usize;
    let len = byte_len / 2;
    let s = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
    SysFreeString(ptr);
    s
}

pub unsafe fn alloc_bstr(s: &str) -> *mut u16 {
    let v: Vec<u16> = s.encode_utf16().collect();
    SysAllocStringLen(v.as_ptr(), v.len() as u32)
}

pub fn os_wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

pub unsafe fn com_vtable_ptr(this: *mut c_void) -> *const *const c_void {
    *(this as *const *const *const c_void)
}

pub unsafe fn com_release(this: *mut c_void) {
    if !this.is_null() {
        let vt = com_vtable_ptr(this);
        let f: unsafe extern "system" fn(*mut c_void) -> u32 = mem::transmute(*vt.add(2));
        f(this);
    }
}

pub unsafe fn co_init() {
    thread_local! {
        static COM_READY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if COM_READY.with(|c| c.replace(true)) {
        return;
    }
    // COINIT_APARTMENTTHREADED = 0x2；进程内所有 UIA/COM 调用集中在主工作线程。
    let _ = CoInitializeEx(ptr::null(), 0x2);
}

pub unsafe fn co_create(clsid: &GUID, ctx: u32, riid: &GUID) -> Result<*mut c_void, String> {
    let mut out: *mut c_void = ptr::null_mut();
    let hr = CoCreateInstance(clsid, ptr::null(), ctx, riid, &mut out);
    if hr < 0 || out.is_null() {
        Err(format!("CoCreateInstance failed: 0x{:08X}", hr as u32))
    } else {
        Ok(out)
    }
}

pub fn now_stamp() -> String {
    unsafe {
        let mut st = SYSTEMTIME::default();
        GetLocalTime(&mut st);
        format!(
            "{:04}{:02}{:02}_{:02}{:02}{:02}_{:03}",
            st.year, st.month, st.day, st.hour, st.minute, st.second, st.milliseconds
        )
    }
}

pub fn init_dpi() {
    unsafe {
        // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 = -4
        if SetProcessDpiAwarenessContext(-4) == 0 {
            let _ = SetProcessDPIAware();
        }
    }
}

// ---------------------------- windows / processes ----------------------------

#[derive(Clone, Debug)]
pub struct WindowInfo {
    pub hwnd: HWND,
    pub title: String,
    pub class: String,
    pub pid: u32,
    pub exe: String,
    pub rect: RECT,
    pub visible: bool,
    pub minimized: bool,
    pub ex_style: isize,
    pub style: isize,
}

pub fn get_window_title(hwnd: HWND) -> String {
    unsafe {
        let mut buf = [0u16; 1024];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if n <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

pub fn get_window_class(hwnd: HWND) -> String {
    unsafe {
        let mut buf = [0u16; 512];
        let n = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if n <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

pub fn window_rect(hwnd: HWND) -> RECT {
    unsafe {
        let mut r = RECT::default();
        let _ = GetWindowRect(hwnd, &mut r);
        r
    }
}

pub fn window_pid(hwnd: HWND) -> u32 {
    unsafe {
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        pid
    }
}

pub fn process_exe(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    unsafe {
        let h = OpenProcess(0x1000, 0, pid);
        if h == 0 {
            return String::new();
        }
        let mut buf = [0u16; 1024];
        let mut sz = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut sz);
        CloseHandle(h);
        if ok != 0 {
            String::from_utf16_lossy(&buf[..sz as usize])
        } else {
            String::new()
        }
    }
}

pub fn process_base_name(pid: u32) -> String {
    let exe = process_exe(pid);
    Path::new(&exe)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

extern "system" fn enum_windows_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        let list = &mut *(lparam as *mut Vec<HWND>);
        list.push(hwnd);
    }
    1
}

pub fn top_level_hwnds() -> Vec<HWND> {
    let mut list: Vec<HWND> = Vec::new();
    unsafe {
        EnumWindows(enum_windows_cb, &mut list as *mut _ as LPARAM);
    }
    list
}

pub fn list_windows() -> Vec<WindowInfo> {
    let mut out = Vec::new();
    for hwnd in top_level_hwnds() {
        unsafe {
            if IsWindow(hwnd) == 0 {
                continue;
            }
            let title = get_window_title(hwnd);
            let class = get_window_class(hwnd);
            let pid = window_pid(hwnd);
            let exe = process_exe(pid);
            let rect = window_rect(hwnd);
            let visible = IsWindowVisible(hwnd) != 0;
            let minimized = IsIconic(hwnd) != 0;
            let ex_style = GetWindowLongPtrW(hwnd, -20);
            let style = GetWindowLongPtrW(hwnd, -16);
            out.push(WindowInfo {
                hwnd,
                title,
                class,
                pid,
                exe,
                rect,
                visible,
                minimized,
                ex_style,
                style,
            });
        }
    }
    out
}

pub fn visible_windows() -> Vec<WindowInfo> {
    list_windows()
        .into_iter()
        .filter(|w| {
            w.visible
                && !w.title.is_empty()
                && w.rect.width() > 0
                && w.rect.height() > 0
                && (w.ex_style & 0x80) == 0 // WS_EX_TOOLWINDOW
                && w.class != "Progman"
                && w.class != "WorkerW"
                && w.class != "Shell_TrayWnd"
                && w.class != "Windows.UI.Core.CoreWindow"
                && w.class != "ApplicationFrameWindow" && false || (w.visible && !w.title.is_empty() && w.rect.width() > 0 && w.rect.height() > 0 && (w.ex_style & 0x80) == 0 && w.class != "Progman" && w.class != "WorkerW" && w.class != "Shell_TrayWnd" && w.class != "Windows.UI.Core.CoreWindow")
        })
        .collect()
}

pub fn find_window(query: &str) -> Option<WindowInfo> {
    let q = query.to_lowercase();
    let wins = list_windows();
    wins.iter()
        .filter(|w| w.visible && !w.title.is_empty())
        .find(|w| {
            w.title.to_lowercase().contains(&q)
                || w.class.to_lowercase().contains(&q)
                || w.exe.to_lowercase().contains(&q)
        })
        .cloned()
        .or_else(|| {
            wins.iter()
                .find(|w| {
                    w.title.to_lowercase().contains(&q)
                        || w.class.to_lowercase().contains(&q)
                        || w.exe.to_lowercase().contains(&q)
                })
                .cloned()
        })
}

pub fn focused_window() -> Option<WindowInfo> {
    unsafe {
        let h = GetForegroundWindow();
        if h == 0 {
            return None;
        }
        let title = get_window_title(h);
        let class = get_window_class(h);
        let pid = window_pid(h);
        Some(WindowInfo {
            hwnd: h,
            title,
            class,
            pid,
            exe: process_exe(pid),
            rect: window_rect(h),
            visible: IsWindowVisible(h) != 0,
            minimized: IsIconic(h) != 0,
            ex_style: GetWindowLongPtrW(h, -20),
            style: GetWindowLongPtrW(h, -16),
        })
    }
}

pub fn activate_window(hwnd: HWND) -> bool {
    unsafe {
        if IsWindow(hwnd) == 0 {
            return false;
        }
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, 9); // SW_RESTORE
        } else {
            ShowWindow(hwnd, 5); // SW_SHOW
        }
        BringWindowToTop(hwnd);
        let ok = SetForegroundWindow(hwnd) != 0;
        ok
    }
}

// ---------------------------- monitors / capture ----------------------------

#[derive(Clone, Debug)]
pub struct MonitorInfo {
    pub index: usize,
    pub device: String,
    pub primary: bool,
    pub rect: RECT,
    pub work: RECT,
    pub dpi: u32,
}

extern "system" fn enum_monitors_cb(hmon: isize, _hdc: HDC, _rect: *mut RECT, lparam: LPARAM) -> BOOL {
    unsafe {
        let list = &mut *(lparam as *mut Vec<(isize, MONITORINFOEXW)>);
        let mut info: MONITORINFOEXW = mem::zeroed();
        info.cb_size = mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmon, &mut info) != 0 {
            list.push((hmon, info));
        }
    }
    1
}

fn get_dpi_for_monitor(hmon: isize) -> u32 {
    unsafe {
        let h = LoadLibraryW(wide("shcore.dll").as_ptr());
        if h != 0 {
            let proc_name = b"GetDpiForMonitor\0";
            let p = GetProcAddress(h, proc_name.as_ptr());
            if !p.is_null() {
                let f: unsafe extern "system" fn(isize, i32, *mut u32, *mut u32) -> HRESULT = mem::transmute(p);
                let mut x: u32 = 0;
                let mut y: u32 = 0;
                let hr = f(hmon, 0, &mut x, &mut y);
                if hr == 0 && x > 0 {
                    return x;
                }
            }
        }
        let dc = GetDC(0);
        let dpi = GetDeviceCaps(dc, 88); // LOGPIXELSX
        ReleaseDC(0, dc);
        if dpi > 0 {
            dpi as u32
        } else {
            96
        }
    }
}

pub fn list_monitors() -> Vec<MonitorInfo> {
    let mut raw: Vec<(isize, MONITORINFOEXW)> = Vec::new();
    unsafe {
        EnumDisplayMonitors(0, ptr::null(), enum_monitors_cb, &mut raw as *mut _ as LPARAM);
    }
    let mut rows: Vec<MonitorInfo> = raw
        .into_iter()
        .map(|(hmon, info)| MonitorInfo {
            index: 0,
            device: from_wide_buf(&info.sz_device),
            primary: (info.dw_flags & 1) != 0,
            rect: info.rc_monitor,
            work: info.rc_work,
            dpi: get_dpi_for_monitor(hmon),
        })
        .collect();
    // Sort by x,y; primary first is not required but stable order by left/top.
    rows.sort_by_key(|m| (m.rect.left, m.rect.top));
    for (i, m) in rows.iter_mut().enumerate() {
        m.index = i;
    }
    rows
}

pub fn virtual_screen_rect() -> RECT {
    unsafe {
        RECT {
            left: GetSystemMetrics(76),   // SM_XVIRTUALSCREEN
            top: GetSystemMetrics(77),    // SM_YVIRTUALSCREEN
            right: GetSystemMetrics(76) + GetSystemMetrics(78),
            bottom: GetSystemMetrics(77) + GetSystemMetrics(79),
        }
    }
}

pub struct CapturedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Capture a screen rectangle in physical virtual-screen pixels (left, top, right, bottom).
pub fn capture_region(region: RECT) -> Result<CapturedImage, String> {
    let w = region.width().max(0);
    let h = region.height().max(0);
    if w <= 0 || h <= 0 {
        return Err("截图区域为空".to_string());
    }
    unsafe {
        let screen_dc = GetDC(0);
        if screen_dc == 0 {
            return Err("GetDC 失败".to_string());
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        let bmp = CreateCompatibleBitmap(screen_dc, w, h);
        if mem_dc == 0 || bmp == 0 {
            if bmp != 0 {
                DeleteObject(bmp);
            }
            if mem_dc != 0 {
                DeleteDC(mem_dc);
            }
            ReleaseDC(0, screen_dc);
            return Err("创建兼容位图失败".to_string());
        }
        let old = SelectObject(mem_dc, bmp);
        // SRCCOPY | CAPTUREBLT
        let ok = BitBlt(mem_dc, 0, 0, w, h, screen_dc, region.left, region.top, 0x00CC0020 | 0x40000000);
        if ok == 0 {
            // Retry without CAPTUREBLT
            BitBlt(mem_dc, 0, 0, w, h, screen_dc, region.left, region.top, 0x00CC0020);
        }
        let mut bi = BITMAPINFOHEADER {
            bi_size: mem::size_of::<BITMAPINFOHEADER>() as u32,
            bi_width: w,
            bi_height: -h,
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: 0,
            bi_size_image: 0,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        };
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(mem_dc, bmp, 0, h as u32, buf.as_mut_ptr() as *mut c_void, &mut bi, 0);
        SelectObject(mem_dc, old);
        DeleteObject(bmp);
        DeleteDC(mem_dc);
        ReleaseDC(0, screen_dc);
        if lines == 0 {
            return Err("GetDIBits 失败".to_string());
        }
        // BGRA -> RGBA, force alpha 255
        for chunk in buf.chunks_exact_mut(4) {
            chunk.swap(0, 2);
            chunk[3] = 255;
        }
        Ok(CapturedImage {
            width: w as u32,
            height: h as u32,
            rgba: buf,
        })
    }
}

pub fn capture_window(hwnd: HWND) -> Result<CapturedImage, String> {
    unsafe {
        let rect = window_rect(hwnd);
        let w = rect.width().max(1);
        let h = rect.height().max(1);
        let screen_dc = GetDC(0);
        let mem_dc = CreateCompatibleDC(screen_dc);
        let bmp = CreateCompatibleBitmap(screen_dc, w, h);
        if mem_dc == 0 || bmp == 0 {
            if bmp != 0 {
                DeleteObject(bmp);
            }
            if mem_dc != 0 {
                DeleteDC(mem_dc);
            }
            ReleaseDC(0, screen_dc);
            return Err("创建位图失败".to_string());
        }
        let old = SelectObject(mem_dc, bmp);
        // 2 = PW_RENDERFULLCONTENT
        let mut ok = PrintWindow(hwnd, mem_dc, 2);
        if ok == 0 {
            ok = PrintWindow(hwnd, mem_dc, 0);
        }
        if ok == 0 {
            let _ = BitBlt(mem_dc, 0, 0, w, h, screen_dc, rect.left, rect.top, 0x00CC0020 | 0x40000000);
        }
        let mut bi = BITMAPINFOHEADER {
            bi_size: mem::size_of::<BITMAPINFOHEADER>() as u32,
            bi_width: w,
            bi_height: -h,
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: 0,
            bi_size_image: 0,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        };
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(mem_dc, bmp, 0, h as u32, buf.as_mut_ptr() as *mut c_void, &mut bi, 0);
        SelectObject(mem_dc, old);
        DeleteObject(bmp);
        DeleteDC(mem_dc);
        ReleaseDC(0, screen_dc);
        if lines == 0 {
            return Err("读取窗口位图失败".to_string());
        }
        for chunk in buf.chunks_exact_mut(4) {
            chunk.swap(0, 2);
            chunk[3] = 255;
        }
        Ok(CapturedImage {
            width: w as u32,
            height: h as u32,
            rgba: buf,
        })
    }
}

pub fn resize_rgba(img: &CapturedImage, new_w: u32, new_h: u32) -> CapturedImage {
    if new_w == img.width && new_h == img.height {
        return CapturedImage {
            width: img.width,
            height: img.height,
            rgba: img.rgba.clone(),
        };
    }
    let mut out = vec![0u8; (new_w * new_h * 4) as usize];
    for y in 0..new_h {
        let sy = ((y as f64 + 0.5) * img.height as f64 / new_h as f64 - 0.5).max(0.0) as u32;
        let sy = sy.min(img.height - 1);
        for x in 0..new_w {
            let sx = ((x as f64 + 0.5) * img.width as f64 / new_w as f64 - 0.5).max(0.0) as u32;
            let sx = sx.min(img.width - 1);
            let si = ((sy * img.width + sx) * 4) as usize;
            let di = ((y * new_w + x) * 4) as usize;
            out[di..di + 4].copy_from_slice(&img.rgba[si..si + 4]);
        }
    }
    CapturedImage {
        width: new_w,
        height: new_h,
        rgba: out,
    }
}

pub fn draw_rect(img: &mut CapturedImage, x: i32, y: i32, w: i32, h: i32, color: [u8; 4], thick: i32) {
    let put = |img: &mut CapturedImage, px: i32, py: i32, c: [u8; 4]| {
        if px >= 0 && py >= 0 && px < img.width as i32 && py < img.height as i32 {
            let idx = ((py as u32 * img.width + px as u32) * 4) as usize;
            img.rgba[idx..idx + 4].copy_from_slice(&c);
        }
    };
    for t in 0..thick {
        for px in x + t..x + w - t {
            put(img, px, y + t, color);
            put(img, px, y + h - t, color);
        }
        for py in y + t..y + h - t {
            put(img, x + t, py, color);
            put(img, x + w - t, py, color);
        }
    }
}

pub fn draw_line_v(img: &mut CapturedImage, x: i32, color: [u8; 4]) {
    for y in 0..img.height as i32 {
        if x >= 0 && x < img.width as i32 {
            let idx = ((y as u32 * img.width + x as u32) * 4) as usize;
            img.rgba[idx..idx + 4].copy_from_slice(&color);
        }
    }
}
pub fn draw_line_h(img: &mut CapturedImage, y: i32, color: [u8; 4]) {
    for x in 0..img.width as i32 {
        if y >= 0 && y < img.height as i32 {
            let idx = ((y as u32 * img.width + x as u32) * 4) as usize;
            img.rgba[idx..idx + 4].copy_from_slice(&color);
        }
    }
}

pub fn encode_png(img: &CapturedImage) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, img.width, img.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&img.rgba).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

// ---------------------------- clipboard ----------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardRead {
    Text(String),
    Empty,
    NonText,
    Unavailable(String),
}

fn open_clipboard_retry() -> bool {
    for i in 0..6u64 {
        if unsafe { OpenClipboard(0) } != 0 {
            return true;
        }
        if i < 5 {
            std::thread::sleep(std::time::Duration::from_millis(20 + i * 10));
        }
    }
    false
}

fn clipboard_formats_are_plain_text(formats: &[u32]) -> bool {
    formats.contains(&13) && formats.iter().all(|f| matches!(*f, 13 | 1 | 7 | 16))
}

unsafe fn clipboard_read_text_locked() -> Result<String, String> {
    let h = GetClipboardData(13);
    if h == 0 {
        return Ok(String::new());
    }
    let p = GlobalLock(h);
    if p.is_null() {
        return Err("锁定剪贴板文本失败".to_string());
    }
    let text = from_wide_ptr(p as *const u16);
    GlobalUnlock(h);
    Ok(text)
}

unsafe fn write_clipboard_text_locked(text: &str) -> Result<(), String> {
    let w = wide(text);
    let h = GlobalAlloc(0x0002, w.len() * 2);
    if h == 0 {
        return Err("分配剪贴板内存失败".to_string());
    }
    let p = GlobalLock(h);
    if p.is_null() {
        GlobalFree(h);
        return Err("锁定剪贴板内存失败".to_string());
    }
    ptr::copy_nonoverlapping(w.as_ptr(), p as *mut u16, w.len());
    GlobalUnlock(h);
    if SetClipboardData(13, h) == 0 {
        GlobalFree(h);
        return Err("写入剪贴板失败".to_string());
    }
    Ok(())
}

pub fn clipboard_read() -> ClipboardRead {
    if !open_clipboard_retry() {
        return ClipboardRead::Unavailable("剪贴板被其他程序占用".to_string());
    }
    let result = unsafe {
        let mut formats: Vec<u32> = Vec::new();
        let mut f = 0u32;
        loop {
            let next = EnumClipboardFormats(f);
            if next == 0 {
                break;
            }
            formats.push(next);
            f = next;
            if formats.len() > 256 {
                break;
            }
        }
        if formats.is_empty() {
            ClipboardRead::Empty
        } else if !clipboard_formats_are_plain_text(&formats) {
            ClipboardRead::NonText
        } else {
            match clipboard_read_text_locked() {
                Ok(text) => ClipboardRead::Text(text),
                Err(e) => ClipboardRead::Unavailable(e),
            }
        }
    };
    unsafe { CloseClipboard(); }
    result
}

pub fn clipboard_set(text: &str) -> Result<(), String> {
    let w = wide(text);
    let bytes = w.len() * 2;
    unsafe {
        let h = GlobalAlloc(0x0002, bytes);
        if h == 0 {
            return Err("分配剪贴板内存失败".to_string());
        }
        let p = GlobalLock(h);
        if p.is_null() {
            GlobalFree(h);
            return Err("锁定剪贴板内存失败".to_string());
        }
        ptr::copy_nonoverlapping(w.as_ptr(), p as *mut u16, w.len());
        GlobalUnlock(h);
        if !open_clipboard_retry() {
            GlobalFree(h);
            return Err("打开剪贴板失败（可能被其他程序占用）".to_string());
        }
        let old_text = clipboard_read_text_locked().ok();
        if EmptyClipboard() == 0 {
            GlobalFree(h);
            CloseClipboard();
            return Err("清空剪贴板失败".to_string());
        }
        if SetClipboardData(13, h) == 0 {
            GlobalFree(h);
            if let Some(old) = old_text {
                let _ = write_clipboard_text_locked(&old);
            }
            CloseClipboard();
            return Err("写入剪贴板失败".to_string());
        }
        CloseClipboard();
        Ok(())
    }
}

pub fn clipboard_clear() -> Result<(), String> {
    if !open_clipboard_retry() {
        return Err("打开剪贴板失败（可能被其他程序占用）".to_string());
    }
    let r = unsafe { EmptyClipboard() };
    unsafe { CloseClipboard(); }
    if r == 0 {
        Err("清空剪贴板失败".to_string())
    } else {
        Ok(())
    }
}

/// 用剪贴板粘贴文字，随后尽量还原原剪贴板；非纯文本或被占用时改用 Unicode 直输，绝不覆盖用户内容。
pub fn paste_text(text: &str) -> Result<Option<String>, String> {
    let mut pasted = false;
    let mut warning: Option<String> = None;
    match clipboard_read() {
        ClipboardRead::Text(old) => {
            if clipboard_set(text).is_ok() {
                if send_shortcut("ctrl+v").is_ok() {
                    std::thread::sleep(std::time::Duration::from_millis(400));
                    if let Err(e) = clipboard_set(&old) {
                        warning = Some(format!("剪贴板还原失败：{e}"));
                    }
                    pasted = true;
                } else if let Err(e) = clipboard_set(&old) {
                    warning = Some(format!("剪贴板还原失败：{e}"));
                }
            }
        }
        ClipboardRead::Empty => {
            if clipboard_set(text).is_ok() {
                if send_shortcut("ctrl+v").is_ok() {
                    std::thread::sleep(std::time::Duration::from_millis(400));
                    if let Err(e) = clipboard_clear() {
                        warning = Some(format!("剪贴板清空失败：{e}"));
                    }
                    pasted = true;
                } else if let Err(e) = clipboard_clear() {
                    warning = Some(format!("剪贴板清空失败：{e}"));
                }
            }
        }
        ClipboardRead::NonText => {}
        ClipboardRead::Unavailable(_) => {}
    }
    if !pasted {
        send_text_unicode(text).map_err(|e| format!("输入文字失败：{e}"))?;
    }
    Ok(warning)
}

// ---------------------------- input ----------------------------

pub fn mouse_button_flags(button: &str, down: bool) -> u32 {
    match button {
        "right" => {
            if down {
                MOUSEEVENTF_RIGHTDOWN
            } else {
                MOUSEEVENTF_RIGHTUP
            }
        }
        "middle" => {
            if down {
                MOUSEEVENTF_MIDDLEDOWN
            } else {
                MOUSEEVENTF_MIDDLEUP
            }
        }
        _ => {
            if down {
                MOUSEEVENTF_LEFTDOWN
            } else {
                MOUSEEVENTF_LEFTUP
            }
        }
    }
}

pub fn send_mouse_event(flags: u32, dx: i32, dy: i32, data: u32) {
    unsafe {
        let input = INPUT {
            r#type: INPUT_MOUSE,
            u: INPUTUNION {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouse_data: data,
                    dw_flags: flags,
                    time: 0,
                    dw_extra_info: 0,
                },
            },
        };
        SendInput(1, &input as *const _ as *mut _, mem::size_of::<INPUT>() as i32);
    }
}

static MOTION_SEED: AtomicU64 = AtomicU64::new(0);

fn next_motion_rand() -> u64 {
    let mut s = MOTION_SEED.load(Ordering::Relaxed);
    if s == 0 {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        s = nanos ^ ((std::process::id() as u64) << 32) ^ 0xA5A5_5A5A_1234_9E37;
        if s == 0 { s = 0x9E37_79B9_7F4A_7C15; }
    }
    s ^= s >> 12;
    s ^= s << 25;
    s ^= s >> 27;
    MOTION_SEED.store(s, Ordering::Relaxed);
    s.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

fn motion_rand(min: i32, max: i32) -> i32 {
    if max <= min { return min; }
    let span = (max - min + 1) as u64;
    min + (next_motion_rand() % span) as i32
}

fn cursor_jump(x: i32, y: i32) {
    unsafe {
        SetCursorPos(x, y);
    }
}

fn cursor_point() -> Option<(i32, i32)> {
    unsafe {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt) != 0 { Some((pt.x, pt.y)) } else { None }
    }
}

fn smoothstep(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

fn ease_in_out_cubic(t: f64) -> f64 {
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}

pub fn mouse_move_smooth(target_x: i32, target_y: i32) {
    let (sx, sy) = match cursor_point() {
        Some(pt) => pt,
        None => { cursor_jump(target_x, target_y); return; }
    };
    let dx = (target_x - sx) as f64;
    let dy = (target_y - sy) as f64;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist < 3.0 {
        cursor_jump(target_x, target_y);
        return;
    }
    let raw_ms = (dist * 0.80).clamp(120.0, 420.0)
        * (0.94 + motion_rand(0, 120) as f64 / 1000.0);
    let duration_ms = raw_ms.clamp(120.0, 420.0);
    let steps = ((dist / 8.0).round() as i32).clamp(12, 48);
    let side = if next_motion_rand() & 1 == 0 { 1.0 } else { -1.0 };
    let arc = (dist * 0.055).min(30.0) * side * (0.70 + motion_rand(0, 300) as f64 / 1000.0);
    let ux = -dy / dist;
    let uy = dx / dist;
    let vx = dx / dist;
    let vy = dy / dist;
    let overshoot = if dist > 160.0 { motion_rand(2, 3) as f64 } else { 0.0 };
    let over_x = target_x as f64 + vx * overshoot;
    let over_y = target_y as f64 + vy * overshoot;
    let c1x = sx as f64 + dx * 0.32 + ux * arc * 1.05;
    let c1y = sy as f64 + dy * 0.32 + uy * arc * 1.05;
    let c2x = sx as f64 + dx * 0.72 - ux * arc * 0.45;
    let c2y = sy as f64 + dy * 0.72 - uy * arc * 0.45;
    let per_step_ms = duration_ms / steps as f64;
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let e = ease_in_out_cubic(t);
        let u = 1.0 - e;
        let nx = u * u * u * sx as f64
            + 3.0 * u * u * e * c1x
            + 3.0 * u * e * e * c2x
            + e * e * e * over_x;
        let ny = u * u * u * sy as f64
            + 3.0 * u * u * e * c1y
            + 3.0 * u * e * e * c2y
            + e * e * e * over_y;
        cursor_jump(nx.round() as i32, ny.round() as i32);
        std::thread::sleep(std::time::Duration::from_secs_f64((per_step_ms / 1000.0).max(0.002)));
    }
    if overshoot > 0.0 {
        let (mut cx, mut cy) = cursor_point()
            .unwrap_or((over_x.round() as i32, over_y.round() as i32));
        let corr_steps = motion_rand(1, 2);
        for i in 1..=corr_steps {
            let t = i as f64 / corr_steps as f64;
            let e = smoothstep(t);
            let nx = cx as f64 + (target_x - cx) as f64 * e;
            let ny = cy as f64 + (target_y - cy) as f64 * e;
            cx = nx.round() as i32;
            cy = ny.round() as i32;
            cursor_jump(cx, cy);
            std::thread::sleep(std::time::Duration::from_millis(motion_rand(10, 16) as u64));
        }
    }
    cursor_jump(target_x, target_y);
}

pub fn mouse_drag_path(from_x: i32, from_y: i32, to_x: i32, to_y: i32, steps: i32, duration_secs: f64) {
    let steps = steps.max(1);
    let dx = (to_x - from_x) as f64;
    let dy = (to_y - from_y) as f64;
    let dist = (dx * dx + dy * dy).sqrt();
    let side = if next_motion_rand() & 1 == 0 { 1.0 } else { -1.0 };
    let arc = if dist > 4.0 { (dist * 0.05).min(24.0) * side } else { 0.0 };
    let (ux, uy) = if dist > 0.0 { (-dy / dist, dx / dist) } else { (0.0, 0.0) };
    let per_step = if duration_secs > 0.0 { duration_secs / steps as f64 } else { 0.0 };
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let e = smoothstep(t);
        let hump = (std::f64::consts::PI * e).sin() * arc;
        let nx = from_x as f64 + dx * e + ux * hump;
        let ny = from_y as f64 + dy * e + uy * hump;
        cursor_jump(nx.round() as i32, ny.round() as i32);
        if per_step > 0.0 {
            std::thread::sleep(std::time::Duration::from_secs_f64(per_step));
        }
    }
    cursor_jump(to_x, to_y);
}

pub fn mouse_click(x: i32, y: i32, button: &str, clicks: i32, hold_ms: u64) {
    mouse_move_smooth(x, y);
    std::thread::sleep(std::time::Duration::from_millis(20));
    for _ in 0..clicks.max(0) {
        send_mouse_event(mouse_button_flags(button, true), 0, 0, 0);
        if hold_ms > 0 {
            std::thread::sleep(std::time::Duration::from_millis(hold_ms));
        } else {
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        send_mouse_event(mouse_button_flags(button, false), 0, 0, 0);
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
}

pub fn send_key_vk(vk: u16, down: bool) {
    unsafe {
        let scan = MapVirtualKeyW(vk as u32, 0) as u16;
        let mut flags = 0u32;
        if !down {
            flags |= KEYEVENTF_KEYUP;
        }
        // Extended keys need flag 0x1; we send scan + vk, SendInput handles vk.
        if matches!(vk, 0x21|0x22|0x23|0x24|0x25|0x26|0x27|0x28|0x2D|0x2E|0x90|0x5B|0x5C|0xA3|0xA5) {
            flags |= 0x0001;
        }
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            u: INPUTUNION {
                ki: KEYBDINPUT {
                    w_vk: vk,
                    w_scan: scan,
                    dw_flags: flags,
                    time: 0,
                    dw_extra_info: 0,
                },
            },
        };
        SendInput(1, &input as *const _ as *mut _, mem::size_of::<INPUT>() as i32);
    }
}

fn unicode_input(unit: u16, down: bool) -> INPUT {
    let mut flags = KEYEVENTF_UNICODE;
    if !down {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        u: INPUTUNION {
            ki: KEYBDINPUT {
                w_vk: 0,
                w_scan: unit,
                dw_flags: flags,
                time: 0,
                dw_extra_info: 0,
            },
        },
    }
}

pub fn send_unicode_char(ch: u16, down: bool) -> bool {
    let mut input = unicode_input(ch, down);
    unsafe { SendInput(1, &mut input as *mut _, std::mem::size_of::<INPUT>() as i32) > 0 }
}

pub fn send_text_unicode(text: &str) -> Result<(), String> {
    let chars: Vec<char> = text.chars().collect();
    let mut idx = 0usize;
    while idx < chars.len() {
        let mut batch: Vec<INPUT> = Vec::new();
        let mut scalars_in_batch = 0usize;
        while idx < chars.len() && scalars_in_batch < 32 {
            let mut buf = [0u16; 2];
            let units = chars[idx].encode_utf16(&mut buf);
            for i in 0..units.len() {
                let u = units[i];
                batch.push(unicode_input(u, true));
                batch.push(unicode_input(u, false));
            }
            idx += 1;
            scalars_in_batch += 1;
        }
        let count = batch.len();
        let sent = unsafe { SendInput(count as u32, batch.as_mut_ptr(), std::mem::size_of::<INPUT>() as i32) };
        if sent != count as u32 {
            return Err(format!("SendInput 只接受了 {sent}/{count} 个键盘事件（目标窗口可能以更高权限运行）"));
        }
    }
    Ok(())
}

pub fn key_name_to_vk(name: &str) -> Option<u16> {
    let n = name.trim().to_lowercase();
    let vk = match n.as_str() {
        "ctrl" | "control" => 0x11,
        "shift" => 0x10,
        "alt" | "menu" => 0x12,
        "win" | "lwin" | "meta" | "super" => 0x5B,
        "rwin" => 0x5C,
        "enter" | "return" => 0x0D,
        "esc" | "escape" => 0x1B,
        "tab" => 0x09,
        "space" => 0x20,
        "backspace" | "back" => 0x08,
        "delete" | "del" => 0x2E,
        "insert" | "ins" => 0x2D,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" | "pgup" => 0x21,
        "pagedown" | "pgdn" => 0x22,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "capslock" => 0x14,
        "numlock" => 0x90,
        "scrolllock" => 0x91,
        "printscreen" | "prtsc" => 0x2C,
        "pause" => 0x13,
        "apps" | "menu_key" => 0x5D,
        "f1" => 0x70,
        "f2" => 0x71,
        "f3" => 0x72,
        "f4" => 0x73,
        "f5" => 0x74,
        "f6" => 0x75,
        "f7" => 0x76,
        "f8" => 0x77,
        "f9" => 0x78,
        "f10" => 0x79,
        "f11" => 0x7A,
        "f12" => 0x7B,
        "f13" => 0x7C,
        "f14" => 0x7D,
        "f15" => 0x7E,
        "f16" => 0x7F,
        "f17" => 0x80,
        "f18" => 0x81,
        "f19" => 0x82,
        "f20" => 0x83,
        "f21" => 0x84,
        "f22" => 0x85,
        "f23" => 0x86,
        "f24" => 0x87,
        "plus" => 0xBB,
        "minus" => 0xBD,
        "comma" => 0xBC,
        "period" | "dot" => 0xBE,
        _ => {
            if n.len() == 1 {
                unsafe {
                    let scan = VkKeyScanW(n.encode_utf16().next().unwrap_or(0));
                    if scan >= 0 {
                        (scan & 0xff) as u16
                    } else {
                        return None;
                    }
                }
            } else {
                return None;
            }
        }
    };
    Some(vk)
}

pub fn send_shortcut(shortcut: &str) -> Result<(), String> {
    let parts: Vec<&str> = shortcut.split('+').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return Err("shortcut 为空".to_string());
    }
    let mut vks = Vec::new();
    for p in &parts {
        vks.push(key_name_to_vk(p).ok_or_else(|| format!("无法识别按键：{p}"))?);
    }
    for vk in &vks {
        send_key_vk(*vk, true);
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    std::thread::sleep(std::time::Duration::from_millis(30));
    for vk in vks.iter().rev() {
        send_key_vk(*vk, false);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    Ok(())
}

// ---------------------------- process helpers ----------------------------

pub fn enumerate_processes() -> Vec<PROCESSENTRY32W> {
    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(0x00000002, 0); // TH32CS_SNAPPROCESS
        if snap == 0 || snap == -1 {
            return out;
        }
        let mut entry: PROCESSENTRY32W = mem::zeroed();
        entry.dw_size = mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                out.push(entry);
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    out
}

pub fn process_times(pid: u32) -> Option<(u64, u64)> {
    unsafe {
        let h = OpenProcess(0x1000, 0, pid);
        if h == 0 {
            return None;
        }
        let mut creation = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        let ok = GetProcessTimes(h, &mut creation, &mut exit, &mut kernel, &mut user);
        CloseHandle(h);
        if ok == 0 {
            None
        } else {
            Some((kernel.as_u64(), user.as_u64()))
        }
    }
}

pub fn process_memory(pid: u32) -> u64 {
    unsafe {
        let h = OpenProcess(0x0400 | 0x1000, 0, pid); // PROCESS_QUERY_INFORMATION | LIMITED
        if h == 0 {
            let h2 = OpenProcess(0x1000, 0, pid);
            if h2 == 0 {
                return 0;
            }
            let mut pmc: PROCESS_MEMORY_COUNTERS = mem::zeroed();
            pmc.cb = mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            let ok = GetProcessMemoryInfo(h2, &mut pmc, pmc.cb);
            CloseHandle(h2);
            return if ok != 0 { pmc.working_set_size as u64 } else { 0 };
        }
        let mut pmc: PROCESS_MEMORY_COUNTERS = mem::zeroed();
        pmc.cb = mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let ok = GetProcessMemoryInfo(h, &mut pmc, pmc.cb);
        CloseHandle(h);
        if ok != 0 {
            pmc.working_set_size as u64
        } else {
            0
        }
    }
}

pub fn shell_execute(file: &str, params: &str, cwd: Option<&str>) -> Result<(), String> {
    unsafe {
        let f = wide(file);
        let p = wide(params);
        let d = cwd.map(wide);
        let r = ShellExecuteW(
            0,
            wide("open").as_ptr(),
            f.as_ptr(),
            if params.is_empty() { ptr::null() } else { p.as_ptr() },
            d.as_ref().map(|v| v.as_ptr()).unwrap_or(ptr::null()),
            1,
        );
        if r <= 32 {
            Err(format!("ShellExecuteW 失败（code {}）", r))
        } else {
            Ok(())
        }
    }
}

pub fn spawn_process_with_stdin(executable: &str, args: &[String], stdin_data: &[u8], cwd: Option<&str>, no_window: bool) -> Result<u32, String> {
    unsafe {
        let mut read_pipe: HANDLE = 0;
        let mut write_pipe: HANDLE = 0;
        if CreatePipe(&mut read_pipe, &mut write_pipe, ptr::null(), 0) == 0 {
            return Err(format!("CreatePipe 失败（错误码 {}）", GetLastError()));
        }
        // only the read end is inherited
        SetHandleInformation(read_pipe, 1, 0);
        let nul_w = wide("NUL");
        let nul_out = CreateFileW(nul_w.as_ptr(), 0x4000_0000, 3, ptr::null(), 3, 0, 0);
        let nul_err = if nul_out != 0 && nul_out != -1 {
            CreateFileW(nul_w.as_ptr(), 0x4000_0000, 3, ptr::null(), 3, 0, 0)
        } else { 0 };
        let app = wide(executable);
        let mut cmdline = quote_command_line(executable, args);
        let mut si: STARTUPINFOW = mem::zeroed();
        si.cb = mem::size_of::<STARTUPINFOW>() as u32;
        si.dw_flags = 0x0000_0100; // STARTF_USESTDHANDLES
        si.h_std_input = read_pipe;
        si.h_std_output = if nul_out != 0 && nul_out != -1 { nul_out as isize } else { 0 };
        si.h_std_error = if nul_err != 0 && nul_err != -1 { nul_err as isize } else { si.h_std_output };
        let mut pi: PROCESS_INFORMATION = mem::zeroed();
        let cwd_w = cwd.map(wide);
        let flags = if no_window { 0x0800_0000 } else { 0 };
        let ok = CreateProcessW(
            app.as_ptr(),
            cmdline.as_mut_ptr(),
            ptr::null(),
            ptr::null(),
            1,
            flags,
            ptr::null(),
            cwd_w.as_ref().map(|v| v.as_ptr()).unwrap_or(ptr::null()),
            &mut si,
            &mut pi,
        );
        CloseHandle(read_pipe);
        if nul_out != 0 && nul_out != -1 { CloseHandle(nul_out); }
        if nul_err != 0 && nul_err != usize::MAX as HANDLE { CloseHandle(nul_err); }
        if ok == 0 {
            let e = GetLastError();
            CloseHandle(write_pipe);
            return Err(format!("CreateProcessW 失败（错误码 {}）", e));
        }
        let mut offset = 0usize;
        while offset < stdin_data.len() {
            let chunk = &stdin_data[offset..stdin_data.len().min(offset + 4096)];
            let mut written: u32 = 0;
            if WriteFile(write_pipe, chunk.as_ptr(), chunk.len() as u32, &mut written, ptr::null()) == 0 {
                break;
            }
            if written == 0 { break; }
            offset += written as usize;
        }
        CloseHandle(write_pipe);
        CloseHandle(pi.h_thread);
        CloseHandle(pi.h_process);
        Ok(pi.dw_process_id)
    }
}

pub fn spawn_process(executable: &str, args: &[String], cwd: Option<&str>) -> Result<u32, String> {
    unsafe {
        let app = wide(executable);
        let mut cmdline = quote_command_line(executable, args);
        let mut si: STARTUPINFOW = mem::zeroed();
        si.cb = mem::size_of::<STARTUPINFOW>() as u32;
        let mut pi: PROCESS_INFORMATION = mem::zeroed();
        let cwd_w = cwd.map(wide);
        let ok = CreateProcessW(
            app.as_ptr(),
            cmdline.as_mut_ptr(),
            ptr::null(),
            ptr::null(),
            0,
            0,
            ptr::null(),
            cwd_w.as_ref().map(|v| v.as_ptr()).unwrap_or(ptr::null()),
            &mut si,
            &mut pi,
        );
        if ok == 0 {
            let e = GetLastError();
            return Err(format!("CreateProcessW 失败（错误码 {}）", e));
        }
        CloseHandle(pi.h_thread);
        CloseHandle(pi.h_process);
        Ok(pi.dw_process_id)
    }
}

pub fn quote_arg(arg: &str) -> String {
    if arg.is_empty() {
        return "\"\"".to_string();
    }
    if !arg.contains(' ') && !arg.contains('\t') && !arg.contains('"') {
        return arg.to_string();
    }
    let mut out = String::from("\"");
    let mut backslashes = 0;
    for ch in arg.chars() {
        if ch == '\\' {
            backslashes += 1;
        } else if ch == '"' {
            out.push_str(&"\\".repeat(backslashes * 2 + 1));
            out.push('"');
            backslashes = 0;
        } else {
            if backslashes > 0 {
                out.push_str(&"\\".repeat(backslashes));
                backslashes = 0;
            }
            out.push(ch);
        }
    }
    if backslashes > 0 {
        out.push_str(&"\\".repeat(backslashes * 2));
    }
    out.push('"');
    out
}

pub fn quote_command_line(exe: &str, args: &[String]) -> Vec<u16> {
    let mut cmd = String::new();
    cmd.push_str(&quote_arg(exe));
    for a in args {
        cmd.push(' ');
        cmd.push_str(&quote_arg(a));
    }
    wide(&cmd)
}

// ---------------------------- registry ----------------------------

pub const HKEY_CURRENT_USER: HKEY = 0x80000001u32 as isize;
pub const HKEY_LOCAL_MACHINE: HKEY = 0x80000002u32 as isize;
pub const HKEY_CLASSES_ROOT: HKEY = 0x80000000u32 as isize;
pub const HKEY_USERS: HKEY = 0x80000003u32 as isize;

pub fn parse_hive(root: &str) -> Option<(HKEY, String)> {
    let s = root.trim();
    let (hive, rest) = if let Some(r) = s.strip_prefix("HKCU:") {
        (HKEY_CURRENT_USER, r)
    } else if let Some(r) = s.strip_prefix("HKCU\\") {
        (HKEY_CURRENT_USER, r)
    } else if let Some(r) = s.strip_prefix("HKEY_CURRENT_USER") {
        (HKEY_CURRENT_USER, r.trim_start_matches('\\'))
    } else if let Some(r) = s.strip_prefix("HKLM:") {
        (HKEY_LOCAL_MACHINE, r)
    } else if let Some(r) = s.strip_prefix("HKLM\\") {
        (HKEY_LOCAL_MACHINE, r)
    } else if let Some(r) = s.strip_prefix("HKEY_LOCAL_MACHINE") {
        (HKEY_LOCAL_MACHINE, r.trim_start_matches('\\'))
    } else if let Some(r) = s.strip_prefix("HKCR:") {
        (HKEY_CLASSES_ROOT, r)
    } else if let Some(r) = s.strip_prefix("HKEY_CLASSES_ROOT") {
        (HKEY_CLASSES_ROOT, r.trim_start_matches('\\'))
    } else if let Some(r) = s.strip_prefix("HKU:") {
        (HKEY_USERS, r)
    } else if let Some(r) = s.strip_prefix("HKEY_USERS") {
        (HKEY_USERS, r.trim_start_matches('\\'))
    } else {
        return None;
    };
    Some((hive, rest.trim_start_matches('\\').trim_end_matches('\\').to_string()))
}

pub fn reg_read_str(spec: &str) -> Result<String, String> {
    let (hive, sub) = parse_hive(spec).ok_or_else(|| "注册表路径需以 HKCU:\\、HKLM:\\ 等开头".to_string())?;
    let (sub, name) = if let Some(idx) = sub.rfind('\\') {
        (&sub[..idx], &sub[idx + 1..])
    } else {
        ("", sub.as_str())
    };
    unsafe {
        let mut key: HKEY = 0;
        let rc = RegOpenKeyExW(hive, wide(&sub).as_ptr(), 0, 0x0001, &mut key);
        if rc != 0 {
            return Err(format!("打开注册表失败（code {}）", rc));
        }
        let mut ty: u32 = 0;
        let mut size: u32 = 0;
        let wname = wide(name);
        let rc = RegQueryValueExW(key, wname.as_ptr(), ptr::null_mut(), &mut ty, ptr::null_mut(), &mut size);
        if rc != 0 {
            RegCloseKey(key);
            return Err(format!("读取注册表值失败（code {}）", rc));
        }
        let mut buf = vec![0u8; size.max(1) as usize];
        let rc = RegQueryValueExW(key, wname.as_ptr(), ptr::null_mut(), &mut ty, buf.as_mut_ptr(), &mut size);
        RegCloseKey(key);
        if rc != 0 {
            return Err(format!("读取注册表值失败（code {}）", rc));
        }
        let text = if ty == 1 || ty == 2 {
            let units: Vec<u16> = buf[..size as usize]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            from_wide_buf(&units)
        } else if ty == 4 && size >= 4 {
            u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]).to_string()
        } else if ty == 11 && size >= 8 {
            u64::from_le_bytes(buf[..8].try_into().unwrap()).to_string()
        } else if ty == 7 {
            let units: Vec<u16> = buf[..size as usize]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            units.split(|&c| c == 0).filter(|s| !s.is_empty()).map(|s| String::from_utf16_lossy(s)).collect::<Vec<_>>().join("; ")
        } else {
            buf[..size as usize / 2].chunks(2).map(|c| format!("{:02X}", c[0])).collect::<Vec<_>>().join(" ")
        };
        Ok(text)
    }
}

pub fn reg_write_value(spec: &str, value: &str, reg_type: &str) -> Result<(), String> {
    let (hive, sub) = parse_hive(spec).ok_or_else(|| "注册表路径需以 HKCU:\\、HKLM:\\ 等开头".to_string())?;
    let (sub, name) = if let Some(idx) = sub.rfind('\\') {
        (&sub[..idx], &sub[idx + 1..])
    } else {
        ("", sub.as_str())
    };
    unsafe {
        let mut key: HKEY = 0;
        let rc = RegCreateKeyExW(hive, wide(sub).as_ptr(), 0, ptr::null(), 0, 0x0002, ptr::null(), &mut key, ptr::null_mut());
        if rc != 0 {
            return Err(format!("打开注册表键失败（code {}）", rc));
        }
        let wname = wide(name);
        let t = reg_type.to_lowercase();
        let (ty, bytes): (u32, Vec<u8>) = if t.contains("expand") {
            (2, wide(value).iter().flat_map(|v| v.to_le_bytes()).collect())
        } else if t.contains("multi") {
            let mut v: Vec<u16> = value.split(';').flat_map(|s| wide(s)).collect();
            v.push(0);
            (7, v.iter().flat_map(|c| c.to_le_bytes()).collect())
        } else if t.contains("qword") {
            (11, value.trim().parse::<u64>().unwrap_or(0).to_le_bytes().to_vec())
        } else if t.contains("dword") {
            (4, value.trim().parse::<u32>().unwrap_or_else(|_| value.trim().parse::<i32>().unwrap_or(0) as u32).to_le_bytes().to_vec())
        } else if t.contains("binary") {
            let bytes: Vec<u8> = value.split_whitespace().filter_map(|s| u8::from_str_radix(s.trim_start_matches("0x"), 16).ok()).collect();
            (3, bytes)
        } else if t.contains("none") {
            (0, Vec::new())
        } else {
            (1, wide(value).iter().flat_map(|v| v.to_le_bytes()).collect())
        };
        let rc = RegSetValueExW(key, wname.as_ptr(), 0, ty, if bytes.is_empty() { ptr::null() } else { bytes.as_ptr() }, bytes.len() as u32);
        RegCloseKey(key);
        if rc != 0 {
            Err(format!("写注册表失败（code {}）", rc))
        } else {
            Ok(())
        }
    }
}

pub fn reg_delete_value(spec: &str) -> Result<(), String> {
    let (hive, sub) = parse_hive(spec).ok_or_else(|| "注册表路径不合法".to_string())?;
    unsafe {
        let mut key: HKEY = 0;
        let rc = RegOpenKeyExW(hive, wide(&sub).as_ptr(), 0, 0x0002, &mut key);
        if rc != 0 {
            return Err(format!("打开注册表键失败（code {}）", rc));
        }
        if let Some(idx) = sub.rfind('\\') {
            let parent = &sub[..idx];
            let name = &sub[idx + 1..];
            RegCloseKey(key);
            let mut pkey: HKEY = 0;
            let rc2 = RegOpenKeyExW(hive, wide(parent).as_ptr(), 0, 0x0002, &mut pkey);
            if rc2 != 0 {
                return Err(format!("打开注册表键失败（code {}）", rc2));
            }
            let rc3 = RegDeleteValueW(pkey, wide(name).as_ptr());
            RegCloseKey(pkey);
            if rc3 != 0 {
                return Err(format!("删除注册表值失败（code {}）", rc3));
            }
            Ok(())
        } else {
            RegCloseKey(key);
            let rc3 = RegDeleteTreeW(hive, wide(&sub).as_ptr());
            if rc3 != 0 {
                Err(format!("删除注册表键失败（code {}）", rc3))
            } else {
                Ok(())
            }
        }
    }
}

pub fn reg_list(spec: &str) -> Result<String, String> {
    let (hive, sub) = parse_hive(spec).ok_or_else(|| "注册表路径不合法".to_string())?;
    unsafe {
        let mut key: HKEY = 0;
        let rc = RegOpenKeyExW(hive, wide(&sub).as_ptr(), 0, 0x0001, &mut key);
        if rc != 0 {
            return Err(format!("打开注册表键失败（code {}）", rc));
        }
        let mut out = String::new();
        out.push_str("Subkeys:\n");
        let mut idx = 0u32;
        loop {
            let mut name = [0u16; 512];
            let mut nlen = name.len() as u32;
            let rc = RegEnumKeyExW(key, idx, name.as_mut_ptr(), &mut nlen, ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
            if rc != 0 {
                break;
            }
            out.push_str(&format!("  {}\n", from_wide_buf(&name[..nlen as usize])));
            idx += 1;
        }
        out.push_str("Values:\n");
        let mut idx = 0u32;
        loop {
            let mut name = [0u16; 512];
            let mut nlen = name.len() as u32;
            let mut ty: u32 = 0;
            let mut size: u32 = 0;
            let rc = RegEnumValueW(key, idx, name.as_mut_ptr(), &mut nlen, ptr::null_mut(), &mut ty, ptr::null_mut(), &mut size);
            if rc != 0 {
                break;
            }
            let nm = String::from_utf16_lossy(&name[..nlen as usize]);
            let mut buf = vec![0u8; size.max(1) as usize];
            let mut size2 = size;
            let rc2 = RegEnumValueW(key, idx, name.as_mut_ptr(), &mut nlen, ptr::null_mut(), &mut ty, buf.as_mut_ptr(), &mut size2);
            if rc2 == 0 {
                let val = if ty == 1 || ty == 2 {
                    let units: Vec<u16> = buf[..size2 as usize].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                    from_wide_buf(&units)
                } else if ty == 4 && size2 >= 4 {
                    u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]).to_string()
                } else if ty == 11 && size2 >= 8 {
                    u64::from_le_bytes(buf[..8].try_into().unwrap()).to_string()
                } else {
                    format!("<{} bytes>", size2)
                };
                out.push_str(&format!("  {} ({}) = {}\n", nm, ty, val));
            }
            idx += 1;
        }
        RegCloseKey(key);
        Ok(out)
    }
}

pub fn registry_read_typed(hive: HKEY, sub: &str, name: &str) -> Option<(u32, Vec<u8>)> {
    unsafe {
        let mut key: HKEY = 0;
        if RegOpenKeyExW(hive, wide(sub).as_ptr(), 0, 0x0001, &mut key) != 0 {
            return None;
        }
        let mut ty: u32 = 0;
        let mut size: u32 = 0;
        if RegQueryValueExW(key, wide(name).as_ptr(), ptr::null_mut(), &mut ty, ptr::null_mut(), &mut size) != 0 {
            RegCloseKey(key);
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let rc = RegQueryValueExW(key, wide(name).as_ptr(), ptr::null_mut(), &mut ty, buf.as_mut_ptr(), &mut size);
        RegCloseKey(key);
        if rc == 0 {
            buf.truncate(size as usize);
            Some((ty, buf))
        } else {
            None
        }
    }
}

pub fn registry_read_string(hive: HKEY, sub: &str, name: &str) -> Option<String> {
    registry_read_typed(hive, sub, name).and_then(|(ty, buf)| {
        if ty == 1 || ty == 2 {
            let units: Vec<u16> = buf.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            Some(from_wide_buf(&units))
        } else {
            None
        }
    })
}

// ---------------------------- icons ----------------------------

pub fn extract_icon_rgba(path: &str, size: i32) -> Result<CapturedImage, String> {
    unsafe {
        let wpath = wide(path);
        let mut icon: HICON = 0;
        let got = PrivateExtractIconsW(wpath.as_ptr(), 0, size, size, &mut icon, ptr::null_mut(), 1, 0);
        if got == 0 || icon == 0 {
            return Err("提取图标失败".to_string());
        }
        let mut ii: ICONINFO = mem::zeroed();
        if GetIconInfo(icon, &mut ii) == 0 || ii.hbm_color == 0 {
            DestroyIcon(icon);
            return Err("读取图标信息失败".to_string());
        }
        let mut bm: BITMAP = mem::zeroed();
        GetObjectW(ii.hbm_color, mem::size_of::<BITMAP>() as i32, &mut bm as *mut _ as *mut c_void);
        let w = bm.bm_width;
        let h = bm.bm_height;
        if w <= 0 || h <= 0 {
            DestroyIcon(icon);
            DeleteObject(ii.hbm_color);
            DeleteObject(ii.hbm_mask);
            return Err("图标尺寸无效".to_string());
        }
        let dc = CreateCompatibleDC(0);
        let mut bi = BITMAPINFOHEADER {
            bi_size: mem::size_of::<BITMAPINFOHEADER>() as u32,
            bi_width: w,
            bi_height: -h,
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: 0,
            bi_size_image: 0,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        };
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(dc, ii.hbm_color, 0, h as u32, buf.as_mut_ptr() as *mut c_void, &mut bi, 0);
        DeleteDC(dc);
        DestroyIcon(icon);
        DeleteObject(ii.hbm_color);
        DeleteObject(ii.hbm_mask);
        if lines == 0 {
            return Err("读取图标位图失败".to_string());
        }
        for chunk in buf.chunks_exact_mut(4) {
            chunk.swap(0, 2);
        }
        Ok(CapturedImage {
            width: w as u32,
            height: h as u32,
            rgba: buf,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_formats_require_unicode_text_only() {
        assert!(clipboard_formats_are_plain_text(&[13]));
        assert!(clipboard_formats_are_plain_text(&[13, 16, 1, 7]));
        assert!(!clipboard_formats_are_plain_text(&[13, 15]));
        assert!(!clipboard_formats_are_plain_text(&[13, 49161]));
        assert!(!clipboard_formats_are_plain_text(&[15]));
        assert!(!clipboard_formats_are_plain_text(&[]));
    }
}
