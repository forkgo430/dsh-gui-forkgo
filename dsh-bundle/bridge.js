/**
 * 宿主侧的授权提问：把「允许操作某个应用吗」交给 DSH 自己的问答卡。
 *
 * 为什么需要它：本包作为 MCP 子进程运行时，宿主没有开放反向提问通道。
 * 这个文件在 bundle 里注册一个宿主插件行和模型可调用工具 `gui_app_access`，
 * 调用时通过 `ctx.userQuestions.ask` 把授权问题送到当前会话。
 *
 * 答案写回 `%LOCALAPPDATA%\dsh-gui\app-consent.json`，与 Rust 内核的 window 工具
 * 共用一个文件、同一套 v2 schema（version / apps / decision / scope）。两个进程不通过
 * 管道说话，只通过这张表：宿主问完写盘，MCP 子进程下次判定时直接读。
 *
 * @module dsh-gui-forkgo/bridge.js
 */

import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { pathToFileURL } from 'node:url'

export const name = 'gui-app-access'
export const inject = ['tools', 'userQuestions']

/**
 * 拿 defineTool。
 *
 * 不在模块顶层静态 import：解析不到的话整行插件直接不激活，连"为什么不激活"都看不见，
 * 表现就成了"卡忽然不弹了"。放在这里，解析失败还有话说，也能退回自己的对话框。
 * 先按包名找（宿主有解析引导，本包是 link 进 profile 的，宿主按安装与 profile 两层查表）；
 * 再按安装目录找一份，绕过解析层。
 */
async function loadDefineTool() {
  const candidates = ['@deepseek-ai/dsh-tools']
  const resources = process.resourcesPath
  if (resources) {
    // 桌面版安装布局有两种：app.asar/node_modules 与 app.asar/dsh/node_modules。
    // 实测 0.3.0-rc.1 的桌面包走的是后者（带 dsh 这一层），少了它就找不到。
    for (const prefix of [
      path.join(resources, 'app.asar', 'dsh'),
      path.join(resources, 'app.asar'),
      path.join(resources, 'app.asar.unpacked', 'dsh'),
    ]) {
      candidates.push(pathToFileURL(path.join(
        prefix, 'node_modules', '@deepseek-ai', 'dsh-tools', 'lib', 'index.js',
      )).href)
    }
  }
  for (const candidate of candidates) {
    try {
      const loaded = await import(candidate)
      if (typeof loaded.defineTool === 'function') return loaded.defineTool
    } catch {
      // 换下一个候选。
    }
  }
  return undefined
}

/** 授权表与「宿主在线」标记的位置，与 Rust 内核保持一致。 */
function storePath() {
  const override = process.env.DSH_GUI_APP_CONSENT_FILE
  if (override) return override
  const base = process.env.LOCALAPPDATA || os.homedir()
  return path.join(base, 'dsh-gui', 'app-consent.json')
}

function markerPath() {
  return path.join(path.dirname(storePath()), 'host-bridge.json')
}

/** app_id 的规则必须与 windows_mcp.surface.apps.app_id_for 一致：normcase 后的绝对路径。 */
function appIdOf(target) {
  const resolved = path.win32.resolve(String(target))
  return resolved.replace(/\//g, '\\').toLowerCase()
}

function readStore() {
  try {
    const data = JSON.parse(fs.readFileSync(storePath(), 'utf8'))
    if (data && typeof data === 'object' && data.apps && typeof data.apps === 'object') {
      data.version = 2
      return data
    }
  } catch {
    // 文件不存在或读坏了：当成空表。坏文件不能让所有授权都变成「允许」。
  }
  return { version: 2, apps: {} }
}

/** 先写临时文件再替换，避免半截 JSON 把整张表读废。 */
function writeStore(data) {
  const file = storePath()
  fs.mkdirSync(path.dirname(file), { recursive: true })
  const temp = `${file}.${process.pid}.${Date.now()}.tmp`
  fs.writeFileSync(temp, `${JSON.stringify(data, null, 2)}\n`, 'utf8')
  fs.renameSync(temp, file)
}

function stamp() {
  const now = new Date()
  const pad = (value) => String(value).padStart(2, '0')
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}T`
    + `${pad(now.getHours())}:${pad(now.getMinutes())}:${pad(now.getSeconds())}`
}

const LABEL_ALLOW_SESSION = '仅本次允许'
const LABEL_ALLOW_ALWAYS = '始终允许这个应用'
const LABEL_DENY = '拒绝'
const LABEL_DENY_RECOMMENDED = '拒绝（推荐）'
const LABEL_DENY_ALWAYS = '始终拒绝这个应用'

export async function apply(ctx) {
  const defineTool = await loadDefineTool()
  if (!defineTool) {
    ctx.logger?.warn?.(
      '[gui-app-access] 找不到 @deepseek-ai/dsh-tools，授权卡不启用；'
      + 'GUI 插件会退回自己的对话框。',
    )
    return
  }

  // 标记文件：Rust 内核看到它，就知道宿主这边有卡可弹，不用退到 Win32 对话框。
  try {
    fs.mkdirSync(path.dirname(markerPath()), { recursive: true })
    fs.writeFileSync(
      markerPath(),
      `${JSON.stringify({ pid: process.pid, at: stamp(), store: storePath() }, null, 2)}\n`,
      'utf8',
    )
  } catch {
    // 标记写不出来不影响提问本身，Rust 内核会走自己的兜底。
  }
  ctx.effect(() => () => {
    try {
      fs.unlinkSync(markerPath())
    } catch {
      // 已经没了就算了。
    }
  }, 'gui-app-access: host bridge marker')

  ctx.tools.register(defineTool({
    name: 'gui_app_access',
    host: 'independent',
    description: 'Ask the user, in this conversation, whether the GUI plugin may operate one application. '
      + 'Call it when the Window tool answers that an application has not been allowed yet: pass the '
      + 'application path it printed, and the user picks allow-once / always-allow / deny / always-deny '
      + 'in the app card. The answer is written to the shared consent table, so the next Window call '
      + 'reads it directly — no need to ask twice.',
    parameters: {
      app: {
        type: 'string',
        required: true,
        description: 'Application path or app id, exactly as the Window tool reported it.',
      },
      title: {
        type: 'string',
        description: 'Human-readable application name for the card heading.',
      },
    },
    output: {
      schema: {
        type: 'object',
        additionalProperties: false,
        properties: {
          app_id: { type: 'string', required: true },
          decision: { type: 'string', required: true },
          scope: { type: 'string', required: true },
          note: { type: 'string' },
        },
      },
      render: (_args, value) => [{ type: 'text', text: JSON.stringify(value) }],
    },
    async execute(args, exec) {
      const appId = appIdOf(args.app)
      const display = (args.title || path.win32.basename(appId) || appId).trim()
      const result = await ctx.userQuestions.ask({
        ...(exec.agent === undefined ? {} : { agent: exec.agent }),
        signal: exec.signal,
        questions: [{
          id: 'gui-app-access',
          question: `允许 agent 操作「${display}」吗？`,
          detail: '允许之后，agent 可以读取这个应用的界面、截它的窗口、点它的控件、输入文字。\n'
            + '「仅本次」只对当前会话有效；「始终」写进本机授权表，下次不再问。\n'
            + '不允许的应用不会被碰，也不会被换个工具绕过去。',
          options: [
            { label: LABEL_DENY_RECOMMENDED, description: '这次不允许' },
            { label: LABEL_ALLOW_SESSION, description: '这次会话里可以操作，结束就失效' },
            { label: LABEL_ALLOW_ALWAYS, description: '写进授权表，以后不再问这个应用' },
            { label: LABEL_DENY_ALWAYS, description: '写进授权表，以后都拒绝' },
          ],
          intent: {
            kind: 'approval',
            approve: LABEL_ALLOW_SESSION,
            reject: LABEL_DENY,
            remember: { approve: LABEL_ALLOW_ALWAYS, reject: LABEL_DENY_ALWAYS },
            subject: { name: display },
          },
        }],
      })
      const answers = Array.isArray(result?.answers) ? result.answers : []
      const answer = answers.find(item => item && item.id === 'gui-app-access')
      const chosen = answer && Array.isArray(answer.selected) && answer.selected.length === 1
        ? answer.selected[0]
        : ''
      let decision = 'deny'
      let scope = 'session'
      if (chosen === LABEL_ALLOW_SESSION) decision = 'allow'
      else if (chosen === LABEL_ALLOW_ALWAYS) { decision = 'allow'; scope = 'always' }
      else if (chosen === LABEL_DENY_ALWAYS) { decision = 'deny'; scope = 'always' }

      const data = readStore()
      const entry = data.apps[appId] || {}
      entry.decision = decision
      entry.scope = scope
      entry.granted_at = entry.granted_at || stamp()
      entry.last_granted_at = stamp()
      entry.note = '用户在授权卡里选择'
      data.apps[appId] = entry
      writeStore(data)

      return {
        app_id: appId,
        decision,
        scope,
        note: chosen ? `用户选择：${chosen}` : '没有拿到选择，按拒绝处理',
      }
    },
  }))
}
