import time
from typing import Literal


__all__ = ["list_processes", "kill_process"]

#: Window over which CPU usage is measured. psutil's ``cpu_percent()`` reports
#: usage since the previous call on the same process, and a meaningless 0.0 on
#: the first one, so a single pass shows every process idle.
CPU_SAMPLE_SECONDS = 0.25


def _filter_by_name(procs: list[dict], name: str) -> list[dict]:
    """Keep the processes whose name contains *name*, or fuzzy matches when none does.

    A fuzzy score alone lets unrelated names through ("svchost.exe" scores
    above 60 against "chrome.exe" on the shared ".exe"), and the extra rows
    push the real matches past *limit*. Fuzzy matching stays as the fallback
    for a misspelled name.
    """
    query = name.strip().lower()
    stem = query.removesuffix(".exe")
    exact = [p for p in procs if stem and stem in p["name"].lower()]
    if exact:
        return exact
    from thefuzz import fuzz

    return [p for p in procs if fuzz.partial_ratio(query, p["name"].lower()) > 60]


def list_processes(
    name: str | None = None,
    sort_by: Literal["memory", "cpu", "name"] = "memory",
    limit: int = 20,
) -> str:
    # A slice with limit 0 is empty and a negative one drops processes from the
    # end, so these said "No processes found." or left out the last few.
    if limit < 1:
        raise ValueError(f"limit must be at least 1, got {limit}")

    import psutil
    from tabulate import tabulate

    candidates = []
    for p in psutil.process_iter(["pid", "name", "memory_info"]):
        # PID 0 is the System Idle Process: its "CPU" is idle time summed over
        # every core, so it would top any CPU ranking. It is not a real process.
        if p.info["pid"] == 0:
            continue
        try:
            p.cpu_percent(None)
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            pass
        candidates.append(p)
    time.sleep(CPU_SAMPLE_SECONDS)

    procs = []
    for p in candidates:
        try:
            info = p.info
            mem_mb = info["memory_info"].rss / (1024 * 1024) if info["memory_info"] else 0
            try:
                cpu = p.cpu_percent(None)
            except psutil.AccessDenied:
                cpu = 0
            procs.append(
                {
                    "pid": info["pid"],
                    "name": info["name"] or "Unknown",
                    "cpu": cpu or 0,
                    "mem_mb": round(mem_mb, 1),
                }
            )
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            continue
    if name:
        procs = _filter_by_name(procs, name)
    sort_key = {
        "memory": lambda x: x["mem_mb"],
        "cpu": lambda x: x["cpu"],
        "name": lambda x: x["name"].lower(),
    }
    procs.sort(key=sort_key.get(sort_by, sort_key["memory"]), reverse=(sort_by != "name"))
    procs = procs[:limit]
    if not procs:
        return f"No processes found{f' matching {name}' if name else ''}."
    table = tabulate(
        [[p["pid"], p["name"], f"{p['cpu']:.1f}%", f"{p['mem_mb']:.1f} MB"] for p in procs],
        headers=["PID", "Name", "CPU%", "Memory"],
        tablefmt="simple",
    )
    return f"Processes ({len(procs)} shown):\n{table}"


#: 结束之后整台机器或整个桌面会失去响应的进程（按去掉 .exe 的名字比对）。
#:
#: 名单只收"杀了必须重启"的那几个。explorer.exe 故意不在里面——重启资源管理器
#: 是常见且能自愈的操作；dwm.exe 也不在，它崩了会被系统重新拉起。
_PROTECTED_STEMS = {
    "smss", "csrss", "wininit", "winlogon", "services",
    "lsass", "lsaiso", "svchost", "fontdrvhost", "memory compression",
}


def _protect_reason(proc, psutil) -> str | None:
    """返回拒绝理由；None 表示可以动。"""
    pid = proc.pid
    if pid in (0, 4):
        return "This is a system pseudo-process (PID 0/4) and cannot be killed."
    try:
        name = (proc.name() or "").lower().removesuffix(".exe")
    except (psutil.NoSuchProcess, psutil.AccessDenied):
        return None
    if name in _PROTECTED_STEMS:
        return (
            "It is a critical Windows process; killing it takes the whole machine "
            "or desktop down with it."
        )
    # 自己和自己上面的每一层：MCP 服务、uvx、dsh 宿主。杀了不会有报错，
    # 只会让这次对话的连接静默断掉，现场很难还原。
    try:
        me = psutil.Process()
        chain = {me.pid} | {parent.pid for parent in me.parents()}
    except (psutil.NoSuchProcess, psutil.AccessDenied, OSError):
        chain = set()
    if pid in chain:
        return (
            "It is this service or one of its parents (the MCP server, uvx, or the "
            "dsh host). Killing it cuts this session off instead of reporting an error."
        )
    return None


def kill_process(
    name: str | None = None, pid: int | None = None, force: bool = False
) -> str:
    import psutil

    if pid is None and name is None:
        return "Error: Provide either pid or name parameter for kill mode."

    killed = []

    if pid is not None:
        try:
            p = psutil.Process(pid)
            why = _protect_reason(p, psutil)
            if why:
                return f'Refused to kill PID {pid} ({p.name()}): {why}'
            pname = p.name()
            if force:
                p.kill()
            else:
                p.terminate()
            killed.append(f"{pname} (PID {pid})")
        except psutil.NoSuchProcess:
            return f"No process with PID {pid} found."
        except psutil.AccessDenied:
            return f"Access denied to kill PID {pid}. Try running as administrator."
    else:
        # psutil reports image names with their extension ("notepad.exe"). Also accept
        # the name without it ("notepad"), as Get-Process and Stop-Process take it.
        wanted = name.strip().lower()
        targets = {wanted} if wanted.endswith(".exe") else {wanted, f"{wanted}.exe"}
        matches = []
        for p in psutil.process_iter(["pid", "name"]):
            try:
                if p.info["name"] and p.info["name"].lower() in targets:
                    matches.append((p.pid, p.info["name"]))
            except (psutil.NoSuchProcess, psutil.AccessDenied):
                continue

        if not matches:
            return f'No process matching "{name}" found.'

        # 按名字杀会一次带走所有同名进程：多开的编辑器、所有 python.exe、
        # 所有 chrome.exe。默认不替调用方做这个决定，把名单交回去让它指定 pid。
        if len(matches) > 1:
            listing = "\n".join(f"  PID {p}  {n}" for p, n in sorted(matches))
            return (
                f'"{name}" matches {len(matches)} processes; nothing was killed.\n'
                f"{listing}\n"
                "Call again with pid=<one of the above> to pick a single target."
            )

        target_pid, target_name = matches[0]
        try:
            p = psutil.Process(target_pid)
            why = _protect_reason(p, psutil)
            if why:
                return f"Refused to kill {target_name} (PID {target_pid}): {why}"
            if force:
                p.kill()
            else:
                p.terminate()
            killed.append(f"{target_name} (PID {target_pid})")
        except psutil.NoSuchProcess:
            return f'{name} (PID {target_pid}) exited before it could be killed.'
        except psutil.AccessDenied:
            return f"Access denied to kill {target_name} (PID {target_pid})."

    if not killed:
        return f'No process matching "{name}" found or access denied.'
    return f"{'Force killed' if force else 'Terminated'}: {', '.join(killed)}"
