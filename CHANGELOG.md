# Changelog

本项目的版本沿革。包名轨迹：`@local/windows-mcp` → `@local/gui` → `dsh-gui-forkgo`。

## 1.3.7

2026-12-08。按商店审核（PR #266，reviewer zhu1090093659）的三条阻塞项改的，只动了
配置与文案，没有功能改动。

### 一、不再覆盖宿主的 `tool-skill` 行

上一版把 `skill-filesystem` 改成独立行 ID，但 `tool-skill` 留成了「无 config 的覆盖行」，
理由是「覆盖成同样的内容、装两个包也不产生差别」。审核不认这个口径：cordis 的分层
语义是后层按 id 整行覆盖，社区里已经有插件声明这一行，谁后加载谁整行赢，另一方写的
config 会静默消失。

这版直接把那行删掉。技能系统交给宿主：dsh 0.2.3 的 web/base preset 自带 `tool-skill`
（本机 `~/.dsh/profiles/desktop/cordis.patch.yml` 第 166 行就有），本包只负责用
`gui-skill-filesystem` 这个独立实例登记自己的技能目录，再由宿主的加载器消费。

不起第二个实例替代的原因不变：`tool-skill` 是单例消费方，两个实例会把同一批工具
重复登记进目录。

### 二、`failOnStartupError` 改成 false

原来是 true，理由是「缺 uvx 时宁可显示红色失败，也不要静默降级成零工具」。审核要求
改 false：插件行的启动失败会被渲染成宿主级错误，一个可选组件的依赖没装不该让用户
以为整个宿主坏了。这条按审核意见改。

代价是缺依赖时不再有红色提示，只能从「工具没出来」看出来。补偿写进三处：
locale 的中英文商店描述（写明 Windows only、依赖 uvx、首次启动拉 Python 3.12–3.14）、
README 的「运行要求与权限」、`docs/DETAIL.md` 的「运行要求」，都给了两步排查法。

### 三、商店文案补齐平台、依赖与权限

`locale/zh.json` 与 `en.json` 的描述加上 Python 版本区间（`uvx` 首次启动拉
3.12–3.14），英文侧明确 `Windows only`。`"os": ["win32"]` 和 LICENSE 进 `files`
上一版已经做了，这版只补文案。

community-plugins 仓库里的条目同步：`version` 从 1.3.1 改成 1.3.7，
`descriptionEn` 补上 only runs on Windows、needs uvx and Python 3.12-3.14、
includes registry and PowerShell operations。

### 验到哪一步

selftest 加了三条断言盯着这次的口径：不许出现 `- id: tool-skill`（覆盖宿主行）、
`failOnStartupError` 必须是 false、商店描述必须写到平台与依赖。离线自检和联网自检
都是全绿。CI 三个 job 在推 main 后跑过。

真机没验的：`tool-skill` 那行删掉后，技能在宿主里是否照旧被消费。本机 profile 自带
这一行，合并结果应该不变，但这是推理，不是实测。

## 1.3.6

2026-12-07。这一版是一次代码审计（19 条问题）的落地，加上商店审核三条阻塞项的收口
和 CI 门禁的补强。没有新功能，全部是「出问题时不至于太难看」的改动。

审计的完整清单、每条怎么改的、验到哪一步，在 `docs/代码审计-2026-12-05.md`。
这里按版本记改了什么。

### 一、`cordis.patch.yml` 不再整行覆盖宿主的 skill-filesystem

审核说的问题是真的，本机就有撞车的另一方。装在这里的
`C:\Users\金东权\.dsh\profiles\desktop\node_modules\dsh-multitool\cordis.patch.yml`
用的是同一个行 ID `skill-filesystem`，配置里带着自己的 `customSkillDirs`；
它自己的注释就写着官方语义：**后层按 id 整行覆盖，config 是整体替换而不是深合并**。
两个包都装时后加载的赢，输的那个包技能根消失，用户在 profile 里配的 `customSkillDirs`
也会被顶掉。

改法是用审核给的第一个方案：`- insert:` 起独立实例 `gui-skill-filesystem`，
`includeDefaultRoots: false`，`customSkillDirs` 只放本包的 `skills/` 目录。
原来那行还带了 `dshHomePath('skills')`，独立实例不该重复登记宿主的技能根，去掉。

`tool-skill` 那行保留成无 config 的覆盖声明，原因写在文件注释里：它是单例消费方，
开出两个实例会把同一批工具重复登记。两边都装时它注入的 skill 内容与多面手一致，
覆盖不改变行为。（1.3.7 按审核口径把这行删了，见上一节。）

审核给的第二个方案 `ctx.skills.registerProvider` 本机有真实用例可查
（`dsh-guizang-design/lib/index.js:123` 在 `apply(ctx)` 里 `ctx.effect(() => ctx.skills.registerProvider(...))`，
provider 形态是 `{ name, async list(), async get(candidate) }`，candidate 带
`resourceBase: { kind: 'directory', path }`），但咱们的 bundle 没有 JS 入口
（`main` 是空字符串，包里只有 selftest.js 和配置资产），走这条路要新增入口文件，
且 `ctx.skills` 在目标 dsh 版本上是否存在无法本地确认。

**必须说清楚的**：这条改动在真实 dsh 宿主上的效果本地验证不了。WorkBuddy 的
`app.asar`（164.9MB）里搜 `customSkillDirs` 和 `includeDefaultRoots` 都是 0 命中，
`registerProvider` 的 11 次命中属于另一套 ConversationHook 注册表；这台机器上没有
dsh 核心可执行物，也没找到它的 asar。所以「独立行 ID 实例登记的技能根会不会被
tool-skill 消费」是按审核口径做的假设，装到真机需要复验一次
（开插件、看 `mcp__gui__*` 八个工具在不在、看 gui-desktop 技能能不能被扫到）。

### 二、打包项：一条已修，两条在 1.3.5 里已经不成立

审核说「根 LICENSE 没进 files」和「vendor 夹带两个 `.bak-20261121` 备份」都是
针对 1.3.1 包说的，现在的情况核过：

- `dsh-bundle/LICENSE` 存在，且已在 `files` 里。`npm pack --dry-run` 显示 LICENSE 1.1kB
  入包，共 107 个文件、383.1kB。
- `git ls-files` 和磁盘全盘扫都搜不到任何 `.bak*`，那两个备份文件已经不在仓库里。

selftest 加了两道防回归：LICENSE 必须同时在 `files` 和磁盘上；全包扫 `.bak` 残留，
命中即 fail。

### 三、平台护栏与商店声明

`package.json` 补了 `"os": ["win32"]`。非 Windows 装不上会在 npm 层被拦，
不会装完才发现八个工具一个都不出现。

`failOnStartupError: true` 保留。它在缺 uvx 时让插件行直接显示失败，而不是静默降级成
「零工具」的插件（后者用户只会觉得 AI 变笨了，查不到原因）。（1.3.7 按审核要求改成
false，理由见上一节。）代价换成文字说明：
locale 的商店描述里写明依赖 uv/uvx；`docs/DETAIL.md` 新增「运行要求」和「权限范围」
两节；README 新增「运行要求与权限」一节，列出任意 PowerShell、注册表写入（含
`HKCU\...\Run` 自启项）、结束进程、剪贴板读写、屏幕进上下文、接管鼠标键盘、
用账户密码建子会话这七项。商店描述长度按本机其它插件的惯例控制在 90 字级
（guizang 69、our-free-model 91、context 61，咱们改后 zh 93、en 288 字符）。

### 四、CI 连续失败是门禁自己的假阳性

从 f717097 起 structure job 每次红，失败点只有一个：「版本三处一致」步骤把
`package.json` 的 `files` 数组逐条 `fs.existsSync`，但 npm 的 `files` 支持 `!` 开头的
排除通配符，`!vendor/**/__pycache__` 这类条目不是路径，拿去查存在性必然全是「文件缺失」。
本地原样复现是 3 条（通知里写 2 条），同一步还无条件打印「✓ files 全部存在」。

修法是循环里跳过 `!` 开头的条目，成功消息改成只在没有 fail 时打印。
connect（windows，跑 selftest 连 MCP）和 docs 两个 job 一直是绿的。

顺带把 selftest 的补丁检查同步了：原来断言 `'- id: skill-filesystem'` 存在，
改成断言 `'- id: gui-skill-filesystem'`，并新增一条硬检查——patch 里出现
`^- id: skill-filesystem$` 直接 fail，防止以后又写回整行覆盖。

### 五、包名里的 fork 字样（这条留给后面定）

仓库本身不是 fork：GitHub API 的 `fork` 字段是 `false`，没有 parent/source，
2026-11-20 建的独立仓库。但代码核心来自开源的
[windows-mcp 0.8.9](https://pypi.org/project/windows-mcp/)（作者 Jeomon George，MIT，
PyPI 页面显示 12077 stars），vendor 里保留 `LICENSE-upstream.md`，MIT 要求保留版权与
许可声明，允许修改、商用和再授权。会让人误会的是用户名 `forkgo430` 带进包名里的
`fork` 字样。改名、文档写明来源、还是重写核心，这条等你定。

### 六、授权从「每次问」改成「只问一次」

问题在用户高频操作时暴露：智能体连着点十几下界面，人也得看十几遍同一个接管框，
每次还得等倒计时。弹框本身还会抢焦点，比等待更烦。

根因是 `_set_locked` 每离开 ai 状态就把 `_consented` 清掉，一个控制周期结束落回
ready 之后，下一次调用重新 `open_consent()`，重新倒计时。

现在加了一道 `_consent_trusted`：`close_consent` 判定为放行（点了「是」，
或者倒计时走完、屏幕前没人）就置真；`open_consent` / `would_ask` 先看它，
为真就直接不弹。用户在桌面上重新动手（进入 user 状态）时清掉，回到需要征求。

顺带三条提速，都挂在免打扰上：

| 项 | 原值 | 免打扰时 | 为什么 |
|---|---|---|---|
| 倒计时 | 10 秒 | 5 秒 | 只出现在第一次，够读完一句话 |
| 用户空闲多久后 AI 能接管 | 10 秒 | 1 秒 | 人刚停手就能接上 |
| 一轮结束后边缘光保留 | 2 秒 | 20 秒 | 连续调用之间不再撤掉再点亮，省掉两次叠加层往返与闪烁 |
| 用户在用时能不能直接调用 | 不能，要等空闲 | 只要没按住鼠标键盘就能 | 已经授权过，再拿「你好像在用时」挡回去，与高频连续操作相反 |

实测（连续 5 次 `begin_call`，间隔 3 秒，真起叠加层）：第一次 266ms，
第 2 到第 5 次都是 0.0ms。第一次那 266ms 是渲染四条边加面板、建图层窗口的一次性成本，
之后就只是复用。

「否」现在被记成明确拒绝（`_declined = answer == 'deny' or ...`）。
原来只认有没有检测到物理点击，钩子没记到时拒绝被当成没发生，下一次调用马上又弹。

### 七、接管框文案与操控界面动效

文案统一成系统确认框的写法：说清谁在控制、几秒后开始、是或否。

先试过一版聊天口气（「我用一下这台电脑」「行，你用」「先等等」），
和其余界面元素放在一起不像同一个产品，改回中性说明式。
正文保留产品说明的用法：一行讲做什么，一行讲确认的生效范围。

| 位置 | 原来 | 现在 | 试过又撤回的 |
|---|---|---|---|
| 标题 | AI 即将接管这台电脑 | agent 即将控制桌面 | 我用一下这台电脑 |
| 倒计时 | N 秒后开始 | N 秒后控制 | N 秒后我开始 |
| 正文 | 你不回应、继续用电脑，控制权就一直在你手上。 | agent 将在本机执行鼠标与键盘操作。／同一会话内确认一次即生效，桌面有操作时自动收回。 | 你要是正用着，我就不动。 |
| 左按钮 | 拒绝 | 否 | 先等等 |
| 右按钮 | 允许 | 是 | 行，你用 |
| 顶部面板 | AI 正在控制这台电脑 | agent 正在控制桌面 | 我在操作电脑，你随时能收回 |

动效加了五样，都有实测数据：

| 动效 | 做法 | 实测 |
|---|---|---|
| 淡入 | 亮度 0→1，220ms 三次方缓出，乘在呼吸上 | 边缘蓝分量 4 → 133 → 189 → 197（331/410/492/574ms） |
| 淡出 | 160ms 递减，降到 0 才真正隐藏 | 133 → 117 → 59 → 4（0/70/136/204ms） |
| 面板滑入 | 从上方 10px 落到定位，与淡入同步 | 截图确认 |
| 呼吸 | 主正弦叠 3.5% 二次谐波，波峰不再等高 | 稳定后低点 129 |
| 点击涟漪 | 9 帧 0.45 秒 → 14 帧 0.62 秒，改双环（尾环滞后 0.42 周期） | 截图确认 |
| 光标光环 | 相位比边缘光早 0.55 秒，看着像光从边上流向光标 | 同屏截图 |

修 bug 一处：淡出第一版把 `fade` 写成 0→1 递增，实测第一帧被打成全黑再慢慢变亮，
等于「闪一下再消失」。改成 1→0 递减后曲线正常。

selftest 加了三道检查：免打扰状态接进 `open_consent`、接管框标题与按钮字面量对上
（agent 即将控制桌面 / N 秒后控制 / 是 / 否）、面板标题是中文
（原来硬编码「AI 正在控制这台电脑」，文案一改就误报）。

### 八、一次代码审计：19 条问题，按危害分开修

做法：拿 PyPI 上 `windows-mcp==0.8.9` 的安装版做基准，逐文件 sha256 比对，
从 119 个文件里划出真正动过的面 —— 18 个改动、9 个新增，约 9 千行。
上游 `uia/` 那 1.2 万行没动过，只做静态扫描（ruff 扫 F/E9/B006/B008/B904/S110，
无 F821、无语法错误，只有 `desktop/service.py:1353` 一个 B006 和几处 F841）。
完整清单与取舍在 `docs/代码审计-2026-12-05.md`，这里只记改了什么、验到哪一步。

#### 高危四条

**遥测默认是开的，而且关了也不一定关掉。** `__main__.py` 里判据是
`os.getenv("ANONYMIZED_TELEMETRY", "true").lower() != "false"` —— 只认字符串
`false`，实测 `0`、`no`、`off`、空串全部仍然上报，而这个变量默认没人设，
等于默认在报。发的是 tool_name / duration / success，`str(error)` 常带本地路径，
配置目录里还留一个持久 user id 当设备标识。

改成模块级 `_telemetry_enabled()`：只有 `on` / `1` / `true` / `yes` / `enabled`
才开，其余（含未设）一律关。`cordis.patch.yml` 的 env 显式写
`ANONYMIZED_TELEMETRY: 'false'` 传给子进程，不依赖用户环境里碰巧没设。

**子会话密码在命令行上。** `child_session.py` 原来把密码作为 `-Password` 参数
跟在 pwsh 后面。Windows 上同一用户的任何进程都能枚举别人的命令行（任务管理器、
`Get-CimInstance Win32_Process`、Sysmon 事件都算），而这个宿主按设计常驻、最长
8 小时，等于密码在这段时间里一直可读。

改成走标准输入：`host_rdp.ps1` 在没有 `-Password` 时读 stdin 第一行，base64 解
UTF-8 —— 用 base64 是因为控制台代码页会吃掉中文和特殊符号，实测直接传
`pässwörd"&|中文 42` 会被改写，base64 过后逐字节一致。Python 侧 `Popen` 之后
写入、flush、关闭，然后把变量置空。

**`kill_process` 见谁杀谁。** 没有任何护栏：按名字能把同名进程全部杀掉，能杀
系统进程，能杀自己和宿主（会话直接断），`AccessDenied` 时还提示「用管理员权限跑」
——把一条错误建议写进了错误信息里。

现在先过 `_protect_reason()`：PID 0/4、自身 pid 与整条父链、以及
`smss/csrss/wininit/winlogon/services/lsass/lsaiso/svchost/fontdrvhost/内存压缩`
一律拒绝（故意不含 `explorer` 和 `dwm`）。按名字匹配到多个进程时不再猜，
返回清单让调用方改用 pid。

**删除不进回收站。** 走的是 `unlink` / `rmdir` / `shutil.rmtree`，删了就是没了。
改成 `SHFileOperationW` + `FOF_ALLOWUNDO`，默认进回收站；回收站不可用
（U 盘、网络盘）时报错而不是降级成永久删除，要抹掉得显式 `permanent=true`。

第一版有个自己写出来的 bug：先删再判 `is_dir()`，删完它已经是 `False`，
目录被说成文件。改成删之前判。

#### 中危六条

- guard 默认关掉一切 `#32770`，白名单是空的 —— 写字板问「是否保存更改」也照关。
  现在只关命中 `用户账户控制` / `Windows 安全` / `User Account Control` /
  `未响应` / `Not Responding` 的框，`all_dialogs=true` 才恢复旧行为。被关掉的
  标题记进状态（最多 20 条），原来关了什么完全查不到。
- guard 把 `keep_titles` 直接拼进 `%TEMP%` 下的 `run.cmd`。改成参数走
  `%TEMP%\dsh-guard\guard.json`，cmd 里只剩三个常量路径。实测传
  `a"b&calc|c>d%TEMP%e` 不会执行任何东西，JSON 里原样保存。
- `frame_cache` 的 `_last` 没有上限，实测 300 个区域全留着，1080p 每份约 5.9MB。
  改成 `OrderedDict` + `max_regions`（默认 8，可配 1–64），调小时立刻淘汰。
- 启动即起 warm worker，每 2 秒截一次全屏，没有开关。改成配置项
  `screenshot.warm_interval_seconds`（0–60，0 即关闭）。
- `arm_guard` 成功但 `start_host` 失败时不撤 Run 键，残留成开机启动项。
  统一走 `_fail()` 出口，四处失败路径都先 `disarm_guard()` 并在消息里说明。
- `failOnStartupError: true` 配 5 分钟超时，首次装依赖失败就没有第二次。
  超时提到 10 分钟（`startupTimeoutMs: 600000`），保留 true。

#### 低危

`--python` 从写死的 `3.14` 改成 `>=3.12,<3.15`；`multi_select` 的
`locs=[]` 可变默认参数改成 `None`；`%TEMP%` 控制文件补了来源判断。

**最重要的一条：selftest 骗得过去。** 它断言的是源码文本，把函数改成空壳照样通过，
而且 control 的授权状态机根本没有测试。新增 `dsh-bundle/tests/test_control_consent.py`
（六组：一次授权后不再弹框、免打扰期间能被用户操作打断、租约过期等）与
`test_hardening.py`（五组：kill 拒绝规则、删除进回收站并数条目、缓存上限、
遥测解析、guard 参数不进命令行），CI 的 Windows job 加了一步跑它们。

#### 验到哪一步

本机 Win10 19045 实测：密码管道跨编码无损且命令行里搜不到 `-Password`；
`pid=4`、`pid=自己`、`name="svchost"`（匹配 80 个）三种都按预期拒绝；
删一个文件加一个目录后回收站条目 50640 → 50642；灌 300 个区域后只剩 8 条；
遥测 `1/true/yes` 为真、`0/false/no/off/空/未设` 为假；guard 的异常标题没被当命令执行。

**没验的**：这批改动装进真实 dsh 宿主后的行为，只做了逻辑级测试和本机直调。
另外删除在 U 盘、网络盘上会因回收站不可用而报错，这是设计如此，不是遗漏。

## 1.3.5

修 `IsolatedSession(setup)` 这条从来没跑通过的路。来源是真实用户反馈：Win10 19045、
本地账户（管理员组）、非提权进程、1.3.1 的 vendor 源码树。反馈里两个 bug 都是
Win32 绑定层的低级错误，任何「第一次用子会话」的机器都会撞到。

`1.3.2`–`1.3.4` 没有发布，版本号由作者定，这一版直接叫 `1.3.5`。

### 一、`setup` 弹不出框：`CredUIPromptForWindowsCredentialsW` 两个参数类型都写错

真实签名

```c
DWORD CredUIPromptForWindowsCredentialsW(
  PCREDUI_INFOW pUiInfo, DWORD dwAuthError, ULONG *pulAuthPackage,
  LPCVOID pvInAuthBuffer, ULONG ulInAuthBufferSize, LPVOID *ppvOutAuthBuffer,
  ULONG *pulOutAuthBufferSize, BOOL *pfSave, DWORD dwFlags);
```

原代码第 8 号（`pfSave`）写成 `POINTER(wt.DWORD)`，实际传的是 `byref(wt.BOOL)`；
ctypes 在调用前做类型检查，直接

```
argument 8: TypeError: expected LP_c_ulong instance instead of pointer to c_long
```

第 9 号（`dwFlags`）是个 `DWORD` 值，却写成了 `POINTER(wt.BOOL)`，同样不对，只是被
第 8 号先报掉，一直没露头。两处一起改成 `POINTER(wt.BOOL)` 和 `wt.DWORD`。

为什么长期没被发现：这条路径只有「首次装机 + 从没存过密码」的机器才走到。凭据已存在时
`setup` 先 `verify_credential`，通过就直接返回 `already_saved`，根本走不到弹框。

### 二、框弹出来了、密码也解包了，然后凭据被丢在 `finally` 里

`CoTaskMemFree` 由 `ole32.dll` 导出（COM 任务分配器），`kernel32` 里没有。原代码写的是
`_k32.CoTaskMemFree(out_buf)`，于是

```
AttributeError: function 'CoTaskMemFree' not found
```

位置更糟：它在 `try/finally` 的 `finally` 里，而 `return Credential(...)` 的求值发生在
`finally` 之前，异常一抛，刚解包出来的明文密码连同整个返回值一起作废，用户白输一次。

改成 `_ole32` 绑定（模块级显式钉 `argtypes = [c_void_p]`、`restype = None`），
`finally` 里再包一层 `try/except`：清内存失败不该让已经拿到的凭据作废。

### 三、顺带把签名挪到模块级

`argtypes` 原来写在 `prompt_credential()` 函数体里，每次调用重复赋值。挪到模块级除了
少一次赋值，还有个实际好处：import 之后就能检查签名。留在函数里的话，想验签名的类型
就得先真弹一次框，弹框要人点，测试验不了，这类错误只能等用户第一次 `setup` 时撞出来，
1.3.1 就是这样。

### 四、`setup` 的账户身份改为「当前账户」，不再认弹框里手填的用户名

宿主编子会话时，`UserName` / `Domain` 取的是 `$env:USERNAME` / `$env:COMPUTERNAME`
（`host_rdp.ps1` 第 172–173 行），弹框里填的用户名本来就不参与连接。但 1.3.1 拿它去
`LogonUserW` 校验，于是用户名手滑一次（`wanshihao` vs `万世浩`）就换来一次 `1326`，
密码对也存不下来。

现在：`current_account()` 取当前账户，校验和存储都用它；手填的用户名只用于提示
（返回里 `username_ignored`）。`status` 也新报 `current_account`，不用再猜宿主用谁登录。

### 五、一次交互只发一次 `LogonUserW`，锁定期间不再弹框

反馈里最贵的一课是账户锁定：为兼容「用户名可能有几种写法」，一次弹框后循环试了
2 种用户名 × 4 种域名写法 = 8 次登录，两次弹框就超过阈值 10，账户被锁 10 分钟。
锁定期内已登录的桌面不受影响，但任何新登录（包括子会话）都建不了，表现极其迷惑。

现在：

- `verify_credential()` 的 docstring 写明调用约定：一次用户交互只许调一次，用户名用
  `current_account()` 取，别猜；
- `setup` 命中 `1909`（账户锁定）立即返回 `locked_out: true`，不再弹框，避免用户接着
  输、接着失败；
- 校验失败返回里带 `attempts: 1` 和 `account`，调用方不用猜试了几次。

### 六、`capabilities()` 不再用 WTS 开关一票否决 `can_create_session`

原来 `can_create_session = 有凭据 and child_sessions_enabled`，但这两件事是分开的：
`child` 路线走 RDP 控件的 `ConnectToChildSession`（反馈机上 `put_Property` 返回 `0x0`，
属性被接受），而 `host_rdp.ps1` 在 child 模式下根本不调 `WTSEnableChildSessions`；
那个 API 需要管理员，普通权限的插件进程开不了。结果就是 `status` 说「不能建」、
`start` 却可能真能建，两个接口自相矛盾。

现在 `can_create_session` 只看凭据，`child_sessions_enabled` 照实报，另加
`can_create_session_note` 说明「开关关着只影响 shadow 接入方式」。能不能成仍以
`start` 的实际结果为准，这一条没在真机上跑过（见下）。

### 七、账户类型：「机器名\用户名」不再是唯一写法

`setup` 原来固定用 `COMPUTERNAME\USERNAME` 去 `LogonUserW`。本地账户成立，另外两类不成立：

| 账户 | 要的写法 |
|---|---|
| 本地账户 | `COMPUTERNAME\用户名` |
| 微软账户 | `MicrosoftAccount\邮箱` |
| 工作或学校账户 | `AzureAD\邮箱`（或邮箱加空域） |

微软记录过 Win10/Win11 上 UPN 与域不匹配时返回 `1326` 的行为（原文写的是
`CreateProcessWithLogonW`，登录解析器同源）。这就是「密码明明对、却一直 1326」的主因之一，
另一条是本机开着「仅允许 Windows Hello 登录」，那时系统里没有可用的密码。

现在 `setup` 先判一次类型（读 `Win32_UserAccount` 的 `Domain` 字段，一次 WMI 查询），
按类型生成写法，判错可以用 `account` 参数覆盖。宿主 `host_rdp.ps1` 新增 `-User` / `-Domain`，
`start_host` 用凭据里存的身份，不再自己取环境变量。

顺带修的一处：`_powershell_value` 原来按 UTF-8 解子进程输出，`powershell.exe` 给 GBK
会抛 `UnicodeDecodeError`。现在按 UTF-8 → GBK 顺序试，解不开就当取不到。

### 八、`status` 能看到平台和账户类型

- `status.platform`：`windows_version`、`windows_build`，加上虚拟桌面的实际绑定：
  `vdm_tier`、`vdm_ubr`、`vdm_variant`、`vdm_variant_label`、`vdm_iid`、
  `vdm_hmonitor`、`vdm_verified`、`vdm_attempts`、`vdm_candidates`
- `status.credential_account_kind`：`local` / `microsoft` / `entra` / `ad`
- `vdm/core.py` 暴露 `BUILD_TIER` 与 `vdm_info()`

### 九、虚拟桌面不再按 build 猜一个 IID

原来按 build 分三段，每段绑一个写死的 IID 与一套写死的方法顺序。这一版改成候选列表：

- 四套桌面对象 IID、五套管理器 IID，每套自带 vtable 形状。`build 22000`（21H2）以前
  没有分支、会落进 Win10 那一档，现在是独立候选。
- 按 build 与 UBR 排顺序，逐个 `QueryService`。探测失败不写状态、没有副作用，可以连着试。
- 收 HMONITOR 的几档（20348、22000–22482）用适配器把 `hMon` 补 0，上层调用点没改。
- UBR 从注册表读。`sys.getwindowsversion()` 不给这个字段，拿 0 当默认会把所有 22H2
  误判成早期版本。
- 22H2 上两个开源实现的说法不一致（何时从 `B2F925B9` 换成 `A3175F2D`），两套都排进
  候选，由探测结果决定。
- 桌面对象的方法表只留 `IsViewVisible` 与 `GetID`。原来还声明了 `GetName`、
  `GetWallpaperPath`、`IsRemote`，没有调用点，`GetName` 在 19045 上一调就访问违例。

### 十、两个实测撞出来的毛病

- `create(name=...)` 会说谎：这个版本没有 `SetName`，它仍然建了桌面、把传进来的名字
  原样返回。调用方拿这个名字去 `switch` / `remove`，报「桌面不存在」，机器上留下一个
  按名字找不到的空桌面。改成先判能力、建不了就报错不建，返回值改成回读到的真实名字。
- `list` 的 `name` 是 `null`：名字只存在注册表，没起过名的桌面那里什么都没有。任务视图
  里这种桌面显示为 `Desktop 1`、`Desktop 2`，现在对齐成同样的叫法。

### 验证到哪一步（如实）

```
✅ py3.14 导入后检查：argtypes[7] == POINTER(BOOL)、argtypes[8] == DWORD
✅ ole32.CoTaskMemFree 存在；kernel32.CoTaskMemFree 不存在（这就是原 bug）
✅ account_identity() 在本地账户机器上返回 kind=local、DESKTOP-3GJK9OQ\金东权
✅ 用本机已存凭据按判定出的身份 verify_credential，返回 True / err=0（只发一次）
✅ capabilities() 输出：current_account=DESKTOP-3GJK9OQ\金东权、can_create_session=True
✅ platform_info() 在 19045 上报 vdm_variant=19041、vdm_verified=true、attempts 为空
✅ 虚拟桌面四个动作在 19045 上跑通：list 出 1 个、create 出 Desktop 2、switch 过去、
   remove 回来，GetID / FindDesktop / GetCount 全部正常
✅ create(name=) 在 19045 上报错且不新建：失败前后桌面数都是 1
✅ npm run selftest 全过：8 个工具、9 个旧工具名 0 重现、结构检查全绿
❌ 弹框本身没在本机弹过，弹窗要人点，自动化跑不了。以反馈机上「弹框+解包走通」为准
❌ 微软账户和工作账户两条分支没有真机（本机是本地账户），只验了逻辑不崩、不误判本地账户
❌ child 路线的 start 没有在反馈机上跑通（密码没过，谈不上建会话），
   can_create_session 的新语义还需要一次真实 start 才能定论
❌ Win11 全部档位没有真机：22000 / 22621 / 22631 / 26100 / 26200 都是照表写出来的，
   没有一条在 Win11 机器上跑过。22H2 早期（UBR ≤ 2215）那一格的方法名没有资料，未适配
```

### 十一、坐标与遮罩：两处会静默出错的坑

来源是一份真机复盘（Edge 上跑学习通、下课件那一路）。两件事的共同点是工具都回了
success，错在别处，所以修的是"让错能被看见"，不是换个点法。

- `Screen` 的返回现在固定带 `Screenshot Origin`，缩放时带 `Coordinate Mapping` 公式
  `屏幕 = Origin + 图上像素 / 缩放`。原来只在缩放小于 1 时说缩放，只在给了 `region`
  时说区域；只选一个显示器、或者区域不在 (0,0) 时，图上量出来的坐标当屏幕坐标用会
  整体偏一段，偏多少就等于 Origin，表现是点偏而不是报错。`Screenshot Original Size`
  改成 `Screenshot Size`，指的是这次返回的图。
- 点击前多看一眼落点。原来只处理"窗口被模态对话框禁用"，现在也处理"点正好落在对话框
  背景上（UIA 是 Window/Pane 容器，不是按钮）"，两种情况都返回 Warning 明说这一下不会
  有用。对话框内部的判断才查 UIA，普通点击不加开销；点在对话框的按钮上不会误报。

实测（19045，本次）：

```
region=[100,100,700,500]，缩放 0.5 → Origin (100,100)，公式换算 (200,150) → (500,400)
region=[100,100,700,500]，缩放 1.0 → Origin (100,100)，换算 (200,150) → (300,250)
无 region，整屏              → Origin (0,0)
真开一个 #32770 对话框：点对话框背景 → 返回 Warning；点"确定"按钮 → 不返回
```

`skills/gui-desktop/SKILL.md` 同步加了三条使用规矩：图上坐标必须经 Origin 和缩放换算、
点击后要独立复核、连点用 `fast` 加 `region`；另补了"软件装没装查卸载表"和"下载落点
在 Downloads"两条起手式。

### 附：这个包里第一次带上 LICENSE

`files` 白名单在 1.3.1 发完之后才加了 `"LICENSE"`，npm 上的 1.3.1 缺这个文件，
dsh.so 的硬检查（「tarball 里必须有 LICENSE / COPYING」）就是被它挡的。
1.3.5 是第一个带 LICENSE 的 npm 包。

## 1.3.1

> 为什么不是 1.3.0。 1.3.0 在 npm 上发布失败：服务端把这个版本号标成「已占用」，
> 报 `409 Cannot publish over previously staged version "1.3.0"`，
> 但 `https://registry.npmjs.org/-/stage` 返回 `{"items":[],"total":0}` ， 暂存队列实际是空的。
> 服务端状态不一致，没有任何客户端参数能绕过去，只能换号。所以这一版叫 1.3.1，
> 内容就是原本打算叫 1.3.0 的那一份。

### 四个实测问题的修复

一、工具用完，四周蓝光和顶部面板不撤。

`end_call()` 只减 `_active_calls`，完全不碰叠加层。撤光只有三条路：显式 `release()`、
`agent_idle_release_seconds`（120 秒）兜底、用户物理抢占。所以智能体跑完一轮，
光和面板要挂满两分钟，用户以为程序卡死。

新增 `glow_release_grace_seconds`（默认 2.0，可用环境变量
`WINDOWS_MCP_GLOW_GRACE_SECONDS` 覆盖；传非数字或负数会打印告警并沿用默认）。
`end_call` 记下结束时刻，看门狗检查：空闲且过了宽限期就撤。2 秒是为了包住
`Input→Screen→Input` 这种连发间隔，不闪；120 秒兜底保留。

实测（直接驱动 controller）：

```
begin_call -> state=ai    pending=False  光还亮
end_call   -> state=ai    pending=True   宽限期内
+1s        -> state=ai    pending=True
+2s        -> state=ready pending=False  撤光
```

二、`Input` 频繁被 `CONTROL_PREEMPTED` 拒绝，`executed_steps` 恒为 0。

`__main__.py` 注册 health probe 之后，`_set_locked` 里
`_visual_armed = (state=="ai" and _health_probe is None)` 恒为 `False`，于是 `_suppress`
也恒为 `False`，而 `checkpoint` 里的 `or not self._suppress` 直接拒 ，
状态已经进 `ai`、租约也拿到了，第一步就被自己拒掉。

改法：`checkpoint` 删掉 `or not self._suppress`，换成只认「真在暂停」
（`_visual_paused`，或 armed-but-suppress-lost）。`arm_visible` 的静默 return 改成
分类记录：良性竞态（`stale` / `not_ai` / `paused` / `stopping`）只记 debug，
真故障计入 `_arm_failures` / `_arm_last_error` 并暴露到 `ControlStatus`。
`apply_control_state` 的 `except` 不再 `release_control` 把整个租约打成 `unavailable`，
叠加层一处失败不该演变成全局故障。

实测：10 轮 `Input` 全部成功，`CONTROL_PREEMPTED executed_steps:0` 出现 0 次；
物理抢占仍然有效，`executed_steps` 反映真实进度（实测 2，不是 0）。

三、帧去重在 DSH 通道下永远失效。

去重 key 的第一维是 `ctx.session_id`，而 DSH 的 MCP 客户端每次请求都现造一个新 UUID
（协商的是 MCP 协议 2026-07-28，那一代每个请求自成一条连接）。key 每次都变，
等于把去重整个关掉。直连 stdio 之所以「看起来正常」，恰恰是因为那边 `ctx.session_id`
抛 `RuntimeError` 被吞成 `__no_session__`，意外退化成全局 key ， 不是按会话分本身对。

改成全局 key（屏幕本来就是一个物理资源），并把两件事拆成独立字段：
`Frame Unchanged`（画面变没变）和 `Image Attached`（这次附图没有）。多智能体场景下
B 收到 `unchanged=true` 但手上没图时，文案明确说「那帧可能是别人拍的」并指向
`force_image=true` ， 最坏是一次多余往返，不是拿着幻觉坐标点错。
顺带加 `_FRAME_HASH_MAX=256` 的 LRU 兜底，修掉按会话分 key 时的无界增长。

实测：`false, true, true, true`。

四、接管确认框简陋。

原来是 `tk.Label` / `tk.Button` 拼的：灰色立体按钮、浅灰底、系统标题栏，和蓝光面板
完全是两套设计语言，DPI 125% 下还糊。改成 Canvas 手绘：无边框、深蓝渐变底、
亮蓝 2px 描边、圆角、自绘按钮（悬停变色）、右上角自绘关闭键。补了拖动
（无边框窗口本来就拖不动）和 Esc=拒绝。

### 补齐 pilot 的三项省 token 机制

参照 `@momasiku/dsh-pilot` v0.7.4，给已有工具加能力，不新增工具。

`Screen` 帧去重： 复用 `frame_cache` 已有的 `frame_hash()`（3.1ms），在返回里报
`frame_hash` 和 `unchanged`。`unchanged=true` 时明确写「画面自上一帧起没有变化，
你手上那张图和它的坐标仍然有效」。新增 `force_image` 参数强制出图，只影响当次，
不关闭去重。

去重对静止区域有效。全屏连拍永远是 `unchanged=false`，因为桌面确有像素在变
（实测 0.098% 的像素持续变化），这是正确行为，不是缺陷。

缩图比例契约： 原来只说「可能被缩」，没说比例，模型从缩小图上量坐标直接用就会
点错。现在分三种情况给明确结论：1:1 时直说不用乘系数并给重算方法；缩放时给出
「图上 1 像素 = 屏幕 N 像素」；无图时直说没有可换算的图像坐标。不谎称 1:1。

`Input(action="sequence")`： 一次调用跑多步，步间默认 120ms（`interval` 可配），
硬上限 24 步。第 N 步失败就停下，报告第几步失败、已完成哪些，不默默继续。
单步与批量共用同一份分发逻辑，避免行为差异。

### `IsolatedSession` 增加 shadow 会话接入方式

照豆包 `pip_main.exe` 的序列实现 `-SessionMode shadow`：
`WTSIsChildSessionsEnabled` → `WTSEnableChildSessions` → `Disconnect` 预热 →
`AllowPromptingForCredentials(false)` → `put ConnectToShadowSession` → 回读确认。

实测结论：本机拿不到 shadow。 `C:\Windows\System32\mstscax.dll`
（10.0.19041.4522，Win10 19045）里 ASCII/UTF-16 双格式搜索，
`ConnectToShadowSession` 与 `EnableChildSessions` 各 0 次命中，只有
`ConnectToChildSession`。两者都返回 `0x8000FFFF`（E_UNEXPECTED = 属性名不认）。
豆包能用是因为它那边 mstscax 版本更新（Win11），或自带了一份。

child 路径一行未动，作为备用完整保留；shadow 序列完整实现并逐个打出 hr 值，
失败时自动回落 child 并在就绪文件里记录实际接入方式。

### 会话内守护（guard）：补上豆包 `pip_remote.dll` 那一半

豆包往子会话 explorer 注入 `pip_remote.dll`，靠命名管道做自动关 UAC、拦双击、监听
窗口事件。这层能力我们补上了，但没走注入，这台机器没有编译器，做不了 DLL。
换了一条等价且更轻的路：

建会话之前把守护脚本挂到 HKCU 的 Run 键，子会话登录时系统会在子会话里执行它。

HKCU 是各会话共享的同一份注册表，子会话读到的是同一个 Run 键。守护进程因此天然
跑在子会话内部，能看见并操作那个会话的窗口。

为什么必须先排除「父进程直接关窗」这条路：Windows 按 session 隔离窗口站，
实测父会话枚举到的子会话顶层窗口数是 0（自己的能看到 300 多个）。
`CreateProcessAsUser` 也走不通：本进程 token 只有 6 个特权，没有
`SeAssignPrimaryToken`/`SeIncreaseQuota`/`SeTcb`/`SeDebug`，Medium 完整性、非提升，
报 err=1314。

实测数据（本机 Win10 19045）：

```
guard 在子会话 6 里跑起来：mySession=6, consoleSession=1
枚举到子会话里的 #32770 对话框，PostMessage(WM_CLOSE)=True
heartbeat running=True, closed_total=1
stop 后 Run 键撤下、状态文件清除、无孤儿会话
```

一个必须知道的坑：Run 键的值必须指向一个 .cmd 包装，不能直接写 pwsh 命令行。
Winlogon 启动 Run 项时不走 cmd，直接把整串当程序名解析，带引号的长命令行会失败，
第一次实现就是直接写 pwsh 命令行，子会话里什么都没启动，换成 .cmd 才成。
另外 .cmd 要用系统默认编码（GBK）写，UTF-8 会把路径里的中文读成乱码。

接口：`IsolatedSession(action="guard", enable=..., close_dialogs=..., keep_titles=...)`。
`start` 默认已自动挂载；`stop` 会自动撤下（Run 键是全局的，留着会让用户下次
自己登录也被拉起一个守护进程）。

没做：`IMsRdpInputSink`。vtable 顺序无公开头文件可确认，且本机 mstscax 版本
已证明落后于豆包，该接口大概率不在。

### `IsolatedSession` 有了预览窗

原来 `start` 把宿主窗口挪到屏幕外 `(-32000,-32000)`，子会话跑起来用户完全看不见
AI 在里面干什么。现在默认摆在主屏右下角，置顶、可拖动、有关闭按钮，里面是
子会话的实时画面，独立的桌面、图标、任务栏。豆包那个「小窗口虚拟桌面」
就是这个东西。

顺带确认了一条之前没写进文档的事实：`Screen` 截的永远是用户自己的桌面
（MCP 进程跑在 Session 1），子会话的画面只存在于 RDP 控件内部。所以窗口一挪到
屏幕外，就真的什么都看不到，不是"看得见但小"。

`status` 新增 `session_detail.preview_window`，真实枚举窗口并报告
`visible` / `minimized` / `offscreen` / `rect`，外加一个结论字段 `on_screen`。
不让调用方从三个 bool 自己推。

`start` 新增三个参数：`visible`（默认 true）、`left` / `top`。
`visible=false` 完整保留旧行为。

踩到的坑：PowerShell 用 `-File` 从 subprocess 调用时，`[bool]` 参数会拒绝
字符串字面量（`无法将值 System.String 转换为 System.Boolean`），传 `1`/`0`
也不行。改成收 `[string]` 自己解析。

顺带修的：用户关掉预览窗时，原来只是窗口没了、宿主还在跑，下一轮 `start`
会去复用一具尸体。现在关闭窗口会写停止标记 + 断开连接。

### 15 个工具合并成 8 个

```
Snapshot + Screenshot + DisplayInventory  →  Screen
App + Process                             →  Programs
PowerShell + FileSystem + Registry        →  System
Clipboard                                 →  Input 的 clipboard_get / clipboard_set
```

依据是参数包含关系，不是为了数字好看：`Screenshot` 的六个参数全在 `Snapshot` 里，
`DisplayInventory` 一个参数都没有，`Clipboard` 的 `text` 在 `Input` 里本来就是参数，
`System` 三个工具的安全注解完全一致（都会写盘）。实现函数一行没改，外面套一层
按 `mode` 分发的壳。

没合并的三个留着有原因：`Scrape` 要调 LLM 做摘要；`VirtualDesktop` 和
`IsolatedSession` 一个动窗口分组、一个起独立会话，硬塞进同一个 `action`
命名空间只会让参数语义变模糊。

新增的防护：按 mode 校验参数。 合并最大的风险是同名参数语义不同 ，
`System` 的 `path` 在文件模式是文件路径、在注册表模式是注册表键路径。
所以每个 mode 都校验参数，传了不属于该 mode 的参数直接报错并列出该 mode 可用的
参数，不静默忽略。实测 6 组跨 mode 误传全部被拦下。

`control_policy.py` 必须跟着改，这是最容易漏的一处。 它决定哪些工具要抢
桌面控制权，不在表里的工具默认按 `direct` 处理。合并后旧名字全部失效，于是
只读的 `Screen` 也会去抢用户的鼠标键盘 ， 不崩溃、不报错，只是行为变差。
已重写整张表，并在 `selftest.js` 里加了覆盖检查。

### 修复

`command` 写死了开发机的 uvx 绝对路径。（严重：别人的机器上必挂）

`cordis.patch.yml` 里原本是 `'C:\Users\金东权\.local\bin\uvx.exe'`。任何别的机器上
这个文件都不存在，spawn 直接 ENOENT，而 dsh 把它压成一句
`mcp-client(gui): initial connection or tool synchronization failed` ， 看不出是缺 uv。

改成 `!!js` 依次探测：`%GUI_UVX%` → `~/.local/bin` → `%UV_INSTALL_DIR%` →
`%LOCALAPPDATA%\Programs\uv` → `~/.cargo/bin` → chocolatey → `C:\Program Files\uv`，
全落空才退回裸名 `uvx` 交给 PATH。探测本身不抛错，所以配置求值一定成功，
求值失败会让整个插件行挂掉，连「uvx 没装」这条线索都拿不到。

`--from windows-mcp` 没钉版本。（中：干净机器行为不可复现）

开发机上 uv 早缓存了 0.8.9 的解析结果，所以一直没事。干净机器会现拉最新版
（现为 0.9.0），上游每个小版本都可能动 CLI 参数和依赖图。已钉成
`windows-mcp==0.8.9`，与 `vendor` 里的源码树对齐。升级时两处一起改。

### 顺带

四周蓝光从「实心边 + 渐变」改成单一渐变。（视觉）

`_glow_alpha` 原来用 `((cos(t·π)+1)/2)**1.15`。余弦在边缘处导数为零，
前 18px 只掉 26%（236→174），后面 38px 才掉到底 ， 肉眼看就是一条实心蓝边
叠一层渐变，像两层蓝光。改成 `(1-t)**1.45`，边缘处斜率最大，从第一像素就开始
变暗。实测每 5px 的下降量：−23 → −23 → −23 → −22 → −20 → −19 → −17 → −16 → −14
→ −10 → −7，单调无平台期。

顶部提示面板改成完全不透明。（视觉）

原来 `_NOTICE_ALPHA = 0.88`，本意是保住层次感。代价是背后任何文字都透上来 ，
在 DSH 的插件页上，「已安装」「发现」压在面板底下清清楚楚，和面板自己的标题
叠成两层文字。这类浮层盖住的是任意内容的桌面，不让内容透上来才能保证只读到自己
那两行字。1.0 之后边缘仍有 8px 羽化，不会切出生硬的直角。

删掉面板外面那圈光晕。

面板外原本还套了一圈 `_notice_glow_bitmap`，与四周框光是同一套蓝色，屏幕上
同时有两层同类光。实测面板区蓝通道均值：两层 74.9 → 只有面板 49.3，光晕自己
贡献约 22。框光承担「AI 在控」的主信号，面板只负责说按什么键接管。
`_notice_glow_bitmap` 函数留着（预览图和几何测试还用），实时指示器不再调它。

面板字体从等线换成思源黑体（Noto Sans SC）。（视觉）

等线 Bold 的横画偏粗、竖画偏细，28px 下笔画边缘发硬，中文的「口」部框架
（正在、这台）显得局促；英文字母又偏窄，「AI」后面会留一块不自然的空隙。
雅黑 Bold 反过来，太粗，深色底上笔画粘连，19px 的提示行尤其发糊。
思源黑体笔画粗细均匀，19px 上依然清晰（字面比雅黑略小、留白更多）。

标题 `Noto Sans SC Medium` 28 → 30px（思源字面小一圈，30 才回到原来的视觉高度），
提示行维持 19px，两者差 11px，层级比原来的 9px 更清楚。回退链
思源 → 等线 → 雅黑 → 黑体，保证没装思源的机器也能出字。

自检加了三类检查，都是「改对了也看不出来」的坑：

- `command` 不许是绝对路径、`--from` 必须钉版本；
- 工具数必须是 8，9 个旧工具名一个都不许重现；
- `control_policy.py` 必须覆盖全部 8 个工具。

### 这一版没做成的事

写清楚，免得下次又去试一遍。

`ConnectToShadowSession`（shadow 会话接入）。 序列是完整实现的：
`WTSIsChildSessionsEnabled` → `WTSEnableChildSessions` → `Disconnect` 预热 →
`AllowPromptingForCredentials(false)` → `put ConnectToShadowSession` → 回读确认，
每一步都打 hr 值。但本机拿不到。 `C:\Windows\System32\mstscax.dll`
（10.0.19041.4522，Win10 19045）里按 ASCII / UTF-16 双格式搜索，
`ConnectToShadowSession` 与 `EnableChildSessions` 各 0 次命中，只有
`ConnectToChildSession`；两者都返回 `0x8000FFFF`（E_UNEXPECTED = 属性名不认）。
豆包能用大概是因为它那边的 mstscax 更新（Win11），或自带了一份。
失败时自动回落 child，并在就绪文件里记录实际接入方式。child 路径一行未动。

`IMsRdpInputSink`。 没做。vtable 顺序无公开头文件可确认，且本机 mstscax
版本已证明落后于豆包，该接口大概率不在。

注入式代理 DLL。 没做，这台机器没有编译器。`guard` 用 HKCU Run 键
走了一条等价且更轻的路（见上文），不需要编译。

### 分发（2026-11-26）

同版本号，不涉及代码改动，只记「这个包到过哪些地方」。

已收录：

- [awesome-dsh-plugin](https://awesome-dsh-plugin.com/p/forkgo430/dsh-gui-forkgo--dsh-bundle/) ， 母索引，PR #18828 已合并
- `dsh-plugin-catalog`（同一个索引的 npm 镜像，Discover 默认源），条目在 `index.json` 里，`source.type: npm`
- [dshmarketplace.dev](https://dshmarketplace.dev/api/v1/plugins?q=dsh-gui-forkgo) ， `inRegistry: true`，安装命令 `dsh plugin --profile web add dsh-gui-forkgo`

挂着的： dsh-community-plugins #266、dsh-plugin-radar #2106、dsh.so（已入库待合并）。

没成的： dshworks/awesome-dsh-plugins（`data/plugins.json` 太大，两次都没写进去）。

未动但已加进工作区： `dsh-bundle/LICENSE` + `files` 加 `"LICENSE"`。
dsh.so 的硬检查要求 tarball 里带许可文件，1.3.1 的包里没有，下次发版生效。


## 1.2.2

修四个实测发现的 bug。前两个是严重的资源问题。

> 注意：npm 上的 1.2.2 只有前三条修复。
> 第四条（智能体空闲自动交还）是 npm 审核期间补的，当时 1.2.2 已经在暂存队列里
> 不能覆盖，所以只进了本地和 GitHub，没进 npm。版本号相同但内容不同。
> 要完整功能请从本地目录或 GitHub 装。

### 修复

智能体忘了 `release()`，叠加层会一直挂在屏幕上。（仅本地/GitHub）

实测踩到：智能体跑完一轮对话没交还控制权，四周蓝光和顶部提示面板在屏幕上挂了
七十多分钟，用户以为程序卡死。

`idle_timeout_seconds`（默认 10 秒）管的是反方向，用户空闲多久后 AI 才被允许
接管。对「AI 拿到控制权后就不管了」没有任何约束，`_deadline` 也只是 1 秒级的输入
抑制心跳，不是交还超时。

现在加了 `agent_idle_release_seconds`（默认 120 秒）：每次 AI 动作刷新活动时间，
watchdog 每轮检查，超时就自动 `ready` 并通知界面撤掉叠加层。实测 200 秒无动作
触发交还，10 秒不触发。

`IsolatedSession` 的 `stop` 只关宿主，不注销会话。

这是最严重的一个。`stop` 写个停止标记让 RDP 宿主断开，然后看「会话里还有没有
active 的 explorer」，宿主一断，会话变 `disconnected`，这个判断立刻不满足，
于是报「子会话已关闭」并返回 `ok: true`。

但会话根本没死：`explorer`、`dwm`、`csrss`、`rdpclip` 三十多个进程还在跑，
每个占几百 MB。而且杀 explorer 三秒就自动重启，因为那是个完整的登录会话。

后果是反复 start/stop 会不断堆积孤儿会话。

现在 `stop` 走三步：让宿主断开 → 调 `WTSLogoffSession` 注销每个子会话 →
等会话从列表里真的消失。实测：

```
修复前  stop 返回 ok:true，会话 4 仍有 31 个进程
修复后  start 17.4s 建出 session 6（21 进程）
        stop 1.6s，消息「子会话已注销：[6]」
        会话彻底消失，零残留
```

`Screenshot` 交还控制权后返回带光晕的旧帧。

控制权在 AI 手上时，四周渐变光和顶部提示面板会画进截图；`release` 后那些装饰
消失，但帧哈希缓存还留着上一帧。下次截图如果画面碰巧命中旧帧，就会把带光晕的
旧图当成当前画面返回，看起来像光效卡死了。

第一次修的时候把清理放在 `if changed:` 里面，条件是 `state == "ai"`。实测发现
`release()` 被调用时 state 往往是 `unavailable` 或已经是 `ready`，changed 为
False，清理被跳过，而用户正是在这时候看到旧图。现在改成无条件执行，清一次
字典没有代价。实测 `cached_regions` 从 1 变成 0。

`VirtualDesktop` 的 index 编号不一致。

`list` 返回的 index 是 `range()` 给的 0 起，而 `target` 参数按 1 起解析。
「列表里第 1 个」和「target=1」指的不是同一个桌面，传错一次就把窗口挪到别处。

现在统一 1 起。同时修掉两处跟着 `+1` 的地方（错误提示里的桌面列表、
`windows` 动作返回的 `desktop_index`），否则会多算一次。实测 `index=1` 与
`_resolve(1)` 拿到同一个桌面。

### 顺带

`control.py` 加了 logger（之前没有，清缓存失败时无处记录）。

## 1.2.1

修 npm 包的污染。

### 修复

1.2.0 的包里混进了 83 个 `.pyc`。 它们散布在 `vendor/windows-mcp/` 下的
12 个 `__pycache__` 目录里，一共 1.6 MB。这不只是体积问题：`.pyc` 是 CPython 3.14
的字节码，用户环境如果是别的 Python 版本，这些陈旧字节码可能让导入出错。

根因是 npm 的优先级：`files` 字段 > `.npmignore` > `.gitignore`。
`dsh-bundle/package.json` 里 `files` 写了 `"vendor"`，npm 就把整个目录原样装进去，
`.gitignore` 里那条 `__pycache__/` 根本没被读到。

修法是在 `files` 里加排除条目：

```json
"files": [
  "vendor",
  "!vendor/**/__pycache__",
  "!vendor/**/*.pyc",
  "!vendor/**/*.pyo",
  ...
]
```

效果：

| | 1.2.0 | 1.2.1 |
|---|---|---|
| 包大小 | 925.8 kB | 317.9 kB |
| 解压后 | 3.0 MB | 1.4 MB |
| 文件数 | 187 | 104 |
| `.pyc` | 83 | 0 |

对了功能没影响，只是包干净了。另外补了一份 `.npmignore` 说明为什么它在这个包里
不生效，免得后来人以为改了它就能排掉文件。

## 1.2.0

新增独立子会话（Child Session）能力：AI 在另一个桌面里干活，不抢用户的鼠标键盘。
工具从 23 个压到 15 个。

### 新增

- `IsolatedSession` 工具。六个动作：
  - `status`：查当前能力，子会话状态、已存凭据、内置脚本运行时、能不能建会话
  - `setup`：弹 Windows 标准凭据框，用户输一次密码，`CryptProtectData` 加密后存进
    凭据管理器 `dsh-gui/Session`。之后不再问
  - `start`：起一个常驻宿主进程建子会话（默认 1280×720），等
    `explorer.exe` 出现才算就绪。实测 4.8 秒就绪，会话 `active`、协议 RDP。
    宿主是独立进程，插件重载不影响它，子会话的存活就绑在它身上
  - `stop`：让宿主断开，子会话随之销毁。实测 1.5 秒
  - `inject`：把 DLL 注入到子会话的 `explorer.exe`（同用户进程不需要
    `SeDebugPrivilege`）
  - `forget`：删掉存下的凭据

- `desktop/child_session.py` 模块。三条路线的实现与探测：
  - RDP 子会话：`ConnectToChildSession` + `ClearTextPassword`（实测 16 秒登录完成，
    `explorer.exe` 出现，会话 `Active`、协议 RDP、同一用户）
  - 注入：`OpenProcess` → `VirtualAllocEx` → `WriteProcessMemory` →
    `CreateRemoteThread(LoadLibraryW)`（实测在 283 个模块中确认新模块加载）
  - 脚本沙箱探测：找机器上已装的 node / python / pwsh，这条不需要密码

- `desktop/frame_cache.py`：帧哈希去重 + 暖 worker。
  - 帧哈希用来跳过重复帧的编码开销。1080p 实测 3.10ms（优化前 37.65ms）
  - 暖 worker 后台每 2s 空转截图，把 DWM flush / DXGI 枚举 / 相机对象保持热态，
    省掉第一次点击时几百毫秒的冷启动
  - 状态通过 `ControlStatus` 的 `capture` 字段暴露

### 变更

- 工具 23 → 15。合并方式是不重写实现、只剥装饰器再套分发器：
  - `Click` / `Type` / `Scroll` / `Move` / `Shortcut` / `Wait` / `WaitFor`
    → 合并为 `Input`（`action` 分发）
  - `MultiSelect` / `MultiEdit` → 并入 `Input`
  - `CaptureStats` 的内容 → 并入 `ControlStatus` 的 `capture` 字段
  - 7 个实现函数一行未改，只是外面套了层壳

- 屏幕提示面板字体换等线。原先是微软雅黑 Bold 24px，中文笔画发虚发灰；
  现在 `Dengb.ttf` 28px（标题）/ `Deng.ttf` 19px（正文），面板不透明度
  0.80 → 0.88。面板 398×112 → 424×118。本机 412 个字体里逐套渲染对比后选定。

### 常驻宿主

子会话的存活绑在 RDP 控件所在的进程上，控件所在的进程一退，会话立刻
`Disconnected`。所以 `start` 会起一个独立的 PowerShell 宿主进程
（`desktop/host_rdp.ps1`），由它持有 ActiveX 并跑消息泵。

关键设计：

- 宿主窗口挪到屏幕外 `(-32000, -32000)`，`ShowInTaskbar = false`，
  用户看不见它
- 宿主和插件是两个进程，插件重载 / 重启都不影响子会话
- 通过两个文件通信：`%TEMP%\dsh-gui-host-ready.txt`（就绪信号）、
  `%TEMP%\dsh-gui-host-stop.txt`（停止信号）
- 宿主自检连接状态，断了就自己退；最长存活 8 小时兜底

一个修过的坑：`find_child_explorer()` 一开始只看「会话里有没有
explorer.exe」，结果断开的会话（`state=4`）里 explorer 进程还在，
被误判成宿主在跑。现在要求会话状态必须是 `active` 或 `connected`。

### 为什么凭据要问用户一次

豆包工作（DoubaoWork）的做法是：从凭据管理器读一条已有的密码，用自定义的
AES-256 + SHA-512 方案解密，再通过命名管道明文发给 helper 进程。它从来不问用户。

我们不照抄这一点。 那条凭据是用户机器上现成的 Windows 密码，换台机器就不存在。
我们的做法是把同样的技术链路拆开，只替换凭据来源：

```
首次运行 → CredUIPromptForWindowsCredentials（Windows 标准框）
        → CryptProtectData（标准 DPAPI，本用户跨进程可解）
        → CredWriteW("dsh-gui/Session")
每次运行 → CredReadW + CryptUnprotectData → LogonUserW(INTERACTIVE) → primary token
```

存的是标准 DPAPI blob，不是自定义方案，便于调试和迁移。

### 已知约束

- 子会话的存活绑在 RDP 宿主进程上。宿主一退，会话立刻 `Disconnected`。
  `start` 动作起的那个宿主就是干这个的，它是独立进程，插件重载不影响它。
- 一个系统同一时刻只能有一个活动子会话（微软文档）。
- `CreateProcessAsUser` 在本机不可用：缺 `SeAssignPrimaryToken`、`SeIncreaseQuota`、
  `SeTcb` 三个特权。所以走注入，不走新建进程，这也是豆包的做法。
- 能用 UIA 控件模式完成的操作本来就不动真实指针，应优先走那条路；
  子会话只解决 canvas / 自绘界面这类 UIA 覆盖不到的场景。

### 工程记录

调查与实测的完整过程记在 `docs/虚拟桌面计划.md`，包括：
- 微软文档说的「自动登录」在 PIN 登录的机器上不成立（未记录的第三个例外）
- `pip_main.exe` 的 IAT 精确解析（`LogonUserW` 在、`CredReadW` 不在）
- 账户锁定策略实测（10 次 / 600 秒）与批量验证的血泪教训
- 纯 Python 手工构造合法 PE 的方法（转发 DLL、最小可注入 DLL，都不需要编译器）
- `premultiplied_bgra()` 返回 BGRA 而不是 RGBA，预览时要把 R/B 换回来

## 1.1.1

包名去掉假 scope，改为无 scope 裸包名；按多面手的方式立项目。

### 变更

- 包名 `@local/gui` → `dsh-gui-forkgo`。`@local` 不是真 scope，npm 上根本没有这个组织，
  纯粹是「本地私有包」的占位写法，好处是不与任何真包冲突，代价是永远发不出去。
  与「WPS 多面手」`dsh-multitool` 同为无 scope 裸包名。
  `forkgo` 后缀是因为 `dsh-gui` 已被 Caxson 预留（0.0.1，占名不发布，走 GitHub Releases）。
- 项目结构改为 monorepo：根目录放文档与许可，`dsh-bundle/` 放可安装的 bundle，
  与 `wps-multitool-mcp/dsh-bundle/` 同构。
- `dsh-bundle/package.json` 去掉 `exports`。上游保持无 `exports` 字段时整包可访问，
  patch 里的 `createRequire.resolve('<包名>/package.json')` 反而不用额外放行；
  有 `exports` 就必须把 `'./package.json'` 列进去，否则 `ERR_PACKAGE_PATH_NOT_EXPORTED`。
- 补 `repository` / `homepage` / `bugs` / `keywords` / `engines`，对齐多面手的元数据形状。

### 修复

- `PYTHONPATH` 从写死绝对路径改成 `!!js` 反解。原来写的是本机
  `D:\EAGENT\DSH G1\bundles\windows-mcp-src`，别人 clone 下来装，这个目录不存在，
  而 dsh 不会报错，它会静默落回 PyPI 上游，于是 `VirtualDesktop` 消失、屏幕提示
  变回英文，看起来像功能没做。现在是「本包位置 + `vendor/windows-mcp`」。
- 源码树随包发布，放在 `dsh-bundle/vendor/windows-mcp/` 并写进 `files`。
  之前它在本仓外面，npm pack 和 DSH 安装都不会带上。上游 MIT，
  版权声明随附在 `vendor/windows-mcp/LICENSE-upstream.md`。
- `selftest.js` 不再从 patch 正则抠 `PYTHONPATH`（那已经是个表达式），
  改为直接验 `vendor/` 目录本身；同时 `uvx` 的位置改成先查 PATH、再试常见安装点，
  不再写死 `C:\Users\金东权\...`。
- README 按去 AI 味的规则重写了一遍。保留全部数字、限制与结论，删掉没有信息量的
  装饰性排版、自我评价式小标题和反复用破折号制造的节奏。

## 1.1.0

（未单独发布，改动并入 1.1.1 的项目化）

- 加 `skills/gui-desktop/SKILL.md`，按多面手「薄壳包 + 外部 MCP + 一份 SKILL.md」补齐第三样。
- `cordis.patch.yml` 按 id 整行覆盖 `skill-filesystem`，`customSkillDirs` 追加本包 `skills/`。
- 加 `selftest.js`：验结构、技能 frontmatter、连接层三件事。


## 1.1.0

（未单独发布，改动并入 1.1.1 的项目化）

- 加 `skills/gui-desktop/SKILL.md`，按多面手「薄壳包 + 外部 MCP + 一份 SKILL.md」补齐第三样。
- `cordis.patch.yml` 按 id 整行覆盖 `skill-filesystem`，`customSkillDirs` 追加本包 `skills/`。
- 加 `selftest.js`：验结构、技能 frontmatter、连接层三件事。

## 1.0.0

首次落仓。

### 新增

- `VirtualDesktop` 工具：8 个 action。上游 `windows_mcp/vdm/core.py` 写好了全套
  虚拟桌面 COM 封装，但只在 `desktop/service.py:1416` 用来过滤窗口列表，
  21 个 MCP 工具里没有一个暴露它。
- 屏幕提示改中文：蓝光边框 + 顶部面板 + 接管确认框，全部来自本包。
  `AI is controlling this computer` → `AI 正在控制这台电脑`。
- 字号压小：上游 `range(24,7,-1)` 在 1920 屏上取 24 → 标题 32px、面板 500×160
  （占屏 26%×15%），像弹窗。上限改 16 → 标题 24px、面板 398×114（占屏 21%×11%）。

### 修复

- 上游封装的静默失败：`switch_desktop` / `remove_desktop` / `move_window_to_desktop`
  出错只 `logger.error` 然后 `return None`，工具拿不到失败信号只能报成功。
  改为「解析 → 直接调 internal manager → 重读状态 → 对不上就抛」。
- 线程亲和：`vdm.core` 的 manager 是 thread-local，`VirtualDesktopManagerInternal`
  属于 explorer.exe 的 apartment，而 MCP 同步工具体默认走 `asyncio.to_thread` 会散开。
  自持 STA 线程跑全部 COM，且故意不用 UIA worker，一次慢 `WaitFor`
  不该把切换桌面排在后面。
- create 的返回名：上游无名字时返回 `get_all_desktops()[-1]["name"]`，
  押「新的排最后」。改为一律按 GUID 回查。
- 中文字体：`seguisb.ttf` / `segoeui.ttf` 没有汉字，直接换文案会出一排方框。
  标题 `msyhbd → Dengb → simhei → 西文`，正文 `msyh → Deng → simsun → 西文`；
  接管框走 Tk `font.families()` 探测。
- 快捷键黑底间距：原来紧贴「接管」只隔 1px，现两侧各留 8px。

### 已确认的本机限制（Windows 10 19045）

- 无 `SetName`：vtable 里没有该方法，命名是 Win11 22000+ 能力。
- `CreateDesktopW` 不自动切换（Win11 会）。
- `MoveWindowToDesktop` 对本进程之外的窗口一律 `E_ACCESSDENIED`。
