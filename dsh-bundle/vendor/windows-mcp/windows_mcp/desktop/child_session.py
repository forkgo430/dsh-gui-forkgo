"""独立子会话（Child Session）—— 让 AI 操作电脑时不抢用户的鼠标键盘。

本模块整合三条已验证的路线：

  路线 A · RDP 子会话（本文件主要实现）
    用 RDP ActiveX 的 ConnectToChildSession 建一个同用户的独立桌面会话。
    需要一次 Windows 密码（ClearTextPassword 属性），之后该会话的
    explorer.exe 里可以注入 helper，AI 在那里操作，用户的鼠标键盘完全不受影响。

  路线 B · UIA 优先（调用方职责）
    能用 UI Automation 控件模式完成的操作本来就不动真实指针。
    本模块提供 session 判断，调用方应优先走 UIA。

  路线 C · 内置脚本运行时（本文件沙箱检测部分）
    不建会话，直接用隔离的解释器跑脚本。不需要密码。

凭据来源（对应计划文档 §5.8）：
    首次运行 → CredUIPromptForWindowsCredentials 弹标准框
             → 用户输一次
             → CryptProtectData 加密存进 dsh-gui/Session
    之后每次 → CredReadW + CryptUnprotectData 读出明文

与参考实现的关键差异：我们存的是**标准 DPAPI** blob（本用户跨进程可解），
不是自定义 AES 方案，便于调试和迁移。
"""
from __future__ import annotations

import base64
import ctypes
import ctypes.wintypes as wt
import json
import os
import shutil
import subprocess
import sys
import time
from dataclasses import dataclass, field
from typing import Optional

# ---------------------------------------------------------------- win32 绑定
_k32 = ctypes.WinDLL("kernel32", use_last_error=True)
_adv = ctypes.WinDLL("advapi32", use_last_error=True)
_crypt = ctypes.WinDLL("crypt32", use_last_error=True)
_credui = ctypes.WinDLL("credui", use_last_error=True)
# CoTaskMemFree 由 ole32 导出（COM 任务分配器），kernel32 里没有这个函数。
# 原来从 _k32 取，取到的是 AttributeError —— 而且它落在 finally 里，
# return 的求值发生在 finally 之前，一抛就把刚解包出来的明文密码连同返回值一起丢掉。
_ole32 = ctypes.WinDLL("ole32", use_last_error=True)
_wts = ctypes.WinDLL("wtsapi32")
_psapi = ctypes.WinDLL("psapi")

CRED_TARGET = "dsh-gui/Session"
CRED_TYPE_GENERIC = 1
CRED_PERSIST_LOCAL_MACHINE = 2
CREDUIWIN_GENERIC = 0x00000001
CRYPTPROTECT_UI_FORBIDDEN = 0x1

LOGON32_LOGON_INTERACTIVE = 2
LOGON32_LOGON_NETWORK = 3

SESSION_STATE = {
    0: "active", 1: "connected", 2: "connectquery", 3: "shadow",
    4: "disconnected", 5: "idle", 6: "listen", 7: "reset",
    8: "down", 9: "init",
}


# ---------------------------------------------------------------- 结构定义
class _DATA_BLOB(ctypes.Structure):
    _fields_ = [("cbData", wt.DWORD),
                ("pbData", ctypes.POINTER(ctypes.c_byte))]


class _CREDUI_INFOW(ctypes.Structure):
    _fields_ = [
        ("cbSize", wt.DWORD),
        ("hwndParent", wt.HWND),
        ("pszMessageText", wt.LPCWSTR),
        ("pszCaptionText", wt.LPCWSTR),
        ("hbmBanner", wt.HANDLE),
    ]


class _CRED_ATTR(ctypes.Structure):
    _fields_ = [("Keyword", wt.LPWSTR), ("Flags", wt.DWORD),
                ("ValueSize", wt.DWORD),
                ("Value", ctypes.POINTER(ctypes.c_byte))]


class _CREDENTIALW(ctypes.Structure):
    _fields_ = [
        ("Flags", wt.DWORD),
        ("Type", wt.DWORD),
        ("TargetName", wt.LPWSTR),
        ("Comment", wt.LPWSTR),
        ("LastWritten", wt.FILETIME),
        ("CredentialBlobSize", wt.DWORD),
        ("CredentialBlob", ctypes.POINTER(ctypes.c_byte)),
        ("Persist", wt.DWORD),
        ("AttributeCount", wt.DWORD),
        ("Attributes", ctypes.POINTER(_CRED_ATTR)),
        ("TargetAlias", wt.LPWSTR),
        ("UserName", wt.LPWSTR),
    ]


class _WSESSION(ctypes.Structure):
    _fields_ = [("SessionId", wt.DWORD), ("pWinStationName", wt.LPWSTR),
                ("State", wt.DWORD)]


class _WPROC(ctypes.Structure):
    _fields_ = [("SessionId", wt.DWORD), ("ProcessId", wt.DWORD),
                ("pProcessName", wt.LPWSTR), ("pUserSid", ctypes.c_void_p)]


# ---------------------------------------------------------------- 函数签名
# 签名是常量，放在模块级只绑一次。放在函数里除了每次调用重复赋值，还有个实际
# 麻烦：弹框要人点，测试想验证签名对不对就得先真弹一次窗，于是这类错误只能等
# 用户第一次 setup 时暴露（1.3.1 就是这样）。
#
# 第 8 个参数是 BOOL *pfSave（「记住凭据」复选框），第 9 个是 DWORD dwFlags 值。
# 1.3.1 写成 POINTER(wt.DWORD) + POINTER(wt.BOOL)：ctypes 拿 byref(c_long) 去匹配
# LP_c_ulong，调用前直接 TypeError（argument 8），弹框根本弹不出来；第 9 号的
# 指针写法同样不对，只是被第 8 个先报掉，一直没露头。
_credui.CredUIPromptForWindowsCredentialsW.argtypes = [
    ctypes.POINTER(_CREDUI_INFOW), wt.DWORD, ctypes.POINTER(wt.DWORD),
    ctypes.c_void_p, wt.DWORD, ctypes.POINTER(ctypes.c_void_p),
    ctypes.POINTER(wt.DWORD), ctypes.POINTER(wt.BOOL), wt.DWORD]
_credui.CredUIPromptForWindowsCredentialsW.restype = wt.DWORD

_credui.CredUnPackAuthenticationBufferW.argtypes = [
    wt.DWORD, ctypes.c_void_p, wt.DWORD,
    wt.LPWSTR, ctypes.POINTER(wt.DWORD),
    wt.LPWSTR, ctypes.POINTER(wt.DWORD),
    wt.LPWSTR, ctypes.POINTER(wt.DWORD)]
_credui.CredUnPackAuthenticationBufferW.restype = wt.BOOL

# CoTaskMemFree 显式钉住签名：不钉的话 ctypes 靠默认推断，虽然这条路径传的是
# c_void_p 实例、推断结果也对，但清内存这种一步错就丢凭据的地方不值得赌推断。
_ole32.CoTaskMemFree.argtypes = [ctypes.c_void_p]
_ole32.CoTaskMemFree.restype = None


# ---------------------------------------------------------------- 凭据：DPAPI
def _dpapi_protect(plaintext: bytes, entropy: bytes = b"dsh-gui-v1") -> bytes:
    buf_in = ctypes.create_string_buffer(plaintext, len(plaintext))
    inb = _DATA_BLOB(len(plaintext),
                     ctypes.cast(buf_in, ctypes.POINTER(ctypes.c_byte)))
    ent = None
    keep_e = None
    if entropy:
        keep_e = ctypes.create_string_buffer(entropy, len(entropy))
        ent = _DATA_BLOB(len(entropy),
                         ctypes.cast(keep_e, ctypes.POINTER(ctypes.c_byte)))
    outb = _DATA_BLOB()
    ok = _crypt.CryptProtectData(
        ctypes.byref(inb), "dsh-gui session password",
        ctypes.byref(ent) if ent else None, None, None,
        CRYPTPROTECT_UI_FORBIDDEN, ctypes.byref(outb))
    if not ok:
        raise OSError(f"CryptProtectData 失败 err={ctypes.get_last_error()}")
    try:
        return ctypes.string_at(outb.pbData, outb.cbData)
    finally:
        _k32.LocalFree(outb.pbData)


def _dpapi_unprotect(blob: bytes, entropy: bytes = b"dsh-gui-v1") -> bytes:
    buf_in = ctypes.create_string_buffer(blob, len(blob))
    inb = _DATA_BLOB(len(blob),
                     ctypes.cast(buf_in, ctypes.POINTER(ctypes.c_byte)))
    ent = None
    keep_e = None
    if entropy:
        keep_e = ctypes.create_string_buffer(entropy, len(entropy))
        ent = _DATA_BLOB(len(entropy),
                         ctypes.cast(keep_e, ctypes.POINTER(ctypes.c_byte)))
    outb = _DATA_BLOB()
    ok = _crypt.CryptUnprotectData(
        ctypes.byref(inb), None, ctypes.byref(ent) if ent else None,
        None, None, CRYPTPROTECT_UI_FORBIDDEN, ctypes.byref(outb))
    if not ok:
        raise OSError(f"CryptUnprotectData 失败 err={ctypes.get_last_error()}")
    try:
        return ctypes.string_at(outb.pbData, outb.cbData)
    finally:
        _k32.LocalFree(outb.pbData)


# ---------------------------------------------------------------- 凭据：存取
@dataclass
class Credential:
    user: str
    domain: str
    password: str = field(repr=False)

    def __str__(self) -> str:
        return f"{self.domain}\\{self.user} ({len(self.password)} 字符)"


def save_credential(user: str, domain: str, password: str) -> None:
    """加密后写进 Windows 凭据管理器"""
    payload = f"{domain}\x00{user}\x00{password}".encode("utf-16-le")
    blob = _dpapi_protect(payload)

    c = _CREDENTIALW()
    ctypes.memset(ctypes.byref(c), 0, ctypes.sizeof(c))
    c.Type = CRED_TYPE_GENERIC
    c.TargetName = CRED_TARGET
    c.Comment = "DSH GUI virtual desktop credential"
    c.CredentialBlobSize = len(blob)
    buf = ctypes.create_string_buffer(blob, len(blob))
    c.CredentialBlob = ctypes.cast(buf, ctypes.POINTER(ctypes.c_byte))
    c.Persist = CRED_PERSIST_LOCAL_MACHINE
    c.UserName = user

    _adv.CredWriteW.argtypes = [ctypes.POINTER(_CREDENTIALW), wt.DWORD]
    if not _adv.CredWriteW(ctypes.byref(c), 0):
        raise OSError(f"CredWriteW 失败 err={ctypes.get_last_error()}")


def load_credential() -> Optional[Credential]:
    """读出来解密"""
    _adv.CredReadW.argtypes = [wt.LPCWSTR, wt.DWORD, wt.DWORD,
                               ctypes.POINTER(ctypes.POINTER(_CREDENTIALW))]
    p = ctypes.POINTER(_CREDENTIALW)()
    if not _adv.CredReadW(CRED_TARGET, CRED_TYPE_GENERIC, 0, ctypes.byref(p)):
        return None
    try:
        c = p.contents
        if not c.CredentialBlobSize:
            return None
        blob = ctypes.string_at(c.CredentialBlob, c.CredentialBlobSize)
        payload = _dpapi_unprotect(blob).decode("utf-16-le").rstrip("\x00")
        parts = payload.split("\x00")
        if len(parts) < 3:
            return None
        return Credential(user=parts[1], domain=parts[0], password=parts[2])
    except Exception:
        return None
    finally:
        _adv.CredFree.argtypes = [ctypes.POINTER(_CREDENTIALW)]
        _adv.CredFree(p)


def delete_credential() -> bool:
    _adv.CredDeleteW.argtypes = [wt.LPCWSTR, wt.DWORD, wt.DWORD]
    return bool(_adv.CredDeleteW(CRED_TARGET, CRED_TYPE_GENERIC, 0))


def prompt_credential(message: str = "", caption: str = "DSH 虚拟桌面"
                      ) -> Optional[Credential]:
    """弹 Windows 标准凭据框。用户取消返回 None。

    函数签名在模块级绑定（见文件上方「函数签名」一节），这里不再重复赋值。
    """

    if not message:
        message = ("DSH 需要一次你的 Windows 密码，用来创建隔离的虚拟桌面。\n"
                   "密码只存本机，用当前账户的 DPAPI 加密，不会外传。")

    info = _CREDUI_INFOW()
    info.cbSize = ctypes.sizeof(_CREDUI_INFOW)
    info.hwndParent = None
    info.pszMessageText = message
    info.pszCaptionText = caption
    info.hbmBanner = None

    pkg = wt.DWORD(0)
    out_buf = ctypes.c_void_p()
    out_size = wt.DWORD()
    save_flag = wt.BOOL(False)

    rc = _credui.CredUIPromptForWindowsCredentialsW(
        ctypes.byref(info), 0, ctypes.byref(pkg), None, 0,
        ctypes.byref(out_buf), ctypes.byref(out_size),
        ctypes.byref(save_flag), CREDUIWIN_GENERIC)
    if rc != 0:
        return None  # 1223 = 用户取消

    try:
        u = ctypes.create_unicode_buffer(514)
        un = wt.DWORD(len(u))
        d = ctypes.create_unicode_buffer(514)
        dn = wt.DWORD(len(d))
        p = ctypes.create_unicode_buffer(257)
        pn = wt.DWORD(len(p))

        if not _credui.CredUnPackAuthenticationBufferW(
                0, out_buf, out_size.value,
                u, ctypes.byref(un), d, ctypes.byref(dn), p, ctypes.byref(pn)):
            return None
        return Credential(user=u.value, domain=d.value, password=p.value)
    finally:
        if out_buf:
            # 清内存失败不该让已经解包出来的凭据作废 —— 再兜一层。
            try:
                _ole32.CoTaskMemFree(out_buf)
            except Exception:
                pass


def current_account() -> tuple[str, str]:
    """当前会话的环境变量身份 —— (user, domain)。

    这是宿主的默认值，不是最终答案：微软账户和工作账户下，这个组合登不进去。
    要能用的写法，用 account_identity()。
    """
    return (os.environ.get("USERNAME", ""), os.environ.get("COMPUTERNAME", ""))


ACCOUNT_LOCAL = "local"
ACCOUNT_MSA = "microsoft"
ACCOUNT_ENTRA = "entra"
ACCOUNT_DOMAIN = "ad"


def _powershell_value(command: str, timeout: float = 10.0) -> str:
    """跑一小段 PowerShell 取一个值。取不到就返回空串，不抛异常。"""
    pwsh = shutil.which("pwsh") or shutil.which("powershell")
    if not pwsh:
        return ""
    try:
        r = subprocess.run(
            [pwsh, "-NoProfile", "-NonInteractive", "-Command", command],
            capture_output=True, timeout=timeout,
            creationflags=0x08000000 if os.name == "nt" else 0)
    except Exception:
        return ""
    raw = r.stdout or b""
    # 子进程输出编码跟着控制台走：pwsh 可能是 UTF-8，powershell.exe 常见 GBK。
    # 逐个试，解不开就当取不到，不要让一次编码异常把 setup 打断。
    for enc in ("utf-8", "gbk", "utf-16-le"):
        try:
            return raw.decode(enc).strip()
        except UnicodeDecodeError:
            continue
    return ""


def account_identity() -> dict:
    """判定当前账户属于哪一类，并给出能通过 LogonUser 的写法。

    三类账户的写法不一样：
      本地账户        COMPUTERNAME\\用户名
      微软账户        MicrosoftAccount\\邮箱
      工作或学校账户  AzureAD\\邮箱

    判据是 Win32_UserAccount 的 Domain 字段，一次 WMI 查询就够，不用逐个试。
    只该在 setup 时调：WMI 要一秒上下，status 这种高频路径不该付这个钱。
    """
    user = os.environ.get("USERNAME", "")
    machine = os.environ.get("COMPUTERNAME", "")
    ad_domain = os.environ.get("USERDOMAIN", "")

    dom = _powershell_value(
        "$m=Get-CimInstance Win32_UserAccount -Filter "
        "\"Name='$env:USERNAME'\" -ErrorAction SilentlyContinue | "
        "Select-Object -First 1; if($m){$m.Domain}else{''}")
    upn = _powershell_value("whoami /upn")
    if "@" not in upn:
        upn = ""

    kind = ACCOUNT_LOCAL
    login_user, login_domain = user, machine
    if dom.lower() == "microsoftaccount":
        kind, login_user, login_domain = ACCOUNT_MSA, (upn or user), "MicrosoftAccount"
    elif dom.lower() == "azuread":
        kind, login_user, login_domain = ACCOUNT_ENTRA, (upn or user), "AzureAD"
    elif dom and machine and dom.lower() != machine.lower() and dom.upper() != "WORKGROUP":
        kind, login_user, login_domain = ACCOUNT_DOMAIN, user, (ad_domain or dom)

    return {
        "kind": kind,
        "user": login_user,
        "domain": login_domain,
        "display": f"{login_domain}\\{login_user}" if login_domain else login_user,
        "account_domain_field": dom,
        "upn": upn,
    }


def account_kind_of(cred: "Credential") -> str:
    """从存下来的凭据反推账户类型，不查系统。"""
    d = (cred.domain or "").lower()
    if d == "microsoftaccount":
        return ACCOUNT_MSA
    if d == "azuread":
        return ACCOUNT_ENTRA
    machine = (os.environ.get("COMPUTERNAME") or "").lower()
    if d and machine and d != machine:
        return ACCOUNT_DOMAIN
    return ACCOUNT_LOCAL


def platform_info() -> dict:
    """当前 Windows 版本，以及虚拟桌面实际绑上的是哪一套接口。

    vdm 那层按候选列表逐一探测，所以「按版本猜的档」和「真绑上的档」可能不是
    同一个。出问题先看这里报的 variant 和 attempts。
    """
    v = sys.getwindowsversion()
    info = {
        "windows_version": f"{v.major}.{v.minor}.{v.build}",
        "windows_build": v.build,
    }
    try:
        from windows_mcp.vdm import core as vdm_core

        snap = vdm_core.vdm_info()
        info.update({
            "vdm_tier": snap["tier"],
            "vdm_ubr": snap["ubr"],
            "vdm_variant": snap["variant"],
            "vdm_variant_label": snap["label"],
            "vdm_iid": snap["iid"],
            "vdm_hmonitor": snap["hmon"],
            "vdm_verified": snap["verified"],
            "vdm_attempts": snap["attempts"],
            "vdm_candidates": snap["candidates"],
        })
    except Exception as exc:
        info["vdm_unavailable"] = f"{type(exc).__name__}: {exc}"
    return info


def verify_credential(c: Credential, logon_type: int = LOGON32_LOGON_NETWORK
                      ) -> tuple[bool, int]:
    """LogonUserW 验证。返回 (ok, error)。

    **调用约定：一次用户交互只许调一次。** 每次失败都计一次账户锁定计数，
    本机默认策略是 10 次 / 10 分钟观察窗 / 锁 10 分钟（`net accounts` 可查）。
    为了兼容「用户名可能有几种写法」在一次弹框后循环试多组，两次弹框就能把
    账户撞锁 —— 锁定期内任何新登录（包括子会话）都建不了，而已登录的桌面
    不受影响，所以表现会非常迷惑。用户名请用 account_identity() 取，别猜。
    """
    _adv.LogonUserW.argtypes = [wt.LPCWSTR, wt.LPCWSTR, wt.LPCWSTR,
                                wt.DWORD, wt.DWORD,
                                ctypes.POINTER(wt.HANDLE)]
    _adv.LogonUserW.restype = ctypes.c_bool
    h = wt.HANDLE()
    # domain 为空按 NULL 传：微软账户 / 工作账户用邮箱登录时就该这样。
    dom = c.domain or None
    ok = _adv.LogonUserW(ctypes.c_wchar_p(c.user), ctypes.c_wchar_p(dom),
                         ctypes.c_wchar_p(c.password), logon_type, 0,
                         ctypes.byref(h))
    err = ctypes.get_last_error()
    if ok:
        _k32.CloseHandle(h)
        return True, 0
    return False, err


def acquire_token(c: Credential) -> tuple[Optional[int], int]:
    """拿 primary token（建子会话用）。返回 (handle, error)"""
    _adv.LogonUserW.argtypes = [wt.LPCWSTR, wt.LPCWSTR, wt.LPCWSTR,
                                wt.DWORD, wt.DWORD,
                                ctypes.POINTER(wt.HANDLE)]
    _adv.LogonUserW.restype = ctypes.c_bool
    h = wt.HANDLE()
    ok = _adv.LogonUserW(ctypes.c_wchar_p(c.user), ctypes.c_wchar_p(c.domain),
                         ctypes.c_wchar_p(c.password),
                         LOGON32_LOGON_INTERACTIVE, 0, ctypes.byref(h))
    if not ok:
        return None, ctypes.get_last_error()
    return h.value, 0


# ---------------------------------------------------------------- 会话查询
def child_sessions_enabled() -> bool:
    e = wt.BOOL(False)
    return bool(_wts.WTSIsChildSessionsEnabled(ctypes.byref(e))) and bool(e.value)


def get_child_session_id() -> Optional[int]:
    sid = wt.DWORD()
    if _wts.WTSGetChildSessionId(ctypes.byref(sid)):
        return sid.value
    return None


def list_sessions() -> list[tuple[int, str, str]]:
    """[(session_id, state, winstation_name)]"""
    p = ctypes.POINTER(_WSESSION)()
    n = wt.DWORD()
    out = []
    if _wts.WTSEnumerateSessionsW(None, 0, 1, ctypes.byref(p), ctypes.byref(n)):
        try:
            for i in range(n.value):
                s = p[i]
                out.append((s.SessionId,
                            SESSION_STATE.get(s.State, str(s.State)),
                            s.pWinStationName or ""))
        finally:
            _wts.WTSFreeMemory(p)
    return out


def session_processes(session_id: int) -> list[tuple[int, str]]:
    p = ctypes.POINTER(_WPROC)()
    n = wt.DWORD()
    out = []
    if _wts.WTSEnumerateProcessesW(None, 0, 1, ctypes.byref(p), ctypes.byref(n)):
        try:
            for i in range(n.value):
                s = p[i]
                if s.SessionId == session_id:
                    out.append((s.ProcessId, s.pProcessName or ""))
        finally:
            _wts.WTSFreeMemory(p)
    return out


def session_info(session_id: int) -> dict:
    def q(cls, as_str=True):
        buf = ctypes.c_void_p()
        size = wt.DWORD()
        if _wts.WTSQuerySessionInformationW(None, session_id, cls,
                                            ctypes.byref(buf),
                                            ctypes.byref(size)):
            try:
                return (ctypes.wstring_at(buf) if as_str
                        else ctypes.cast(buf, ctypes.POINTER(wt.DWORD))[0])
            finally:
                _wts.WTSFreeMemory(buf)
        return None
    return {
        "user": q(5),
        "domain": q(7),
        "state": q(8, False),
        "protocol": q(16, False),
        "is_remote": q(29, False),
    }


def find_child_explorer() -> Optional[tuple[int, int]]:
    """返回 (session_id, pid) 或 None。

    只认 state 为 active(0) 或 connected(1) 的会话。断开的会话里 explorer.exe
    可能还在（进程没死透），但那个会话已经不能用了——拿它去截图或注入
    都是错的。
    """
    active_states = {0, 1}
    for sid, state, _ in list_sessions():
        if sid < 2 or state not in ("active", "connected"):
            continue
        for pid, name in session_processes(sid):
            if name.lower() == "explorer.exe":
                return sid, pid
    return None


def wait_for_login(timeout: float = 60.0, interval: float = 0.4
                   ) -> Optional[tuple[int, int]]:
    """等子会话登录完成（explorer 出现）。返回 (session_id, pid)。"""
    deadline = time.time() + timeout
    while time.time() < deadline:
        el = find_child_explorer()
        if el:
            return el
        time.sleep(interval)
    return None


# ---------------------------------------------------------------- 进程注入
def inject_dll(pid: int, dll_path: str) -> tuple[bool, str]:
    """照抄豆包的 RemoteInjection：OpenProcess → VirtualAllocEx →
    WriteProcessMemory → CreateRemoteThread(LoadLibraryW)。

    同用户进程不需要 SeDebugPrivilege。
    """
    dll_path = os.path.abspath(dll_path)
    if not os.path.isfile(dll_path):
        return False, f"DLL 不存在: {dll_path}"

    PROCESS_ALL = 0x1F0FFF
    MEM_COMMIT, MEM_RESERVE = 0x1000, 0x2000
    PAGE_RW = 0x04

    h = _k32.OpenProcess(PROCESS_ALL, False, pid)
    if not h:
        return False, f"OpenProcess({pid}) 失败 err={ctypes.get_last_error()}"

    try:
        path_b = dll_path.encode("utf-16-le") + b"\x00\x00"

        _k32.VirtualAllocEx.restype = ctypes.c_void_p
        _k32.VirtualAllocEx.argtypes = [wt.HANDLE, ctypes.c_void_p,
                                        ctypes.c_size_t, wt.DWORD, wt.DWORD]
        remote = _k32.VirtualAllocEx(h, None, len(path_b),
                                     MEM_COMMIT | MEM_RESERVE, PAGE_RW)
        if not remote:
            return False, f"VirtualAllocEx 失败 err={ctypes.get_last_error()}"

        _k32.WriteProcessMemory.argtypes = [
            wt.HANDLE, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t,
            ctypes.POINTER(ctypes.c_size_t)]
        written = ctypes.c_size_t(0)
        buf = ctypes.create_string_buffer(path_b, len(path_b))
        if not _k32.WriteProcessMemory(h, ctypes.c_void_p(remote), buf,
                                        len(path_b), ctypes.byref(written)):
            return False, f"WriteProcessMemory 失败 err={ctypes.get_last_error()}"

        _k32.GetModuleHandleW.restype = ctypes.c_void_p
        _k32.GetModuleHandleW.argtypes = [wt.LPCWSTR]
        _k32.GetProcAddress.restype = ctypes.c_void_p
        _k32.GetProcAddress.argtypes = [ctypes.c_void_p, ctypes.c_char_p]

        k32 = _k32.GetModuleHandleW("kernel32.dll")
        load_lib = _k32.GetProcAddress(k32, b"LoadLibraryW")
        if not load_lib:
            return False, "取 LoadLibraryW 地址失败"

        _k32.CreateRemoteThread.restype = wt.HANDLE
        _k32.CreateRemoteThread.argtypes = [
            wt.HANDLE, ctypes.c_void_p, ctypes.c_size_t, ctypes.c_void_p,
            ctypes.c_void_p, wt.DWORD, ctypes.POINTER(wt.DWORD)]
        tid = wt.DWORD()
        th = _k32.CreateRemoteThread(h, None, 0, ctypes.c_void_p(load_lib),
                                      ctypes.c_void_p(remote), 0,
                                      ctypes.byref(tid))
        if not th:
            return False, f"CreateRemoteThread 失败 err={ctypes.get_last_error()}"

        try:
            _k32.WaitForSingleObject(th, 15000)
            code = wt.DWORD()
            _k32.GetExitCodeThread(th, ctypes.byref(code))
            ok = code.value != 0
            return ok, (f"注入成功（模块句柄 0x{code.value:X}）" if ok
                        else "LoadLibrary 返回 0")
        finally:
            _k32.CloseHandle(th)
    finally:
        _k32.CloseHandle(h)


def module_loaded(pid: int, name: str) -> bool:
    h = _k32.OpenProcess(0x0410, False, pid)
    if not h:
        return False
    try:
        mods = (ctypes.c_void_p * 4096)()
        need = wt.DWORD()
        if not _psapi.EnumProcessModulesEx(h, mods, ctypes.sizeof(mods),
                                            ctypes.byref(need), 0x03):
            return False
        n = need.value // ctypes.sizeof(ctypes.c_void_p)
        buf = ctypes.create_unicode_buffer(260)
        for i in range(n):
            if _psapi.GetModuleBaseNameW(h, ctypes.c_void_p(mods[i]), buf, 260):
                if buf.value.lower() == name.lower():
                    return True
        return False
    finally:
        _k32.CloseHandle(h)


# ---------------------------------------------------------------- 脚本沙箱
def find_bundled_runtimes() -> dict:
    """找机器上已装的内置运行时（豆包那套）。只是探测，不自带。

    返回 {"node": path, "python": path, "pwsh": path}
    """
    out = {}
    roots = [
        os.path.expandvars(
            r"%LOCALAPPDATA%\DoubaoWork\User Data\sandbox_runtime\bases"),
    ]
    for root in roots:
        if not os.path.isdir(root):
            continue
        for base in os.listdir(root):
            bdir = os.path.join(root, base)
            for name, rel in (("node", r"node\node.exe"),
                              ("python", r"python\python.exe"),
                              ("pwsh", r"pwsh\pwsh.exe")):
                p = os.path.join(bdir, rel)
                if os.path.isfile(p) and name not in out:
                    out[name] = p
    return out


def capabilities() -> dict:
    """汇总当前机器能用的能力"""
    el = find_child_explorer()
    cred = load_credential()
    runtimes = find_bundled_runtimes()
    enabled = child_sessions_enabled()
    user, domain = current_account()

    # can_create_session 以前要求「有凭据 + WTS 子会话开关开着」同时成立，这两件事
    # 其实是分开的：child 路线走 RDP 控件的 ConnectToChildSession（本机
    # put_Property 返回 0x0，属性被接受），host_rdp.ps1 在 child 模式下根本不调
    # WTSEnableChildSessions；而 WTSEnableChildSessions 需要管理员，普通权限的
    # 插件进程开不了。拿它一票否决的结果就是 status 说「不能建」、start 却可能
    # 真能建，两个接口自相矛盾。所以这里只看凭据，开关状态单独报并说明影响面。
    return {
        "child_sessions_enabled": enabled,
        "child_session_id": get_child_session_id(),
        "child_explorer": ({"session": el[0], "pid": el[1]} if el else None),
        "credential_saved": cred is not None,
        "credential_user": (str(cred) if cred else None),
        "current_account": f"{domain}\\{user}",
        "script_runtimes": sorted(runtimes.keys()),
        "can_create_session": cred is not None,
        "can_create_session_note": (
            None if enabled else
            "WTS 子会话开关是关的（WTSEnableChildSessions 需要管理员）。这只影响 "
            "shadow 接入方式；child 路线仍会尝试，能不能成以 start 的实际结果为准。"
        ),
        "can_inject": el is not None,
        "needs_password": cred is None,
        "host_running": host_running(),
    }


# ---------------------------------------------------------------- 常驻宿主
def _host_paths() -> tuple[str, str, str]:
    """(脚本路径, 就绪文件, 停止文件)"""
    here = os.path.dirname(os.path.abspath(__file__))
    script = os.path.join(here, "host_rdp.ps1")
    tmpdir = os.environ.get("TEMP") or os.path.expanduser("~")
    ready = os.path.join(tmpdir, "dsh-gui-host-ready.txt")
    stop = os.path.join(tmpdir, "dsh-gui-host-stop.txt")
    return script, ready, stop


# ---------------------------------------------------------------- 会话内守护（guard）
#
# 为什么需要：父会话看不见子会话的窗口。Windows 按 session 隔离窗口站，实测父进程
# EnumWindows 拿到的子会话顶层窗口数是 0（自己的能看到 300 多个）。所以在父进程里
# "找 UAC 弹窗再关掉"这条路根本不成立 —— 找不到。
#
# 豆包（DoubaoWork）往子会话的 explorer 注入 pip_remote.dll 来解决，那需要编译器。
# 这台机器没有编译器，于是换一条等价但更轻的路：
#
#   **建会话之前先往 HKCU 的 Run 键预置一个启动项**，子会话登录时系统会在子会话里
#   自动执行它。HKCU 是各会话共享的同一份注册表，子会话读到的是同一份 Run 键。
#
# 实测（本机 Win10 19045）：
#   guard 在子会话 3 里跑起来，mySession=3、consoleSession=1，
#   枚举到子会话里的 #32770 对话框（PowerToys 错误），
#   PostMessage(WM_CLOSE) 返回 True，对话框确实关掉了。
#
# 代价与边界：
#   - Run 键是全局的，所以在 start 之前设、在 stop 之后撤，中间别让用户自己去登录。
#   - 只关 #32770（标准对话框类名）。UAC 的安全桌面是另一个窗口站，够不着；
#     这里关的是普通对话框、报错框、安装确认框这类会阻塞自动化的东西。

GUARD_STATE_NAME = "dsh-gui-guard-state.json"
GUARD_RUN_KEY = r"Software\Microsoft\Windows\CurrentVersion\Run"
GUARD_RUN_VALUE = "DshGuiGuard"

#: 状态文件里超过这么久没心跳，就认为 guard 没在跑（秒）。
GUARD_STALE_SECONDS = 8.0


def _guard_paths() -> tuple[str, str]:
    """(脚本路径, 状态文件路径)。状态文件放在 guard 自己的工作目录里，
    撤掉 guard 时跟着目录一起消失。"""
    here = os.path.dirname(os.path.abspath(__file__))
    script = os.path.join(here, "guard_in_session.ps1")
    return script, os.path.join(_guard_dir(), GUARD_STATE_NAME)


def _guard_dir() -> str:
    """guard 的工作目录：包装脚本、参数文件、状态文件都放这里。"""
    tmpdir = os.environ.get("TEMP") or os.path.expanduser("~")
    return os.path.join(tmpdir, "dsh-guard")


def _guard_cmd_path() -> str:
    """Run 键指向的那个 .cmd 包装。

    为什么不能直接把 pwsh 命令行写进 Run 键：Winlogon 启动 Run 项时不走 cmd，
    直接把整串当程序名去 CreateProcess，带引号的长命令行会被截断或解析失败。
    用 .cmd 包一层最稳 —— 实测直接写 pwsh 命令行那次子会话里什么都没启动，
    换成 .cmd 之后同样的脚本就能起来。
    """
    return os.path.join(_guard_dir(), "run.cmd")


def _guard_config_path() -> str:
    return os.path.join(_guard_dir(), "guard.json")


def _guard_command(script: str, state: str, close_dialogs: bool,
                   interval_ms: int = 1500, keep_titles: str = "",
                   all_dialogs: bool = False) -> str:
    """写参数文件和 .cmd 包装，返回 .cmd 路径；失败返回空串。

    参数一律走 JSON 文件，不进命令行。原来 keep_titles 是直接拼进 cmd 的，
    标题里带一个引号或者 `&` 就能把命令行结构改掉（`&` 后的东西会被 cmd
    当新命令执行）。JSON 这一层没有可被解释的字符。

    Run 键存的值是 ``"<这个 cmd 的路径>"``，cmd 里只有 pwsh 路径、脚本路径
    和一个 -Config 指向的常量路径。
    """
    pwsh = shutil.which("pwsh") or shutil.which("powershell")
    if not pwsh:
        return ""
    cmd_path = _guard_cmd_path()
    try:
        os.makedirs(_guard_dir(), exist_ok=True)
    except OSError:
        return ""

    keep = [t.strip() for t in keep_titles.replace(";", ",").split(",") if t.strip()] \
        if keep_titles else []
    config = {
        "state_file": state,
        "interval_ms": int(interval_ms),
        "close_dialogs": bool(close_dialogs),
        "all_dialogs": bool(all_dialogs),
        "keep_titles": keep,
        "max_seconds": 28800,
    }
    try:
        with open(_guard_config_path(), "w", encoding="utf-8") as f:
            json.dump(config, f, ensure_ascii=False)
    except OSError:
        return ""

    parts = [
        f'"{pwsh}"', "-NoProfile", "-ExecutionPolicy", "Bypass",
        "-WindowStyle", "Hidden",
        "-File", f'"{script}"',
        "-Config", f'"{_guard_config_path()}"',
    ]

    body = "@echo off\r\n" + " ".join(parts) + "\r\n"
    try:
        # 用系统默认编码（GBK）写：路径里可能带中文，UTF-8 会被 cmd 读成乱码。
        with open(cmd_path, "wb") as f:
            f.write(body.encode("mbcs", errors="replace"))
    except (OSError, LookupError):
        try:
            with open(cmd_path, "w", encoding="utf-8", newline="\r\n") as f:
                f.write(body)
        except OSError:
            return ""
    return cmd_path


def arm_guard(close_dialogs: bool = True, interval_ms: int = 1500,
              keep_titles: str = "", all_dialogs: bool = False) -> tuple[bool, str]:
    """在建会话之前把 guard 挂到 HKCU 的 Run 键上。

    必须在 start_host 之前调用 —— 子会话登录时才会读 Run 键，登录完了再设就没用了。
    """
    script, state = _guard_paths()
    if not os.path.isfile(script):
        return False, f"guard 脚本缺失: {script}"

    cmd_path = _guard_command(script, state, close_dialogs, interval_ms,
                              keep_titles, all_dialogs)
    if not cmd_path:
        return False, "找不到 pwsh 或写不了参数文件，guard 无法挂载"

    try:
        import winreg
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, GUARD_RUN_KEY, 0,
                            winreg.KEY_SET_VALUE) as key:
            winreg.SetValueEx(key, GUARD_RUN_VALUE, 0, winreg.REG_SZ, f'"{cmd_path}"')
    except OSError as e:
        return False, f"写 Run 键失败: {e}"

    # 清掉上一次的状态，免得 status 读到旧心跳以为它还活着
    try:
        os.remove(state)
    except OSError:
        pass
    return True, f"guard 已挂到 Run 键（{cmd_path}），下次子会话登录时启动"


def disarm_guard() -> bool:
    """把 guard 从 Run 键撤掉，连带删掉它的工作目录。

    目录必须删：里面的 run.cmd 是 Run 键曾经指向的东西，留着等于在 %TEMP%
    里放了一个"下次登录会执行"的脚本，而 %TEMP% 谁能写谁的，就不是我们能
    决定的。参数文件里有会话状态路径，同样没必要留着。
    """
    removed = False
    try:
        import winreg
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, GUARD_RUN_KEY, 0,
                            winreg.KEY_SET_VALUE) as key:
            winreg.DeleteValue(key, GUARD_RUN_VALUE)
            removed = True
    except FileNotFoundError:
        pass
    except OSError:
        pass

    try:
        shutil.rmtree(_guard_dir(), ignore_errors=True)
    except OSError:
        pass
    return removed


def guard_armed() -> bool:
    """Run 键上还挂着 guard 吗。"""
    try:
        import winreg
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, GUARD_RUN_KEY, 0,
                            winreg.KEY_QUERY_VALUE) as key:
            winreg.QueryValueEx(key, GUARD_RUN_VALUE)
            return True
    except OSError:
        return False


def guard_status() -> dict:
    """读 guard 的心跳状态。父进程只能通过这个文件知道子会话里发生了什么。"""
    _, state = _guard_paths()
    result: dict = {"armed": guard_armed(), "state_file": state}
    if not os.path.isfile(state):
        result.update({"running": False, "reason": "状态文件还没生成（子会话可能刚起，或 Run 键没生效）"})
        return result
    try:
        with open(state, "r", encoding="utf-8") as f:
            data = json.load(f)
    except (OSError, ValueError) as e:
        result.update({"running": False, "reason": f"状态文件读不了: {e}"})
        return result

    result.update({
        "pid": data.get("pid"),
        "session": data.get("session"),
        "console_session": data.get("console_session"),
        "close_dialogs": data.get("close_dialogs"),
        "all_dialogs": data.get("all_dialogs"),
        "closed_total": data.get("closed_total", 0),
        # 关了什么框必须能查：父会话看不见子会话的窗口，这个列表是唯一证据。
        "closed_titles": data.get("closed_titles") or [],
        "started": data.get("started"),
        "beat_at": data.get("now"),
    })

    # 心跳新鲜度：状态文件每秒写一次，超过阈值就是停了
    age = None
    try:
        age = time.time() - os.path.getmtime(state)
    except OSError:
        pass
    result["beat_age_seconds"] = round(age, 1) if age is not None else None
    result["running"] = bool(age is not None and age <= GUARD_STALE_SECONDS)
    if not result["running"]:
        result["reason"] = f"心跳已停 {result['beat_age_seconds']}s（阈值 {GUARD_STALE_SECONDS}s）"
    return result


def host_running() -> bool:
    """靠「有活动的子会话 explorer」来判断宿主还活着。

    更精确的办法是记 PID，但宿主是独立进程，插件重载后 PID 就丢了。
    子会话活着 ⇒ 宿主一定活着，这个反推足够用。
    """
    return find_child_explorer() is not None


PREVIEW_TITLE = "DSH 子会话"


def preview_window() -> Optional[dict]:
    """找出宿主那个预览窗，报告它到底在哪、看不看得见。

    为什么不让调用方假设：宿主可能被 ``-Visible:$false`` 起成屏幕外，
    也可能被用户拖走了、最小化了、或者关掉了。这三种状态下"有子会话"
    都成立，但用户能不能看见完全是另一回事。status 里报一句空话没用，
    这里真的去枚举窗口。

    返回 None 表示找不到窗口（宿主用了旧脚本，或进程已退）。
    """
    import ctypes.wintypes as _wt

    user32 = ctypes.WinDLL("user32", use_last_error=True)
    EnumProc = ctypes.WINFUNCTYPE(_wt.BOOL, _wt.HWND, _wt.LPARAM)

    found: list[int] = []

    def _cb(hwnd, _lparam):
        buf = ctypes.create_unicode_buffer(256)
        user32.GetWindowTextW(hwnd, buf, 256)
        if buf.value.startswith(PREVIEW_TITLE):
            found.append(hwnd)
        return True

    try:
        user32.EnumWindows(EnumProc(_cb), 0)
    except Exception:
        return None

    if not found:
        return None

    hwnd = found[0]
    rect = _wt.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(rect))
    visible = bool(user32.IsWindowVisible(hwnd))
    minimized = bool(user32.IsIconic(hwnd))
    # 屏幕外判定：左上角跑到 -30000 一带就是老行为
    offscreen = rect.left <= -30000 or rect.top <= -30000
    return {
        "hwnd": hwnd,
        "title": PREVIEW_TITLE,
        "visible": visible,
        "minimized": minimized,
        "offscreen": offscreen,
        "rect": {
            "left": rect.left, "top": rect.top,
            "right": rect.right, "bottom": rect.bottom,
            "width": rect.right - rect.left,
            "height": rect.bottom - rect.top,
        },
        # 一句话结论，省得调用方自己去推三个 bool
        "on_screen": visible and not minimized and not offscreen,
    }


def start_host(width: int = 1280, height: int = 720,
               timeout: float = 70.0, visible: bool = True,
               left: int = -1, top: int = -1,
               guard: bool = True, guard_close_dialogs: bool = True,
               guard_keep_titles: str = "") -> tuple[bool, str, Optional[dict]]:
    """起常驻宿主，等它把子会话拉起来。

    返回 (成功, 消息, 会话信息)。宿主是一个独立进程，插件卸载 / 重载
    都不影响它——这正是子会话能长期活着的原因。

    ``visible=True``（默认）把宿主窗口摆在主屏右下角，用户能看见 AI 在里面
    操作什么。这不会让子会话的输入影响用户：AI 动手是在另一个会话里，
    用户的键鼠本来就不在那边。窗口只在用户主动点它时才会拿到焦点。

    ``left``/``top`` 传非负值可以指定位置，例如用户想把窗挪到副屏。

    ``guard=True``（默认）会在建会话**之前**把守护脚本挂到 HKCU 的 Run 键上，
    子会话登录时自动在子会话里跑起来，负责关掉 #32770 对话框（UAC、报错框、
    安装确认框这类会阻塞自动化的东西）。父会话看不见子会话的窗口，这层代理是
    唯一能碰到那些对话框的手段。``guard_close_dialogs=False`` 只挂载不关窗。
    """
    if host_running():
        el = find_child_explorer()
        sid, pid = el  # type: ignore[misc]
        info = session_info(sid)
        return True, "宿主已在运行，复用现有子会话", {
            "session_id": sid, "explorer_pid": pid,
            "user": info.get("user"), "state": info.get("state"),
            "guard": guard_status(),
        }

    cred = load_credential()
    if cred is None:
        return False, "还没有保存凭据，先执行 setup", None

    script, ready_file, stop_file = _host_paths()
    if not os.path.isfile(script):
        return False, f"宿主脚本缺失: {script}", None

    # 清掉上次的残留标记
    for p in (ready_file, stop_file):
        try:
            os.remove(p)
        except OSError:
            pass

    # guard 必须在建会话之前挂上：子会话登录时才读 Run 键，登录完再设就没用了。
    guard_msg = ""
    if guard:
        guard_ok, guard_msg = arm_guard(
            close_dialogs=guard_close_dialogs, keep_titles=guard_keep_titles)
        if not guard_ok:
            # 挂不上不算致命错误：子会话照样能建，只是没有自动关窗能力。
            # 把这个事实带回去，别让调用方以为 guard 在跑。
            guard_msg = f"guard 未挂载（{guard_msg}），子会话仍会创建"

    def _fail(message: str, extra=None):
        """建会话失败的统一出口：把已经挂上的 guard 撤掉再返回。

        原来几条失败路径都是直接 return，Run 键留着。用户机器上于是多一个
        开机启动项：下次任何非 console 会话登录都会起一个守护进程，
        在用户不知情的情况下关掉那边的对话框。
        """
        if guard and guard_armed():
            if disarm_guard():
                message += "；guard 已从 Run 键撤下"
            else:
                message += "；guard 撤下失败，请检查 HKCU\\...\\Run 里的 DshGuiGuard"
        return False, message, extra

    # 找 pwsh；没有就退回 powershell.exe
    pwsh = shutil.which("pwsh") or shutil.which("powershell")
    if not pwsh:
        return _fail("找不到 PowerShell")

    cmd = [
        pwsh, "-NoProfile", "-ExecutionPolicy", "Bypass",
        "-File", script,
        "-ReadyFile", ready_file,
        "-StopFile", stop_file,
        "-Width", str(width), "-Height", str(height),
        # 身份用凭据里存的那份。宿主原来自己取环境变量，遇到微软账户或工作账户
        # 会拿 COMPUTERNAME\用户名 去连，密码对也登不进去。
        "-User", (cred.user or ""),
        "-Domain", (cred.domain or ""),
        # [bool] 参数只接受真正的布尔值或数字。从 subprocess 传进来的每个
        # token 都是字符串，所以 "$true" 会以字面量 "System.String '$true'"
        # 到达，参数绑定直接失败（"无法将值 System.String 转换为 System.Boolean"）。
        # 数字是 PowerShell 明确支持的布尔字面量，1/0 最稳。
        "-Visible", ("1" if visible else "0"),
    ]
    if left >= 0:
        cmd += ["-Left", str(int(left))]
    if top >= 0:
        cmd += ["-Top", str(int(top))]

    # 密码不进命令行，走 stdin。
    #
    # 原来的做法是在参数表里写 -Password 再跟上密码值本身。Windows 上同一用户的
    # 任何进程都能枚举别人的命令行（任务管理器、Get-CimInstance Win32_Process、
    # Sysmon 的事件、终端审计工具都算），而这个宿主按设计常驻（最长 8 小时），
    # 等于密码在那段时间里一直可读。
    #
    # 现在开一条 stdin 管道，写一行 base64(UTF-8 密码) 就关掉。base64 是纯 ASCII，
    # 跨 pwsh 的控制台编码不会出错；明文只在两边的内存里出现。
    secret = base64.b64encode(cred.password.encode("utf-8")) + b"\n"

    creationflags = 0
    if os.name == "nt":
        # 隐藏控制台窗口。注意这跟预览窗无关：CREATE_NO_WINDOW 只压控制台，
        # WinForms 的窗体照样能显示。
        creationflags = 0x08000000  # CREATE_NO_WINDOW

    try:
        proc = subprocess.Popen(
            cmd,
            stdin=subprocess.PIPE,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            creationflags=creationflags,
        )
    except OSError as e:
        return _fail(f"启动宿主失败: {e}")

    # 写完立刻关管道：脚本读第一行就够，早关早减少一个可被别的进程继承的句柄。
    try:
        if proc.stdin is not None:
            proc.stdin.write(secret)
            proc.stdin.flush()
            proc.stdin.close()
    except (BrokenPipeError, OSError) as e:
        return _fail(f"写密码到宿主失败: {e}")
    finally:
        secret = b""

    deadline = time.time() + timeout
    while time.time() < deadline:
        if os.path.isfile(ready_file):
            el = find_child_explorer()
            if el:
                sid, pid = el
                info = session_info(sid)
                # guard 是 Run 键拉起的，登录完成后还要几秒才写出第一份心跳。
                # 这里不等它，先把会话状态报回去；调用方要看 guard 就再查 status。
                return True, f"宿主已就绪（pid {proc.pid}），子会话 {sid}", {
                    "session_id": sid, "explorer_pid": pid,
                    "user": info.get("user"), "state": info.get("state"),
                    "host_pid": proc.pid,
                    "preview_visible": visible,
                    "guard_armed": guard_armed(),
                    "guard_note": guard_msg,
                }
        if proc.poll() is not None:
            return _fail(f"宿主进程已退出（码 {proc.returncode}）")
        time.sleep(0.4)

    return _fail(f"等 {timeout:.0f} 秒仍未登录成功", {"host_pid": proc.pid})


def logoff_session(session_id: int, wait_logon: bool = False) -> tuple[bool, int]:
    """注销一个会话。返回 (成功, 错误码)。

    为什么必须有这一步：RDP 宿主断开只是让会话变成 disconnected，
    会话本身还活着——explorer、dwm、csrss 全在跑，每个占几百 MB。
    而且杀了 explorer 三秒就自动重启，因为那是个完整的登录会话。
    只有注销才能真正清掉。

    ``wait_logon=False`` 表示不等登录完成（子会话没有登录界面，
    等它反而是浪费时间），传 True 时会阻塞到会话真正退出。
    """
    _wts.WTSLogoffSession.argtypes = [wt.HANDLE, wt.DWORD, wt.BOOL]
    _wts.WTSLogoffSession.restype = wt.BOOL
    ok = _wts.WTSLogoffSession(None, wt.DWORD(session_id),
                                wt.BOOL(wait_logon))
    if ok:
        return True, 0
    return False, ctypes.get_last_error()


def wait_session_gone(session_id: int, timeout: float = 20.0) -> bool:
    """等某个会话彻底从会话列表里消失。"""
    deadline = time.time() + timeout
    while time.time() < deadline:
        if not any(sid == session_id for sid, _, _ in list_sessions()):
            return True
        time.sleep(0.4)
    return False


def stop_host(timeout: float = 30.0) -> tuple[bool, str]:
    """关掉子会话。

    三步，缺一不可：
      1. 写停止标记，让 RDP 宿主自己断开并退出
      2. **注销会话**——宿主断开只是让会话变 disconnected，不注销的话
         那 30 多个进程会一直留着
      3. 等会话真的从列表里消失

    之前只做了第 1 步就报「已关闭」，于是 start/stop 反复跑会不断堆积
    孤儿会话，每个几百 MB。
    """
    _, ready_file, stop_file = _host_paths()

    # 先把 guard 从 Run 键撤掉。Run 键是全局的，留着的话用户下次自己登录
    # 也会被拉起一个守护进程，那不是他要的。
    guard_removed = disarm_guard()

    # 先记下当前有哪些子会话，注销时按这个名单来
    targets = [sid for sid, _, _ in list_sessions() if sid >= 2]
    host_alive = host_running()

    if not targets and not host_alive:
        return True, ("没有运行中的子会话" + ("（guard 已撤下）" if guard_removed else ""))

    # 第 1 步：让宿主断开
    if host_alive:
        try:
            with open(stop_file, "w", encoding="utf-8") as f:
                f.write("stop")
        except OSError as e:
            return False, f"写停止标记失败: {e}"

        deadline = time.time() + min(timeout / 2, 10.0)
        while time.time() < deadline and host_running():
            time.sleep(0.3)

    # 第 2 步：注销会话。重新扫一遍，把宿主断开后残留的也算上。
    to_logoff = {sid for sid, _, _ in list_sessions() if sid >= 2} | set(targets)
    logged_off = []
    failed = []
    for sid in sorted(to_logoff):
        ok, err = logoff_session(sid)
        if ok:
            logged_off.append(sid)
        else:
            failed.append(f"{sid}(err={err})")

    # 第 3 步：等它们真的消失
    still = []
    for sid in to_logoff:
        if not wait_session_gone(sid, timeout=max(5.0, timeout / max(1, len(to_logoff)))):
            still.append(sid)

    # 收尾：清掉标记文件
    for p in (ready_file, stop_file):
        try:
            os.remove(p)
        except OSError:
            pass

    # guard 的状态文件也清掉，免得下次 status 读到上一次的旧心跳
    _, guard_state = _guard_paths()
    try:
        os.remove(guard_state)
    except OSError:
        pass

    if still:
        return False, (f"注销了 {logged_off or '无'}，但这些会话仍在：{still}"
                       + (f"；注销失败：{', '.join(failed)}" if failed else ""))
    if failed:
        return False, f"注销失败：{', '.join(failed)}"
    if logged_off:
        return True, (f"子会话已注销：{logged_off}"
                      + ("；guard 已从 Run 键撤下" if guard_removed else ""))
    return True, "没有需要注销的子会话"
