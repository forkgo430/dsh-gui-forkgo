use super::*;
use serde_json::Value;
use std::time::Duration;

fn decode_entities(s: &str) -> String {
    let mut out = s.to_string();
    for (k, v) in [
        ("&nbsp;", " "), ("&amp;", "&"), ("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""),
        ("&#39;", "'"), ("&apos;", "'"), ("&mdash;", "—"), ("&ndash;", "–"), ("&hellip;", "…"),
        ("&middot;", "·"), ("&copy;", "©"), ("&reg;", "®"), ("&times;", "×"), ("&laquo;", "«"), ("&raquo;", "»"),
    ] {
        out = out.replace(k, v);
    }
    // numeric entities
    let mut res = String::with_capacity(out.len());
    let chars: Vec<char> = out.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '&' && i + 2 < chars.len() && chars[i + 1] == '#' {
            let mut j = i + 2;
            let hex = chars.get(j) == Some(&'x') || chars.get(j) == Some(&'X');
            if hex { j += 1; }
            let start = j;
            while j < chars.len() && chars[j] != ';' && j - start < 8 { j += 1; }
            if j < chars.len() && chars[j] == ';' && j > start {
                let digits: String = chars[start..j].iter().collect();
                if let Ok(code) = u32::from_str_radix(&digits, if hex { 16 } else { 10 }) {
                    if let Some(c) = char::from_u32(code) {
                        res.push(c);
                        i = j + 1;
                        continue;
                    }
                }
            }
        }
        res.push(chars[i]);
        i += 1;
    }
    res
}

fn html_to_text(html: &str) -> String {
    let mut s = html.to_string();
    // remove comments, scripts, styles, noscript, svg
    for (open, close) in [("<!--", "-->"), ("<script", "</script>"), ("<style", "</style>"), ("<noscript", "</noscript>"), ("<svg", "</svg>")] {
        loop {
            let lower = s.to_lowercase();
            let Some(start) = lower.find(open) else { break; };
            let Some(rel_end) = lower[start..].find(close) else {
                s.truncate(start);
                break;
            };
            let end = start + rel_end + close.len();
            let before = s[..start].to_string();
            let after = s[end..].to_string();
            s = before + " " + &after;
        }
    }
    // block tags -> newline
    let lower = s.to_lowercase();
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    let bytes = s.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'<' {
            if let Some(rel) = s[i..].find('>') {
                let tag_end = i + rel;
                let tag: String = lower[i..tag_end].chars().take(30).collect();
                let is_block = ["br", "p", "div", "li", "tr", "h1", "h2", "h3", "h4", "h5", "h6", "section", "article", "table", "ul", "ol", "pre", "blockquote", "hr"].iter().any(|t| tag.starts_with(&format!("<{}", t)) || tag.starts_with(&format!("</{}", t)));
                if is_block { out.push('\n'); } else { out.push(' '); }
                i = tag_end + 1;
                continue;
            }
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    let out = decode_entities(&out);
    let mut lines = Vec::new();
    for line in out.lines() {
        let cleaned: String = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !cleaned.is_empty() {
            lines.push(cleaned);
        }
    }
    let mut text = lines.join("\n");
    if text.chars().count() > 30000 {
        text = text.chars().take(30000).collect();
    }
    text
}

fn fetch_url(url: &str) -> Result<String, String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("url 需要以 http:// 或 https:// 开头".to_string());
    }
    let args = vec![
        "-L".to_string(), "-sS".to_string(), "--max-time".to_string(), "25".to_string(),
        "-A".to_string(), "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36".to_string(),
        "--compressed".to_string(),
        url.to_string(),
    ];
    let (out, code, timed_out) = run_capture_command("curl.exe", &args, Some(Duration::from_secs(30)));
    if timed_out {
        return Err("抓取超时（30 秒）".to_string());
    }
    if let Some(c) = code {
        if c != 0 {
            return Err(format!("curl 退出码 {}：{}", c, out.chars().take(300).collect::<String>()));
        }
    }
    if out.trim().is_empty() {
        // fallback to PowerShell
        let ps = format!(
            "$ProgressPreference='SilentlyContinue'; [Console]::OutputEncoding=[Text.Encoding]::UTF8; (Invoke-WebRequest -UseBasicParsing -Uri '{}' -TimeoutSec 25).Content",
            url.replace('\'', "''")
        );
        let (o2, c2, t2) = run_capture_command("powershell.exe", &["-NoProfile".to_string(), "-Command".to_string(), ps], Some(Duration::from_secs(30)));
        if t2 || (c2.is_some() && c2 != Some(0)) || o2.trim().is_empty() {
            let err_snip = if o2.trim().is_empty() { "空响应".to_string() } else { o2.chars().take(300).collect::<String>() };
            return Err(format!("抓取失败：{}", err_snip));
        }
        return Ok(o2);
    }
    Ok(out)
}

pub fn run(args: &Value) -> ToolResult {
    let a = args_obj(args);
    let url = arg_string(&a, "url", "");
    if url.trim().is_empty() {
        return Err("Scrape 需要 url".to_string());
    }
    let query = arg_string(&a, "query", "");
    let html = fetch_url(url.trim())?;
    let text = html_to_text(&html);
    if text.trim().is_empty() {
        return Ok(ok_text(format!("URL: {}\nContent:\n（页面没有可读文本）", url)));
    }
    let max_out = 12000usize;
    let lower_text = text.to_lowercase();
    if !query.trim().is_empty() {
        let terms: Vec<String> = query.split_whitespace().map(|t| t.to_lowercase()).filter(|t| !t.is_empty()).collect();
        let lines: Vec<&str> = text.lines().collect();
        let mut hits: Vec<String> = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            let ll = line.to_lowercase();
            if terms.iter().any(|t| ll.contains(t)) {
                let start = i.saturating_sub(1);
                let end = (i + 2).min(lines.len());
                let snippet = lines[start..end].join("\n");
                if !hits.iter().any(|h| h == &snippet) {
                    hits.push(snippet);
                }
                if hits.len() >= 12 { break; }
            }
        }
        if hits.is_empty() {
            return Ok(ok_text(format!("URL: {}\nQuery: {}\n没有找到包含该关键词的段落。页面文本共 {} 字符。", url, query, text.chars().count())));
        }
        let mut out = format!("URL: {}\nQuery: {}\nMatches ({}):\n", url, query, hits.len());
        for (i, h) in hits.iter().enumerate() {
            out.push_str(&format!("--- {} ---\n{}\n", i + 1, truncate_middle(h, 1200)));
        }
        return Ok(ok_text(truncate_middle(&out, max_out)));
    }
    let lowered = lower_text;
    let _ = lowered;
    let body = truncate_middle(&text, max_out);
    Ok(ok_text(format!("URL: {}\nContent:\n{}", url, body)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_to_text_strips_scripts_and_decodes_entities() {
        let html = "<html><head><style>.x{}</style></head><body><h1>A &amp; B</h1><script>alert(1)</script><p>Hello&nbsp;world &#39;ok&#39;</p></body></html>";
        let text = html_to_text(html);
        assert!(text.contains("A & B"));
        assert!(text.contains("Hello world 'ok'"));
        assert!(!text.contains("alert"));
        assert!(!text.contains(".x{}"));
    }

    #[test]
    fn decode_entities_handles_numeric_references() {
        assert_eq!(decode_entities("&#x4E2D;&#25991;"), "中文");
    }
}