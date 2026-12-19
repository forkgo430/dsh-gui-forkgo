#![allow(dead_code, unused_imports, unused_variables, unused_mut, unused_parens, private_interfaces)]

mod state;
mod tools;
mod win;

use serde_json::{json, Map, Value};
use std::io::{self, BufRead, Write};

const VERSION: &str = "2.2.2";

fn obj_schema(properties: Value, required: &[&str]) -> Value {
    let mut m = Map::new();
    m.insert("type".to_string(), json!("object"));
    m.insert("properties".to_string(), properties);
    if !required.is_empty() {
        m.insert("required".to_string(), json!(required));
    }
    Value::Object(m)
}

fn pstr(desc: &str) -> Value { json!({"type": "string", "description": desc}) }
fn pbool(desc: &str) -> Value { json!({"type": "boolean", "description": desc}) }
fn pint(desc: &str) -> Value { json!({"type": "integer", "description": desc}) }
fn pnum(desc: &str) -> Value { json!({"type": "number", "description": desc}) }
fn pstr_enum(desc: &str, vals: &[&str]) -> Value { json!({"type": "string", "enum": vals, "description": desc}) }
fn pany(desc: &str) -> Value { json!({"description": desc}) }

fn tools_list() -> Value {
    let list = vec![
        json!({
            "name": "ControlStatus",
            "description": "查看或释放当前桌面控制状态：是否允许控制、控制策略、空闲计时、截图缓存与预热/显示器监听概况。release=true 表示用户要求立刻交还控制。",
            "inputSchema": obj_schema(json!({
                "release": pbool("是否处理一次释放请求，默认 false")
            }), &[])
        }),
        json!({
            "name": "Screen",
            "description": "截取桌面截图（全屏 / 快速 / 显示器清单），可按显示器、区域裁剪，缩放、标注框与网格，保存 PNG；可附带 UIA 元素摘要与帧去重状态。",
            "inputSchema": obj_schema(json!({
                "mode": pstr_enum("截图模式，默认 full", &["full", "fast", "displays"]),
                "use_vision": pbool("full 模式下是否附带图片，默认 false"),
                "use_dom": pbool("是否尝试读取浏览器 DOM，默认 false"),
                "use_annotation": {"type": ["boolean", "null"], "description": "是否绘制带编号的标注框；full 默认 true，fast 默认 false"},
                "use_ui_tree": pbool("是否附带 UI 树摘要，默认 true"),
                "width_reference_line": pint("宽度参考线位置（像素），0 表示不画"),
                "height_reference_line": pint("高度参考线位置（像素），0 表示不画"),
                "display": pint("显示器编号（1 开始），不填为全部"),
                "region": {"type": "array", "items": {"type": "number"}, "description": "截图区域 [x, y, width, height]"},
                "save_path": pstr("保存 PNG 的路径或目录"),
                "force_image": pbool("即使 use_vision=false 也强制返回图片，默认 false")
            }), &[])
        }),
        json!({
            "name": "Input",
            "description": "真实键鼠输入与剪贴板：点击、输入文字、滚动、移动/拖拽、快捷键、等待、等待条件、多选/多填、按下/抬起、剪贴板读写，以及最多 24 步的 sequence 编排。",
            "inputSchema": obj_schema(json!({
                "action": pstr_enum("动作", &["click", "type", "scroll", "move", "shortcut", "wait", "wait_for", "multi_select", "multi_edit", "mouse_down", "mouse_up", "key_down", "key_up", "held", "release_all", "clipboard_get", "clipboard_set", "sequence"]),
                "loc": {"type": "array", "items": {"type": "number"}, "description": "屏幕坐标 [x, y]"},
                "label": pint("最近一次 Screen(mode=\"full\") 标注里的编号"),
                "button": pstr("鼠标按键：left / right / middle，默认 left"),
                "clicks": pint("点击次数，默认 1"),
                "text": pstr("输入的文字"),
                "clear": pbool("输入前清空，默认 false"),
                "caret_position": pstr("光标位置：idle / start / end，默认 idle"),
                "press_enter": pbool("输入后回车，默认 false"),
                "direction": pstr("滚动方向：down / up / left / right，默认 down"),
                "wheel_times": pint("滚动次数，默认 1"),
                "amount": pint("每次滚动格数，默认 3"),
                "to_x": pint("拖拽终点 x"),
                "to_y": pint("拖拽终点 y"),
                "drag": pbool("是否拖拽"),
                "duration": pnum("移动/拖拽时长（秒）"),
                "hold_ms": pint("点击按住毫秒数，默认 0"),
                "drag_steps": pint("拖拽步数，默认 20"),
                "key": pstr("按键名，例如 enter / tab / esc / ctrl+c"),
                "shortcut": pstr("快捷键组合，例如 ctrl+c / win+r / alt+tab"),
                "condition": pstr("wait_for 条件：text_exists / active_window / element_exists / element_enabled / focused_element / window_closed / element_gone / process_exited"),
                "window_name": pstr("wait_for 的窗口名"),
                "process": pstr("wait_for 的进程名或 PID（condition=process_exited 时使用）"),
                "timeout": pnum("wait_for 超时秒数，默认 10"),
                "interval": pnum("wait_for 轮询间隔秒数"),
                "use_dom": pbool("保留参数，默认 false"),
                "type": pstr("保留参数，默认 vertical"),
                "locs": {"type": "array", "items": {"type": "number"}, "description": "多组坐标 [x1,y1,x2,y2,...]"},
                "labels": {"type": "array", "items": {"type": "number"}, "description": "多个标注编号"},
                "press_ctrl": pbool("多选时是否按住 Ctrl，默认 true"),
                "steps": {"type": "array", "items": {"type": "object"}, "description": "sequence 的步骤数组，最多 24 步"}
            }), &["action"])
        }),
        json!({
            "name": "Programs",
            "description": "管理程序与进程：列出进程（按内存/CPU/名称排序）、启动程序或可执行文件、调整或切换窗口、结束进程。",
            "inputSchema": obj_schema(json!({
                "mode": pstr_enum("动作模式", &["list", "launch", "launch_executable", "resize", "switch", "kill"]),
                "name": pstr("程序名或窗口标题"),
                "window_loc": {"type": "array", "items": {"type": "number"}, "description": "窗口位置与大小 [x, y, w, h]"},
                "window_size": {"type": "array", "items": {"type": "number"}, "description": "窗口大小 [w, h]"},
                "executable": pstr("可执行文件路径"),
                "args": {"type": "array", "items": {"type": "string"}, "description": "启动参数"},
                "cwd": pstr("工作目录"),
                "pid": pint("进程 PID"),
                "sort_by": pstr_enum("排序字段", &["memory", "cpu", "name"]),
                "limit": pint("返回条数，默认 20"),
                "force": pbool("结束进程时是否强制，默认 false")
            }), &[])
        }),
        json!({
            "name": "System",
            "description": "文件系统、注册表与 Shell 命令：读写/复制/移动/删除（默认回收站）文件、列目录、搜索、信息，读写删查注册表，以及带超时和输出截断的命令行执行。",
            "inputSchema": obj_schema(json!({
                "mode": pstr_enum("动作模式", &["read", "write", "copy", "move", "delete", "list", "search", "info", "reg_get", "reg_set", "reg_delete", "reg_list", "shell"]),
                "path": pstr("文件、目录或注册表路径"),
                "destination": pstr("复制/移动目标"),
                "content": pstr("写入内容"),
                "pattern": pstr("搜索通配符或注册表值名"),
                "recursive": pbool("是否递归，默认 false"),
                "append": pbool("写入是否追加，默认 false"),
                "overwrite": pbool("是否覆盖，默认 false"),
                "permanent": pbool("删除是否永久（不进回收站），默认 false"),
                "offset": pint("读取偏移"),
                "limit": pint("读取/列表条数上限"),
                "encoding": pstr("编码，默认 utf-8，支持 utf-16/gbk 等"),
                "show_hidden": pbool("是否显示隐藏文件，默认 false"),
                "name": pstr("注册表值名"),
                "value": pstr("注册表写入值"),
                "type": pstr("注册表值类型，默认 String"),
                "command": pstr("shell 模式要执行的命令"),
                "timeout": pint("命令超时秒数，默认 30"),
                "max_output": pint("最大输出字符数，默认 20000")
            }), &["mode"])
        }),
        json!({
            "name": "Scrape",
            "description": "抓取网页并转为可读文本；可按 query 提取相关片段，适合快速查资料或读取页面内容。",
            "inputSchema": obj_schema(json!({
                "url": pstr("网页地址"),
                "query": pstr("可选关键词，只返回相关段落"),
                "use_dom": pbool("是否尝试 DOM 模式，默认 false"),
                "use_sampling": pbool("是否启用摘要采样，默认 true")
            }), &["url"])
        }),
        json!({
            "name": "VirtualDesktop",
            "description": "Windows 虚拟桌面管理：列出、查询当前、查看窗口归属、创建、切换、改名（取决于系统版本）、删除、把窗口移到指定桌面。",
            "inputSchema": obj_schema(json!({
                "action": pstr_enum("动作", &["list", "current", "windows", "create", "switch", "rename", "remove", "move_window"]),
                "target": {"type": ["string", "integer"], "description": "目标桌面：编号（1 开始）、名称或 desktop_id"},
                "name": pstr("新桌面名称"),
                "handle": {"type": ["integer", "string"], "description": "窗口句柄，可十进制或 0x 十六进制"},
                "title": pstr("窗口标题片段")
            }), &[])
        }),
        json!({
            "name": "IsolatedSession",
            "description": "管理隔离的 Windows 子会话，让 AI 在独立桌面里操作、不抢用户键鼠：查看状态、保存凭据、启动/停止常驻宿主、管理会话内守护、忘记凭据。",
            "inputSchema": obj_schema(json!({
                "action": pstr_enum("动作", &["status", "setup", "inject", "start", "guard", "stop", "forget"]),
                "dll_path": pstr("inject 时要注入的 DLL 路径"),
                "width": pint("子会话宽度，默认 1280"),
                "height": pint("子会话高度，默认 720"),
                "visible": pbool("是否显示预览窗，默认 true"),
                "left": pint("预览窗左边位置，-1 自动"),
                "top": pint("预览窗上边位置，-1 自动"),
                "enable": pbool("guard 是否启用，默认 true"),
                "close_dialogs": pbool("guard 是否关闭卡住流程的对话框，默认 true"),
                "keep_titles": pstr("guard 不关的标题白名单，分号分隔"),
                "account": pstr("覆盖自动判定的账户，如 MicrosoftAccount\\me@outlook.com")
            }), &[])
        }),
        json!({
            "name": "Window",
            "description": "按应用和窗口操作界面：列出/查找应用与窗口、观察 UIA 元素树、对元素执行 UIA 动作或后台输入、窗口截图、应用授权表、图标、显示与激活窗口。",
            "inputSchema": obj_schema(json!({
                "mode": pstr_enum("模式", &["apps", "find", "windows", "observe", "act", "input", "shot", "authz", "icon", "show", "activate"]),
                "app": pstr("应用名或可执行文件名"),
                "query": pstr("查找关键词"),
                "window": pint("窗口句柄"),
                "max_elements": pint("最多元素数，默认 500"),
                "max_depth": pint("最大深度，默认 15"),
                "include_menus": pbool("是否包含菜单，默认 false"),
                "show_diff": pbool("observe 时是否显示与上次的差异，默认 false"),
                "element": pstr("observe 得到的元素 ID，例如 e1"),
                "action": pstr("动作或 authz/input 的子动作"),
                "value": pstr("动作参数或输入值"),
                "text": pstr("输入文字或 select_text 的目标文本"),
                "prefix": pstr("select_text 前缀"),
                "suffix": pstr("select_text 后缀"),
                "selection_type": pstr_enum("select_text 选择类型", &["text", "cursor_before", "cursor_after"]),
                "x": pint("后台点击/滚动的客户区 x"),
                "y": pint("后台点击/滚动的客户区 y"),
                "argument": pany("附加参数"),
                "activate_window": pbool("act 前是否切前台，默认 false"),
                "wait_quiet_ms": pint("切前台前等待静默毫秒数")
            }), &[])
        }),
        json!({
            "name": "Script",
            "description": "在一步里跑一段轻量脚本编排桌面操作：支持变量赋值、字符串/数字/列表/字典、% 格式化、len/str、apps()/find()/windows()/observe()/act()/type_text()/key()/click()/move()/scroll_at()/sleep()/log() 等，有步数预算和超时保护。",
            "inputSchema": obj_schema(json!({
                "code": pstr("要执行的脚本代码"),
                "budget": pint("最多工具调用步数，默认 40"),
                "timeout_ms": pint("超时毫秒数，默认 30000")
            }), &["code"])
        }),
    ];
    json!({ "tools": list })
}

fn call_tool(name: &str, args: &Value) -> tools::ToolResult {
    match name {
        "ControlStatus" => tools::control::run(args),
        "Screen" => tools::screen::run(args),
        "Input" => tools::input::run(args),
        "Programs" => tools::programs::run(args),
        "System" => tools::system::run(args),
        "Scrape" => tools::scrape::run(args),
        "VirtualDesktop" => tools::vdesk::run(args),
        "IsolatedSession" => tools::isolated::run(args),
        "Window" => tools::window::run(args),
        "Script" => tools::script::run(args),
        _ => Err(format!("未知工具：{}", name)),
    }
}

fn handle_message(msg: &Value) -> Option<Value> {
    let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let id = msg.get("id").cloned();
    if id.is_none() || method.starts_with("notifications/") {
        return None;
    }
    let id = id.unwrap();
    let params = msg.get("params").cloned().unwrap_or(json!({}));
    match method {
        "initialize" => {
            let proto = params.get("protocolVersion").and_then(|v| v.as_str()).unwrap_or("2024-11-05");
            Some(json!({
                "jsonrpc": "2.0", "id": id,
                "result": {
                    "protocolVersion": proto,
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": { "name": "dsh-gui-core", "version": VERSION },
                    "instructions": "Windows 桌面操作 MCP 服务（Rust 内核）。需要操作界面时先用 Window(mode=\"apps\")/Windows 或 Screen 了解当前状态，再用 Window 的元素动作或 Input 执行。"
                }
            }))
        }
        "ping" => Some(json!({"jsonrpc": "2.0", "id": id, "result": {}})),
        "tools/list" => Some(json!({"jsonrpc": "2.0", "id": id, "result": tools_list()})),
        "tools/call" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let result = match call_tool(name, &args) {
                Ok(mut v) => {
                    if v.get("content").is_none() {
                        v = tools::ok_json(v);
                    }
                    v
                }
                Err(e) => json!({
                    "content": [{ "type": "text", "text": format!("Error: {}", e) }],
                    "isError": true
                }),
            };
            Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
        }
        "resources/list" => Some(json!({"jsonrpc": "2.0", "id": id, "result": {"resources": []}})),
        "prompts/list" => Some(json!({"jsonrpc": "2.0", "id": id, "result": {"prompts": []}})),
        _ => {
            if method.is_empty() && msg.get("result").is_some() {
                return None; // response to our request, ignore
            }
            Some(json!({
                "jsonrpc": "2.0", "id": id,
                "error": {"code": -32601, "message": format!("Method not found: {}", method)}
            }))
        }
    }
}

fn main() {
    win::init_dpi();
    unsafe { win::co_init(); }
    let (in_tx, in_rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            match line {
                Ok(l) => {
                    if in_tx.send(l).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    let (out_tx, out_rx) = std::sync::mpsc::channel::<String>();
    let writer = std::thread::spawn(move || {
        let stdout = io::stdout();
        let mut out = stdout.lock();
        while let Ok(text) = out_rx.recv() {
            let _ = out.write_all(text.as_bytes());
            let _ = out.write_all(b"\n");
            let _ = out.flush();
        }
    });
    for line in in_rx {
        let trimmed = line.trim();
        if trimmed.is_empty() { continue; }
        let msg: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err = json!({"jsonrpc": "2.0", "id": Value::Null, "error": {"code": -32700, "message": format!("Parse error: {}", e)}});
                let _ = out_tx.send(err.to_string());
                continue;
            }
        };
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handle_message(&msg)));
        match outcome {
            Ok(Some(resp)) => {
                let text = serde_json::to_string(&resp).unwrap_or_else(|_| "{}".to_string());
                let _ = out_tx.send(text);
            }
            Ok(None) => {}
            Err(_) => {
                let id = msg.get("id").cloned().unwrap_or(Value::Null);
                let err = json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error: 工具执行时发生内部异常"}});
                let _ = out_tx.send(err.to_string());
            }
        }
    }
    drop(out_tx);
    let _ = writer.join();
}