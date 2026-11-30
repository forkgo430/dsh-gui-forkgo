import comtypes.client
from comtypes import GUID, IUnknown, COMMETHOD
from ctypes import POINTER
from ctypes.wintypes import HWND, BOOL
import logging
import threading
import sys
import ctypes
from ctypes import HRESULT, c_void_p, byref
from ctypes.wintypes import UINT
from comtypes import STDMETHOD

logger = logging.getLogger(__name__)

_thread_local = threading.local()


def _get_manager():
    if not hasattr(_thread_local, "manager"):
        _thread_local.manager = VirtualDesktopManager()
    return _thread_local.manager


def _forget_manager():
    # The internal manager is a proxy to an object that explorer.exe serves. Once
    # Explorer restarts, every call on that proxy fails, so drop this thread's
    # manager and let the next call create a new one.
    if hasattr(_thread_local, "manager"):
        del _thread_local.manager


def is_window_on_current_desktop(hwnd: int) -> bool:
    return _get_manager().is_window_on_current_desktop(hwnd)


def get_window_desktop_id(hwnd: int) -> str:
    return _get_manager().get_window_desktop_id(hwnd)


def move_window_to_desktop(hwnd: int, desktop_id: str):
    _get_manager().move_window_to_desktop(hwnd, desktop_id)


# standard COM CLSIDs for VirtualDesktopManager
CLSID_VirtualDesktopManager = GUID("{aa509086-5ca9-4c25-8f95-589d3c07b48a}")


class IVirtualDesktopManager(IUnknown):
    _iid_ = GUID("{a5cd92ff-29be-454c-8d04-d82879fb3f1b}")
    _methods_ = [
        COMMETHOD(
            [],
            HRESULT,
            "IsWindowOnCurrentVirtualDesktop",
            (["in"], HWND, "topLevelWindow"),
            (["out", "retval"], POINTER(BOOL), "onCurrentDesktop"),
        ),
        COMMETHOD(
            [],
            HRESULT,
            "GetWindowDesktopId",
            (["in"], HWND, "topLevelWindow"),
            (["out", "retval"], POINTER(GUID), "desktopId"),
        ),
        COMMETHOD(
            [],
            HRESULT,
            "MoveWindowToDesktop",
            (["in"], HWND, "topLevelWindow"),
            (["in"], POINTER(GUID), "desktopId"),
        ),
    ]


# 内部接口：ImmersiveShell 提供，Win10 与 Win11 共用入口
CLSID_ImmersiveShell = GUID("{C2F03A33-21F5-47FA-B4BB-156362A2F239}")
CLSID_VirtualDesktopManagerInternal = GUID("{C5E0CDCA-7B6E-41B2-9FC4-D93975CC467B}")
IID_IServiceProvider = GUID("{6D5140C1-7436-11CE-8034-00AA006009FA}")


class IServiceProvider(IUnknown):
    _iid_ = IID_IServiceProvider
    _methods_ = [
        COMMETHOD(
            [],
            HRESULT,
            "QueryService",
            (["in"], POINTER(GUID), "guidService"),
            (["in"], POINTER(GUID), "riid"),
            (["out"], POINTER(POINTER(IUnknown)), "ppvObject"),
        ),
    ]


# IObjectArray for iterating desktops
class IObjectArray(IUnknown):
    _iid_ = GUID("{92CA9DCD-5622-4BBA-A805-5E9F541BD8CC}")
    _methods_ = [
        COMMETHOD([], HRESULT, "GetCount", (["out"], POINTER(UINT), "pcObjects")),
        COMMETHOD(
            [],
            HRESULT,
            "GetAt",
            (["in"], UINT, "uiIndex"),
            (["in"], POINTER(GUID), "riid"),
            (["out"], POINTER(POINTER(IUnknown)), "ppv"),
        ),
    ]


# Wrapper for HSTRING
class HSTRING(c_void_p):
    pass


try:
    _combase = ctypes.windll.combase
    _WindowsCreateString = _combase.WindowsCreateString
    _WindowsCreateString.argtypes = [ctypes.c_wchar_p, UINT, POINTER(HSTRING)]
    _WindowsCreateString.restype = HRESULT
    _WindowsDeleteString = _combase.WindowsDeleteString
    _WindowsDeleteString.argtypes = [HSTRING]
    _WindowsDeleteString.restype = HRESULT
except Exception:
    _WindowsCreateString = None
    _WindowsDeleteString = None


def create_hstring(text):
    if not _WindowsCreateString:
        return HSTRING(0)
    hs = HSTRING()
    hr = _WindowsCreateString(text, len(text), byref(hs))
    if hr != 0:
        raise OSError(f"WindowsCreateString failed: {hr}")
    return hs


def delete_hstring(hs):
    if _WindowsDeleteString and hs:
        _WindowsDeleteString(hs)


# ---------------------------------------------------------------- 版本表
# 这套接口没有公开头文件。微软在相邻两代 Windows 之间换过 IID，也换过方法签名，
# 而且换的时间点落在某个累积更新的 UBR 上，不是干净的 build 边界。硬编码一个
# 猜测的后果是「QueryService 成功、调用行为诡异」，比直接失败难查得多。
#
# 所以改成「按 build 排候选、用 QueryService 试」：失败的 QueryService 什么都不
# 写，没有副作用，可以安全地逐个试。
#
# IID 与 vtable 形状对照两个独立实现，两边在 22000–22482 和 22631+ 上一致，只有
# 22H2 后期版本有分歧，所以 22621 把两套都排进候选：
#   FuPeiJiang/VD.ahk（alpha，按 build + UBR 建表）
#   ramensoftware/windhawk-mods · virtual-desktop-helper（五档）
BUILD = sys.getwindowsversion().build


def _read_ubr() -> int | None:
    """累积更新号。sys.getwindowsversion() 不给这个，只能读注册表。

    取不到就返回 None，代表「不知道」，不是「等于 0」：22H2 早期那一格要靠它
    判断，拿 0 当默认值会把所有 22H2 都判成早期版本。
    """
    try:
        import winreg

        with winreg.OpenKey(
            winreg.HKEY_LOCAL_MACHINE,
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        ) as key:
            return int(winreg.QueryValueEx(key, "UBR")[0])
    except Exception:
        return None


UBR = _read_ubr()


def build_tier(build: int | None = None) -> str:
    b = BUILD if build is None else build
    if b >= 28000:
        return "26H1(28000+)"
    if b >= 26100:
        return "24H2/25H2(26100+)"
    if b >= 22631:
        return "23H2(22631+)"
    if b >= 22621:
        return "22H2(22621)"
    if b >= 22000:
        return "21H2(22000-22620)"
    if b >= 20348:
        return "Server2022(20348-21999)"
    return "Win10(19041+)"


BUILD_TIER = build_tier()


# 桌面对象：四套 IID，方法表一样。comtypes 要求每个具体类自带 _iid_，
# 继承带不过来，所以表只写一份、每类各挂一次。
# 对外只需要 IsViewVisible 与 GetID。原来还声明了 GetName / GetWallpaperPath /
# IsRemote，三者在 19045 上调用 GetName 直接访问违例，没有调用点、也验证不了，
# 删掉比留着强。
_VD_METHODS = (
    STDMETHOD(HRESULT, "IsViewVisible", (POINTER(IUnknown), POINTER(UINT))),
    COMMETHOD([], HRESULT, "GetID", (["out"], POINTER(GUID), "pGuid")),
)


class IVirtualDesktop_19041(IUnknown):
    _iid_ = GUID("{FF72FFDD-BE7E-43FC-9C03-AD81681E88E4}")
    _methods_ = _VD_METHODS


class IVirtualDesktop_20348(IUnknown):
    _iid_ = GUID("{62FDF88B-11CA-4AFB-8BD8-2296DFAE49E2}")
    _methods_ = _VD_METHODS


class IVirtualDesktop_22000(IUnknown):
    _iid_ = GUID("{536D3495-B208-4CC9-AE26-DE8111275BF8}")
    _methods_ = _VD_METHODS


class IVirtualDesktop_22631(IUnknown):
    _iid_ = GUID("{3F07F4BE-B107-441A-AF0F-39D82529072C}")
    _methods_ = _VD_METHODS


# 解析完成前先用 Win10 那套。_bind_internal() 会把这两个名字换成解析结果，
# 上层一直按 core.IVirtualDesktop 取值，不用关心到底绑了哪一套。
IVirtualDesktop = IVirtualDesktop_19041
IID_IVirtualDesktop = IVirtualDesktop._iid_


# Needed placeholders
class IApplicationView(IUnknown):
    _iid_ = GUID("{372E1D3B-38D3-42E4-A15B-8AB2B178F513}")  # Generic match


def _manager_methods(D, *, hmon=False, include_exclude=True,
                     move_desktop=True, naming=True, switch_and_move=False):
    """按形状拼 IVirtualDesktopManagerInternal 的方法表。

    hmon            GetCount / GetCurrentDesktop / GetDesktops 多收一个 HMONITOR
    include_exclude 有 GetDesktopSwitchIncludeExcludeViews
    move_desktop    有 MoveDesktop
    naming          有 SetName
    switch_and_move 有 SwitchDesktopAndMoveForegroundView
    """
    mon = (["in"], HWND, "hMon")
    pre = [mon] if hmon else []
    methods = [
        COMMETHOD([], HRESULT, "GetCount", *pre,
                  (["out"], POINTER(UINT), "pCount")),
        STDMETHOD(HRESULT, "MoveViewToDesktop",
                  (POINTER(IApplicationView), POINTER(D))),
        STDMETHOD(HRESULT, "CanViewMoveDesktops",
                  (POINTER(IApplicationView), POINTER(UINT))),
        COMMETHOD([], HRESULT, "GetCurrentDesktop", *pre,
                  (["out"], POINTER(POINTER(D)), "pDesktop")),
        COMMETHOD([], HRESULT, "GetDesktops", *pre,
                  (["out"], POINTER(POINTER(IObjectArray)), "array")),
        STDMETHOD(HRESULT, "GetAdjacentDesktop",
                  (POINTER(D), UINT, POINTER(POINTER(D)))),
        STDMETHOD(HRESULT, "SwitchDesktop", (POINTER(D),)),
    ]
    if switch_and_move:
        methods.append(
            STDMETHOD(HRESULT, "SwitchDesktopAndMoveForegroundView", (POINTER(D),)))
    methods.append(
        COMMETHOD([], HRESULT, "CreateDesktopW",
                  (["out"], POINTER(POINTER(D)), "pDesktop")))
    if move_desktop:
        methods.append(STDMETHOD(HRESULT, "MoveDesktop", (POINTER(D), UINT)))
    methods += [
        COMMETHOD([], HRESULT, "RemoveDesktop",
                  (["in"], POINTER(D), "destroyDesktop"),
                  (["in"], POINTER(D), "fallbackDesktop")),
        COMMETHOD([], HRESULT, "FindDesktop",
                  (["in"], POINTER(GUID), "pGuid"),
                  (["out"], POINTER(POINTER(D)), "pDesktop")),
    ]
    if include_exclude:
        methods.append(
            STDMETHOD(HRESULT, "GetDesktopSwitchIncludeExcludeViews",
                      (POINTER(D), POINTER(POINTER(IObjectArray)),
                       POINTER(POINTER(IObjectArray)))))
    if naming:
        methods.append(
            COMMETHOD([], HRESULT, "SetName",
                      (["in"], POINTER(D), "pDesktop"),
                      (["in"], HSTRING, "name")))
    return methods


class IVirtualDesktopManagerInternal_19041(IUnknown):
    _iid_ = GUID("{F31574D6-B682-4CDC-BD56-1827860ABEC6}")
    _methods_ = _manager_methods(
        IVirtualDesktop_19041, include_exclude=False,
        move_desktop=False, naming=False)


class IVirtualDesktopManagerInternal_20348(IUnknown):
    _iid_ = GUID("{094AFE11-44F2-4BA0-976F-29A97E263EE0}")
    _methods_ = _manager_methods(IVirtualDesktop_20348, hmon=True)


class IVirtualDesktopManagerInternal_22000(IUnknown):
    _iid_ = GUID("{B2F925B9-5A0F-4D2E-9F4D-2B1507593C10}")
    _methods_ = _manager_methods(IVirtualDesktop_22000, hmon=True)


class IVirtualDesktopManagerInternal_22631(IUnknown):
    _iid_ = GUID("{A3175F2D-239C-4BD2-8AA0-EEBA8B0B138E}")
    _methods_ = _manager_methods(IVirtualDesktop_22631)


class IVirtualDesktopManagerInternal_26100(IUnknown):
    _iid_ = GUID("{53F5CA0B-158F-4124-900C-057158060B27}")
    _methods_ = _manager_methods(IVirtualDesktop_22631, switch_and_move=True)


# verified 只表示「在这台机器上真跑过」，不表示「一定对」。
_VARIANTS = {
    "19041": {"manager": IVirtualDesktopManagerInternal_19041,
              "desktop": IVirtualDesktop_19041, "hmon": False,
              "verified": True, "label": "Win10 19041+"},
    "20348": {"manager": IVirtualDesktopManagerInternal_20348,
              "desktop": IVirtualDesktop_20348, "hmon": True,
              "verified": False, "label": "Server2022 / Win10 20348"},
    "22000": {"manager": IVirtualDesktopManagerInternal_22000,
              "desktop": IVirtualDesktop_22000, "hmon": True,
              "verified": False, "label": "Win11 21H2 / 22H2 早期"},
    "22631": {"manager": IVirtualDesktopManagerInternal_22631,
              "desktop": IVirtualDesktop_22631, "hmon": False,
              "verified": False, "label": "Win11 23H2"},
    "26100": {"manager": IVirtualDesktopManagerInternal_26100,
              "desktop": IVirtualDesktop_22631, "hmon": False,
              "verified": False, "label": "Win11 24H2 / 25H2"},
}


def _candidate_order(build: int | None = None, ubr: int | None = None) -> list[str]:
    """按当前 build 给出要依次尝试的变体。

    顺序本身就是判断：先试最可能的，失败再退。22H2 那格两个实现说法不一
    （VD.ahk 说 UBR > 2215 之后换了 IID，windhawk 说 22621 一直是新的那个），
    所以两套都排进去，让 QueryService 自己说哪个对。
    """
    b = BUILD if build is None else build
    r = UBR if ubr is None else ubr
    if b >= 28000:
        # 26H1 是另一条分支（硬件优化版），没有公开资料说它换了 IID。
        # 先按 24H2 试；失败退 23H2。
        return ["26100", "22631"]
    if b >= 26100:
        return ["26100", "22631"]
    if b >= 22631:
        return ["22631", "22000"]
    if b == 22621 and r and r <= 2215:
        return ["22000", "22631"]
    if b >= 22621:
        return ["22631", "22000"]
    if b >= 22000:
        return ["22000"]
    if b >= 20348:
        return ["20348"]
    return ["19041"]


class _HMonitorAdapter:
    """把收 HMONITOR 的那几档，适配成不收的那套调用方式。

    这些 build 的 GetCount / GetCurrentDesktop / GetDesktops 第一个参数是显示器
    句柄，传 0 表示当前显示器。上层统一按新签名调用，差这一次转换不会报错，
    只会把上一个寄存器里的残留值当成参数，所以必须在这里补上。
    """

    __slots__ = ("_raw",)

    def __init__(self, raw):
        self._raw = raw

    def GetCount(self):
        return self._raw.GetCount(0)

    def GetCurrentDesktop(self):
        return self._raw.GetCurrentDesktop(0)

    def GetDesktops(self):
        return self._raw.GetDesktops(0)

    def __getattr__(self, name):
        return getattr(self._raw, name)


# 解析结果。status 从这里读，出问题先看它。绑定前 label 是空，探测失败时也只有 attempts。
RESOLVED = {
    "variant": None,
    "label": None,
    "iid": None,
    "hmon": None,
    "verified": None,
    "attempts": [],
}

# 解析前先指向 Win10 那套，_bind_internal() 会把它们换掉。
IVirtualDesktopManagerInternal = IVirtualDesktopManagerInternal_19041
IID_IVirtualDesktopManagerInternal = IVirtualDesktopManagerInternal._iid_


def _bind_internal(service_provider):
    """按候选顺序绑定内部管理器，返回可直接用的对象（失败返回 None）。"""
    attempts = []
    for key in _candidate_order():
        variant = _VARIANTS[key]
        try:
            unk = service_provider.QueryService(
                byref(CLSID_VirtualDesktopManagerInternal),
                byref(variant["manager"]._iid_))
            raw = unk.QueryInterface(variant["manager"])
        except Exception as exc:
            attempts.append({"variant": key, "result": f"{type(exc).__name__}: {exc}"})
            continue

        globals()["IVirtualDesktop"] = variant["desktop"]
        globals()["IID_IVirtualDesktop"] = variant["desktop"]._iid_
        globals()["IVirtualDesktopManagerInternal"] = variant["manager"]
        globals()["IID_IVirtualDesktopManagerInternal"] = variant["manager"]._iid_
        RESOLVED.update({
            "variant": key,
            "label": variant["label"],
            "iid": str(variant["manager"]._iid_),
            "hmon": variant["hmon"],
            "verified": variant["verified"],
            "attempts": attempts,
        })
        return _HMonitorAdapter(raw) if variant["hmon"] else raw

    RESOLVED.update({"variant": None, "label": None, "iid": None,
                     "hmon": None, "verified": None, "attempts": attempts})
    return None


def vdm_info() -> dict:
    """给 status 用的一份快照。"""
    return {
        "build": BUILD,
        "ubr": UBR,
        "tier": BUILD_TIER,
        "candidates": _candidate_order() if RESOLVED["variant"] is None else None,
        **{k: RESOLVED[k] for k in ("variant", "label", "iid", "hmon",
                                    "verified", "attempts")},
    }

class VirtualDesktopManager:
    """
    Wrapper around the Windows IVirtualDesktopManager interface.
    Allows checking if a window is on the current virtual desktop, getting its Desktop ID,
    and moving windows between desktops.
    """

    def __init__(self):
        self._manager = None
        self._internal_manager = None
        try:
            # 同一进程可能已在别的线程初始化过 COM，这里失败可以继续。
            import ctypes

            try:
                ctypes.windll.ole32.CoInitialize(None)
            except Exception:
                pass

            self._manager = comtypes.client.CreateObject(
                CLSID_VirtualDesktopManager, interface=IVirtualDesktopManager
            )

            try:
                service_provider = comtypes.client.CreateObject(
                    CLSID_ImmersiveShell, interface=IServiceProvider
                )
                self._internal_manager = _bind_internal(service_provider)
                if self._internal_manager is None:
                    logger.warning(
                        "虚拟桌面内部接口全部候选都失败，build=%s ubr=%s 试过=%s",
                        BUILD, UBR, [a["variant"] for a in RESOLVED["attempts"]],
                    )
                else:
                    logger.info(
                        "虚拟桌面内部接口已绑定 %s（%s，hmon=%s，真机验证过=%s）",
                        RESOLVED["variant"], RESOLVED["label"],
                        RESOLVED["hmon"], RESOLVED["verified"],
                    )
            except Exception as e:
                logger.warning(f"Failed to initialize VirtualDesktopManagerInternal: {e}")
                self._internal_manager = None

        except Exception as e:
            logger.error(f"Failed to initialize VirtualDesktopManager: {e}")

    def is_window_on_current_desktop(self, hwnd: int) -> bool:
        """
        Checks if the specified window is on the currently active virtual desktop.
        """
        if not self._manager:
            return True  # Fallback: assume visible if manager failed
        try:
            return self._manager.IsWindowOnCurrentVirtualDesktop(hwnd)
        except Exception:
            return True  # Fail open

    def get_window_desktop_id(self, hwnd: int) -> str:
        """
        Returns the GUID (as a string) of the virtual desktop the window is on.
        """
        if not self._manager:
            return ""
        try:
            guid = self._manager.GetWindowDesktopId(hwnd)
            return str(guid)
        except Exception:
            return ""

    def _get_name_from_registry(self, guid_str: str) -> str:
        """
        Retrieves the user-friendly name of a desktop from the Registry.
        Returns None if no custom name is set.
        """
        try:
            import winreg

            path = f"Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops\\Desktops\\{guid_str}"
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, path) as key:
                name, _ = winreg.QueryValueEx(key, "Name")
                return name
        except Exception:
            return None

    def _resolve_to_guid(self, name: str) -> str:
        """
        Resolves a desktop Name to a GUID string.
        Also supports passing the GUID string directly if needed, but prioritizes Name.
        """
        # 1. Get current state (Names and GUIDs)
        desktops_map = {}  # Name -> GUID

        try:
            desktops_array = self._internal_manager.GetDesktops()
            count = desktops_array.GetCount()

            for i in range(count):
                unk = desktops_array.GetAt(i, byref(IVirtualDesktop._iid_))
                desktop = unk.QueryInterface(IVirtualDesktop)
                guid = getattr(desktop, "GetID", lambda: None)()
                if not guid:
                    continue
                guid_str = str(guid)

                # Determine Name
                reg_name = self._get_name_from_registry(guid_str)
                display_name = reg_name if reg_name else f"Desktop {i + 1}"

                desktops_map[display_name.lower()] = guid_str
                # Also verify if the input IS the GUID (fallback support)
                if name.lower() == guid_str.lower():
                    return guid_str

        except Exception as e:
            logger.error(f"Error scanning desktops for resolution: {e}")
            return None

        if name.lower() in desktops_map:
            return desktops_map[name.lower()]

        return None

    def move_window_to_desktop(self, hwnd: int, desktop_name: str):
        """
        Moves a window to the specified virtual desktop (by Name).
        """
        if not self._manager:
            return
        try:
            target_guid_str = self._resolve_to_guid(desktop_name)
            if not target_guid_str:
                logger.error(f"Desktop '{desktop_name}' not found.")
                return
            guid = GUID(target_guid_str)
            self._manager.MoveWindowToDesktop(hwnd, byref(guid))
        except Exception as e:
            logger.error(f"Failed to move window to desktop: {e}")

    def create_desktop(self, name: str | None = None) -> str:
        """新建一个桌面，返回它实际的名字。

        名字改不了就宁可不动手：先建再改名，一旦改不了，桌面上会多出一个
        按名字找不到的空桌面，调用方拿到的还是它自己传进来的那个名字。
        """
        if not self._internal_manager:
            raise RuntimeError("Internal VDM not initialized")
        if name and not hasattr(self._internal_manager, "SetName"):
            raise RuntimeError(
                "这个版本的虚拟桌面接口没有改名方法，建出来的桌面没法按名字"
                "引用；不传 name 再试。"
            )

        desktop = self._internal_manager.CreateDesktopW()
        guid_str = str(desktop.GetID())
        if name:
            self.rename_desktop_by_guid(guid_str, name)

        for found in self.get_all_desktops():
            if found["id"] == guid_str:
                return found["name"]
        return name or guid_str

    def remove_desktop(self, desktop_name: str):
        """
        Removes a virtual desktop by Name.
        """
        if not self._internal_manager:
            raise RuntimeError("Internal VDM not initialized")

        target_guid_str = self._resolve_to_guid(desktop_name)
        if not target_guid_str:
            logger.error(f"Desktop '{desktop_name}' not found.")
            return

        target_guid = GUID(target_guid_str)

        try:
            target_desktop = self._internal_manager.FindDesktop(target_guid)
        except Exception:
            logger.error(f"Could not find desktop with GUID {target_guid_str}")
            return

        # Find a fallback desktop
        desktops_array = self._internal_manager.GetDesktops()
        count = desktops_array.GetCount()
        fallback_desktop = None

        for i in range(count):
            unk = desktops_array.GetAt(i, byref(IVirtualDesktop._iid_))
            candidate = unk.QueryInterface(IVirtualDesktop)
            candidate_id = candidate.GetID()
            if str(candidate_id) != str(target_guid):
                fallback_desktop = candidate
                break

        if not fallback_desktop:
            logger.error("No fallback desktop found (cannot delete the only desktop)")
            return

        self._internal_manager.RemoveDesktop(target_desktop, fallback_desktop)

    def rename_desktop(self, desktop_name: str, new_name: str):
        """
        Renames a virtual desktop (identified by current Name).
        """
        target_guid_str = self._resolve_to_guid(desktop_name)
        if not target_guid_str:
            logger.error(f"Desktop '{desktop_name}' not found.")
            return

        self.rename_desktop_by_guid(target_guid_str, new_name)

    def rename_desktop_by_guid(self, guid_str: str, new_name: str):
        """
        Internal helper to rename by GUID.
        """
        if not self._internal_manager:
            return

        target_guid = GUID(guid_str)
        try:
            target_desktop = self._internal_manager.FindDesktop(target_guid)
        except Exception:
            return

        hs_name = create_hstring(new_name)
        try:
            if hasattr(self._internal_manager, "SetName"):
                self._internal_manager.SetName(target_desktop, hs_name)
            else:
                logger.warning("Rename desktop is not supported on this Windows build.")
        except Exception as e:
            logger.error(f"Failed to rename desktop: {e}")
        finally:
            delete_hstring(hs_name)

    def switch_desktop(self, desktop_name: str):
        """
        Switches to the specified virtual desktop (by Name).
        """
        if not self._internal_manager:
            raise RuntimeError("Internal VDM not initialized")

        target_guid_str = self._resolve_to_guid(desktop_name)
        if not target_guid_str:
            logger.error(f"Desktop '{desktop_name}' not found")
            return

        target_guid = GUID(target_guid_str)
        try:
            target_desktop = self._internal_manager.FindDesktop(target_guid)
            self._internal_manager.SwitchDesktop(target_desktop)
        except Exception as e:
            logger.error(f"Failed to switch desktop: {e}")

    def get_all_desktops(self) -> list[dict]:
        """
        Returns a list of all virtual desktops.
        Returns [{'name': 'Desktop 1', 'id': '...'}, ...]
        Note: ID is kept for internal robustness but name is preferred.
        """
        if not self._internal_manager:
            # Fallback for Server/unsupported builds
            return [
                {
                    "id": "00000000-0000-0000-0000-000000000000",
                    "name": "Default Desktop",
                }
            ]

        desktops_array = self._internal_manager.GetDesktops()
        count = desktops_array.GetCount()

        result = []
        for i in range(count):
            try:
                unk = desktops_array.GetAt(i, byref(IVirtualDesktop._iid_))
                desktop = unk.QueryInterface(IVirtualDesktop)
                guid = getattr(desktop, "GetID", lambda: None)()
                if not guid:
                    continue

                guid_str = str(guid)

                # Get Name from Registry or Fallback
                reg_name = self._get_name_from_registry(guid_str)
                if reg_name:
                    name = reg_name
                else:
                    name = f"Desktop {i + 1}"

                result.append({"id": guid_str, "name": name})
            except Exception as e:
                logger.error(f"Error retrieving desktop at index {i}: {e}")
                continue

        return result

    def get_current_desktop(self) -> dict:
        """
        Returns info about the current virtual desktop.
        Returns: {'name': str, 'id': str}
        """
        if not self._internal_manager:
            # Fallback for Server/unsupported builds
            return {
                "id": "00000000-0000-0000-0000-000000000000",
                "name": "Default Desktop",
            }

        current_desktop = self._internal_manager.GetCurrentDesktop()
        guid = current_desktop.GetID()
        guid_str = str(guid)

        # 名字与位置都从 get_all_desktops 拿，避免两套编号各说各话。
        all_desktops = self.get_all_desktops()
        for d in all_desktops:
            if d["id"] == guid_str:
                return d

        return {"id": guid_str, "name": "Unknown"}


def create_desktop(name: str = None) -> str:
    return _get_manager().create_desktop(name)


def remove_desktop(desktop_name: str):
    _get_manager().remove_desktop(desktop_name)


def rename_desktop(desktop_name: str, new_name: str):
    _get_manager().rename_desktop(desktop_name, new_name)


def switch_desktop(desktop_name: str):
    _get_manager().switch_desktop(desktop_name)


def get_all_desktops() -> list[dict]:
    try:
        return _get_manager().get_all_desktops()
    except Exception:
        _forget_manager()
        raise


def get_current_desktop() -> dict:
    try:
        return _get_manager().get_current_desktop()
    except Exception:
        _forget_manager()
        raise
