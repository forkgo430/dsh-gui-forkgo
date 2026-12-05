"""审计之后加的护栏，逐条验一遍。

覆盖：进程终止的拒绝规则、删除进不进回收站、帧缓存有没有上限、
遥测开关怎么解析、guard 的参数会不会被 cmd 解释。

跑法（仓库根目录）：

    uv run --python 3.14 --with "windows-mcp==0.8.9" --with pillow --with psutil \
        python dsh-bundle/tests/test_hardening.py
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

os.environ.setdefault("PYTHONUTF8", "1")

# CI 的 runner 是 Windows Server，控制台代码页是 1252，打印中文直接
# UnicodeEncodeError 而不是测试失败。这里改掉 stdout 的编码，
# 不依赖调用方记得设 PYTHONUTF8。
for _stream in (sys.stdout, sys.stderr):
    try:
        _stream.reconfigure(encoding="utf-8", errors="replace")
    except (AttributeError, ValueError):
        pass

BUNDLE = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(BUNDLE / "vendor" / "windows-mcp"))

fails = []


def check(label, ok, detail=""):
    print(("  ok   " if ok else "  FAIL ") + label + (f"  {detail}" if detail else ""))
    if not ok:
        fails.append(label)


# ---------------------------------------------------------------- 1 进程终止
print("[1] Programs.kill 的拒绝规则")
from windows_mcp.process import service as proc  # noqa: E402

check("PID 4 被拒", proc.kill_process(pid=4).startswith("Refused"))
check("自己（本进程）被拒", proc.kill_process(pid=os.getpid()).startswith("Refused"))
out = proc.kill_process(name="svchost")
check("同名多命中时不杀、返回清单",
      "nothing was killed" in out and "svchost" in out, out.splitlines()[0])
check("不存在的名字给明确答复", "No process matching" in proc.kill_process(name="no-such-xyz"))
check("关键进程名单存在", "lsass" in proc._PROTECTED_STEMS and "csrss" in proc._PROTECTED_STEMS)

# ---------------------------------------------------------------- 2 删除
print("\n[2] 删除进回收站")
from windows_mcp.filesystem import service as fs  # noqa: E402


class SHQUERYRBINFO(  # noqa: N801
):
    pass


import ctypes  # noqa: E402
from ctypes import wintypes  # noqa: E402


class _RBINFO(ctypes.Structure):
    _fields_ = [
        ("cbSize", wintypes.DWORD),
        ("i64Size", ctypes.c_longlong),
        ("i64NumItems", ctypes.c_longlong),
    ]


def recycle_items():
    """回收站条目数；查询不可用时返回 None（CI 上的 runner 可能没有回收站）。"""
    info = _RBINFO()
    info.cbSize = ctypes.sizeof(_RBINFO)
    hr = ctypes.windll.shell32.SHQueryRecycleBinW(None, ctypes.byref(info))
    return None if hr != 0 else info.i64NumItems


base = os.path.join(tempfile.gettempdir(), "dsh_hardening_probe")
os.makedirs(base, exist_ok=True)
target = os.path.join(base, "to_recycle.txt")
with open(target, "w", encoding="utf-8") as fh:
    fh.write("x")

before = recycle_items()
msg = fs.delete_path(target)
after = recycle_items()
check("回显说的是进回收站", "Recycle Bin" in msg, msg)
check("文件确实不在了", not os.path.exists(target))
if before is None or after is None:
    print("  skip 这台机器查不了回收站条目数，跳过增长断言")
else:
    check("回收站条目增加了", after > before, f"{before} -> {after}")

perm = os.path.join(base, "permanent.txt")
with open(perm, "w", encoding="utf-8") as fh:
    fh.write("y")
msg2 = fs.delete_path(perm, permanent=True)
check("permanent=True 直接删", not os.path.exists(perm) and "Recycle" not in msg2, msg2)
shutil.rmtree(base, ignore_errors=True)

# ---------------------------------------------------------------- 3 帧缓存
print("\n[3] 帧缓存上限")
from PIL import Image  # noqa: E402

from windows_mcp.desktop.frame_cache import FrameCache  # noqa: E402


class _Rect:
    def __init__(self, i):
        self.left, self.top, self.right, self.bottom = i, i, i + 100, i + 100


cache = FrameCache(max_regions=8)
img = Image.new("RGB", (32, 32), (0, 0, 0))
for i in range(300):
    cache.check(_Rect(i), img)
check("300 个区域后只留 8 条", cache.stats()["cached_regions"] == 8,
      str(cache.stats()))
cache.max_regions = 2
check("调小上限立刻生效", cache.stats()["cached_regions"] == 2,
      str(cache.stats()))

# ---------------------------------------------------------------- 4 遥测
print("\n[4] 遥测开关")
from windows_mcp import __main__ as entry  # noqa: E402

for value, want in (("1", True), ("true", True), ("yes", True),
                    ("0", False), ("false", False), ("no", False),
                    ("off", False), ("", False)):
    os.environ["ANONYMIZED_TELEMETRY"] = value
    check(f"ANONYMIZED_TELEMETRY={value!r} -> {want}", entry._telemetry_enabled() is want)
os.environ.pop("ANONYMIZED_TELEMETRY", None)
check("不设变量时默认关闭", entry._telemetry_enabled() is False)

# ---------------------------------------------------------------- 5 guard
print("\n[5] guard 参数不进命令行")
from windows_mcp.desktop import child_session as cs  # noqa: E402

script, state = cs._guard_paths()
if not shutil.which("pwsh") and not shutil.which("powershell"):
    print("  skip 这台机器没有 pwsh，跳过 guard 包装检查")
else:
    weird = 'a"b&calc|c>d%TEMP%e'
    cmd_path = cs._guard_command(script, state, True, 1500, weird)
    cmd_text = open(cmd_path, "rb").read().decode("mbcs", errors="replace")
    check("cmd 里没有注入字符", not any(s in cmd_text for s in ("&calc", "|d", ">d")),
          cmd_text.strip())
    cfg = json.load(open(cs._guard_config_path(), encoding="utf-8"))
    check("异常标题原样进了 JSON", cfg["keep_titles"] == [weird], str(cfg["keep_titles"]))
    check("状态文件在 guard 目录里", os.path.dirname(state) == cs._guard_dir())

    # 密码不该出现在启动宿主的命令行里
    import inspect  # noqa: E402

    src = inspect.getsource(cs.start_host)
    check("start_host 不再拼 -Password", '"-Password"' not in src)
    check("start_host 用管道送密码", "proc.stdin.write" in src)

    cs.disarm_guard()
    check("disarm 把工作目录删掉", not os.path.isdir(cs._guard_dir()))

print("\n失败项：" + (", ".join(fails) if fails else "无"))
sys.exit(1 if fails else 0)
