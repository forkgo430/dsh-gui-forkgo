/**
 * dsh-gui-forkgo 自检：结构 + 技能 + 宿主问答卡 + Rust 内核连接与冒烟。
 *
 * 用法：
 *   node selftest.js              # 全跑（会真起一次 bin/dsh-gui-core.exe）
 *   node selftest.js --no-connect # 只验结构、技能、文档与源码
 *
 * 不依赖 dsh、不依赖 Python/uv。失败 exit 1。
 */

import { existsSync, readFileSync, readdirSync, statSync, mkdtempSync, rmSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';

const HERE = dirname(fileURLToPath(import.meta.url));
const NO_CONNECT = process.argv.includes('--no-connect');
export const EXPECTED_TOOL_COUNT = 10;
const EXPECTED_TOOLS = [
  'ControlStatus', 'Screen', 'Input', 'Programs', 'System',
  'Scrape', 'VirtualDesktop', 'IsolatedSession', 'Window', 'Script',
];
const OLD_TOOL_NAMES = [
  'Snapshot', 'Screenshot', 'DisplayInventory', 'App', 'Process',
  'PowerShell', 'FileSystem', 'Registry', 'Clipboard',
];

let failed = 0;
const ok = (msg) => console.log(`  ✓ ${msg}`);
const bad = (msg) => { failed++; console.error(`  ✗ ${msg}`); };
const note = (msg) => console.log(`  · ${msg}`);
const read = (p) => readFileSync(p, 'utf8');

// ---------------------------------------------------------------- 1. 结构

console.log('结构：');

const pkg = JSON.parse(read(join(HERE, 'package.json')));
const rootPkg = JSON.parse(read(join(HERE, '..', 'package.json')));

if (pkg.version === '2.2.2' && rootPkg.version === '2.2.2') ok('版本号 2.2.2（根与 bundle 一致）');
else bad(`版本不一致：bundle=${pkg.version} root=${rootPkg.version}`);

if (pkg.dsh?.bundle?.patch === './cordis.patch.yml') ok('package.json 声明了 dsh.bundle.patch');
else bad(`dsh.bundle.patch 不对：${JSON.stringify(pkg.dsh?.bundle?.patch)}`);

if (pkg.author) ok(`author = ${pkg.author}`); else bad('缺 author');
if (pkg.license) ok(`license = ${pkg.license}`); else bad('缺 license');

if (pkg.exports && !pkg.exports['./package.json']) bad("有 exports 但没暴露 './package.json'");
else if (pkg.exports) ok("exports 暴露了 './package.json'");
else ok('无 exports 字段');

if (Array.isArray(pkg.os) && pkg.os.includes('win32')) ok(`os 限定：${pkg.os.join(', ')}`);
else bad(`package.json 没声明 "os": ["win32"]（当前：${JSON.stringify(pkg.os)}）`);

if (pkg.engines?.dsh === '>=0.2.0 <0.4.0-0') {
  ok(`engines.dsh 覆盖 0.3 且排除 0.4 预发布：${pkg.engines.dsh}`);
} else {
  bad(`engines.dsh 应为 >=0.2.0 <0.4.0-0（当前：${JSON.stringify(pkg.engines?.dsh)}）`);
}

if (pkg.dsh?.manifestVersion === 1) ok('dsh.manifestVersion = 1');
else bad('缺 dsh.manifestVersion: 1');
if (Array.isArray(pkg.dsh?.bundle?.platforms) && pkg.dsh.bundle.platforms.includes('win32')) {
  ok(`dsh.bundle.platforms = ${pkg.dsh.bundle.platforms.join(', ')}`);
} else bad('缺 dsh.bundle.platforms: ["win32"]');

for (const entry of pkg.files ?? []) {
  if (entry.startsWith('!')) continue;
  if (!existsSync(join(HERE, entry))) bad(`files 列了不存在的条目：${entry}`);
}
ok('files 的正向条目都在');

if ((pkg.files ?? []).includes('LICENSE') && existsSync(join(HERE, 'LICENSE'))) ok('LICENSE 在 files 里且存在');
else bad('LICENSE 没进 files 或文件不在');
if ((pkg.files ?? []).includes('NOTICE.md') && existsSync(join(HERE, 'NOTICE.md'))) ok('NOTICE.md 在 files 里且存在');
else bad('NOTICE.md 没进 files 或文件不在');

const exePath = join(HERE, 'bin', 'dsh-gui-core.exe');
if ((pkg.files ?? []).includes('bin/dsh-gui-core.exe')) ok('bin/dsh-gui-core.exe 在 files 里');
else bad('内核可执行文件没进 files，发布包不会带内核');
if (existsSync(exePath)) {
  const size = statSync(exePath).size;
  if (size > 300 * 1024 && size < 3 * 1024 * 1024) ok(`bin/dsh-gui-core.exe 存在（${(size / 1024).toFixed(0)} KB）`);
  else bad(`bin/dsh-gui-core.exe 大小异常：${size} 字节`);
} else bad('bin/dsh-gui-core.exe 不存在');

if ((pkg.files ?? []).some((entry) => entry === 'assets' || entry.startsWith('third_party') || entry === 'launcher.cjs')) {
  bad('files 里还带着旧 Python/assets 分发项');
} else ok('发布包不携带旧 Python 与字体资源');

// 备份文件与旧字节码残留（跳过依赖与 Rust 构建输出）
const strays = [];
const walk = (dir, depth) => {
  if (depth > 6) return;
  for (const d of readdirSync(dir, { withFileTypes: true })) {
    if (['node_modules', '__pycache__', 'target', 'third_party', '.git'].includes(d.name)) continue;
    const full = join(dir, d.name);
    if (d.isDirectory()) walk(full, depth + 1);
    else if (/\.(bak|old)(\.|[-0-9]|$)/i.test(d.name)) strays.push(full.slice(HERE.length + 1));
  }
};
walk(HERE, 0);
if (strays.length) bad(`包里夹带备份文件：${strays.join(', ')}`);
else ok('没有 .bak / .old 残留');

// 对外描述的红线：不出现内部 build 号、负面未验证表述和旧依赖要求
const shippedDocs = [
  'package.json', 'README.md', 'docs/DETAIL.md', 'locale/zh.json', 'locale/en.json',
  'skills/gui-desktop/SKILL.md',
];
const forbidden = ['190' + '45', '十有' + '八九', '没' + '实测', '没有' + '实测', '需要 uv', 'Requires uv'];
const hits = [];
for (const rel of shippedDocs) {
  const text = read(join(HERE, rel));
  for (const kw of forbidden) if (text.includes(kw)) hits.push(`${rel}: ${kw}`);
}
if (hits.length) bad(`对外文案出现禁用表述：${hits.join('、')}`);
else ok('对外文案没有 build 号、负面表述和旧依赖要求');

const zhMeta = JSON.parse(read(join(HERE, 'locale/zh.json'))).meta ?? {};
const zhDesc = zhMeta.description ?? '';
const zhNeed = [['仅 Windows', '平台'], ['Rust', '内核'], ['PowerShell', '命令权限'], ['注册表', '注册表权限'], ['进程', '进程权限']];
const zhMiss = zhNeed.filter(([kw]) => !zhDesc.includes(kw)).map(([, label]) => label);
if (zhMiss.length) bad(`商店描述缺项：${zhMiss.join('、')}`);
else ok('商店描述写清了平台、内核与高权限行为');
if (pkg.description?.includes('10 个 MCP 工具')) ok('package.json 描述保留 10 个 MCP 工具口径');
else bad('package.json 描述缺少「10 个 MCP 工具」');

// ------------------------------------------------------------ 2. 补丁配置

console.log('补丁配置：');

const patchPath = join(HERE, 'cordis.patch.yml');
const patch = existsSync(patchPath) ? read(patchPath) : '';
if (!patch) bad('cordis.patch.yml 不存在');
else {
  for (const [needle, label] of [
    ["name: '@deepseek-ai/dsh-mcp-client'", '挂了 MCP 客户端'],
    ['serverName: gui', 'serverName = gui（前缀 mcp__gui__*）'],
    ['- id: gui-skill-filesystem', '技能扫描根用独立行 ID'],
  ]) {
    if (patch.includes(needle)) ok(label); else bad(`patch 里缺：${label}`);
  }
  if (/^- id: skill-filesystem\s*$/m.test(patch)) bad('patch 覆盖了宿主的 skill-filesystem');
  else ok('没有覆盖宿主 skill-filesystem');
  if (/^- id: tool-skill\s*$/m.test(patch)) bad('patch 覆盖了宿主的 tool-skill');
  else ok('没有覆盖宿主 tool-skill');
  const provider = patch.match(/^\s*providerName:\s*['"]?([A-Za-z0-9_-]+)['"]?\s*$/m)?.[1] ?? '';
  if (provider && provider !== 'filesystem') ok(`技能 provider 另起名字：${provider}`);
  else bad(`技能 provider 名是 ${JSON.stringify(provider)}`);
  if (/args:\s*\n\s*-\s*['"]?\.\.?\//.test(patch)) bad('args 里有相对路径');
  else ok('args 里没有相对路径');
  if (/^\s*failOnStartupError:\s*false\s*$/m.test(patch)) ok('failOnStartupError = false');
  else bad('patch 里找不到 failOnStartupError: false');
  const cmd = patch.match(/^\s*command:.*$/m)?.[0] ?? '';
  if (/^\s*command:\s*['"]?[A-Za-z]:[\\/]/.test(cmd)) bad('command 写死了绝对路径');
  else if (/^\s*command:\s*!!js/.test(cmd)) ok('command 由 !!js 解析（可移植）');
  else bad('patch 里找不到 !!js command');
  if (patch.includes('dsh-gui-core.exe')) ok('command 指向 bin/dsh-gui-core.exe');
  else bad('command 没指向 bin/dsh-gui-core.exe');
  if (patch.includes('bin') && patch.includes("'bin'")) ok('command 拼接 bin 目录');
  else bad('command 没拼接 bin 目录');
  if (/\b(PYTHONPATH|PYTHONUTF8|PYTHONIOENCODING|ELECTRON_RUN_AS_NODE|GUI_UV|uv run)\b/.test(patch)) bad('patch 仍残留 Python/uv 启动配置');
  else ok('patch 不依赖 Python/uv');
}

// ------------------------------------------------------------ 3. Rust 源码

console.log('Rust 内核：');

const rustDir = join(HERE, 'rust');
const cargoPath = join(rustDir, 'Cargo.toml');
if (existsSync(cargoPath)) {
  const cargo = read(cargoPath);
  if (/^version\s*=\s*"2\.2\.2"/m.test(cargo)) ok('Cargo.toml 版本 2.2.2');
  else bad('Cargo.toml 版本不是 2.2.2');
  if (/opt-level\s*=\s*"z"/.test(cargo) && /lto\s*=\s*true/.test(cargo)) ok('release 配置开启体积优化');
  else bad('release 配置没有体积优化');
  if (/^\s*(windows|windows-sys|windows-sys64)\s*=/m.test(cargo)) bad('Cargo.toml 引入了 windows crate（本机工具链链接不了）');
  else ok('没有引入 windows crate（手写 FFI）');
} else bad('rust/Cargo.toml 不存在');

const rustModules = [
  'main.rs', 'win.rs', 'state.rs', 'tools/mod.rs', 'tools/control.rs', 'tools/input.rs',
  'tools/programs.rs', 'tools/screen.rs', 'tools/system.rs', 'tools/scrape.rs',
  'tools/vdesk.rs', 'tools/isolated.rs', 'tools/window.rs', 'tools/script.rs',
];
const missingModules = rustModules.filter((m) => !existsSync(join(rustDir, 'src', m)));
if (missingModules.length) bad(`Rust 模块缺失：${missingModules.join(', ')}`);
else ok(`Rust 源码模块齐全（${rustModules.length} 个文件）`);

for (const asset of ['host_rdp.ps1', 'guard_in_session.ps1']) {
  if (existsSync(join(rustDir, 'assets', asset))) ok(`内嵌资源 ${asset} 存在`);
  else bad(`内嵌资源 ${asset} 缺失`);
}

if (existsSync(join(rustDir, 'src', 'main.rs'))) {
  const mainText = read(join(rustDir, 'src', 'main.rs'));
  const missingTools = EXPECTED_TOOLS.filter((t) => !mainText.includes(`"${t}"`));
  if (missingTools.length) bad(`main.rs 缺工具注册：${missingTools.join(', ')}`);
  else ok('main.rs 注册了 10 个工具');
  if (/const VERSION:\s*&str\s*=\s*"2\.2\.2"/.test(mainText)) ok('serverInfo 版本 2.2.2');
  else bad('serverInfo 版本不是 2.2.2');
  if (['window_closed', 'element_gone', 'process_exited', '"process"'].every((k) => mainText.includes(k))) ok('Input wait_for 参数表包含窗口关闭、元素消失、进程退出与 process 字段');
  else bad('Input wait_for 参数表缺少新等待条件或 process 字段');
  const winText = read(join(HERE, 'rust', 'src', 'win.rs'));
  if (winText.includes('mouse_move_smooth') && winText.includes('mouse_drag_path') && winText.includes('ease_in_out_cubic')) ok('鼠标移动与拖拽使用平滑轨迹');
  else bad('鼠标平滑轨迹实现缺失');
  if (mainText.includes('in_rx') && mainText.includes('catch_unwind') && mainText.includes('out_tx')) ok('内核采用读/执行/写分离线程并捕获 panic');
  else bad('内核线程模型或 panic 兜底缺失');
  const oldInMain = OLD_TOOL_NAMES.filter((t) => new RegExp(`"name":\\s*"${t}"`).test(mainText));
  if (oldInMain.length) bad(`main.rs 仍有旧工具名：${oldInMain.join(', ')}`);
  else ok('没有旧 Python 工具名');
}
if (existsSync(join(rustDir, 'src', 'tools', 'window.rs'))) {
  const winText = read(join(rustDir, 'src', 'tools', 'window.rs'));
  if (winText.includes('app-consent.json')) ok('Window 读取共享授权表 app-consent.json');
  else bad('Window 没有接授权表 app-consent.json');
  if (winText.includes('authz_gate') && winText.includes('gui_app_access')) ok('Window 默认拒绝并引导 gui_app_access');
  else bad('Window 授权门不完整');
  if (!/"grant"\s*=>/.test(winText) && !winText.includes('action=\\"grant\\"') && winText.includes('只能由宿主 gui_app_access 问答卡确认')) ok('Window 无模型侧授权捷径，仅保留宿主问答卡路径');
  else bad('Window 仍保留模型侧 grant 入口或提示');
} else bad('tools/window.rs 不存在');
if (existsSync(join(rustDir, 'src', 'tools', 'control.rs'))) {
  const ctlText = read(join(rustDir, 'src', 'tools', 'control.rs'));
  if (ctlText.includes('ensure_control') && ctlText.includes('message_box_yes_no_timeout') && ctlText.includes('CONSENT_TIMEOUT_MS')) ok('ControlStatus/Input 接管前确认门带超时');
  else bad('ControlStatus 接管确认门缺失');
  if (ctlText.includes('mark_released') && ctlText.includes('consent_trusted = false')) ok('交还/接管回收会清掉信任状态');
  else bad('控制权回收没有清信任状态');
  if (ctlText.includes('control-consent.json') && ctlText.includes('CONSENT_TTL_MS') && ctlText.includes('DSH_GUI_CONTROL_CONSENT_FILE')) ok('接管授权持久化带 TTL 与测试路径覆盖');
  else bad('接管授权持久化缺失');
  if (ctlText.includes('记住 60 分钟') && ctlText.includes('重启插件仍然有效')) ok('键鼠接管弹框明确说明 60 分钟持久化');
  else bad('键鼠接管弹框未说明 60 分钟持久化');
} else bad('tools/control.rs 不存在');
if (existsSync(join(rustDir, 'src', 'tools', 'script.rs'))) {
  const scriptText = read(join(rustDir, 'src', 'tools', 'script.rs'));
  if (['Stmt::If', 'Stmt::For', 'Stmt::While', 'Stmt::Def', 'invoke_func'].every((k) => scriptText.includes(k))) ok('Script 控制流实现齐全（分支/循环/函数）');
  else bad('Script 控制流实现不完整');
} else bad('tools/script.rs 不存在');
if (existsSync(join(rustDir, 'src', 'tools', 'isolated.rs'))) {
  const isoText = read(join(rustDir, 'src', 'tools', 'isolated.rs'));
  if (['CreateRemoteThread', 'WriteProcessMemory', 'module_loaded', 'can_inject'].every((k) => isoText.includes(k))) ok('IsolatedSession 跨会话注入实现存在');
  else bad('IsolatedSession 注入实现不完整');
} else bad('tools/isolated.rs 不存在');
if (existsSync(join(rustDir, 'src', 'win.rs'))) {
  const winText = read(join(rustDir, 'src', 'win.rs'));
  if (winText.includes('keyboard_is_physical') && winText.includes('mouse_is_physical') && winText.includes('HOOKS_READY')) ok('键鼠收回钩子带物理输入过滤与就绪等待');
  else bad('键鼠收回钩子实现不完整');
  if (winText.includes('ClipboardRead') && winText.includes('paste_text') && winText.includes('message_box_yes_no_timeout')) ok('剪贴板格式保护与独立线程超时弹窗实现存在');
  else bad('剪贴板保护或超时弹窗实现不完整');
  if (winText.includes('close_message_box') && winText.includes('SendMessageTimeoutW') && winText.includes('IDNO')) ok('超时确认框使用同步消息关闭，避免残留堆叠');
  else bad('超时确认框关闭逻辑不完整');
} else bad('win.rs 不存在');

// ---------------------------------------------------------------- 4. 技能

console.log('技能：');

const skillsRoot = join(HERE, 'skills');
if (!existsSync(skillsRoot)) bad('skills/ 不存在');
else {
  const dirs = readdirSync(skillsRoot, { withFileTypes: true }).filter((d) => d.isDirectory());
  if (!dirs.length) bad('skills/ 下没有子目录');
  for (const d of dirs) {
    const md = join(skillsRoot, d.name, 'SKILL.md');
    if (!existsSync(md)) { bad(`${d.name}/SKILL.md 不存在`); continue; }
    const text = read(md);
    const fm = /^---\r?\n([\s\S]*?)\r?\n---/.exec(text);
    if (!fm) { bad(`${d.name}: SKILL.md 没有 YAML frontmatter`); continue; }
    const name = /^name:\s*(.+)$/m.exec(fm[1])?.[1]?.trim();
    const desc = /^description:\s*(.+)$/m.exec(fm[1])?.[1]?.trim();
    if (name && /^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(name)) ok(`${d.name}: name = ${name}（kebab-case 合规）`);
    else bad(`${d.name}: name 不合规：${name ?? '(缺失)'}`);
    if (name && name !== d.name) bad(`${d.name}: name(${name}) 与目录名不一致`);
    else if (name) ok(`${d.name}: name 与目录名一致`);
    if (desc && desc.length > 20) ok(`${d.name}: description ${desc.length} 字`);
    else bad(`${d.name}: description 缺失或过短`);
  }
  const skillText = read(join(skillsRoot, 'gui-desktop', 'SKILL.md'));
  if (skillText.includes('version: "2.2.2"')) ok('gui-desktop 技能版本 2.2.2');
  else bad('gui-desktop 技能版本不是 2.2.2');
  if (/^x/.test(skillText)) note('unreachable');
  for (const stale of ['windows_mcp/windows_mcp', 'third_party/windows_mcp', 'RuntimeId', 'control_overlay_art.py']) {
    if (skillText.includes(stale)) bad(`SKILL.md 仍引用旧实现：${stale}`);
  }
}

// ------------------------------------------------------------ 5. 宿主提问卡

console.log('宿主提问卡：');

const bridgeFile = join(HERE, 'bridge.js');
if (existsSync(bridgeFile)) {
  const src = read(bridgeFile);
  if (/userQuestions\.ask/.test(src)) ok('bridge.js 走 ctx.userQuestions.ask');
  else bad('bridge.js 没有调用 ctx.userQuestions.ask');
  if (/gui_app_access/.test(src)) ok('bridge.js 注册了 gui_app_access');
  else bad('bridge.js 里找不到 gui_app_access');
  if (/app-consent\.json/.test(src)) ok('bridge.js 写入共享授权表 app-consent.json');
  else bad('bridge.js 没写到共享授权表');
  if (src.includes("LABEL_DENY_RECOMMENDED = '拒绝（推荐）'") && src.includes('{ label: LABEL_DENY_RECOMMENDED')) ok('授权问答卡默认推荐拒绝选项');
  else bad('授权问答卡未提供推荐拒绝选项');
  if (src.includes('Python 侧')) bad('bridge.js 注释还写着 Python 侧');
  else ok('bridge.js 已改为 Rust 内核口径');
} else bad('bridge.js 不在包里');
if (patch.includes('gui-app-access') && patch.includes('dsh-gui-forkgo/bridge.js')) ok('patch 挂了 bridge.js 这一行');
else bad('patch 没有挂 bridge.js');
if (/inject:\s*\[tools,\s*userQuestions\]/.test(patch)) ok('补丁行声明了 tools + userQuestions');
else bad('补丁行没有 inject tools + userQuestions');
if ((pkg.files ?? []).includes('bridge.js')) ok('package.json 的 files 含 bridge.js');
else bad('files 没有 bridge.js');
if (pkg.exports?.['./bridge.js']) ok('exports 暴露了 ./bridge.js');
else bad('exports 没暴露 ./bridge.js');

// ------------------------------------------------------------ 6. 文档与版本

console.log('文档与发布信息：');

const changelogPath = join(HERE, '..', 'CHANGELOG.md');
if (existsSync(changelogPath)) {
  const log = read(changelogPath);
  if (/^##\s*2\.2\.2\b/m.test(log)) ok('CHANGELOG 有 2.2.2 条目');
  else bad('CHANGELOG 缺少 2.2.2 条目');
} else bad('CHANGELOG.md 不存在');
const readme = existsSync(join(HERE, 'README.md')) ? read(join(HERE, 'README.md')) : '';
if (readme.includes('10 个工具')) ok('bundle README 保留 10 个工具说明');
else bad('bundle README 缺少 10 个工具说明');
if (readme.includes('VirtualDesktop')) ok('bundle README 提到 VirtualDesktop');
else bad('bundle README 缺少 VirtualDesktop');
if (existsSync(join(HERE, 'docs', 'DETAIL.md'))) ok('docs/DETAIL.md 存在');
else bad('docs/DETAIL.md 不存在');

// ------------------------------------------------------------ 7. 连接层

console.log('连接层：');

if (NO_CONNECT) {
  note('--no-connect：跳过启动内核');
} else if (process.platform !== 'win32' && !process.env.DSH_SELFTEST_FORCE_WIN) {
  note('非 Windows 平台：跳过启动 Windows 可执行文件');
} else if (!existsSync(exePath)) {
  bad('bin/dsh-gui-core.exe 不存在，无法做连接层自检');
} else {
  await runConnectChecks(exePath);
}

console.log('');
if (failed) {
  console.error(`自检失败：${failed} 项`);
  process.exit(1);
} else {
  console.log('自检通过。');
}

// ------------------------------------------------------------ 连接层实现

async function runConnectChecks(exe) {
  const tmp = mkdtempSync(join(tmpdir(), 'dsh-gui-selftest-'));
  const consentFile = join(tmp, 'app-consent.json');
  const startedAt = Date.now();
  const child = spawn(exe, [], {
    stdio: ['pipe', 'pipe', 'pipe'],
    windowsHide: true,
    env: { ...process.env, DSH_GUI_APP_CONSENT_FILE: consentFile, DSH_GUI_CONTROL_CONSENT_FILE: join(tmp, 'control-consent.json') },
  });
  let stderr = '';
  child.stderr.on('data', (d) => { stderr += d.toString(); });
  let buf = '';
  let nextId = 1;
  const pending = new Map();
  child.stdout.on('data', (chunk) => {
    buf += chunk.toString('utf8');
    let idx;
    while ((idx = buf.indexOf('\n')) >= 0) {
      const line = buf.slice(0, idx).trim();
      buf = buf.slice(idx + 1);
      if (!line) continue;
      let msg;
      try { msg = JSON.parse(line); } catch { continue; }
      if (msg.id !== undefined && pending.has(msg.id)) {
        const { resolve, reject, timer } = pending.get(msg.id);
        clearTimeout(timer);
        pending.delete(msg.id);
        if (msg.error) reject(new Error(JSON.stringify(msg.error)));
        else resolve(msg.result);
      }
    }
  });
  child.on('exit', (code) => {
    for (const { reject, timer } of pending.values()) {
      clearTimeout(timer);
      reject(new Error(`内核提前退出 code=${code}: ${stderr.slice(0, 300)}`));
    }
    pending.clear();
  });
  const rpc = (method, params, timeout = 20000) => new Promise((resolve, reject) => {
    const id = nextId++;
    const timer = setTimeout(() => {
      pending.delete(id);
      reject(new Error(`RPC 超时：${method}`));
    }, timeout);
    pending.set(id, { resolve, reject, timer });
    child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', id, method, params })}\n`);
  });
  const notify = (method, params) => {
    child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', method, params })}\n`);
  };
  const textOf = (res) => {
    if (!res) return '';
    if (typeof res === 'string') return res;
    if (Array.isArray(res.content)) return res.content.map((c) => c?.text ?? '').join('\n');
    if (res.structuredContent) return JSON.stringify(res.structuredContent);
    return JSON.stringify(res);
  };
  const callTool = async (name, args = {}) => {
    const res = await rpc('tools/call', { name, arguments: args }, 30000);
    return { text: textOf(res), isError: Boolean(res?.isError), raw: res };
  };

  let server = null;
  try {
    const init = await rpc('initialize', {
      protocolVersion: '2024-11-05',
      capabilities: {},
      clientInfo: { name: 'dsh-selftest', version: '2.2.2' },
    }, 15000);
    const info = init?.serverInfo ?? {};
    if (info.name === 'dsh-gui-core' && info.version === '2.2.2') ok(`initialize 成功：${info.name} ${info.version}`);
    else bad(`initialize serverInfo 不对：${JSON.stringify(info)}`);
    notify('notifications/initialized', {});

    const list = await rpc('tools/list', {}, 15000);
    const tools = Array.isArray(list?.tools) ? list.tools : [];
    const names = tools.map((t) => t.name);
    if (tools.length === EXPECTED_TOOL_COUNT) ok(`tools/list 返回 ${tools.length} 个工具`);
    else bad(`工具数量是 ${tools.length}，应为 ${EXPECTED_TOOL_COUNT}`);
    const missing = EXPECTED_TOOLS.filter((t) => !names.includes(t));
    const extra = names.filter((t) => !EXPECTED_TOOLS.includes(t));
    if (missing.length || extra.length) bad(`工具名单不符：missing=${missing.join(',')} extra=${extra.join(',')}`);
    else ok('10 个工具名单与 schema 一致');
    for (const old of OLD_TOOL_NAMES) {
      if (names.includes(old)) bad(`仍暴露旧工具名：${old}`);
    }
    const schemaOf = (n) => tools.find((t) => t.name === n)?.inputSchema?.properties ?? {};
    const enumOf = (n, key) => schemaOf(n)[key]?.enum ?? [];
    const hasAll = (arr, vals) => vals.every((v) => arr.includes(v));
    if (hasAll(enumOf('Screen', 'mode'), ['full', 'fast', 'displays'])) ok('Screen.mode 枚举齐全');
    else bad(`Screen.mode 枚举不全：${JSON.stringify(enumOf('Screen', 'mode'))}`);
    if (hasAll(enumOf('Programs', 'mode'), ['list', 'launch', 'launch_executable', 'resize', 'switch', 'kill'])) ok('Programs.mode 枚举齐全');
    else bad(`Programs.mode 枚举不全：${JSON.stringify(enumOf('Programs', 'mode'))}`);
    if (hasAll(enumOf('System', 'mode'), ['read', 'write', 'delete', 'reg_get', 'shell'])) ok('System.mode 枚举齐全');
    else bad(`System.mode 枚举不全：${JSON.stringify(enumOf('System', 'mode'))}`);
    if (hasAll(enumOf('Window', 'mode'), ['apps', 'find', 'windows', 'observe', 'act', 'input', 'shot', 'authz', 'icon', 'show', 'activate'])) ok('Window.mode 枚举齐全');
    else bad('Window.mode 枚举不全');
    if (hasAll(enumOf('VirtualDesktop', 'action'), ['list', 'current', 'windows', 'create', 'switch', 'rename', 'remove', 'move_window'])) ok('VirtualDesktop.action 枚举齐全');
    else bad('VirtualDesktop.action 枚举不全');
    if (hasAll(enumOf('IsolatedSession', 'action'), ['status', 'setup', 'inject', 'start', 'guard', 'stop', 'forget'])) ok('IsolatedSession.action 枚举齐全');
    else bad('IsolatedSession.action 枚举不全');
    if (hasAll(enumOf('Input', 'action'), ['click', 'type', 'scroll', 'move', 'shortcut', 'sequence'])) ok('Input.action 枚举齐全');
    else bad('Input.action 枚举不全');
    if ((schemaOf('Script').required ?? []).includes('code')) ok('Script 要求 code');
    else {
      const scriptTool = tools.find((t) => t.name === 'Script');
      if ((scriptTool?.inputSchema?.required ?? []).includes('code')) ok('Script 要求 code');
      else bad('Script schema 缺 code');
    }
    if (tools.some((t) => typeof t.description === 'string' && /Snapshot|Screenshot/.test(t.description))) {
      bad('工具描述里仍出现旧名字');
    }

    const ping = await rpc('ping', {}, 5000);
    ok(`ping 正常${ping ? `：${JSON.stringify(ping)}` : ''}`);

    const cs = await callTool('ControlStatus', {});
    if (!cs.isError && cs.text.includes('available')) ok('ControlStatus 响应正常');
    else bad(`ControlStatus 异常：${cs.text.slice(0, 160)}`);

    const csRelease = await callTool('ControlStatus', { release: true });
    if (!csRelease.isError && /"released_this_call"\s*:\s*true/.test(csRelease.text) && /"consent_trusted"\s*:\s*false/.test(csRelease.text)) {
      ok('ControlStatus(release) 撤回信任并标记已交还');
    } else bad(`ControlStatus(release) 异常：${csRelease.text.slice(0, 200)}`);
    const csAfter = await callTool('ControlStatus', {});
    if (!csAfter.isError && /"consent_trusted"\s*:\s*false/.test(csAfter.text) && /"mode"\s*:\s*"released"/.test(csAfter.text)) {
      ok('交还后状态保持为 released / 未信任');
    } else bad(`ControlStatus 交还后状态不对：${csAfter.text.slice(0, 200)}`);

    const apps = await callTool('Window', { mode: 'apps' });
    if (!apps.isError && /Running apps|Installed apps/.test(apps.text)) ok('Window(apps) 返回应用列表');
    else bad(`Window(apps) 异常：${apps.text.slice(0, 160)}`);

    const authzList = await callTool('Window', { mode: 'authz', action: 'list' });
    if (!authzList.isError) ok('Window(authz list) 响应正常');
    else bad(`Window(authz list) 异常：${authzList.text.slice(0, 160)}`);

    const authzRequest = await callTool('Window', {
      mode: 'authz', action: 'request', app: 'C:\\Windows\\System32\\notepad.exe',
    });
    if (!authzRequest.isError && authzRequest.text.includes('gui_app_access') && !authzRequest.text.includes('grant')) {
      ok('Window(authz request) 只引导宿主 gui_app_access 问答卡');
    } else bad(`Window(authz request) 文案异常：${authzRequest.text.slice(0, 200)}`);

    const grant = await callTool('Window', {
      mode: 'authz', action: 'grant', app: 'C:\\Windows\\System32\\notepad.exe',
    });
    let grantLeaked = false;
    if (existsSync(consentFile)) {
      try {
        const store = JSON.parse(read(consentFile));
        grantLeaked = Boolean(store?.apps?.['c:\\windows\\system32\\notepad.exe']);
      } catch { grantLeaked = false; }
    }
    if (grant.text.includes('不支持') && !grantLeaked && !grant.text.includes('允许操作')) ok('Window(authz grant) 已禁用且不会写入授权表');
    else bad(`Window(authz grant) 仍可用或写入了授权表：${grant.text.slice(0, 160)}`);

    const disp = await callTool('Screen', { mode: 'displays' });
    if (!disp.isError && disp.text.length > 10) ok('Screen(displays) 返回显示器信息');
    else bad(`Screen(displays) 异常：${disp.text.slice(0, 160)}`);

    const progs = await callTool('Programs', { mode: 'list', limit: 3 });
    if (!progs.isError && progs.text.length > 10) ok('Programs(list) 返回进程列表');
    else bad(`Programs(list) 异常：${progs.text.slice(0, 160)}`);

    const vd = await callTool('VirtualDesktop', { action: 'list' });
    if (!vd.isError && vd.text.length > 3) ok('VirtualDesktop(list) 响应正常');
    else bad(`VirtualDesktop(list) 异常：${vd.text.slice(0, 160)}`);

    const sys = await callTool('System', { mode: 'info', path: 'C:\\Windows' });
    if (!sys.isError && sys.text.length > 10) ok('System(info) 响应正常');
    else bad(`System(info) 异常：${sys.text.slice(0, 160)}`);

    const iso = await callTool('IsolatedSession', { action: 'status' });
    if (!iso.isError && /"action"\s*:\s*"status"/.test(iso.text) && /"can_inject"\s*:/.test(iso.text) && /"child_sessions_enabled"\s*:/.test(iso.text)) {
      ok('IsolatedSession(status) 响应正常并带注入状态');
    } else bad(`IsolatedSession(status) 异常：${iso.text.slice(0, 160)}`);
    const isoInjectEmpty = await callTool('IsolatedSession', { action: 'inject' });
    if (!isoInjectEmpty.isError && isoInjectEmpty.text.includes('dll_path')) ok('IsolatedSession(inject) 缺路径时给出明确提示');
    else bad(`IsolatedSession(inject) 缺路径响应异常：${isoInjectEmpty.text.slice(0, 200)}`);

    const script = await callTool('Script', {
      code: "log('selftest-ok')\nlog('n=%d' % len('abc'))\n", budget: 10,
    });
    if (!script.isError && script.text.includes('selftest-ok') && script.text.includes('3')) ok('Script 执行冒烟通过');
    else bad(`Script 异常：${script.text.slice(0, 200)}`);

    const scriptFlow = await callTool('Script', {
      code: [
        'total = 0',
        'for i in range(1, 5):',
        '    if i % 2 == 0:',
        '        total += i',
        'def add(a, b=1):',
        '    return a + b',
        "log('sum=%d add=%d' % (total, add(5, 2)))",
      ].join('\n'),
      budget: 10,
    });
    if (!scriptFlow.isError && scriptFlow.text.includes('sum=6 add=7') && scriptFlow.text.includes('跑完了')) {
      ok('Script 控制流（循环/条件/函数）通过');
    } else bad(`Script 控制流异常：${scriptFlow.text.slice(0, 240)}`);

    // 本地 HTTP 服务验证 Scrape，不依赖外网
    await new Promise((resolve) => {
      server = createServer((req, res) => {
        res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
        res.end('<html><body><h1>Selftest Page</h1><p>Hello Rust 2.2</p></body></html>');
      });
      server.listen(0, '127.0.0.1', resolve);
    });
    const port = server.address().port;
    const scrape = await callTool('Scrape', { url: `http://127.0.0.1:${port}/` });
    if (!scrape.isError && /Selftest Page/.test(scrape.text)) ok('Scrape 抓取本地页面正常');
    else bad(`Scrape 异常：${scrape.text.slice(0, 200)}`);
    await new Promise((resolve) => server.close(resolve));
    server = null;

    // 快速验证冷启动延迟（同一进程内 RPC 往返，只做信息记录）
    note(`连接层冒烟耗时 ${Date.now() - startedAt}ms`);
  } catch (err) {
    bad(`连接层异常：${err?.message ?? err}`);
  } finally {
    try { if (server) await new Promise((resolve) => server.close(resolve)); } catch { /* ignore */ }
    try { child.stdin.end(); } catch { /* ignore */ }
    setTimeout(() => { try { child.kill(); } catch { /* ignore */ } }, 300);
    try { rmSync(tmp, { recursive: true, force: true }); } catch { /* ignore */ }
  }
}