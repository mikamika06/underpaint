use crate::ast::{self, Doc, Node};
use serde_json::Value;

#[derive(Debug)]
struct Located {
    line: usize,
    rest: Vec<String>,
}

fn seg_of(n: &Node, comps: &[String]) -> String {
    if let Some(name) = &n.name {
        return name.clone();
    }
    if comps.contains(&n.kind) {
        return n.kind.clone();
    }
    n.kind.clone()
}

fn segs_of(children: &[Node], comps: &[String]) -> Vec<String> {
    let names: Vec<String> = children.iter().map(|c| seg_of(c, comps)).collect();
    let mut seen = std::collections::HashMap::new();
    names
        .iter()
        .map(|b| {
            let total = names.iter().filter(|x| *x == b).count();
            let k = seen.entry(b.clone()).or_insert(0);
            *k += 1;
            if total > 1 {
                format!("{}[{}]", b, k)
            } else {
                b.clone()
            }
        })
        .collect()
}

fn locate(doc: &Doc, path: &str) -> Result<Located, String> {
    let comps: Vec<String> = doc.components.iter().map(|c| c.name.clone()).collect();
    let segs: Vec<&str> = path.trim_matches('/').split('/').filter(|s| !s.is_empty()).collect();
    if segs.is_empty() {
        return Err("empty path".into());
    }
    let screen = doc
        .screens()
        .find(|s| s.name.as_deref() == Some(segs[0]))
        .or_else(|| if doc.screens().count() == 1 { doc.screens().next() } else { None })
        .ok_or_else(|| format!("no screen {}", segs[0]))?;
    let start = if screen.name.as_deref() == Some(segs[0]) { 1 } else { 0 };
    let mut cur = screen;
    let mut i = start;
    while i < segs.len() {
        if comps.contains(&cur.kind) {
            return Ok(Located { line: cur.line, rest: segs[i..].iter().map(|s| s.split('[').next().unwrap_or(s).to_string()).collect() });
        }
        let names = segs_of(&cur.children, &comps);
        match names.iter().position(|n| n == segs[i]) {
            Some(k) => {
                cur = &cur.children[k];
                i += 1;
            }
            None => {
                return Err(format!(
                    "no node `{}` under `{}`; children are: {}",
                    segs[i],
                    segs[..i].join("/"),
                    if names.is_empty() { "(none)".to_string() } else { names.join(", ") }
                ))
            }
        }
    }
    Ok(Located { line: cur.line, rest: Vec::new() })
}

fn indent_of(l: &str) -> usize {
    l.len() - l.trim_start().len()
}

fn split_comment(l: &str) -> (String, String) {
    let mut in_str = false;
    let b = l.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if in_str {
            if b[i] == b'\\' {
                i += 2;
                continue;
            }
            if b[i] == b'"' {
                in_str = false;
            }
        } else if b[i] == b'"' {
            in_str = true;
        } else if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'/' && (i == 0 || b[i - 1] == b' ') {
            return (l[..i].trim_end().to_string(), format!(" {}", &l[i..]));
        }
        i += 1;
    }
    (l.trim_end().to_string(), String::new())
}

fn reparse_line(l: &str) -> Result<(usize, Node, String), String> {
    let (body, comment) = split_comment(l);
    let ind = indent_of(&body);
    let doc = ast::parse(&format!("screen __p w=1 h=1\n  {}\n", body.trim())).map_err(|e| e.msg)?;
    let n = doc.screens().next().and_then(|s| s.children.first()).cloned().ok_or("could not parse the line")?;
    Ok((ind, n, comment))
}

fn render_line(ind: usize, n: &Node, comment: &str) -> String {
    let mut s = String::new();
    let mut tmp = n.clone();
    tmp.children.clear();
    ast::print_node(&tmp, 0, &mut s);
    format!("{}{}{}", " ".repeat(ind), s.trim_end(), comment)
}

fn subtree_end(lines: &[String], idx: usize) -> usize {
    let ind = indent_of(&lines[idx]);
    let mut j = idx + 1;
    while j < lines.len() {
        let t = lines[j].trim();
        if !t.is_empty() && !t.starts_with("//") && indent_of(&lines[j]) <= ind {
            break;
        }
        j += 1;
    }
    while j > idx + 1 && lines[j - 1].trim().is_empty() {
        j -= 1;
    }
    j
}

fn val_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Array(a) => a.iter().map(val_str).collect::<Vec<_>>().join(","),
        _ => String::new(),
    }
}

pub fn apply(src: &str, ops: &[Value]) -> Result<(String, Vec<String>), String> {
    let crlf = src.contains("\r\n");
    let mut text = src.replace("\r\n", "\n");
    let mut log = Vec::new();
    for (k, op) in ops.iter().enumerate() {
        let kind = op.get("op").and_then(|v| v.as_str()).unwrap_or("");
        let res = apply_one(&text, op, kind);
        match res {
            Ok((t, msg)) => {
                text = t;
                log.push(msg);
            }
            Err(e) => return Err(format!("op {} ({}): {}", k + 1, kind, e)),
        }
    }
    ast::parse(&text).map_err(|e| format!("the patched file does not parse: {}", e))?;
    if crlf {
        text = text.replace('\n', "\r\n");
    }
    Ok((text, log))
}

fn apply_one(src: &str, op: &Value, kind: &str) -> Result<(String, String), String> {
    if kind == "replace" {
        let find = op.get("find").and_then(|v| v.as_str()).ok_or("replace needs \"find\"")?;
        let with = op.get("with").or_else(|| op.get("replace")).and_then(|v| v.as_str()).ok_or("replace needs \"with\"")?;
        let count = src.matches(find).count();
        if count != 1 {
            return Err(format!("\"find\" must match exactly once, it matched {} times", count));
        }
        return Ok((src.replacen(find, with, 1), format!("replaced {:?}", find)));
    }
    if src.trim_start().starts_with('{') {
        return Err("patches other than replace need the indented .up format; convert with `underpaint fmt file.json`".into());
    }
    let doc = ast::parse(src).map_err(|e| e.to_string())?;
    let mut lines: Vec<String> = src.lines().map(|s| s.to_string()).collect();
    match kind {
        "token" => {
            let name = op.get("name").and_then(|v| v.as_str()).ok_or("token needs \"name\"")?.trim_start_matches('$');
            let value = op.get("value").map(val_str).ok_or("token needs \"value\"")?;
            let tok_line = lines.iter().position(|l| l.trim() == "tokens");
            match tok_line {
                Some(t) => {
                    let end = subtree_end(&lines, t);
                    for j in t + 1..end {
                        let tl = lines[j].trim();
                        let key = tl.split(|c: char| c.is_whitespace() || c == '=' || c == ':').next().unwrap_or("");
                        if key == name {
                            let ind = indent_of(&lines[j]);
                            lines[j] = format!("{}{} {}", " ".repeat(ind), name, value);
                            return Ok((lines.join("\n") + "\n", format!("token {} = {}", name, value)));
                        }
                    }
                    lines.insert(end, format!("  {} {}", name, value));
                }
                None => {
                    lines.insert(0, String::new());
                    lines.insert(0, format!("  {} {}", name, value));
                    lines.insert(0, "tokens".into());
                }
            }
            Ok((lines.join("\n") + "\n", format!("token {} = {}", name, value)))
        }
        "set" | "unset" | "text" => {
            let path = op.get("path").and_then(|v| v.as_str()).ok_or("needs \"path\"")?;
            let loc = locate(&doc, path)?;
            let idx = loc.line.checked_sub(1).ok_or("node has no source line")?;
            let (ind, mut node, comment) = reparse_line(&lines[idx])?;
            let prefix = if loc.rest.is_empty() { String::new() } else { format!("{}.", loc.rest.join(".")) };
            let msg;
            match kind {
                "set" => {
                    let props = op.get("props").and_then(|v| v.as_object()).ok_or("set needs \"props\": {\"key\": value}")?;
                    let mut changed = Vec::new();
                    for (k, v) in props {
                        let key = format!("{}{}", prefix, k);
                        let val = val_str(v);
                        if (k == "text" || k == "content") && prefix.is_empty() {
                            node.content = Some(val.clone());
                        } else {
                            node.set_prop(&key, &val);
                        }
                        changed.push(format!("{}={}", key, val));
                    }
                    msg = format!("{}: {}", path, changed.join(" "));
                }
                "unset" => {
                    let keys = op.get("props").and_then(|v| v.as_array()).ok_or("unset needs \"props\": [\"key\"]")?;
                    let mut removed = Vec::new();
                    for k in keys {
                        let key = format!("{}{}", prefix, val_str(k));
                        if node.remove_prop(&key) {
                            removed.push(key);
                        }
                    }
                    msg = format!("{}: removed {}", path, removed.join(" "));
                }
                _ => {
                    let t = op.get("text").map(val_str).ok_or("text needs \"text\"")?;
                    if prefix.is_empty() {
                        node.content = Some(t.clone());
                    } else {
                        node.set_prop(&format!("{}text", prefix), &t);
                    }
                    msg = format!("{}: text {:?}", path, t);
                }
            }
            lines[idx] = render_line(ind, &node, &comment);
            Ok((lines.join("\n") + "\n", msg))
        }
        "remove" | "delete" => {
            let path = op.get("path").and_then(|v| v.as_str()).ok_or("remove needs \"path\"")?;
            let loc = locate(&doc, path)?;
            if !loc.rest.is_empty() {
                return Err(format!("{} is inside a component instance; hide it with set {{\"visible\": false}} instead", path));
            }
            let idx = loc.line - 1;
            let end = subtree_end(&lines, idx);
            lines.drain(idx..end);
            Ok((lines.join("\n") + "\n", format!("removed {}", path)))
        }
        "insert" | "add" => {
            let parent = op.get("parent").and_then(|v| v.as_str()).ok_or("insert needs \"parent\"")?;
            let snippet = op.get("source").or_else(|| op.get("node")).and_then(|v| v.as_str()).ok_or("insert needs \"source\" with mock lines")?;
            let loc = locate(&doc, parent)?;
            if !loc.rest.is_empty() {
                return Err("cannot insert inside a component instance".into());
            }
            let pidx = loc.line - 1;
            let pind = indent_of(&lines[pidx]);
            let pend = subtree_end(&lines, pidx);
            let mut child_starts = Vec::new();
            let mut child_ind = pind + 2;
            for j in pidx + 1..pend {
                let t = lines[j].trim();
                if t.is_empty() || t.starts_with("//") {
                    continue;
                }
                let ind = indent_of(&lines[j]);
                if child_starts.is_empty() {
                    child_ind = ind;
                }
                if ind == child_ind {
                    child_starts.push(j);
                }
            }
            let index = op.get("index").and_then(|v| v.as_i64()).unwrap_or(-1);
            let at = if index < 0 || index as usize >= child_starts.len() { pend } else { child_starts[index as usize] };
            let base_ind = snippet.lines().filter(|l| !l.trim().is_empty()).map(indent_of).min().unwrap_or(0);
            let new_lines: Vec<String> = snippet
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| format!("{}{}", " ".repeat(child_ind), &l[base_ind.min(l.len())..]))
                .collect();
            let n = new_lines.len();
            for (k, l) in new_lines.into_iter().enumerate() {
                lines.insert(at + k, l);
            }
            Ok((lines.join("\n") + "\n", format!("inserted {} line{} under {}", n, if n == 1 { "" } else { "s" }, parent)))
        }
        "" => Err("each op needs \"op\": set, unset, text, remove, insert, token or replace".into()),
        other => Err(format!("unknown op `{}`; use set, unset, text, remove, insert, token or replace", other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SRC: &str = "component Btn label=\"OK\"\n  row box h=40\n    text lbl \"{label}\"\n\nscreen A w=100 h=100\n  col body pad=8 // main\n    Btn go \"Go\" w=80\n    text \"one\"\n    text \"two\"\n";

    #[test]
    fn keeps_windows_line_endings() {
        let src = "screen A w=390 h=200\r\n  row b w=60 h=44\r\n    text l \"Go\"\r\n";
        let ops: Vec<Value> = serde_json::from_str(r#"[{"op":"set","path":"A/b","props":{"w":80}}]"#).unwrap();
        let (out, _) = apply(src, &ops).unwrap();
        assert!(out.contains("w=80"));
        assert_eq!(out.matches("\r\n").count(), 3);
        assert_eq!(out.matches('\n').count(), 3);
    }

    #[test]
    fn set_and_override() {
        let (out, _) = apply(SRC, &[json!({"op":"set","path":"A/body","props":{"pad":16}})]).unwrap();
        assert!(out.contains("col body pad=16 // main"), "{}", out);
        let (out, _) = apply(SRC, &[json!({"op":"set","path":"A/body/go/lbl","props":{"color":"#000"}})]).unwrap();
        assert!(out.contains("lbl.color=#000"), "{}", out);
        let (out, _) = apply(SRC, &[json!({"op":"text","path":"A/body/text[2]","text":"three"})]).unwrap();
        assert!(out.contains("text \"three\""), "{}", out);
        let (out, _) = apply(SRC, &[json!({"op":"remove","path":"A/body/text[1]"})]).unwrap();
        assert!(!out.contains("\"one\""));
        let (out, _) = apply(SRC, &[json!({"op":"insert","parent":"A/body","index":0,"source":"text hi \"Hi\""})]).unwrap();
        assert!(out.contains("    text hi \"Hi\"\n    Btn go"), "{}", out);
        let (out, _) = apply(SRC, &[json!({"op":"token","name":"x","value":"#fff"})]).unwrap();
        assert!(out.starts_with("tokens\n  x #fff"), "{}", out);
    }
}
