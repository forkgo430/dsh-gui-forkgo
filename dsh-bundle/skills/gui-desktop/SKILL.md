---
name: gui-desktop
description: 通过 GUI（dsh-gui-forkgo）MCP 操作整台 Windows 机器：看屏幕、点击输入、快捷键拖拽、剪贴板、窗口与进程、文件、注册表、命令、虚拟桌面、控制权。当用户要求"帮我在电脑上点/输入/打开某个程序/看屏幕上有什么/操作只有界面才能完成的流程"时使用。强制走「先观察后动手 → 精确定位 → 小步验证 → 控制权交还」四步，避免盲点、点错位置、把用户的鼠标抢走不放。仅限 Windows；纯命令行能解决的任务不要用本技能。
license: MIT
compatibility: Windows 10/11；由 GUI 插件（dsh-gui-forkgo）挂载内置 Rust MCP 内核
metadata:
  author: 赢容
  version: "2.2.2"
---

# 在 Windows 上操作界面的正确链路

> 作者：赢容

工具不缺（10 个，`mcp__gui__*`），缺的是按什么顺序用。
本技能只管顺序和判断，不重复工具清单 ， 清单会过期，以 `tools/list` 为准。

## 十个工具，先认清楚

| 工具 | 一句话 | 找它的哪个参数 |
|---|---|---|
| `Screen` | 看屏幕 | `mode`：`full` 控件树 + 图 / `fast` 只出图 / `displays` 显示器与 DPI；另有 `force_image` |
| `Window` | 按应用→窗口→元素操作，不动鼠标键盘 | `mode`：apps / find / windows / observe / act / input / shot / authz / icon / show / activate |
| `Script` | 一次调用连做多步 | `code`（白名单函数）、`budget`、`timeout_ms` |
| `Input` | 动手 | `action`：click / type / scroll / move / shortcut / wait / wait_for / multi_select / multi_edit / clipboard_get / clipboard_set / sequence |
| `Programs` | 开程序、管窗口、查杀进程 | `mode`：launch / launch_executable / resize / switch / list / kill |
| `System` | 命令、文件、注册表 | `mode`：文件 8 种（`delete` 另有 `permanent`）+ 注册表 `reg_*` 4 种 + `shell` |
| `Scrape` | 抓网页 | `url` / `query` / `use_dom` / `use_sampling` |
| `ControlStatus` | 谁在控制 | `release=true` 交还 |
| `VirtualDesktop` | 任务栏那几组窗口 | `action` 八种 |
| `IsolatedSession` | 独立子会话（不抢键鼠） | `action`：status/setup/start/stop/inject/guard/forget |

`Window` 是另一条路，和 `Screen`+`Input` 并列，不是替代。它读写的是目标窗口自己的
UI Automation 子树，元素 ID 是最近一次 `observe` 给出的短编号（形如 `e12`），动手靠
pattern 让应用自己执行，全程不移动指针、不抢焦点 —— 用户正在打字的时候也能用。
`Screen` 的控件树是**整屏**视角、按坐标点；`Window` 是**单窗口**视角、按元素 ID 操作。
要跨窗口、要按坐标、要键盘组合键，仍然回 `Screen` + `Input`。

`Script` 把 `Window` 这条路的多步收进一次调用：写一小段代码，里面能用的就是
`apps` `find` `windows` `observe` `act` `type_text` `key` `show` `activate` `icon`
`shot` `click` `write` `keys` `move` `scroll_at` `sleep` `log` `print` 这些名字，没有 `import`、
没有 `open`、没有 `class` / `try` / `with`。支持 `if` / `elif` / `else`、`for`、`while`、
`break` / `continue`、`def` / `return` 等基础控制流，以及比较、逻辑、算术运算和常用的
字符串/列表/字典操作。
四步以上、或者中间要看一眼再决定的，用 `Script` 一次走完，比十次往返省事。
步数超 `budget`、时长超 `timeout_ms` 就停在当时那一步，回复里列出跑过哪几步。

动手之前先想一句「这次会打扰到什么程度」。工具会给每条回复标档位：
0 读树与 pattern 派发（界面不动）、1 `mode="show"` 只让窗口露头、2 `mode="activate"`
切到前台、3 `Input` 与 `Script` 里的真实键鼠。用户正在打字时别跳到第 2 档以上。

用 `Window` 的顺序固定是 `apps` → `windows` → `observe` → `act`：先列出应用（拿 `id`），
再选窗口（拿 `window=` 的 hwnd），再读元素（拿元素 ID 和它支持的 pattern），最后动手。
元素 ID 只在最近一次 `observe` 里有效，界面一变就重新观察；拿旧 ID 去猜新控件会被拒绝。

`Window` 的边界，都是真机试出来的：

- 后台输入（`mode="input"`）必须投到元素的原生句柄，投到窗口顶层没有反应；WPF / WinUI /
  UWP 的控件根本不收窗口消息，这时只能回 `Input` 的系统输入（会动真实指针、要求前台）。
- `act`、`input`、`observe`、`shot` 动手前会先查授权表，默认拒绝：没有明确允许的应用会被拦下，
  回复里会给出应用的 `app` 路径。按回复指引调用 `gui_app_access`（`app` 传该路径，`title` 传应用名），
  用户在对话的问答卡里选完后，答案写进授权表，直接重试原来的动作，不用再问第二次。
- Electron 与浏览器是壳，UIA 只看得到外壳（菜单栏、标签栏、窗口按钮），页面内容要走
  `Screen` 的 `use_dom` 或 `Scrape`。
- `act` 返回 `dispatched=True` 只代表消息送出去了，不保证界面响应；要紧的结果一定回
  `observe` 或 `Screen` 复核一次。

参数认 mode，不认工具。 `mode` 决定参数的含义：
`System(mode="read", path="C:\\a.txt")` 读文件，`System(mode="reg_get", path="HKCU:\\X")`
读注册表。传错 mode 会报错并列出该 mode 可用的参数，不会静默写错地方。

## 什么时候用 / 不用

用：需要看屏幕、点按钮、填表单、开程序、读弹窗，或者只有图形界面能走完的流程
（安装向导、登录弹窗、只提供界面的旧客户端、必须拖拽才能完成的排序或布局）。

不用：
- 改文件、跑脚本、抓日志 → 优先用命令行和文件工具，比模拟界面操作更稳、更快
- 纯知识问答、代码任务
- 已经在对话里的内容（不需要去屏幕上找）

先问自己：这件事有直接的命令行或文件工具做法吗？有就别开 GUI。

## 四步主链路

### 1. 先观察后动手

动手之前一定先看。四种看法，按需选：

| 用法 | 什么时候用 | 代价 |
|---|---|---|
| `Screen(mode="full")` | 优先。标准控件都能报出角色、名称、坐标 | 纯文本，便宜 |
| `Screen(mode="full", use_vision=True)` | 要在画面上判断位置、看排版、认图标 | 附图，贵 |
| `Screen(mode="fast")` | 只要一眼画面，不要控件树 | 总是附图 |
| `Screen(mode="displays")` | 查显示器布局、DPI、缩放，不截图 | 极便宜 |

默认走 `full` 不附图。Electron / 浏览器 / 原生 Win32 的按钮都在控件树里，
直接给你可点的坐标，不用从图上量。只有 canvas、WebGL、游戏、图片里的文字
才必须看图。

`Screen` 支持 `region=[left,top,right,bottom]`，一定要用：全屏快照会把任务栏、
壁纸、无关窗口全塞进来，既贵又乱。锁到你要操作的那一块。

帧没变就别再量坐标。 返回里带 `unchanged`、`image_attached` 字段：

- `unchanged=true` → 这个截图范围和上次拍的像素完全一致，返回里会出现一段
  `Frame Unchanged Note`，并且不重复附图（`image_attached=false`）。
- 这时候先问自己一件事：我手上到底有没有这块区域的上一帧图？
  - 有 → 那张图和它上面的坐标仍然有效，直接用，不必重新量，也不必再要图。
  - 没有（比如你这次才第一次拍这块）→ 带 `force_image=true` 再调一次。去重状态是
    进程级全局的，不区分调用方，所以 `true` 也可能是别的智能体拍的。
- `force_image=true` 只影响本次是否附图，不会关掉去重簿记。

> 注意：全屏连拍通常永远是 `unchanged=false`（桌面总有像素在变，实测 0.098% 持续变化），
> 静止区域才会触发去重。所以 `region` 锁得越准，越容易拿到这个信号。

返回里还有一行 `Coordinate Contract`，说清这张图和屏幕的换算关系。只认这行：
`image pixel = screen pixel`（1:1）时直接用；缩放时按它给的倍率乘你从图上量出来的坐标；
控件树里的坐标永远是屏幕物理像素，不乘。没有附图时它也会直说没有可换算的图像坐标。

### 2. 精确定位

拿到坐标后有两种点法：

- 按坐标点：`Input(action="click", loc=[x,y])` ， 坐标是屏幕像素，和 `Screen` 报的一致，直接用。
- 按控件点：`Input(action="click", label=<控件编号>)` ， 比坐标稳，控件移动了也不会点空。

坐标不要猜。看着像 (300,400) 就点 (300,400) 是本技能最常见的失败原因。
每次点之前问自己：这个坐标是刚才哪一次观察报出来的？

从图上量的坐标要先换算，不能直接当屏幕坐标用。`Screen` 的返回里固定带三行：
`Screenshot Size`、`Screenshot Origin`、以及需要缩放时的 `Coordinate Mapping`。
换算式是 `屏幕 = Origin + 图上像素 / 缩放`。只选了一个显示器、或者给了 `region`
的时候 Origin 不是 (0,0)，直接拿图上像素当屏幕坐标就会整体偏一截，偏的量和
Origin 一样大，表现出来是"点偏了"而不是报错。UI 树给的坐标本来就是屏幕坐标，
不用换算，优先用它。

一次调多步用 `sequence`： `Input(action="sequence", steps=[{...}, {...}])`，
最多 24 步，步间默认 120ms（`interval` 可配）。适合「点 A → 填 B → 点确定」这种
紧凑连动，省往返。

某一步失败就停下，会告诉你第几步失败、已完成哪些，不会默默继续。
`wait` / `wait_for` 这类等步不要用 `sequence`，等的时间不确定，会把后面的步挤在一起。

`Input(action="move")` 只移动不点击，用来触发悬停菜单；`scroll` 在指定点滚动，
`wheel_times` 控制量。移动和点击前的定位带平滑轨迹，拖拽按缓动路径移动，不需要额外传参数。
`multi_edit` 一次填多个输入框，`multi_select` 处理多选
（`press_ctrl` 控制是否按住 Ctrl）。

### 3. 小步验证

一次动作，一次确认。 不要连续点五次然后才看结果。

工具说 clicked 只代表事件发出去了，不代表界面认了。 有对话框、遮罩、iframe
盖在上面时，点击照样"成功"，只是落在别人身上。所以：

- 点完 → `Screen(mode="full", region=同一块)` 看有没有出现预期变化
- 点完 → 或者再取一次 UI 树，看刚才那个控件的文字/状态有没有变；没变就是没点进去
- 输入完 → 读回来看值对不对（`type` 的 `clear` / `caret_position` 会影响结果）
- 打开程序 → `Input(action="wait_for", condition="text_exists", text=...)` 比固定等待可靠
- 等收尾 → `Input(action="wait_for")`：窗口关闭用 `condition="window_closed", window_name=...`；文字/控件消失用 `condition="element_gone", text=...`；进程结束用 `condition="process_exited", process=进程名或PID`

工具返回 `clicked` 并不检查落点有没有被模态框盖住；如果怀疑有对话框挡路，
先 `Screen` / `Window(mode="windows")` 看一眼，把挡路的对话框处理掉再点。

连续操作多用 `Screen(mode="fast", region=...)` 缩小范围，比每次整屏 `full` 省一轮
往返和一大截 token；需要坐标和控件时再用 `full`。

连续动作要合并时用 `multi_edit` / 多步脚本，但每步之间要留时间，
给界面反应的机会。太快会点到还没画出来的东西上。

### 4. 控制权交还

这个工具会抢占真实鼠标键盘。人在键盘前动一下就会打架。

- 开场先 `ControlStatus` 看当前状态（`mode` / `consent_trusted` / `policy` / `capture`）
- 干完活主动 `ControlStatus(release=true)` 交还，不要让用户等你
- 接管只问一次：第一次真实键鼠输入前会弹系统确认框（默认按钮是「否」，25 秒无人选择自动取消）；用户允许后本进程内 `consent_trusted` 为真，并在本机记住 60 分钟，期间重启不再弹框；用户拒绝或超时时输入不会发送，按回复说明告知即可
- 高频连续点击的场景不要每步之间停下来等用户确认，用户已经授权过就连续做完
- 需要长时间操作时，先说一句"接下来会接管鼠标键盘"

默认策略是 `relaxed`：`Input` 会先拿桌面所有权（`wait` / `wait_for` / `held` 除外）；
`Programs` 的 `resize` / `switch` 也会切到前台；`Screen` / `Scrape` / `IsolatedSession` 不接管键鼠。

## 虚拟桌面（`VirtualDesktop`）

`action` 八个：`list` / `current` / `windows` / `create` / `switch` / `rename` /
`remove` / `move_window`。
`target` 接受 `desktop_id`、精确名称、从 1 开始的序号、或 `current`。

Windows 10 上有三条硬限制（Windows 11 支持命名；可先 `list` 看 `naming` 字段）：

| 限制 | 表现 | 该怎么办 |
|---|---|---|
| 不支持命名 | `rename` / `create(name=)` 会被拒绝；`create` 不传 name 才能建，名称按位置生成 `Desktop N` | 用 `desktop_id` 或序号指定 |
| 新建不自动切换 | `create` 返回 `switched:false` | 要过去就再调 `switch` |
| `move_window` 只搬本程序窗口 | 别的进程的窗口会被拒绝并说明原因 | 不动它，直接在那个桌面上操作 |

Windows 11 上起名可用，`list` 的 `naming` 会是 `true`。

这不是输入隔离。 切走以后鼠标键盘还是共享的，被切走的桌面里进程照跑、照出声。
要真正隔离得用 `IsolatedSession`，那是另一个量级的东西。

## 隔离会话（`IsolatedSession`）

要长时间操作、又不想抢用户键鼠时用它。`action` 七个：

| action | 干什么 | 代价 |
|---|---|---|
| `status` | 查能不能建、凭据存了没、宿主在不在跑、预览窗在不在屏幕上 | 无 |
| `setup` | 弹一次 Windows 凭据框，密码用 DPAPI 加密存本机 | 要输一次密码 |
| `start` | 起一个常驻宿主进程建子会话，默认 1280×720 | 约 16 秒 |
| `stop` | 让宿主断开，`WTSLogoffSession` 注销会话 | 约 2 秒 |
| `inject` | 往子会话的 explorer 里注入 DLL（`dll_path` 传路径），完成后返回是否加载成功 | 需有活动子会话 |
| `guard` | 会话内守护：默认只关会卡住自动化的几类框（UAC、Windows 安全、「未响应」）。`enable` 挂/撤，`close_dialogs` 关不关，`keep_titles` 白名单，`all_dialogs` 恢复"见 #32770 就关" | 改 HKCU 的 Run 键，不碰当前桌面 |
| `forget` | 删掉存下的凭据 |，|

`start` 会在主屏右下角摆一个预览窗，里面是子会话的实时画面。用户能看见
AI 在里面做什么，但 AI 的动作发生在另一个会话里，碰不到用户的键鼠。

三个参数控制它：`visible`（默认 true，传 false 回到完全不可见）、
`left` / `top`（指定位置，例如挪到副屏）。

`Screen` 永远看不到子会话。 它截的是用户自己的桌面（MCP 进程在 Session 1
里跑），子会话画面只存在于那个 RDP 控件内部。想知道子会话里发生了什么，
唯一的途径是看预览窗，所以别把 `visible` 关掉，除非用户明确要求。

`status` 里的宿主与守护字段（`host_pid`、`guard.running`）告诉你宿主和守护在不在跑。

`guard` 是唯一能碰到子会话内部的通道。 父会话看不见也碰不到子会话的窗口
（Windows 按 session 隔离窗口站，实测父会话枚举到的子会话顶层窗口数是 0），
所以 UAC、报错框、安装确认框这类弹窗只能靠守护进程在子会话里面关掉。

`start` 默认已经挂上它，`stop` 自动撤下。要确认它活没活，看 `status` 里的
`guard.running`（心跳）、`guard.closed_total`（关了几个）和 `guard.closed_titles`
（最近关掉的框标题）。想让它别关窗只挂载，传 `start(close_dialogs=false)`；
想保留某些标题不关，用 `keep_titles` 传分号分隔的白名单。

默认只关明确会卡住流程的几类框。写字板问「是否保存更改」这种不该替用户决定 ——
需要它连普通对话框一起关时才传 `all_dialogs=true`，并且提前跟用户说明。
被关掉的标题记在状态里，用户问"你关了什么"能答上来。

子会话的存活绑在宿主进程上。 宿主一退会话立刻掉线。插件重载不影响它 ，
宿主是独立进程。用完记得 `stop`，不然会堆孤儿会话，每个几百 MB。
用户手动关掉预览窗也等于 `stop`（会断连并写停止标记）。

## 三条红线

### 一、`Screen` 之后再点，不要反过来

坐标只有一个来源：刚才那次观察。改窗口大小、切标签、弹新窗口都会让旧坐标失效。
如果两次动作之间过了一秒以上，或者有任何界面变化，重新 `Screen`。

### 二、破坏性操作先想清楚在改什么

`System` 的 `shell` / `write` / `delete` / `reg_set` / `reg_delete`、`Programs` 的
`kill`、`Input` 的 `clipboard_set` 都能改东西。

- 删文件、改注册表、杀进程、关闭文档之前先说一句，别默默干
- `delete` 默认把东西放进回收站，用户能还原；确实要抹掉才写 `permanent=true`。
  回收站不可用的盘（U 盘、网络盘）会直接报错，这不是失败，换法子前先跟用户说
- `kill` 只能杀一个：给 `pid`，或者给一个只匹配到一个进程的名字。给 `name` 而匹配到
  多个时会返回清单让你挑，不会替你选。系统核心进程、当前会话自己和它的父进程链
  一律拒绝 —— 遇到拒绝就去查这个进程是什么，不要换成 `shell` 里的 `Stop-Process` 绕过去
- `System(mode="shell")` 是整台机器的 shell，不是沙箱 ， 它不受 DSH 的文件沙箱限制
- 写文件优先用 `write` / `edit` 工具，不必绕道 `shell`
- `clipboard_set` 覆盖的是用户真的剪贴板，别拿它当工具之间的传参通道；`type` / `multi_edit` 粘贴文字时只在剪贴板本来是纯文本或空才临时借用并在约 0.4 秒后还原，遇到图片、HTML、文件等非文本内容不会覆盖

### 三、窗口标题别当唯一标识

按 `title` 找窗口时，标题可能重复（两个记事本、多个浏览器标签）。
`VirtualDesktop` 的 `move_window` 遇到多个匹配会直接报错并列出候选，不会瞎选。
`Screen(mode="full")` 的窗口列表带 `handle`，用 handle 更稳。

## 常见任务的正确起手

| 任务 | 起手 |
|---|---|
| "帮我看看屏幕上有什么" | `Screen(mode="full", region=关心的区域)` 不附图 |
| "点一下那个按钮" | `Screen(mode="full", region=那块)` → 从控件树拿坐标 → `Input(action="click", loc=...)` |
| "在那个输入框里填内容" | `Screen` 确认输入框坐标 → `click` 聚焦 → `type` |
| "打开某某程序" | 先 `pwsh` 试 `Start-Process`；GUI 流程才用 `Programs(mode="launch")` |
| "等某个东西出现/消失、窗口关闭或进程结束" | `Input(action="wait_for")`：`text_exists` / `window_closed` / `element_gone` / `process_exited`，别用固定等待 |
| "连点一串按钮/填一串表单" | `Input(action="sequence", steps=[...])`，一次调用跑完，比一步步省往返 |
| "帮我整理窗口" | `VirtualDesktop` 建桌面 → `move_window`（只对本进程窗口有效） |
| "这台机器几个屏、缩放多少" | `Screen(mode="displays")` |
| "别抢我鼠标" | `IsolatedSession(action="start")` |
| "确认某软件装没装" | 查卸载表（`HKLM\...\Uninstall`）和安装目录，开始菜单只是线索，缺了不等于没装 |
| "帮我下载 X" | 浏览器默认落到 `%USERPROFILE%\Downloads`，要放别处下完再 `System(mode="move")`，别指望它自己存到你想要的位置 |

## 参考

- 工具清单与参数：`tools/list`（10 个，别凭记忆写参数名）
- 内核源码：`rust/src/tools/`（`control.rs` 管控制权，`window.rs` 管窗口与授权，`input.rs` 管键鼠）
- 技能随包分发，修改后重新跑 `node selftest.js` 验证 frontmatter 与结构
