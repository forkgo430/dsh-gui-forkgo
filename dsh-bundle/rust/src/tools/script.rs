use super::*;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
struct FuncDef {
    name: String,
    params: Vec<(String, Option<String>)>,
    body: Vec<Stmt>,
}

#[derive(Clone, Debug)]
enum Stmt {
    Simple(String, usize),
    If { branches: Vec<(String, Vec<Stmt>, usize)>, orelse: Vec<Stmt> },
    For { targets: Vec<String>, iter: String, body: Vec<Stmt>, orelse: Vec<Stmt>, line: usize },
    While { cond: String, body: Vec<Stmt>, orelse: Vec<Stmt>, line: usize },
    Def { name: String, params: Vec<(String, Option<String>)>, body: Vec<Stmt>, line: usize },
}

#[derive(Clone, Debug)]
enum Val {
    Str(String),
    Num(f64),
    Bool(bool),
    List(Vec<Val>),
    Dict(Vec<(String, Val)>),
    Func(Rc<FuncDef>),
    Null,
}

impl Val {
    fn display(&self) -> String {
        match self {
            Val::Str(s) => s.clone(),
            Val::Num(n) => {
                if n.fract() == 0.0 && n.abs() < 1e15 { format!("{}", *n as i64) } else { format!("{}", n) }
            }
            Val::Bool(b) => if *b { "True".to_string() } else { "False".to_string() },
            Val::List(items) => format!("[{}]", items.iter().map(|v| v.repr()).collect::<Vec<_>>().join(", ")),
            Val::Dict(items) => format!("{{{}}}", items.iter().map(|(k, v)| format!("{}: {}", quote_str(k), v.repr())).collect::<Vec<_>>().join(", ")),
            Val::Func(f) => f.name.clone(),
            Val::Null => "None".to_string(),
        }
    }
    fn repr(&self) -> String {
        match self {
            Val::Str(s) => quote_str(s),
            _ => self.display(),
        }
    }
    fn truthy(&self) -> bool {
        match self {
            Val::Bool(b) => *b,
            Val::Num(n) => *n != 0.0,
            Val::Str(s) => !s.is_empty(),
            Val::List(l) => !l.is_empty(),
            Val::Dict(d) => !d.is_empty(),
            Val::Func(_) => true,
            Val::Null => false,
        }
    }
    fn as_f64(&self) -> Option<f64> {
        match self {
            Val::Num(n) => Some(*n),
            Val::Str(s) => s.trim().parse().ok(),
            Val::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            _ => None,
        }
    }
    fn as_string(&self) -> Option<String> {
        match self {
            Val::Str(s) => Some(s.clone()),
            Val::Num(n) => Some(self.display()),
            _ => None,
        }
    }
}

fn quote_str(s: &str) -> String {
    let escaped = s.replace('\\', "\\\\").replace('\'', "\\'").replace('\n', "\\n");
    format!("'{}'", escaped)
}

fn format_percent(fmt: &str, arg: &Val) -> Result<Val, String> {
    let args: Vec<Val> = match arg {
        Val::List(items) => items.clone(),
        Val::Dict(_) => return Err("% 格式化暂不支持字典参数".to_string()),
        other => vec![other.clone()],
    };
    let mut out = String::new();
    let chars: Vec<char> = fmt.chars().collect();
    let mut i = 0usize;
    let mut ai = 0usize;
    while i < chars.len() {
        if chars[i] == '%' && i + 1 < chars.len() {
            match chars[i + 1] {
                '%' => { out.push('%'); i += 2; continue; }
                's' => {
                    if ai >= args.len() { return Err("not enough arguments for format string".to_string()); }
                    out.push_str(&args[ai].display());
                    ai += 1; i += 2; continue;
                }
                'd' | 'i' => {
                    if ai >= args.len() { return Err("not enough arguments for format string".to_string()); }
                    let n = args[ai].as_f64().unwrap_or(0.0) as i64;
                    out.push_str(&n.to_string());
                    ai += 1; i += 2; continue;
                }
                'r' => {
                    if ai >= args.len() { return Err("not enough arguments for format string".to_string()); }
                    out.push_str(&args[ai].repr());
                    ai += 1; i += 2; continue;
                }
                'f' => {
                    if ai >= args.len() { return Err("not enough arguments for format string".to_string()); }
                    out.push_str(&format!("{:.6}", args[ai].as_f64().unwrap_or(0.0)));
                    ai += 1; i += 2; continue;
                }
                _ => {}
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    Ok(Val::Str(out))
}

fn values_equal(a: &Val, b: &Val) -> bool {
    match (a, b) {
        (Val::Num(x), Val::Num(y)) => x == y,
        (Val::Bool(x), Val::Bool(y)) => x == y,
        (Val::Str(x), Val::Str(y)) => x == y,
        (Val::Null, Val::Null) => true,
        (Val::List(x), Val::List(y)) => x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| values_equal(p, q)),
        (Val::Dict(x), Val::Dict(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.iter().find(|(k2, _)| k2 == k).map(|(_, v2)| values_equal(v, v2)).unwrap_or(false)),
        _ => false,
    }
}

fn compare_values(a: &Val, b: &Val, op: &str) -> Result<bool, String> {
    match op {
        "==" => return Ok(values_equal(a, b)),
        "!=" => return Ok(!values_equal(a, b)),
        _ => {}
    }
    if let (Some(x), Some(y)) = (a.as_f64(), b.as_f64()) {
        return Ok(match op { "<" => x < y, "<=" => x <= y, ">" => x > y, ">=" => x >= y, _ => return Err(format!("不认识的比较符 {}", op)) });
    }
    if let (Val::Str(x), Val::Str(y)) = (a, b) {
        return Ok(match op { "<" => x < y, "<=" => x <= y, ">" => x > y, ">=" => x >= y, _ => return Err(format!("不认识的比较符 {}", op)) });
    }
    Err(format!("不能用 {} 比较 {} 和 {}", op, a.repr(), b.repr()))
}

fn value_contains(container: &Val, item: &Val) -> Result<bool, String> {
    match container {
        Val::Str(s) => Ok(s.contains(&item.display())),
        Val::List(l) => Ok(l.iter().any(|v| values_equal(v, item))),
        Val::Dict(d) => Ok(d.iter().any(|(k, _)| k == &item.display())),
        _ => Err("in 左边需要字符串、列表或字典".to_string()),
    }
}

fn add_values(a: Val, b: Val) -> Result<Val, String> {
    match (a, b) {
        (Val::Num(x), Val::Num(y)) => Ok(Val::Num(x + y)),
        (Val::Str(x), Val::Str(y)) => Ok(Val::Str(x + &y)),
        (Val::List(mut x), Val::List(y)) => { x.extend(y); Ok(Val::List(x)) }
        (x, y) => Err(format!("不能相加：{} 和 {}", x.repr(), y.repr())),
    }
}

fn mul_values(a: Val, b: Val) -> Result<Val, String> {
    match (a, b) {
        (Val::Num(x), Val::Num(y)) => Ok(Val::Num(x * y)),
        (Val::Str(s), Val::Num(n)) | (Val::Num(n), Val::Str(s)) => {
            let n = n.max(0.0) as usize;
            Ok(Val::Str(s.repeat(n.min(10000))))
        }
        (Val::List(l), Val::Num(n)) | (Val::Num(n), Val::List(l)) => {
            let n = n.max(0.0) as usize;
            let mut out = Vec::new();
            for _ in 0..n.min(1000) { out.extend(l.clone()); }
            Ok(Val::List(out))
        }
        (x, y) => Err(format!("不能相乘：{} 和 {}", x.repr(), y.repr())),
    }
}

fn div_values(a: Val, b: Val, floor: bool) -> Result<Val, String> {
    let x = a.as_f64().ok_or_else(|| "除法左边需要数字".to_string())?;
    let y = b.as_f64().ok_or_else(|| "除法右边需要数字".to_string())?;
    if y == 0.0 { return Err("除数不能是 0".to_string()); }
    Ok(Val::Num(if floor { (x / y).floor() } else { x / y }))
}

fn mod_values(a: Val, b: Val) -> Result<Val, String> {
    match a {
        Val::Str(fmt) => format_percent(&fmt, &b),
        other => {
            let x = other.as_f64().ok_or_else(|| "% 左边需要字符串或数字".to_string())?;
            let y = b.as_f64().ok_or_else(|| "% 右边需要数字".to_string())?;
            if y == 0.0 { return Err("取模的除数不能是 0".to_string()); }
            Ok(Val::Num(x % y))
        }
    }
}

fn as_iter(v: &Val) -> Result<Vec<Val>, String> {
    match v {
        Val::List(l) => Ok(l.clone()),
        Val::Str(s) => Ok(s.chars().map(|c| Val::Str(c.to_string())).collect()),
        Val::Dict(d) => Ok(d.iter().map(|(k, _)| Val::Str(k.clone())).collect()),
        other => Err(format!("不能遍历 {} 类型", other.repr())),
    }
}

struct ExecCtx {
    calls: usize,
    budget: usize,
    timeout_ms: u64,
    start: Instant,
    logs: Vec<String>,
    used_real_input: bool,
    depth: usize,
    steps: usize,
    step_limit: usize,
}

impl ExecCtx {
    fn tick(&mut self, what: &str) -> Result<(), String> {
        self.calls += 1;
        if self.calls > self.budget {
            return Err(format!("超出预算（budget={} 步），停在第 {} 步（{}）", self.budget, self.calls, what));
        }
        if self.start.elapsed().as_millis() as u64 > self.timeout_ms {
            return Err(format!("超时（timeout_ms={}），停在 {} 的动作上", self.timeout_ms, what));
        }
        Ok(())
    }
}

fn tool_text(v: &Value) -> String {
    if let Some(arr) = v.get("content").and_then(|c| c.as_array()) {
        let parts: Vec<String> = arr.iter().filter_map(|x| {
            if x.get("type").and_then(|t| t.as_str()) == Some("text") {
                x.get("text").and_then(|t| t.as_str()).map(|s| s.to_string())
            } else { None }
        }).collect();
        return parts.join("\n");
    }
    v.to_string()
}

fn call_tool(module: &str, args: Value) -> Result<String, String> {
    let res = match module {
        "window" => super::window::run(&args),
        "input" => super::input::run(&args),
        "screen" => super::screen::run(&args),
        "system" => super::system::run(&args),
        "programs" => super::programs::run(&args),
        "scrape" => super::scrape::run(&args),
        "vdesk" => super::vdesk::run(&args),
        "isolated" => super::isolated::run(&args),
        _ => Err(format!("未知模块 {module}")),
    };
    res.map(|v| tool_text(&v))
}

fn map_from_kwargs(kwargs: &HashMap<String, Val>, pairs: &[(Option<String>, Val)]) -> Map<String, Value> {
    let mut m = Map::new();
    let mut pos = 0usize;
    for (name, val) in pairs {
        if let Some(n) = name {
            m.insert(n.clone(), serde_json::to_value(val_to_json(val)).unwrap_or(Value::Null));
        } else {
            pos += 1;
            let _ = pos;
        }
    }
    for (k, v) in kwargs {
        m.insert(k.clone(), serde_json::to_value(val_to_json(v)).unwrap_or(Value::Null));
    }
    m
}

fn val_to_json(v: &Val) -> Value {
    match v {
        Val::Str(s) => Value::String(s.clone()),
        Val::Num(n) => json!(n),
        Val::Bool(b) => json!(b),
        Val::List(l) => Value::Array(l.iter().map(val_to_json).collect()),
        Val::Dict(d) => {
            let mut m = serde_json::Map::new();
            for (k, v) in d { m.insert(k.clone(), val_to_json(v)); }
            Value::Object(m)
        }
        Val::Func(_) => Value::Null,
        Val::Null => Value::Null,
    }
}

fn val_from_json(v: &Value) -> Val {
    match v {
        Value::Null => Val::Null,
        Value::Bool(b) => Val::Bool(*b),
        Value::Number(n) => Val::Num(n.as_f64().unwrap_or(0.0)),
        Value::String(s) => Val::Str(s.clone()),
        Value::Array(a) => Val::List(a.iter().map(val_from_json).collect()),
        Value::Object(o) => Val::Dict(o.iter().map(|(k, v)| (k.clone(), val_from_json(v))).collect()),
    }
}

fn get_arg(pairs: &[(Option<String>, Val)], kwargs: &HashMap<String, Val>, pos: usize, name: &str) -> Option<Val> {
    if let Some(v) = kwargs.get(name) { return Some(v.clone()); }
    let mut i = 0usize;
    for (n, v) in pairs {
        if n.is_none() {
            if i == pos { return Some(v.clone()); }
            i += 1;
        }
    }
    None
}

fn get_arg_str(pairs: &[(Option<String>, Val)], kwargs: &HashMap<String, Val>, pos: usize, name: &str) -> String {
    get_arg(pairs, kwargs, pos, name).map(|v| match v { Val::Str(s) => s, other => other.display() }).unwrap_or_default()
}

fn get_arg_i64(pairs: &[(Option<String>, Val)], kwargs: &HashMap<String, Val>, pos: usize, name: &str, default: i64) -> i64 {
    get_arg(pairs, kwargs, pos, name).and_then(|v| v.as_f64()).map(|n| n as i64).unwrap_or(default)
}

fn get_arg_bool(pairs: &[(Option<String>, Val)], kwargs: &HashMap<String, Val>, pos: usize, name: &str, default: bool) -> bool {
    get_arg(pairs, kwargs, pos, name).map(|v| v.truthy()).unwrap_or(default)
}

fn call_function(name: &str, pairs: &[(Option<String>, Val)], kwargs: &HashMap<String, Val>, ctx: &mut ExecCtx) -> Result<Val, String> {
    match name {
        "log" | "print" => {
            let parts: Vec<String> = if pairs.is_empty() && kwargs.is_empty() {
                vec![]
            } else {
                let mut out = Vec::new();
                for p in pairs { out.push(p.1.display()); }
                for (_, v) in kwargs { out.push(v.display()); }
                out
            };
            if kwargs.is_empty() {
                // print/log with positional args joined by space (Python print) vs single log arg
                let text = parts.join(" ");
                ctx.logs.push(text);
            } else {
                ctx.logs.push(parts.join(" "));
            }
            Ok(Val::Null)
        }
        "len" => {
            let v = get_arg(pairs, kwargs, 0, "obj").ok_or_else(|| "len() 需要参数".to_string())?;
            let n = match v {
                Val::Str(s) => s.chars().count(),
                Val::List(l) => l.len(),
                Val::Dict(d) => d.len(),
                _ => return Err("len() 不支持这个类型".to_string()),
            };
            Ok(Val::Num(n as f64))
        }
        "str" => Ok(Val::Str(get_arg(pairs, kwargs, 0, "obj").map(|v| v.display()).unwrap_or_default())),
        "repr" => Ok(Val::Str(get_arg(pairs, kwargs, 0, "obj").map(|v| v.repr()).unwrap_or_default())),
        "int" => {
            let v = get_arg(pairs, kwargs, 0, "x").ok_or_else(|| "int() 需要参数".to_string())?;
            Ok(Val::Num(v.as_f64().unwrap_or(0.0).trunc()))
        }
        "float" => {
            let v = get_arg(pairs, kwargs, 0, "x").ok_or_else(|| "float() 需要参数".to_string())?;
            Ok(Val::Num(v.as_f64().unwrap_or(0.0)))
        }
        "range" => {
            let positional: Vec<&Val> = pairs.iter().filter(|(n, _)| n.is_none()).map(|(_, v)| v).collect();
            let (start, stop, step) = match positional.len() {
                0 => (0i64, get_arg_i64(pairs, kwargs, 0, "stop", 0), 1i64),
                1 => (0, positional[0].as_f64().unwrap_or(0.0) as i64, 1),
                2 => (positional[0].as_f64().unwrap_or(0.0) as i64, positional[1].as_f64().unwrap_or(0.0) as i64, 1),
                _ => (positional[0].as_f64().unwrap_or(0.0) as i64, positional[1].as_f64().unwrap_or(0.0) as i64, positional[2].as_f64().unwrap_or(1.0) as i64),
            };
            if step == 0 { return Err("range() 的步长不能是 0".to_string()); }
            let mut out = Vec::new();
            let mut i = start;
            while (step > 0 && i < stop) || (step < 0 && i > stop) {
                out.push(Val::Num(i as f64));
                if out.len() >= 10000 { break; }
                i += step;
            }
            Ok(Val::List(out))
        }
        "bool" => Ok(Val::Bool(get_arg(pairs, kwargs, 0, "x").map(|v| v.truthy()).unwrap_or(false))),
        "abs" => {
            let v = get_arg(pairs, kwargs, 0, "x").and_then(|v| v.as_f64()).ok_or_else(|| "abs() 需要数字".to_string())?;
            Ok(Val::Num(v.abs()))
        }
        "round" => {
            let v = get_arg(pairs, kwargs, 0, "number").and_then(|v| v.as_f64()).ok_or_else(|| "round() 需要数字".to_string())?;
            let digits = get_arg_i64(pairs, kwargs, 1, "ndigits", 0) as i32;
            let factor = 10f64.powi(digits);
            Ok(Val::Num((v * factor).round() / factor))
        }
        "min" | "max" => {
            let mut vals: Vec<Val> = pairs.iter().filter(|(n, _)| n.is_none()).map(|(_, v)| v.clone()).collect();
            if vals.len() == 1 {
                if let Val::List(items) = &vals[0] { vals = items.clone(); }
            }
            if vals.is_empty() { return Err(format!("{}() 需要参数", name)); }
            let mut best = vals[0].clone();
            for v in vals.iter().skip(1) {
                let better = if let (Some(x), Some(y)) = (v.as_f64(), best.as_f64()) {
                    if name == "min" { x < y } else { x > y }
                } else {
                    let ord = v.display().cmp(&best.display());
                    if name == "min" { ord == std::cmp::Ordering::Less } else { ord == std::cmp::Ordering::Greater }
                };
                if better { best = v.clone(); }
            }
            Ok(best)
        }
        "sum" => {
            let v = get_arg(pairs, kwargs, 0, "iterable").ok_or_else(|| "sum() 需要列表".to_string())?;
            let start = get_arg(pairs, kwargs, 1, "start").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let items = as_iter(&v)?;
            let mut total = start;
            for item in items {
                total += item.as_f64().ok_or_else(|| "sum() 只能对数字求和".to_string())?;
            }
            Ok(Val::Num(total))
        }
        "sorted" => {
            let v = get_arg(pairs, kwargs, 0, "iterable").ok_or_else(|| "sorted() 需要列表".to_string())?;
            let mut items = as_iter(&v)?;
            items.sort_by(|a, b| {
                if let (Some(x), Some(y)) = (a.as_f64(), b.as_f64()) {
                    x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal)
                } else {
                    a.display().cmp(&b.display())
                }
            });
            if get_arg_bool(pairs, kwargs, 1, "reverse", false) { items.reverse(); }
            Ok(Val::List(items))
        }
        "enumerate" => {
            let v = get_arg(pairs, kwargs, 0, "iterable").ok_or_else(|| "enumerate() 需要列表".to_string())?;
            let start = get_arg_i64(pairs, kwargs, 1, "start", 0);
            let items = as_iter(&v)?;
            Ok(Val::List(items.into_iter().enumerate().map(|(i, item)| Val::List(vec![Val::Num((i as i64 + start) as f64), item])).collect()))
        }
        "zip" => {
            let lists: Vec<Vec<Val>> = pairs.iter().filter(|(n, _)| n.is_none()).map(|(_, v)| as_iter(v)).collect::<Result<_, _>>()?;
            if lists.is_empty() { return Ok(Val::List(vec![])); }
            let n = lists.iter().map(|l| l.len()).min().unwrap_or(0);
            let mut out = Vec::new();
            for i in 0..n { out.push(Val::List(lists.iter().map(|l| l[i].clone()).collect())); }
            Ok(Val::List(out))
        }
        "list" | "tuple" => {
            match get_arg(pairs, kwargs, 0, "iterable") {
                Some(v) => Ok(Val::List(as_iter(&v)?)),
                None => Ok(Val::List(vec![])),
            }
        }
        "set" => {
            let mut out: Vec<Val> = Vec::new();
            if let Some(v) = get_arg(pairs, kwargs, 0, "iterable") {
                for item in as_iter(&v)? {
                    if !out.iter().any(|x| values_equal(x, &item)) { out.push(item); }
                }
            }
            Ok(Val::List(out))
        }
        "dict" => {
            match get_arg(pairs, kwargs, 0, "mapping") {
                Some(Val::Dict(d)) => Ok(Val::Dict(d)),
                Some(Val::List(items)) => {
                    let mut out = Vec::new();
                    for item in items {
                        if let Val::List(pair) = item {
                            if pair.len() >= 2 {
                                let k = pair[0].as_string().unwrap_or_else(|| pair[0].display());
                                out.push((k, pair[1].clone()));
                            }
                        }
                    }
                    Ok(Val::Dict(out))
                }
                Some(_) => Err("dict() 参数不支持这种类型".to_string()),
                None => {
                    let mut out = Vec::new();
                    for (name, val) in kwargs {
                        if !matches!(val, Val::Null) { out.push((name.clone(), val.clone())); }
                    }
                    Ok(Val::Dict(out))
                }
            }
        }
        "any" | "all" => {
            let v = get_arg(pairs, kwargs, 0, "iterable").ok_or_else(|| format!("{}() 需要列表", name))?;
            let items = as_iter(&v)?;
            let result = if name == "any" { items.iter().any(|x| x.truthy()) } else { items.iter().all(|x| x.truthy()) };
            Ok(Val::Bool(result))
        }
        "isinstance" => {
            let v = get_arg(pairs, kwargs, 0, "obj").ok_or_else(|| "isinstance() 需要对象".to_string())?;
            let t = get_arg(pairs, kwargs, 1, "classinfo").map(|v| v.display()).unwrap_or_default();
            let ok = match t.as_str() {
                "str" => matches!(v, Val::Str(_)),
                "int" | "float" => matches!(v, Val::Num(_)),
                "bool" => matches!(v, Val::Bool(_)),
                "list" | "tuple" | "set" => matches!(v, Val::List(_)),
                "dict" => matches!(v, Val::Dict(_)),
                _ => false,
            };
            Ok(Val::Bool(ok))
        }
        "sleep" => {
            let secs = get_arg(pairs, kwargs, 0, "seconds").and_then(|v| v.as_f64()).unwrap_or(0.2).clamp(0.0, 30.0);
            std::thread::sleep(Duration::from_secs_f64(secs));
            Ok(Val::Null)
        }
        "apps" => {
            ctx.tick("apps")?;
            let q = get_arg_str(pairs, kwargs, 0, "query");
            Ok(Val::List(super::window::script_apps(&q).into_iter().map(Val::Str).collect()))
        }
        "find" => {
            ctx.tick("find")?;
            let q = get_arg_str(pairs, kwargs, 0, "query");
            Ok(Val::List(super::window::script_apps(&q).into_iter().map(Val::Str).collect()))
        }
        "windows" => {
            ctx.tick("windows")?;
            let app = get_arg_str(pairs, kwargs, 0, "app");
            Ok(Val::List(super::window::script_windows(&app).into_iter().map(Val::Str).collect()))
        }
        "observe" => {
            ctx.tick("observe")?;
            let app = get_arg_str(pairs, kwargs, 0, "app");
            let mut args = map_from_kwargs(kwargs, pairs);
            args.insert("mode".into(), json!("observe"));
            args.insert("app".into(), json!(app));
            call_tool("window", Value::Object(args)).map(Val::Str)
        }
        "act" => {
            ctx.tick("act")?;
            let mut args = map_from_kwargs(kwargs, pairs);
            let app = get_arg_str(pairs, kwargs, 0, "app");
            let element = get_arg_str(pairs, kwargs, 1, "element");
            let action = get_arg_str(pairs, kwargs, 2, "action");
            let value = get_arg_str(pairs, kwargs, 3, "value");
            args.insert("mode".into(), json!("act"));
            args.insert("app".into(), json!(app));
            args.insert("element".into(), json!(element));
            if !action.is_empty() { args.insert("action".into(), json!(action)); }
            if !value.is_empty() { args.insert("value".into(), json!(value)); }
            call_tool("window", Value::Object(args)).map(Val::Str)
        }
        "show" | "activate" | "shot" => {
            ctx.tick(name)?;
            let app = get_arg_str(pairs, kwargs, 0, "app");
            let mut args = map_from_kwargs(kwargs, pairs);
            if name == "shot" {
                args.insert("mode".into(), json!("full"));
                if !args.contains_key("save_path") && !app.is_empty() { args.insert("save_path".into(), json!(app)); }
                args.remove("app");
            } else {
                args.insert("mode".into(), json!(name));
                args.insert("app".into(), json!(app));
            }
            call_tool("window", Value::Object(args)).map(Val::Str)
        }
        "icon" => {
            ctx.tick("icon")?;
            let app = get_arg_str(pairs, kwargs, 0, "app");
            let mut args = Map::new();
            args.insert("mode".into(), json!("icon"));
            args.insert("app".into(), json!(app));
            call_tool("window", Value::Object(args)).map(Val::Str)
        }
        "type_text" | "write_text" => {
            ctx.tick("type_text")?;
            ctx.used_real_input = true;
            let text = get_arg_str(pairs, kwargs, 0, "text");
            let clear = get_arg_bool(pairs, kwargs, 1, "clear", false);
            let press_enter = get_arg_bool(pairs, kwargs, 2, "press_enter", false);
            let mut args = Map::new();
            args.insert("action".into(), json!("type"));
            args.insert("text".into(), json!(text));
            args.insert("clear".into(), json!(clear));
            args.insert("press_enter".into(), json!(press_enter));
            call_tool("input", Value::Object(args)).map(Val::Str)
        }
        "key" | "keys" => {
            ctx.tick("key")?;
            ctx.used_real_input = true;
            let shortcut = get_arg_str(pairs, kwargs, 0, "shortcut");
            let mut args = Map::new();
            if shortcut.contains('+') || shortcut.contains(' ') {
                args.insert("action".into(), json!("shortcut"));
                args.insert("shortcut".into(), json!(shortcut));
            } else {
                args.insert("action".into(), json!("key_down"));
                args.insert("key".into(), json!(shortcut));
                let _ = call_tool("input", Value::Object(args.clone()));
                args.insert("action".into(), json!("key_up"));
            }
            call_tool("input", Value::Object(args)).map(Val::Str)
        }
        "click" => {
            ctx.tick("click")?;
            ctx.used_real_input = true;
            let x = get_arg_i64(pairs, kwargs, 0, "x", 0);
            let y = get_arg_i64(pairs, kwargs, 1, "y", 0);
            let button = get_arg_str(pairs, kwargs, 2, "button");
            let mut args = Map::new();
            args.insert("action".into(), json!("click"));
            args.insert("loc".into(), json!([x, y]));
            if !button.is_empty() { args.insert("button".into(), json!(button)); }
            call_tool("input", Value::Object(args)).map(Val::Str)
        }
        "move" => {
            ctx.tick("move")?;
            ctx.used_real_input = true;
            let x = get_arg_i64(pairs, kwargs, 0, "x", 0);
            let y = get_arg_i64(pairs, kwargs, 1, "y", 0);
            let drag = get_arg_bool(pairs, kwargs, 2, "drag", false);
            let mut args = Map::new();
            args.insert("action".into(), json!("move"));
            args.insert("loc".into(), json!([x, y]));
            args.insert("drag".into(), json!(drag));
            call_tool("input", Value::Object(args)).map(Val::Str)
        }
        "scroll_at" => {
            ctx.tick("scroll_at")?;
            ctx.used_real_input = true;
            let x = get_arg_i64(pairs, kwargs, 0, "x", 0);
            let y = get_arg_i64(pairs, kwargs, 1, "y", 0);
            let amount = get_arg_i64(pairs, kwargs, 2, "amount", 3);
            let direction = get_arg_str(pairs, kwargs, 3, "direction");
            let mut args = Map::new();
            args.insert("action".into(), json!("scroll"));
            args.insert("loc".into(), json!([x, y]));
            args.insert("amount".into(), json!(amount));
            if !direction.is_empty() { args.insert("direction".into(), json!(direction)); }
            call_tool("input", Value::Object(args)).map(Val::Str)
        }
        "write" => {
            ctx.tick("write")?;
            let path = get_arg_str(pairs, kwargs, 0, "path");
            let content = get_arg_str(pairs, kwargs, 1, "content");
            let mut args = Map::new();
            args.insert("mode".into(), json!("write"));
            args.insert("path".into(), json!(path));
            args.insert("content".into(), json!(content));
            call_tool("system", Value::Object(args)).map(Val::Str)
        }
        _ => Err(format!("不认识的函数：{}", name)),
    }
}

struct Parser<'a> {
    s: &'a str,
    pos: usize,
    env: &'a mut HashMap<String, Val>,
    ctx: &'a mut ExecCtx,
}

impl<'a> Parser<'a> {
    fn new(s: &'a str, env: &'a mut HashMap<String, Val>, ctx: &'a mut ExecCtx) -> Self {
        Self { s, pos: 0, env, ctx }
    }
    fn rest(&self) -> &str { &self.s[self.pos..] }
    fn skip_ws(&mut self) {
        while let Some(c) = self.rest().chars().next() {
            if c.is_whitespace() { self.pos += c.len_utf8(); } else { break; }
        }
    }
    fn peek_char(&mut self) -> Option<char> {
        self.skip_ws();
        self.rest().chars().next()
    }
    fn eat(&mut self, c: char) -> bool {
        self.skip_ws();
        if self.rest().starts_with(c) {
            self.pos += c.len_utf8();
            true
        } else { false }
    }
    fn expect(&mut self, c: char) -> Result<(), String> {
        if self.eat(c) { Ok(()) } else { Err(format!("语法错误：位置 {} 处需要 '{}'，看到 {:?}", self.pos, c, self.rest().chars().take(12).collect::<String>())) }
    }
    fn parse_ident(&mut self) -> Option<String> {
        self.skip_ws();
        let mut chars = self.rest().chars();
        let first = chars.next()?;
        if !(first.is_alphabetic() || first == '_') { return None; }
        let mut len = first.len_utf8();
        for c in chars {
            if c.is_alphanumeric() || c == '_' { len += c.len_utf8(); } else { break; }
        }
        let name = self.s[self.pos..self.pos + len].to_string();
        self.pos += len;
        Some(name)
    }
    fn consume_keyword(&mut self, kw: &str) -> bool {
        self.skip_ws();
        if !self.rest().starts_with(kw) { return false; }
        let after = self.rest()[kw.len()..].chars().next();
        if let Some(c) = after { if c.is_alphanumeric() || c == '_' { return false; } }
        self.pos += kw.len();
        true
    }
    fn parse_expr(&mut self) -> Result<Val, String> { self.parse_or() }
    fn parse_or(&mut self) -> Result<Val, String> {
        let mut left = self.parse_and()?;
        loop {
            if self.consume_keyword("or") {
                let right = self.parse_and()?;
                left = Val::Bool(left.truthy() || right.truthy());
            } else { break; }
        }
        Ok(left)
    }
    fn parse_and(&mut self) -> Result<Val, String> {
        let mut left = self.parse_not()?;
        loop {
            if self.consume_keyword("and") {
                let right = self.parse_not()?;
                left = Val::Bool(left.truthy() && right.truthy());
            } else { break; }
        }
        Ok(left)
    }
    fn parse_not(&mut self) -> Result<Val, String> {
        if self.consume_keyword("not") {
            let v = self.parse_not()?;
            return Ok(Val::Bool(!v.truthy()));
        }
        self.parse_comparison()
    }
    fn parse_comparison(&mut self) -> Result<Val, String> {
        let mut left = self.parse_add()?;
        let mut acc: Option<bool> = None;
        loop {
            self.skip_ws();
            let rest = self.rest();
            let op = if rest.starts_with("==") { self.pos += 2; Some("==") }
                else if rest.starts_with("!=") { self.pos += 2; Some("!=") }
                else if rest.starts_with("<=") { self.pos += 2; Some("<=") }
                else if rest.starts_with(">=") { self.pos += 2; Some(">=") }
                else if rest.starts_with('<') { self.pos += 1; Some("<") }
                else if rest.starts_with('>') { self.pos += 1; Some(">") }
                else if self.consume_keyword("in") { Some("in") }
                else {
                    let save = self.pos;
                    if self.consume_keyword("not") {
                        if self.consume_keyword("in") { Some("not in") } else { self.pos = save; None }
                    } else { None }
                };
            let Some(op) = op else { break; };
            let right = self.parse_add()?;
            let ok = match op {
                "in" => value_contains(&right, &left)?,
                "not in" => !value_contains(&right, &left)?,
                _ => compare_values(&left, &right, op)?,
            };
            acc = Some(acc.map(|a| a && ok).unwrap_or(ok));
            left = right;
        }
        Ok(match acc { Some(b) => Val::Bool(b), None => left })
    }
    fn parse_add(&mut self) -> Result<Val, String> {
        let mut left = self.parse_mul()?;
        loop {
            self.skip_ws();
            if self.rest().starts_with('+') && !self.rest().starts_with("+=") {
                self.pos += 1;
                let right = self.parse_mul()?;
                left = add_values(left, right)?;
            } else if self.rest().starts_with('-') && !self.rest().starts_with("-=") {
                self.pos += 1;
                let right = self.parse_mul()?;
                let x = left.as_f64().ok_or_else(|| "减法左边需要数字".to_string())?;
                let y = right.as_f64().ok_or_else(|| "减法右边需要数字".to_string())?;
                left = Val::Num(x - y);
            } else { break; }
        }
        Ok(left)
    }
    fn parse_mul(&mut self) -> Result<Val, String> {
        let mut left = self.parse_unary()?;
        loop {
            self.skip_ws();
            let rest = self.rest();
            if rest.starts_with("//") && !rest.starts_with("//=") {
                self.pos += 2;
                let right = self.parse_unary()?;
                left = div_values(left, right, true)?;
            } else if rest.starts_with('*') && !rest.starts_with("*=") {
                self.pos += 1;
                let right = self.parse_unary()?;
                left = mul_values(left, right)?;
            } else if rest.starts_with('/') && !rest.starts_with("/=") {
                self.pos += 1;
                let right = self.parse_unary()?;
                left = div_values(left, right, false)?;
            } else if rest.starts_with('%') && !rest.starts_with("%=") {
                self.pos += 1;
                let right = self.parse_unary()?;
                left = mod_values(left, right)?;
            } else { break; }
        }
        Ok(left)
    }
    fn parse_unary(&mut self) -> Result<Val, String> {
        self.skip_ws();
        if self.rest().starts_with('-') {
            self.pos += 1;
            let v = self.parse_unary()?;
            let n = v.as_f64().ok_or_else(|| "负号需要数字".to_string())?;
            return Ok(Val::Num(-n));
        }
        if self.rest().starts_with('+') {
            self.pos += 1;
            let v = self.parse_unary()?;
            let n = v.as_f64().ok_or_else(|| "正号需要数字".to_string())?;
            return Ok(Val::Num(n));
        }
        self.parse_postfix()
    }
    fn parse_postfix(&mut self) -> Result<Val, String> {
        let mut val = self.parse_atom()?;
        loop {
            self.skip_ws();
            if self.rest().starts_with('.') {
                self.pos += 1;
                let Some(method) = self.parse_ident() else { return Err("'.' 后面需要方法名".to_string()); };
                if self.peek_char() == Some('(') {
                    let (pairs, kwargs) = self.parse_call_args()?;
                    val = self.call_method(val, &method, &pairs, &kwargs)?;
                } else {
                    // attribute access on dict
                    if let Val::Dict(items) = &val {
                        if let Some((_, v)) = items.iter().find(|(k, _)| k == &method) { val = v.clone(); continue; }
                    }
                    return Err(format!("属性访问 .{} 暂不支持", method));
                }
            } else if self.rest().starts_with('[') {
                self.pos += 1;
                self.skip_ws();
                // find slice or index until matching ']'
                let start_pos = self.pos;
                let mut depth = 1i32;
                let bytes = self.s.as_bytes();
                let mut end_pos = self.pos;
                while end_pos < bytes.len() {
                    let c = bytes[end_pos] as char;
                    if c == '[' { depth += 1; } else if c == ']' { depth -= 1; if depth == 0 { break; } }
                    end_pos += 1;
                }
                if depth != 0 { return Err("缺少 ']'".to_string()); }
                let inside = self.s[start_pos..end_pos].trim().to_string();
                self.pos = end_pos + 1;
                val = self.apply_index(val, &inside)?;
            } else { break; }
        }
        Ok(val)
    }
    fn apply_index(&mut self, val: Val, inside: &str) -> Result<Val, String> {
        let eval_part = |p: &str, env: &mut HashMap<String, Val>, ctx: &mut ExecCtx| -> Result<Option<i64>, String> {
            let t = p.trim();
            if t.is_empty() { return Ok(None); }
            let mut sub = Parser::new(t, env, ctx);
            let v = sub.parse_expr()?;
            Ok(Some(v.as_f64().unwrap_or(0.0) as i64))
        };
        match val {
            Val::Str(s) => {
                let chars: Vec<char> = s.chars().collect();
                let n = chars.len() as i64;
                if let Some((a, b)) = inside.split_once(':') {
                    let start = eval_part(a, self.env, self.ctx)?.unwrap_or(0).max(0).min(n) as usize;
                    let end = eval_part(b, self.env, self.ctx)?.unwrap_or(n).max(0).min(n) as usize;
                    if start >= end { return Ok(Val::Str(String::new())); }
                    Ok(Val::Str(chars[start..end].iter().collect()))
                } else {
                    let mut idx = eval_part(inside, self.env, self.ctx)?.unwrap_or(0);
                    if idx < 0 { idx += n; }
                    if idx < 0 || idx >= n { return Err("字符串索引越界".to_string()); }
                    Ok(Val::Str(chars[idx as usize].to_string()))
                }
            }
            Val::List(items) => {
                let n = items.len() as i64;
                if let Some((a, b)) = inside.split_once(':') {
                    let start = eval_part(a, self.env, self.ctx)?.unwrap_or(0).max(0).min(n) as usize;
                    let end = eval_part(b, self.env, self.ctx)?.unwrap_or(n).max(0).min(n) as usize;
                    if start >= end { return Ok(Val::List(vec![])); }
                    Ok(Val::List(items[start..end].to_vec()))
                } else {
                    let mut idx = eval_part(inside, self.env, self.ctx)?.unwrap_or(0);
                    if idx < 0 { idx += n; }
                    if idx < 0 || idx >= n { return Err("列表索引越界".to_string()); }
                    Ok(items[idx as usize].clone())
                }
            }
            Val::Dict(items) => {
                let mut sub = Parser::new(inside, self.env, self.ctx);
                let kv = sub.parse_expr()?;
                let key = kv.as_string().unwrap_or_else(|| kv.display());
                items.into_iter().find(|(k, _)| k == &key).map(|(_, v)| v).ok_or_else(|| format!("字典没有键 {}", key))
            }
            _ => Err("不支持下标访问的类型".to_string()),
        }
    }
    fn parse_call_args(&mut self) -> Result<(Vec<(Option<String>, Val)>, HashMap<String, Val>), String> {
        self.expect('(')?;
        let mut pairs = Vec::new();
        let mut kwargs = HashMap::new();
        if self.eat(')') { return Ok((pairs, kwargs)); }
        loop {
            self.skip_ws();
            // detect keyword arg: ident = expr (not ==)
            let save = self.pos;
            if let Some(ident) = self.parse_ident() {
                self.skip_ws();
                if self.rest().starts_with('=') && !self.rest().starts_with("==") {
                    self.pos += 1;
                    let v = self.parse_expr()?;
                    kwargs.insert(ident.clone(), v);
                    pairs.push((Some(ident), Val::Null));
                    // remove placeholder? keep ignored in get_arg name lookup uses kwargs first
                    if self.eat(',') { continue; }
                    self.expect(')')?;
                    break;
                } else {
                    self.pos = save;
                }
            } else {
                self.pos = save;
            }
            let v = self.parse_expr()?;
            pairs.push((None, v));
            if self.eat(',') {
                if self.peek_char() == Some(')') { self.pos += 1; break; }
                continue;
            }
            self.expect(')')?;
            break;
        }
        Ok((pairs, kwargs))
    }
    fn parse_atom(&mut self) -> Result<Val, String> {
        self.skip_ws();
        let Some(c) = self.rest().chars().next() else { return Err("表达式不完整".to_string()); };
        match c {
            '\'' | '"' => {
                let quote = c;
                self.pos += 1;
                let mut out = String::new();
                let mut chars = self.rest().chars();
                let mut consumed = 0usize;
                while let Some(ch) = chars.next() {
                    consumed += ch.len_utf8();
                    if ch == '\\' {
                        if let Some(esc) = chars.next() {
                            consumed += esc.len_utf8();
                            match esc {
                                'n' => out.push('\n'), 't' => out.push('\t'), 'r' => out.push('\r'),
                                '\\' => out.push('\\'), '\'' => out.push('\''), '"' => out.push('"'),
                                other => { out.push('\\'); out.push(other); }
                            }
                            continue;
                        }
                    }
                    if ch == quote {
                        self.pos += consumed;
                        return Ok(Val::Str(out));
                    }
                    out.push(ch);
                }
                Err("字符串没有结束引号".to_string())
            }
            '[' => {
                self.pos += 1;
                let mut items = Vec::new();
                if self.eat(']') { return Ok(Val::List(items)); }
                loop {
                    let v = self.parse_expr()?;
                    items.push(v);
                    if self.eat(',') {
                        if self.eat(']') { break; }
                        continue;
                    }
                    self.expect(']')?;
                    break;
                }
                Ok(Val::List(items))
            }
            '{' => {
                self.pos += 1;
                let mut items = Vec::new();
                if self.eat('}') { return Ok(Val::Dict(items)); }
                loop {
                    let k = self.parse_expr()?;
                    let ks = k.as_string().ok_or_else(|| "字典键需要字符串".to_string())?;
                    self.expect(':')?;
                    let v = self.parse_expr()?;
                    items.push((ks, v));
                    if self.eat(',') {
                        if self.eat('}') { break; }
                        continue;
                    }
                    self.expect('}')?;
                    break;
                }
                Ok(Val::Dict(items))
            }
            '(' => {
                self.pos += 1;
                // tuple in parentheses with commas -> List
                let first = self.parse_expr()?;
                if self.eat(',') {
                    let mut items = vec![first];
                    loop {
                        if self.eat(')') { break; }
                        items.push(self.parse_expr()?);
                        if self.eat(',') { continue; }
                        self.expect(')')?;
                        break;
                    }
                    Ok(Val::List(items))
                } else {
                    self.expect(')')?;
                    Ok(first)
                }
            }
            '-' | '+' => {
                self.pos += 1;
                let v = self.parse_postfix()?;
                let n = v.as_f64().ok_or_else(|| "一元符号需要数字".to_string())?;
                Ok(Val::Num(if c == '-' { -n } else { n }))
            }
            _ if c.is_ascii_digit() || c == '.' => {
                let start = self.pos;
                let bytes = self.s.as_bytes();
                let mut p = self.pos;
                while p < bytes.len() {
                    let b = bytes[p] as char;
                    if b.is_ascii_digit() || b == '.' { p += 1; } else { break; }
                }
                let text = &self.s[start..p];
                self.pos = p;
                text.parse::<f64>().map(Val::Num).map_err(|_| format!("数字格式不对：{}", text))
            }
            _ if c.is_alphabetic() || c == '_' => {
                let ident = self.parse_ident().unwrap();
                match ident.as_str() {
                    "True" => return Ok(Val::Bool(true)),
                    "False" => return Ok(Val::Bool(false)),
                    "None" => return Ok(Val::Null),
                    _ => {}
                }
                if self.peek_char() == Some('(') {
                    let (pairs, kwargs) = self.parse_call_args()?;
                    if let Some(Val::Func(f)) = self.env.get(&ident).cloned() {
                        return invoke_func(&f, &pairs, &kwargs, self.env, self.ctx);
                    }
                    return call_function(&ident, &pairs, &kwargs, self.ctx);
                }
                if let Some(v) = self.env.get(&ident) { return Ok(v.clone()); }
                if matches!(ident.as_str(), "str" | "int" | "float" | "bool" | "list" | "dict" | "tuple" | "set") {
                    return Ok(Val::Str(ident));
                }
                Err(format!("未定义的变量：{}", ident))
            }
            _ => Err(format!("看不懂的字符：{:?}（位置 {}）", c, self.pos)),
        }
    }
    fn call_method(&mut self, target: Val, method: &str, pairs: &[(Option<String>, Val)], kwargs: &HashMap<String, Val>) -> Result<Val, String> {
        let arg0 = get_arg(pairs, kwargs, 0, "");
        match (target, method) {
            (Val::Str(s), "strip") => Ok(Val::Str(s.trim().to_string())),
            (Val::Str(s), "lstrip") => Ok(Val::Str(s.trim_start().to_string())),
            (Val::Str(s), "rstrip") => Ok(Val::Str(s.trim_end().to_string())),
            (Val::Str(s), "lower") => Ok(Val::Str(s.to_lowercase())),
            (Val::Str(s), "upper") => Ok(Val::Str(s.to_uppercase())),
            (Val::Str(s), "startswith") => Ok(Val::Bool(s.starts_with(&arg0.and_then(|v| v.as_string()).unwrap_or_default()))),
            (Val::Str(s), "endswith") => Ok(Val::Bool(s.ends_with(&arg0.and_then(|v| v.as_string()).unwrap_or_default()))),
            (Val::Str(s), "replace") => {
                let a = get_arg_str(pairs, kwargs, 0, "old");
                let b = get_arg_str(pairs, kwargs, 1, "new");
                Ok(Val::Str(s.replace(&a, &b)))
            }
            (Val::Str(s), "split") => {
                let sep = get_arg_str(pairs, kwargs, 0, "sep");
                if sep.is_empty() {
                    Ok(Val::List(s.split_whitespace().map(|x| Val::Str(x.to_string())).collect()))
                } else {
                    Ok(Val::List(s.split(&sep).map(|x| Val::Str(x.to_string())).collect()))
                }
            }
            (Val::Str(s), "find") => {
                let needle = get_arg_str(pairs, kwargs, 0, "sub");
                Ok(Val::Num(s.find(&needle).map(|i| i as f64).unwrap_or(-1.0)))
            }
            (Val::List(l), "append") => {
                let mut l2 = l;
                if let Some(v) = arg0 { l2.push(v); }
                Ok(Val::List(l2))
            }
            (Val::List(l), "copy") => Ok(Val::List(l)),
            (Val::Str(s), "join") => {
                let items = match arg0 {
                    Some(Val::List(items)) => items,
                    _ => return Err("join() 需要列表".to_string()),
                };
                Ok(Val::Str(items.iter().map(|v| v.display()).collect::<Vec<_>>().join(&s)))
            }
            (Val::Dict(d), "get") => {
                let key = get_arg_str(pairs, kwargs, 0, "key");
                let default = get_arg(pairs, kwargs, 1, "default").unwrap_or(Val::Null);
                Ok(d.into_iter().find(|(k, _)| k == &key).map(|(_, v)| v).unwrap_or(default))
            }
            (Val::Dict(d), "keys") => Ok(Val::List(d.into_iter().map(|(k, _)| Val::Str(k)).collect())),
            (Val::Dict(d), "values") => Ok(Val::List(d.into_iter().map(|(_, v)| v).collect())),
            (Val::Dict(d), "items") => Ok(Val::List(d.into_iter().map(|(k, v)| Val::List(vec![Val::Str(k), v])).collect())),
            (Val::Dict(d), "copy") => Ok(Val::Dict(d)),
            (Val::Str(s), "title") => {
                let mut out = String::new();
                let mut cap = true;
                for c in s.chars() {
                    if c.is_alphabetic() {
                        if cap { out.extend(c.to_uppercase()); cap = false; } else { out.extend(c.to_lowercase()); }
                    } else { out.push(c); cap = true; }
                }
                Ok(Val::Str(out))
            }
            (Val::Str(s), "capitalize") => {
                let mut chars = s.chars();
                let out = match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase(),
                    None => String::new(),
                };
                Ok(Val::Str(out))
            }
            (Val::Str(s), "isdigit") => Ok(Val::Bool(!s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))),
            (Val::Str(s), "isalpha") => Ok(Val::Bool(!s.is_empty() && s.chars().all(|c| c.is_alphabetic()))),
            (Val::Str(s), "count") => {
                let needle = get_arg_str(pairs, kwargs, 0, "sub");
                Ok(Val::Num(if needle.is_empty() { 0.0 } else { s.matches(&needle).count() as f64 }))
            }
            (Val::Str(s), "splitlines") => Ok(Val::List(s.lines().map(|x| Val::Str(x.to_string())).collect())),
            (Val::List(l), "count") => {
                let target = arg0.unwrap_or(Val::Null);
                Ok(Val::Num(l.iter().filter(|v| values_equal(v, &target)).count() as f64))
            }
            (Val::List(l), "index") => {
                let target = arg0.unwrap_or(Val::Null);
                match l.iter().position(|v| values_equal(v, &target)) {
                    Some(i) => Ok(Val::Num(i as f64)),
                    None => Err("列表里没有这个元素".to_string()),
                }
            }
            (_, other) => Err(format!("不支持的方法：.{}()", other)),
        }
    }
}

enum Flow {
    None,
    Break,
    Continue,
    Return(Val),
}

fn invoke_func(f: &Rc<FuncDef>, pairs: &[(Option<String>, Val)], kwargs: &HashMap<String, Val>, env: &HashMap<String, Val>, ctx: &mut ExecCtx) -> Result<Val, String> {
    if ctx.depth >= 16 {
        return Err(format!("{}() 调用层数太深（最多 16 层）", f.name));
    }
    let mut local = env.clone();
    let positional: Vec<Val> = pairs.iter().filter(|(n, _)| n.is_none()).map(|(_, v)| v.clone()).collect();
    let mut pi = 0usize;
    for (pname, default) in &f.params {
        let val = if let Some(v) = kwargs.get(pname) {
            v.clone()
        } else if pi < positional.len() {
            let v = positional[pi].clone();
            pi += 1;
            v
        } else if let Some(d) = default {
            eval_expr(d, &mut local, ctx).map_err(|e| format!("{}() 默认参数 {} 求值失败：{}", f.name, pname, e))?
        } else {
            return Err(format!("{}() 缺少参数 {}", f.name, pname));
        };
        local.insert(pname.clone(), val);
    }
    if pi < positional.len() {
        return Err(format!("{}() 参数太多：给了 {} 个，需要 {} 个", f.name, positional.len(), f.params.len()));
    }
    ctx.depth += 1;
    let result = exec_block(&f.body, &mut local, ctx);
    ctx.depth -= 1;
    match result? {
        Flow::Return(v) => Ok(v),
        Flow::Break | Flow::Continue => Err(format!("{}() 里的 break/continue 没有放在循环里", f.name)),
        Flow::None => Ok(Val::Null),
    }
}

fn eval_expr(expr: &str, env: &mut HashMap<String, Val>, ctx: &mut ExecCtx) -> Result<Val, String> {
    let mut p = Parser::new(expr, env, ctx);
    let v = p.parse_expr()?;
    p.skip_ws();
    if !p.rest().trim().is_empty() {
        return Err(format!("表达式后面有多余内容：{}", p.rest().chars().take(20).collect::<String>()));
    }
    Ok(v)
}

fn split_top_level(s: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut depth = 0i32;
    for ch in s.chars() {
        if let Some(q) = quote {
            cur.push(ch);
            if escaped { escaped = false; }
            else if ch == '\\' { escaped = true; }
            else if ch == q { quote = None; }
            continue;
        }
        match ch {
            '\'' | '"' => { quote = Some(ch); cur.push(ch); }
            '(' | '[' | '{' => { depth += 1; cur.push(ch); }
            ')' | ']' | '}' => { depth -= 1; cur.push(ch); }
            c if c == sep && depth == 0 => { out.push(cur.trim().to_string()); cur.clear(); }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() || !out.is_empty() { out.push(cur.trim().to_string()); }
    out
}

fn is_ident(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_alphanumeric() || c == '_')
}

fn header_arg<'a>(text: &'a str, kw: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(kw)?;
    let next = rest.chars().next()?;
    if next.is_whitespace() || next == ':' { Some(rest.trim_start()) } else { None }
}

#[derive(Clone, Debug)]
struct Line {
    indent: usize,
    text: String,
    no: usize,
}

fn count_indent(s: &str) -> usize {
    let mut n = 0usize;
    for ch in s.chars() {
        match ch {
            ' ' => n += 1,
            '\t' => n += 4 - (n % 4),
            _ => break,
        }
    }
    n
}

fn lex_lines(code: &str) -> Result<Vec<Line>, String> {
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut start_no = 0usize;
    let mut base_indent = 0usize;
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (i, raw) in code.lines().enumerate() {
        let line_no = i + 1;
        let clean = strip_comment(raw);
        if buf.is_empty() {
            if clean.trim().is_empty() { continue; }
            start_no = line_no;
            base_indent = count_indent(&clean);
        }
        let mut piece = clean.trim().to_string();
        let mut cont_bs = false;
        if quote.is_none() && piece.ends_with('\\') {
            piece.pop();
            cont_bs = true;
        }
        if !buf.is_empty() { buf.push(' '); }
        buf.push_str(&piece);
        for ch in piece.chars() {
            if let Some(q) = quote {
                if escaped { escaped = false; }
                else if ch == '\\' { escaped = true; }
                else if ch == q { quote = None; }
                continue;
            }
            match ch {
                '\'' | '"' => quote = Some(ch),
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
        }
        if depth <= 0 && quote.is_none() && !cont_bs {
            out.push(Line { indent: base_indent, text: buf.trim().to_string(), no: start_no });
            buf.clear();
            depth = 0;
            quote = None;
            escaped = false;
        }
    }
    if !buf.trim().is_empty() {
        if depth > 0 || quote.is_some() {
            return Err(format!("第 {} 行开始的多行语句没有结束", start_no));
        }
        out.push(Line { indent: base_indent, text: buf.trim().to_string(), no: start_no });
    }
    Ok(out)
}

fn parse_indented_body(lines: &[Line], idx: &mut usize, parent_indent: usize, header_line: usize) -> Result<Vec<Stmt>, String> {
    if *idx >= lines.len() || lines[*idx].indent <= parent_indent {
        return Err(format!("第 {} 行：冒号后面缺少缩进代码块", header_line));
    }
    let child_indent = lines[*idx].indent;
    parse_block(lines, idx, child_indent)
}

fn parse_block(lines: &[Line], idx: &mut usize, indent: usize) -> Result<Vec<Stmt>, String> {
    let mut out: Vec<Stmt> = Vec::new();
    while *idx < lines.len() {
        let line = lines[*idx].clone();
        if line.indent < indent { break; }
        if line.indent > indent { return Err(format!("第 {} 行：缩进对不上", line.no)); }
        let text = line.text.trim().to_string();
        if let Some(rest) = header_arg(&text, "if") {
            let Some(cond) = rest.strip_suffix(':') else { return Err(format!("第 {} 行：if 后面少了冒号", line.no)); };
            let cond = cond.trim().to_string();
            if cond.is_empty() { return Err(format!("第 {} 行：if 后面缺少条件", line.no)); }
            let base_indent = line.indent;
            *idx += 1;
            let body = parse_indented_body(lines, idx, base_indent, line.no)?;
            let mut branches = vec![(cond, body, line.no)];
            let mut orelse: Vec<Stmt> = Vec::new();
            while *idx < lines.len() && lines[*idx].indent == base_indent {
                let t2 = lines[*idx].text.trim().to_string();
                if let Some(r2) = header_arg(&t2, "elif") {
                    let Some(c2) = r2.strip_suffix(':') else { return Err(format!("第 {} 行：elif 后面少了冒号", lines[*idx].no)); };
                    let no2 = lines[*idx].no;
                    *idx += 1;
                    let b2 = parse_indented_body(lines, idx, base_indent, no2)?;
                    branches.push((c2.trim().to_string(), b2, no2));
                } else if t2 == "else:" {
                    let no2 = lines[*idx].no;
                    *idx += 1;
                    orelse = parse_indented_body(lines, idx, base_indent, no2)?;
                    break;
                } else { break; }
            }
            out.push(Stmt::If { branches, orelse });
            continue;
        }
        if text == "elif:" || text.starts_with("elif ") || text == "else:" || text.starts_with("else ") {
            return Err(format!("第 {} 行：{} 前面没有对应的 if", line.no, text.split(':').next().unwrap_or("else").trim()));
        }
        if let Some(rest) = header_arg(&text, "for") {
            let Some(inner) = rest.strip_suffix(':') else { return Err(format!("第 {} 行：for 后面少了冒号", line.no)); };
            let inner = inner.trim();
            let Some((targets_s, iter_s)) = inner.split_once(" in ") else {
                return Err(format!("第 {} 行：for 语句应写成 for x in 列表:", line.no));
            };
            let targets: Vec<String> = targets_s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
            if targets.is_empty() || !targets.iter().all(|t| is_ident(t)) {
                return Err(format!("第 {} 行：for 的变量名不对：{}", line.no, targets_s));
            }
            let iter = iter_s.trim().to_string();
            if iter.is_empty() { return Err(format!("第 {} 行：for 后面缺少可遍历对象", line.no)); }
            let base_indent = line.indent;
            *idx += 1;
            let body = parse_indented_body(lines, idx, base_indent, line.no)?;
            let mut orelse = Vec::new();
            if *idx < lines.len() && lines[*idx].indent == base_indent && lines[*idx].text.trim() == "else:" {
                let no2 = lines[*idx].no;
                *idx += 1;
                orelse = parse_indented_body(lines, idx, base_indent, no2)?;
            }
            out.push(Stmt::For { targets, iter, body, orelse, line: line.no });
            continue;
        }
        if let Some(rest) = header_arg(&text, "while") {
            let Some(cond) = rest.strip_suffix(':') else { return Err(format!("第 {} 行：while 后面少了冒号", line.no)); };
            let cond = cond.trim().to_string();
            if cond.is_empty() { return Err(format!("第 {} 行：while 后面缺少条件", line.no)); }
            let base_indent = line.indent;
            *idx += 1;
            let body = parse_indented_body(lines, idx, base_indent, line.no)?;
            let mut orelse = Vec::new();
            if *idx < lines.len() && lines[*idx].indent == base_indent && lines[*idx].text.trim() == "else:" {
                let no2 = lines[*idx].no;
                *idx += 1;
                orelse = parse_indented_body(lines, idx, base_indent, no2)?;
            }
            out.push(Stmt::While { cond, body, orelse, line: line.no });
            continue;
        }
        if let Some(rest) = header_arg(&text, "def") {
            let Some(inner) = rest.strip_suffix(':') else { return Err(format!("第 {} 行：def 后面少了冒号", line.no)); };
            let inner = inner.trim();
            let Some(open) = inner.find('(') else { return Err(format!("第 {} 行：def 后面需要函数名和括号", line.no)); };
            if !inner.ends_with(')') { return Err(format!("第 {} 行：def 的参数列表缺少右括号", line.no)); }
            let name = inner[..open].trim().to_string();
            if !is_ident(&name) { return Err(format!("第 {} 行：函数名不对：{}", line.no, name)); }
            let params_s = &inner[open + 1..inner.len() - 1];
            let mut params: Vec<(String, Option<String>)> = Vec::new();
            if !params_s.trim().is_empty() {
                for part in split_top_level(params_s, ',') {
                    let part = part.trim();
                    if part.is_empty() { continue; }
                    if part.starts_with('*') { return Err(format!("第 {} 行：暂不支持 *args/**kwargs", line.no)); }
                    let (pname, default) = if let Some((a, b)) = part.split_once('=') {
                        (a.trim().to_string(), Some(b.trim().to_string()))
                    } else {
                        (part.to_string(), None)
                    };
                    if !is_ident(&pname) { return Err(format!("第 {} 行：参数名不对：{}", line.no, pname)); }
                    params.push((pname, default));
                }
            }
            let base_indent = line.indent;
            *idx += 1;
            let body = parse_indented_body(lines, idx, base_indent, line.no)?;
            out.push(Stmt::Def { name, params, body, line: line.no });
            continue;
        }
        if text.starts_with("try:") || text.starts_with("with ") || text.starts_with("class ") {
            let kw = text.split(|c: char| c == ':' || c.is_whitespace()).next().unwrap_or("");
            return Err(format!("第 {} 行：暂不支持 `{}` 语句（支持 if/elif/else、for、while、def）", line.no, kw));
        }
        *idx += 1;
        for stmt in split_statements(&text) {
            let stmt = stmt.trim().to_string();
            if stmt.is_empty() { continue; }
            out.push(Stmt::Simple(stmt, line.no));
        }
    }
    Ok(out)
}

fn parse_program(code: &str) -> Result<Vec<Stmt>, String> {
    let lines = lex_lines(code)?;
    if lines.is_empty() { return Ok(vec![]); }
    if lines[0].indent != 0 {
        return Err(format!("第 {} 行：最外层代码不要缩进", lines[0].no));
    }
    let mut idx = 0usize;
    let program = parse_block(&lines, &mut idx, 0)?;
    if idx < lines.len() {
        return Err(format!("第 {} 行：缩进对不上", lines[idx].no));
    }
    Ok(program)
}

fn eval_condition(expr: &str, env: &mut HashMap<String, Val>, ctx: &mut ExecCtx, line: usize) -> Result<bool, String> {
    match eval_expr(expr, env, ctx) {
        Ok(v) => Ok(v.truthy()),
        Err(e) => Err(format!("第 {} 行：{}", line, e)),
    }
}

fn check_limits(ctx: &mut ExecCtx) -> Result<(), String> {
    ctx.steps += 1;
    if ctx.steps > ctx.step_limit {
        return Err(format!("执行步数太多（超过 {} 步），可能是死循环", ctx.step_limit));
    }
    if ctx.start.elapsed().as_millis() as u64 > ctx.timeout_ms {
        return Err(format!("超时（timeout_ms={}）", ctx.timeout_ms));
    }
    Ok(())
}

fn exec_block(stmts: &[Stmt], env: &mut HashMap<String, Val>, ctx: &mut ExecCtx) -> Result<Flow, String> {
    for st in stmts {
        let flow = exec_stmt(st, env, ctx)?;
        if !matches!(flow, Flow::None) {
            return Ok(flow);
        }
    }
    Ok(Flow::None)
}

fn exec_stmt(st: &Stmt, env: &mut HashMap<String, Val>, ctx: &mut ExecCtx) -> Result<Flow, String> {
    check_limits(ctx)?;
    match st {
        Stmt::Def { name, params, body, line } => {
            let _ = line;
            env.insert(name.clone(), Val::Func(Rc::new(FuncDef { name: name.clone(), params: params.clone(), body: body.clone() })));
            Ok(Flow::None)
        }
        Stmt::If { branches, orelse } => {
            for (cond, body, line) in branches {
                if eval_condition(cond, env, ctx, *line)? {
                    return exec_block(body, env, ctx);
                }
            }
            exec_block(orelse, env, ctx)
        }
        Stmt::For { targets, iter, body, orelse, line } => {
            let iterable = match eval_expr(iter, env, ctx) {
                Ok(v) => v,
                Err(e) => return Err(format!("第 {} 行：{}", line, e)),
            };
            let items = as_iter(&iterable).map_err(|e| format!("第 {} 行：{}", line, e))?;
            let mut broke = false;
            for item in items {
                check_limits(ctx)?;
                if targets.len() == 1 {
                    env.insert(targets[0].clone(), item);
                } else {
                    let parts = match &item {
                        Val::List(l) => l.clone(),
                        other => return Err(format!("第 {} 行：这个循环变量需要解包，但拿到的是 {}", line, other.repr())),
                    };
                    if parts.len() != targets.len() {
                        return Err(format!("第 {} 行：要解包 {} 个变量，但这一项有 {} 个值", line, targets.len(), parts.len()));
                    }
                    for (t, v) in targets.iter().zip(parts.into_iter()) {
                        env.insert(t.clone(), v);
                    }
                }
                match exec_block(body, env, ctx)? {
                    Flow::Break => { broke = true; break; }
                    Flow::Continue | Flow::None => {}
                    Flow::Return(v) => return Ok(Flow::Return(v)),
                }
            }
            if !broke {
                return exec_block(orelse, env, ctx);
            }
            Ok(Flow::None)
        }
        Stmt::While { cond, body, orelse, line } => {
            let mut broke = false;
            loop {
                check_limits(ctx)?;
                if !eval_condition(cond, env, ctx, *line)? { break; }
                match exec_block(body, env, ctx)? {
                    Flow::Break => { broke = true; break; }
                    Flow::Continue | Flow::None => {}
                    Flow::Return(v) => return Ok(Flow::Return(v)),
                }
            }
            if !broke {
                return exec_block(orelse, env, ctx);
            }
            Ok(Flow::None)
        }
        Stmt::Simple(stmt, line) => exec_simple(stmt, *line, env, ctx),
    }
}

fn apply_aug(op: &str, cur: Val, rhs: Val) -> Result<Val, String> {
    match op {
        "+=" => add_values(cur, rhs),
        "-=" => {
            let x = cur.as_f64().ok_or_else(|| "-= 左边需要数字".to_string())?;
            let y = rhs.as_f64().ok_or_else(|| "-= 右边需要数字".to_string())?;
            Ok(Val::Num(x - y))
        }
        "*=" => mul_values(cur, rhs),
        "/=" => div_values(cur, rhs, false),
        "//=" => div_values(cur, rhs, true),
        "%=" => mod_values(cur, rhs),
        _ => Err(format!("不认识的赋值运算符 {}", op)),
    }
}

fn find_aug_assignment(stmt: &str) -> Option<(String, String, String)> {
    for op in ["+=", "-=", "*=", "/=", "//=", "%="] {
        let mut quote: Option<char> = None;
        let mut depth = 0i32;
        let bytes = stmt.as_bytes();
        let mut i = 0usize;
        while i + op.len() <= bytes.len() {
            let ch = bytes[i] as char;
            if let Some(q) = quote {
                if ch == '\\' { i += 2; continue; }
                if ch == q { quote = None; }
                i += 1;
                continue;
            }
            match ch {
                '\'' | '"' => quote = Some(ch),
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
            if depth == 0 && !stmt[i..].starts_with(op) {
                // continue scanning; only match if the lhs ends right here
            }
            if depth == 0 {
                if op == "/=" && stmt[i..].starts_with("//=") {
                    i += 1;
                    continue;
                }
                if stmt[i..].starts_with(op) {
                    let lhs = stmt[..i].trim();
                    if is_ident(lhs) {
                        return Some((lhs.to_string(), op.to_string(), stmt[i + op.len()..].trim().to_string()));
                    }
                }
            }
            i += 1;
        }
    }
    None
}

fn set_target(lhs: &str, val: Val, env: &mut HashMap<String, Val>, ctx: &mut ExecCtx) -> Result<(), String> {
    if is_ident(lhs) {
        env.insert(lhs.to_string(), val);
        return Ok(());
    }
    if let Some(dot) = lhs.find('.') {
        if !lhs.contains('[') && lhs[dot + 1..].chars().all(|c| c.is_alphanumeric() || c == '_') {
            let base = lhs[..dot].trim();
            let key = lhs[dot + 1..].trim().to_string();
            if is_ident(base) && !key.is_empty() {
                let mut container = env.get(base).cloned().ok_or_else(|| format!("未定义的变量：{}", base))?;
                match &mut container {
                    Val::Dict(items) => {
                        if let Some((_, v)) = items.iter_mut().find(|(k, _)| k == &key) { *v = val; }
                        else { items.push((key, val)); }
                        env.insert(base.to_string(), container);
                        return Ok(());
                    }
                    _ => return Err(format!("{} 不是字典，不能设置 .{}", base, key)),
                }
            }
        }
    }
    if lhs.ends_with(']') {
        if let Some(open) = lhs.find('[') {
            let base = lhs[..open].trim();
            let inside = &lhs[open + 1..lhs.len() - 1];
            if is_ident(base) {
                let idx = eval_expr(inside, env, ctx)?;
                let mut container = env.get(base).cloned().ok_or_else(|| format!("未定义的变量：{}", base))?;
                match &mut container {
                    Val::List(items) => {
                        let n = items.len() as i64;
                        let mut i = idx.as_f64().ok_or_else(|| "列表下标需要数字".to_string())? as i64;
                        if i < 0 { i += n; }
                        if i < 0 || i >= n { return Err("列表下标越界".to_string()); }
                        items[i as usize] = val;
                        env.insert(base.to_string(), container);
                        return Ok(());
                    }
                    Val::Dict(items) => {
                        let key = idx.as_string().unwrap_or_else(|| idx.display());
                        if let Some((_, v)) = items.iter_mut().find(|(k, _)| k == &key) { *v = val; }
                        else { items.push((key, val)); }
                        env.insert(base.to_string(), container);
                        return Ok(());
                    }
                    _ => return Err(format!("{} 不支持下标赋值", base)),
                }
            }
        }
    }
    Err(format!("看不懂的赋值左边：{}", lhs))
}

fn try_mutating_method(stmt: &str, env: &mut HashMap<String, Val>, ctx: &mut ExecCtx) -> Result<Option<Flow>, String> {
    let Some(open) = stmt.find('(') else { return Ok(None); };
    if !stmt.ends_with(')') { return Ok(None); }
    let head = stmt[..open].trim();
    let Some((base, method)) = head.split_once('.') else { return Ok(None); };
    if !is_ident(base) || !is_ident(method) { return Ok(None); }
    let mutating = matches!(method, "append" | "extend" | "insert" | "pop" | "remove" | "clear" | "sort" | "reverse" | "update" | "setdefault" | "discard" | "add");
    if !mutating { return Ok(None); }
    let Some(mut value) = env.get(base).cloned() else { return Ok(None); };
    let (pairs, kwargs) = {
        let mut p = Parser::new(&stmt[open..], env, ctx);
        p.parse_call_args()?
    };
    let _ = &kwargs;
    match (&mut value, method) {
        (Val::List(list), "append") => {
            let v = get_arg(&pairs, &kwargs, 0, "item").ok_or_else(|| "append() 需要参数".to_string())?;
            list.push(v);
        }
        (Val::List(list), "extend") => {
            let v = get_arg(&pairs, &kwargs, 0, "iterable").ok_or_else(|| "extend() 需要参数".to_string())?;
            list.extend(as_iter(&v)?);
        }
        (Val::List(list), "insert") => {
            let i = get_arg_i64(&pairs, &kwargs, 0, "index", 0);
            let v = get_arg(&pairs, &kwargs, 1, "item").ok_or_else(|| "insert() 需要值".to_string())?;
            let idx = if i < 0 { (list.len() as i64 + i).max(0) as usize } else { (i as usize).min(list.len()) };
            list.insert(idx, v);
        }
        (Val::List(list), "pop") => {
            if list.is_empty() { return Err("空列表不能 pop()".to_string()); }
            let i = get_arg_i64(&pairs, &kwargs, 0, "index", (list.len() as i64) - 1);
            let idx = if i < 0 { list.len() as i64 + i } else { i };
            if idx < 0 || idx >= list.len() as i64 { return Err("pop() 下标越界".to_string()); }
            list.remove(idx as usize);
        }
        (Val::List(list), "remove") => {
            let target = get_arg(&pairs, &kwargs, 0, "value").unwrap_or(Val::Null);
            let Some(pos) = list.iter().position(|v| values_equal(v, &target)) else { return Err("remove() 找不到这个元素".to_string()); };
            list.remove(pos);
        }
        (Val::List(list), "clear") => list.clear(),
        (Val::List(list), "reverse") => list.reverse(),
        (Val::List(list), "sort") => {
            list.sort_by(|a, b| {
                if let (Some(x), Some(y)) = (a.as_f64(), b.as_f64()) {
                    x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal)
                } else { a.display().cmp(&b.display()) }
            });
            if get_arg_bool(&pairs, &kwargs, 0, "reverse", false) { list.reverse(); }
        }
        (Val::Dict(d), "update") => {
            match get_arg(&pairs, &kwargs, 0, "other") {
                Some(Val::Dict(other)) => {
                    for (k, v) in other {
                        if let Some((_, old)) = d.iter_mut().find(|(x, _)| x == &k) { *old = v; } else { d.push((k, v)); }
                    }
                }
                Some(Val::List(items)) => {
                    for item in items {
                        if let Val::List(pair) = item {
                            if pair.len() >= 2 {
                                let key = pair[0].as_string().unwrap_or_else(|| pair[0].display());
                                let val = pair[1].clone();
                                if let Some((_, old)) = d.iter_mut().find(|(x, _)| x == &key) { *old = val; } else { d.push((key, val)); }
                            }
                        }
                    }
                }
                _ => {}
            }
            for (name, val) in pairs.iter().filter_map(|(n, v)| n.as_ref().map(|n| (n, v))) {
                if !matches!(val, Val::Null) {
                    if let Some((_, old)) = d.iter_mut().find(|(x, _)| x == name) { *old = val.clone(); } else { d.push((name.clone(), val.clone())); }
                }
            }
        }
        (Val::Dict(d), "setdefault") => {
            let key = get_arg_str(&pairs, &kwargs, 0, "key");
            if !d.iter().any(|(k, _)| k == &key) {
                let default = get_arg(&pairs, &kwargs, 1, "default").unwrap_or(Val::Null);
                d.push((key, default));
            }
        }
        (Val::Dict(d), "pop") => {
            let key = get_arg_str(&pairs, &kwargs, 0, "key");
            if let Some(pos) = d.iter().position(|(k, _)| k == &key) { d.remove(pos); }
            else if get_arg(&pairs, &kwargs, 1, "default").is_none() {
                return Err(format!("字典没有键 {}", key));
            }
        }
        (Val::Dict(d), "clear") => d.clear(),
        _ => return Ok(None),
    }
    env.insert(base.to_string(), value);
    Ok(Some(Flow::None))
}

fn exec_simple(stmt: &str, line: usize, env: &mut HashMap<String, Val>, ctx: &mut ExecCtx) -> Result<Flow, String> {
    let s = stmt.trim();
    if s.is_empty() || s == "pass" || s.starts_with("import ") || s.starts_with("from ") {
        return Ok(Flow::None);
    }
    if s == "break" { return Ok(Flow::Break); }
    if s == "continue" { return Ok(Flow::Continue); }
    if s == "return" { return Ok(Flow::Return(Val::Null)); }
    if let Some(rest) = s.strip_prefix("return ") {
        let v = eval_expr(rest.trim(), env, ctx).map_err(|e| format!("第 {} 行：{}", line, e))?;
        return Ok(Flow::Return(v));
    }
    if let Some((lhs, op, rhs)) = find_aug_assignment(s) {
        let rhs_val = eval_expr(&rhs, env, ctx).map_err(|e| format!("第 {} 行：{}", line, e))?;
        let cur = if is_ident(&lhs) {
            env.get(&lhs).cloned().ok_or_else(|| format!("第 {} 行：未定义的变量：{}", line, lhs))?
        } else {
            eval_expr(&lhs, env, ctx).map_err(|e| format!("第 {} 行：{}", line, e))?
        };
        let new_val = apply_aug(&op, cur, rhs_val).map_err(|e| format!("第 {} 行：{}", line, e))?;
        set_target(&lhs, new_val, env, ctx).map_err(|e| format!("第 {} 行：{}", line, e))?;
        return Ok(Flow::None);
    }
    if let Some((lhs, rhs)) = find_assignment(s) {
        let val = eval_expr(&rhs, env, ctx).map_err(|e| format!("第 {} 行：{}", line, e))?;
        let targets = split_top_level(&lhs, ',');
        if targets.len() > 1 {
            let parts = match val {
                Val::List(l) => l,
                Val::Str(txt) => txt.chars().map(|c| Val::Str(c.to_string())).collect(),
                other => return Err(format!("第 {} 行：要解包 {} 个变量，但右边只有一个值 {}", line, targets.len(), other.repr())),
            };
            if parts.len() != targets.len() {
                return Err(format!("第 {} 行：左边 {} 个变量，右边 {} 个值，对不上", line, targets.len(), parts.len()));
            }
            for (t, v) in targets.iter().zip(parts.into_iter()) {
                set_target(t.trim(), v, env, ctx).map_err(|e| format!("第 {} 行：{}", line, e))?;
            }
        } else {
            set_target(lhs.trim(), val, env, ctx).map_err(|e| format!("第 {} 行：{}", line, e))?;
        }
        return Ok(Flow::None);
    }
    if let Some(flow) = try_mutating_method(s, env, ctx).map_err(|e| format!("第 {} 行：{}", line, e))? {
        return Ok(flow);
    }
    eval_expr(s, env, ctx).map_err(|e| format!("第 {} 行：{}", line, e))?;
    Ok(Flow::None)
}

fn strip_comment(line: &str) -> String {
    let mut out = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in line.chars() {
        if let Some(q) = quote {
            out.push(ch);
            if escaped { escaped = false; }
            else if ch == '\\' { escaped = true; }
            else if ch == q { quote = None; }
        } else if ch == '\'' || ch == '"' {
            quote = Some(ch);
            out.push(ch);
        } else if ch == '#' {
            break;
        } else {
            out.push(ch);
        }
    }
    out
}

fn split_statements(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut depth = 0i32;
    let mut escaped = false;
    for ch in line.chars() {
        if let Some(q) = quote {
            cur.push(ch);
            if escaped { escaped = false; }
            else if ch == '\\' { escaped = true; }
            else if ch == q { quote = None; }
            continue;
        }
        match ch {
            '\'' | '"' => { quote = Some(ch); cur.push(ch); }
            '(' | '[' | '{' => { depth += 1; cur.push(ch); }
            ')' | ']' | '}' => { depth -= 1; cur.push(ch); }
            ';' if depth == 0 => { if !cur.trim().is_empty() { out.push(cur.trim().to_string()); } cur.clear(); }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() { out.push(cur.trim().to_string()); }
    out
}

fn find_assignment(stmt: &str) -> Option<(String, String)> {
    let mut quote: Option<char> = None;
    let mut depth = 0i32;
    let bytes = stmt.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let ch = bytes[i] as char;
        if let Some(q) = quote {
            if ch == '\\' { i += 2; continue; }
            if ch == q { quote = None; }
            i += 1;
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            '=' if depth == 0 => {
                let prev = if i > 0 { bytes[i - 1] as char } else { ' ' };
                let next = if i + 1 < bytes.len() { bytes[i + 1] as char } else { ' ' };
                if prev != '=' && prev != '!' && prev != '<' && prev != '>' && next != '=' {
                    let lhs = stmt[..i].trim();
                    let rhs = stmt[i + 1..].trim();
                    if !lhs.is_empty() && (is_ident(lhs) || split_top_level(lhs, ',').iter().all(|x| is_ident(x.trim())) || (lhs.contains('[') || lhs.contains('.')) && lhs.chars().next().map(|c| c.is_alphabetic() || c == '_').unwrap_or(false)) {
                        return Some((lhs.to_string(), rhs.to_string()));
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

pub fn run(args: &Value) -> ToolResult {
    let a = args_obj(args);
    let code = arg_string(&a, "code", "");
    if code.trim().is_empty() {
        return Ok(ok_text("Error: code 是空的，没东西可跑"));
    }
    let budget = arg_i64(&a, "budget", 40).clamp(1, 200) as usize;
    let timeout_ms = arg_i64(&a, "timeout_ms", 30000).clamp(1000, 300000) as u64;
    let mut env: HashMap<String, Val> = HashMap::new();
    let mut ctx = ExecCtx {
        calls: 0, budget, timeout_ms, start: Instant::now(), logs: Vec::new(), used_real_input: false,
        depth: 0, steps: 0, step_limit: 200000,
    };
    let mut failure: Option<String> = None;
    match parse_program(&code) {
        Err(e) => failure = Some(e),
        Ok(program) => match exec_block(&program, &mut env, &mut ctx) {
            Ok(Flow::None) => {}
            Ok(Flow::Break) | Ok(Flow::Continue) => failure = Some("break/continue 只能放在循环里面".to_string()),
            Ok(Flow::Return(_)) => failure = Some("return 只能放在函数里面".to_string()),
            Err(e) => failure = Some(e),
        },
    }
    let mut parts: Vec<String> = Vec::new();
    if !ctx.logs.is_empty() { parts.push(ctx.logs.join("\n")); }
    parts.push(format!("{} 步 / 预算 {} 步，用时 {:.2}s。", ctx.calls, ctx.budget, ctx.start.elapsed().as_secs_f64()));
    if let Some(f) = failure {
        parts.push(format!("停在这里：{}", f));
    } else {
        parts.push("跑完了。".to_string());
    }
    if ctx.used_real_input {
        parts.push("这一段用了真实键鼠，用户手上的输入被打断过。".to_string());
    }
    Ok(ok_text(parts.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_format_handles_tuples_and_escapes() {
        let arg = Val::List(vec![Val::Str("ok".into()), Val::Num(7.0)]);
        let out = format_percent("state=%s n=%d %%", &arg).unwrap();
        assert_eq!(out.display(), "state=ok n=7 %");
    }

    #[test]
    fn split_statements_respects_quotes_and_parens() {
        let parts = split_statements("a = (1 + 2); b = 'x;y'; write('a', a)");
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[1], "b = 'x;y'");
    }

    #[test]
    fn strip_comment_keeps_hash_inside_string() {
        assert_eq!(strip_comment("x = '# not comment' # real comment").trim(), "x = '# not comment'");
    }

    fn run_text(code: &str) -> String {
        let args = json!({"code": code, "budget": 10, "timeout_ms": 5000});
        let res = run(&args).unwrap();
        res.get("content").and_then(|c| c.get(0)).and_then(|c| c.get("text")).and_then(|t| t.as_str()).unwrap_or("").to_string()
    }

    #[test]
    fn script_runs_basic_program() {
        let text = run_text("x = len('abc')\nlog('n=%d' % x)\n");
        assert!(text.contains("n=3"));
        assert!(text.contains("跑完了"));
    }

    #[test]
    fn script_supports_if_elif_else_and_comparisons() {
        let code = "x = 5\nif x < 3:\n    log('small')\nelif x <= 5 and not x == 4:\n    log('mid')\nelse:\n    log('big')\n";
        let text = run_text(code);
        assert!(text.contains("mid"), "{}", text);
        assert!(!text.contains("small"), "{}", text);
        assert!(text.contains("跑完了"), "{}", text);
    }

    #[test]
    fn script_supports_for_while_break_continue_and_mutation() {
        let code = "items = []\nfor i in range(1, 7):\n    if i % 2 == 0:\n        continue\n    if i > 5:\n        break\n    items.append(i)\nn = 0\nwhile n < 3:\n    n += 1\nlog('%s / %d' % ('-'.join([str(v) for v in items]), n))\n";
        // list comprehension isn't part of the dialect, so use a plain loop for display
        let code = code.replace("[str(v) for v in items]", "items");
        let text = run_text(&code);
        assert!(text.contains("1-3-5 / 3"), "{}", text);
        assert!(text.contains("跑完了"), "{}", text);
    }

    #[test]
    fn script_supports_functions_recursion_defaults() {
        let code = "def fact(n):\n    if n <= 1:\n        return 1\n    return n * fact(n - 1)\ndef wrap(s, left='[', right=']'):\n    return left + s + right\nlog(wrap('ok'))\nlog(fact(5))\n";
        let text = run_text(code);
        assert!(text.contains("[ok]"), "{}", text);
        assert!(text.contains("120"), "{}", text);
        assert!(text.contains("跑完了"), "{}", text);
    }

    #[test]
    fn script_supports_dicts_index_unpack_and_multiline() {
        let code = "counts = {}\nfor w in ['a', 'b', 'a']:\n    counts[w] = counts.get(w, 0) + 1\nfor i, k in enumerate(sorted(counts.keys())):\n    log('%d:%s=%d' % (i, k, counts[k]))\nnums = [\n    3,\n    1,\n    2,\n]\nnums.sort()\nlog(nums)\n";
        let text = run_text(code);
        assert!(text.contains("0:a=2"), "{}", text);
        assert!(text.contains("1:b=1"), "{}", text);
        assert!(text.contains("[1, 2, 3]"), "{}", text);
        assert!(text.contains("跑完了"), "{}", text);
    }

    #[test]
    fn script_reports_missing_colon_or_bad_indent() {
        let missing = run_text("if True\n    log('x')\n");
        assert!(missing.contains("停在这里"), "{}", missing);
        let try_err = run_text("try:\n    log('x')\n");
        assert!(try_err.contains("暂不支持"), "{}", try_err);
    }
}
