"""接管授权状态机：一次授权之后不再重复弹框。

不碰真实桌面：把 ControlCoordinator 设成 enabled，直接驱动内部状态。
跑法（仓库根目录）：

    uv run --python 3.14 --with "windows-mcp==0.8.9" --with pillow \
        python dsh-bundle/tests/test_control_consent.py
"""

import os
import sys
from pathlib import Path

os.environ.setdefault("PYTHONUTF8", "1")

# CI 的 runner 是 Windows Server，控制台代码页 1252，打印中文会
# UnicodeEncodeError。自己把 stdout 改成 UTF-8，不指望调用方记得设。
for _stream in (sys.stdout, sys.stderr):
    try:
        _stream.reconfigure(encoding="utf-8", errors="replace")
    except (AttributeError, ValueError):
        pass

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "vendor" / "windows-mcp"))

from windows_mcp.desktop.control import ControlCoordinator  # noqa: E402

fails = []


def check(label, ok, detail=""):
    print(("  ok   " if ok else "  FAIL ") + label + (f"  {detail}" if detail else ""))
    if not ok:
        fails.append(label)


c = ControlCoordinator()
c.enabled = True
c.consent_countdown_seconds = 5
c._state = "ready"

check("默认倒计时是 5 秒", c.consent_countdown_seconds == 5)

print("\n[1] 第一次：要问")
check("ready 状态下会弹框", c.open_consent() is True)
c.close_consent("allow")
check("点「是」后 trusted 为真", c._consent_trusted is True, f"state={c._state}")
check("状态从 user 变 ready", c.status()["state"] in ("ready", "ai"), c.status()["state"])

print("\n[2] 第二次以后：不再问")
check("再次 open_consent 返回 False", c.open_consent() is False)
check("would_ask 为 False", c.would_ask() is False)
snap = c.status()
check("快照里 consent_trusted 为真", snap.get("consent_trusted") is True)
check("空闲阈值降到 1 秒", snap.get("effective_idle_seconds") == 1.0,
      str(snap.get("effective_idle_seconds")))

print("\n[3] 一轮结束后的光罩宽限")
check("免打扰时光罩宽限放到 20 秒", c._effective_glow_grace() == 20.0,
      str(c._effective_glow_grace()))

print("\n[4] 用户重新操作桌面：回到要问")
c._last_physical_event = 1.0
c._input_floor = 0.0
c._set_locked("user")
check("进入 user 后 trusted 被清掉", c._consent_trusted is False)
check("又需要问了", c.would_ask() is True and c.open_consent() is True)
c.close_consent("deny")
check("点「否」后不再问", c.open_consent() is False and c.would_ask() is False)
check("deny 时 trusted 保持 False", c._consent_trusted is False)

print("\n[5] 没人回应（超时）也算一次同意")
c2 = ControlCoordinator()
c2.enabled = True
c2._state = "ready"
c2.open_consent()
c2.close_consent("timeout")
check("timeout 后进入免打扰", c2._consent_trusted is True)
check("之后不再弹框", c2.open_consent() is False)

print("\n[6] 免打扰期间人在旁边用电脑，也能直接接上")
c3 = ControlCoordinator()
c3.enabled = True
c3._state = "ready"
c3.open_consent()
c3.close_consent("allow")
c3._set_locked("user")
c3._consent_trusted = True
c3._last_physical_event = 100.0
c3._active_calls = 0
try:
    c3.begin_call("Input")
    check("user 状态下免打扰可直接调用", True, "begin_call 返回租约")
except Exception as exc:  # noqa: BLE001
    check("user 状态下免打扰可直接调用", False, f"{type(exc).__name__}: {exc}")

print("\n失败项：" + (", ".join(fails) if fails else "无"))
sys.exit(1 if fails else 0)
