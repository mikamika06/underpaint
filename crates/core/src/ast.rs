use serde_json::Value;
use std::fmt::Write as _;

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub kind: String,
    pub name: Option<String>,
    pub content: Option<String>,
    pub props: Vec<(String, String)>,
    pub children: Vec<Node>,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Component {
    pub name: String,
    pub params: Vec<(String, String)>,
    pub root: Node,
    pub line: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Doc {
    pub uses: Vec<String>,
    pub tokens: Vec<(String, String)>,
    pub components: Vec<Component>,
    pub screens: Vec<Node>,
}

#[derive(Clone, Debug)]
pub struct ParseError {
    pub line: usize,
    pub msg: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.line > 0 {
            write!(f, "line {}: {}", self.line, self.msg)
        } else {
            write!(f, "{}", self.msg)
        }
    }
}

impl Node {
    pub fn new(kind: &str) -> Node {
        Node { kind: kind.to_string(), name: None, content: None, props: Vec::new(), children: Vec::new(), line: 0 }
    }
    pub fn prop(&self, key: &str) -> Option<&str> {
        self.props.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
    pub fn set_prop(&mut self, key: &str, value: &str) {
        if let Some(p) = self.props.iter_mut().find(|(k, _)| k == key) {
            p.1 = value.to_string();
        } else {
            self.props.push((key.to_string(), value.to_string()));
        }
    }
    pub fn remove_prop(&mut self, key: &str) -> bool {
        let n = self.props.len();
        self.props.retain(|(k, _)| k != key);
        n != self.props.len()
    }
}

fn err<T>(line: usize, msg: impl Into<String>) -> Result<T, ParseError> {
    Err(ParseError { line, msg: msg.into() })
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Word(String),
    Str(String),
    Pair(String, String),
}

fn strip_comment(line: &str) -> &str {
    let b = line.as_bytes();
    let mut in_str = false;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if in_str {
            if c == b'\\' {
                i += 2;
                continue;
            }
            if c == b'"' {
                in_str = false;
            }
        } else if c == b'"' {
            in_str = true;
        } else if c == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            let prev_ok = i == 0 || b[i - 1] == b' ' || b[i - 1] == b'\t';
            if prev_ok {
                return &line[..i];
            }
        }
        i += 1;
    }
    line
}

fn read_string(chars: &[char], start: usize, line: usize) -> Result<(String, usize), ParseError> {
    let mut out = String::new();
    let mut i = start + 1;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            i += 1;
            if i >= chars.len() {
                break;
            }
            match chars[i] {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '{' => out.push_str("\\{"),
                other => {
                    out.push('\\');
                    out.push(other)
                }
            }
            i += 1;
            continue;
        }
        if c == '"' {
            return Ok((out, i + 1));
        }
        out.push(c);
        i += 1;
    }
    err(line, "unterminated string: add a closing \"")
}

fn tokenize(text: &str, line: usize) -> Result<Vec<Tok>, ParseError> {
    let chars: Vec<char> = text.chars().collect();
    let mut toks = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '"' {
            let (s, ni) = read_string(&chars, i, line)?;
            toks.push(Tok::Str(s));
            i = ni;
            continue;
        }
        let start = i;
        let mut depth = 0i32;
        while i < chars.len() {
            let ch = chars[i];
            if ch == '(' {
                depth += 1;
            } else if ch == ')' {
                depth -= 1;
            } else if ch == '=' && depth == 0 {
                break;
            } else if ch.is_whitespace() && depth <= 0 {
                break;
            }
            i += 1;
        }
        let word: String = chars[start..i].iter().collect();
        if i < chars.len() && chars[i] == '=' {
            i += 1;
            if i < chars.len() && chars[i] == '"' {
                let (s, ni) = read_string(&chars, i, line)?;
                toks.push(Tok::Pair(word, s));
                i = ni;
            } else {
                let vs = i;
                let mut depth = 0i32;
                while i < chars.len() {
                    let ch = chars[i];
                    if ch == '(' {
                        depth += 1;
                    } else if ch == ')' {
                        depth -= 1;
                    } else if ch.is_whitespace() && depth <= 0 {
                        break;
                    }
                    i += 1;
                }
                let v: String = chars[vs..i].iter().collect();
                if v.is_empty() {
                    return err(line, format!("`{}=` has no value", word));
                }
                toks.push(Tok::Pair(word, v));
            }
        } else {
            toks.push(Tok::Word(word));
        }
    }
    Ok(toks)
}

struct RawLine {
    indent: usize,
    text: String,
    line: usize,
}

fn is_ident(s: &str) -> bool {
    !s.is_empty()
        && s.chars().next().map(|c| c.is_alphabetic() || c == '_').unwrap_or(false)
        && s.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '.')
}

fn node_from_tokens(toks: Vec<Tok>, line: usize) -> Result<Node, ParseError> {
    let mut it = toks.into_iter();
    let kind = match it.next() {
        Some(Tok::Word(w)) => w,
        Some(Tok::Str(_)) => return err(line, "a line must start with a node kind such as `text`, `row` or `col`"),
        Some(Tok::Pair(k, _)) => return err(line, format!("a line must start with a node kind, found `{}=`", k)),
        None => return err(line, "empty line"),
    };
    if !is_ident(&kind) {
        return err(line, format!("`{}` is not a valid node kind", kind));
    }
    let mut node = Node::new(&kind);
    node.line = line;
    for t in it {
        match t {
            Tok::Word(w) => {
                if node.name.is_none() && node.content.is_none() && node.props.is_empty() {
                    if !is_ident(&w) {
                        return err(line, format!("`{}` is not a valid name; names use letters, digits, - and _", w));
                    }
                    node.name = Some(w);
                } else {
                    return err(
                        line,
                        format!("unexpected `{}`: write properties as key=value, and quote text like \"{}\"", w, w),
                    );
                }
            }
            Tok::Str(s) => {
                if node.content.is_some() {
                    return err(line, "only one quoted string per line");
                }
                node.content = Some(s);
            }
            Tok::Pair(k, v) => node.props.push((k, v)),
        }
    }
    Ok(node)
}

fn build_tree(lines: &[RawLine], start: usize, parent_indent: Option<usize>) -> Result<(Vec<Node>, usize), ParseError> {
    let mut out: Vec<Node> = Vec::new();
    let mut i = start;
    let mut level: Option<usize> = None;
    while i < lines.len() {
        let l = &lines[i];
        if let Some(p) = parent_indent {
            if l.indent <= p {
                break;
            }
        }
        match level {
            None => level = Some(l.indent),
            Some(lv) => {
                if l.indent < lv {
                    if parent_indent.map(|p| l.indent > p).unwrap_or(true) {
                        return err(l.line, "indentation does not match any outer level");
                    }
                    break;
                }
                if l.indent > lv {
                    return err(l.line, "unexpected indentation");
                }
            }
        }
        let toks = tokenize(&l.text, l.line)?;
        let mut node = node_from_tokens(toks, l.line)?;
        let (children, next) = build_tree(lines, i + 1, Some(l.indent))?;
        node.children = children;
        out.push(node);
        i = next;
    }
    Ok((out, i))
}

pub fn parse(src: &str) -> Result<Doc, ParseError> {
    let trimmed = src.trim_start();
    if trimmed.starts_with('{') {
        return parse_json(trimmed);
    }
    let mut lines = Vec::new();
    for (idx, raw) in src.lines().enumerate() {
        let no = idx + 1;
        let expanded = raw.replace('\t', "  ");
        let body = strip_comment(&expanded);
        if body.trim().is_empty() {
            continue;
        }
        let indent = body.len() - body.trim_start().len();
        lines.push(RawLine { indent, text: body.trim().to_string(), line: no });
    }
    let mut doc = Doc::default();
    let mut rest = Vec::with_capacity(lines.len());
    let mut in_tokens = false;
    for l in lines {
        if l.indent == 0 {
            in_tokens = l.text == "tokens" || l.text.starts_with("tokens ") || l.text == "tokens:";
            if in_tokens {
                continue;
            }
        } else if in_tokens {
            doc.tokens.push(token_line(&l.text, l.line)?);
            continue;
        }
        rest.push(l);
    }
    let (top, _) = build_tree(&rest, 0, None)?;
    for n in top {
        match n.kind.as_str() {
            "use" | "import" => match &n.content {
                Some(p) => doc.uses.push(p.clone()),
                None => return err(n.line, "use needs a quoted path, for example: use \"design.up\""),
            },
            "component" => {
                let name = match &n.name {
                    Some(s) => s.clone(),
                    None => return err(n.line, "component needs a name, for example: component Button label=\"OK\""),
                };
                if !name.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
                    return err(n.line, format!("component names start with a capital letter: {}", name));
                }
                let mut params = n.props.clone();
                if let Some(c) = &n.content {
                    params.insert(0, ("text".to_string(), c.clone()));
                }
                let root = if n.children.len() == 1 {
                    n.children[0].clone()
                } else if n.children.is_empty() {
                    return err(n.line, format!("component {} has no body; indent one node under it", name));
                } else {
                    let mut c = Node::new("col");
                    c.line = n.line;
                    c.children = n.children.clone();
                    c
                };
                doc.components.push(Component { name, params, root, line: n.line });
            }
            "screen" => doc.screens.push(n),
            other => {
                return err(
                    n.line,
                    format!("top level allows tokens, component, screen and use; found `{}` (indent it under a screen)", other),
                )
            }
        }
    }
    Ok(doc)
}

fn token_line(text: &str, line: usize) -> Result<(String, String), ParseError> {
    let t = text.trim();
    let split = t.find(|c: char| c.is_whitespace() || c == '=' || c == ':').unwrap_or(t.len());
    let key = t[..split].trim().to_string();
    let mut rest = t[split..].trim();
    if rest.starts_with('=') || rest.starts_with(':') {
        rest = rest[1..].trim();
    }
    if key.is_empty() || rest.is_empty() {
        return err(line, format!("token line `{}` needs a name and a value, for example: primary #2563EB", t));
    }
    let key = key.trim_start_matches('$').to_string();
    let value = if rest.len() >= 2 && rest.starts_with('"') && rest.ends_with('"') {
        rest[1..rest.len() - 1].to_string()
    } else {
        rest.to_string()
    };
    Ok((key, value))
}

fn json_scalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Array(a) => Some(a.iter().filter_map(json_scalar).collect::<Vec<_>>().join(",")),
        Value::Null => None,
        Value::Object(_) => None,
    }
}

fn json_node(v: &Value, default_kind: &str) -> Result<Node, ParseError> {
    let obj = match v.as_object() {
        Some(o) => o,
        None => return err(0, "every node must be a JSON object"),
    };
    let kind = obj
        .get("kind")
        .or_else(|| obj.get("type"))
        .and_then(|k| k.as_str())
        .unwrap_or(default_kind)
        .to_string();
    let mut n = Node::new(&kind);
    for (k, val) in obj {
        match k.as_str() {
            "kind" | "type" => {}
            "name" | "id" => n.name = json_scalar(val),
            "text" | "content" => n.content = json_scalar(val),
            "icon" if kind == "icon" => n.content = json_scalar(val),
            "src" if kind == "image" => n.content = json_scalar(val),
            "children" => {
                if let Some(arr) = val.as_array() {
                    for c in arr {
                        n.children.push(json_node(c, "frame")?);
                    }
                }
            }
            "props" | "overrides" => {
                if let Some(o) = val.as_object() {
                    for (pk, pv) in o {
                        if let Some(s) = json_scalar(pv) {
                            n.props.push((pk.clone(), s));
                        }
                    }
                }
            }
            _ => {
                if let Some(s) = json_scalar(val) {
                    n.props.push((k.clone(), s));
                }
            }
        }
    }
    Ok(n)
}

pub fn parse_json(src: &str) -> Result<Doc, ParseError> {
    let v: Value = match serde_json::from_str(src) {
        Ok(v) => v,
        Err(e) => return err(e.line(), format!("JSON: {}", e)),
    };
    let mut doc = Doc::default();
    if let Some(u) = v.get("use").and_then(|u| u.as_array()) {
        for x in u {
            if let Some(s) = x.as_str() {
                doc.uses.push(s.to_string());
            }
        }
    }
    if let Some(t) = v.get("tokens").and_then(|t| t.as_object()) {
        for (k, val) in t {
            if let Some(s) = json_scalar(val) {
                doc.tokens.push((k.clone(), s));
            }
        }
    }
    if let Some(c) = v.get("components").and_then(|c| c.as_object()) {
        for (name, def) in c {
            let mut params = Vec::new();
            if let Some(p) = def.get("params").and_then(|p| p.as_object()) {
                for (k, val) in p {
                    if let Some(s) = json_scalar(val) {
                        params.push((k.clone(), s));
                    }
                }
            }
            let root = match def.get("root") {
                Some(r) => json_node(r, "col")?,
                None => return err(0, format!("component {} needs a \"root\" node", name)),
            };
            doc.components.push(Component { name: name.clone(), params, root, line: 0 });
        }
    }
    let screens = v.get("screens").and_then(|s| s.as_array()).cloned().unwrap_or_default();
    for s in &screens {
        let mut n = json_node(s, "screen")?;
        n.kind = "screen".to_string();
        doc.screens.push(n);
    }
    if screens.is_empty() {
        if let Some(s) = v.get("screen") {
            let mut n = json_node(s, "screen")?;
            n.kind = "screen".to_string();
            doc.screens.push(n);
        }
    }
    Ok(doc)
}

pub fn quote(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            _ => o.push(c),
        }
    }
    o.push('"');
    o
}

fn needs_quote(v: &str) -> bool {
    v.is_empty() || v.chars().any(|c| c.is_whitespace() || c == '"')
}

pub fn print_node(n: &Node, indent: usize, out: &mut String) {
    for _ in 0..indent {
        out.push_str("  ");
    }
    out.push_str(&n.kind);
    if let Some(name) = &n.name {
        out.push(' ');
        out.push_str(name);
    }
    if let Some(c) = &n.content {
        out.push(' ');
        out.push_str(&quote(c));
    }
    for (k, v) in &n.props {
        out.push(' ');
        out.push_str(k);
        out.push('=');
        if needs_quote(v) {
            out.push_str(&quote(v));
        } else {
            out.push_str(v);
        }
    }
    out.push('\n');
    for c in &n.children {
        print_node(c, indent + 1, out);
    }
}

pub fn print_doc(doc: &Doc) -> String {
    let mut out = String::new();
    for u in &doc.uses {
        let _ = writeln!(out, "use {}", quote(u));
    }
    if !doc.uses.is_empty() {
        out.push('\n');
    }
    if !doc.tokens.is_empty() {
        out.push_str("tokens\n");
        for (k, v) in &doc.tokens {
            let _ = writeln!(out, "  {} {}", k, v);
        }
        out.push('\n');
    }
    for c in &doc.components {
        out.push_str("component ");
        out.push_str(&c.name);
        for (k, v) in &c.params {
            out.push(' ');
            out.push_str(k);
            out.push('=');
            if needs_quote(v) {
                out.push_str(&quote(v));
            } else {
                out.push_str(v);
            }
        }
        out.push('\n');
        print_node(&c.root, 1, &mut out);
        out.push('\n');
    }
    for (i, s) in doc.screens.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        print_node(s, 0, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_tree() {
        let src = "tokens\n  primary #2563EB\n  h1 28/36/700\n\ncomponent Button label=\"OK\"\n  row h=48 fill=$primary\n    text label \"{label}\"\n\nscreen Login w=390 h=844\n  col form pad=24 gap=16 // comment\n    text title \"Welcome // back\" style=$h1\n    Button \"Sign in\" w=fill\n";
        let d = parse(src).unwrap();
        assert_eq!(d.tokens.len(), 2);
        assert_eq!(d.tokens[1], ("h1".to_string(), "28/36/700".to_string()));
        assert_eq!(d.components[0].name, "Button");
        let s = &d.screens[0];
        assert_eq!(s.name.as_deref(), Some("Login"));
        let form = &s.children[0];
        assert_eq!(form.name.as_deref(), Some("form"));
        assert_eq!(form.prop("pad"), Some("24"));
        assert_eq!(form.children[0].content.as_deref(), Some("Welcome // back"));
        assert_eq!(form.children[1].kind, "Button");
        let printed = print_doc(&d);
        let d2 = parse(&printed).unwrap();
        assert_eq!(d2.screens, d.screens);
    }

    #[test]
    fn json_roundtrip() {
        let src = r##"{"tokens":{"bg":"#fff"},"screens":[{"name":"A","w":390,"h":844,"children":[{"kind":"text","text":"Hi","size":16}]}]}"##;
        let d = parse(src).unwrap();
        assert_eq!(d.screens[0].children[0].content.as_deref(), Some("Hi"));
        assert_eq!(d.screens[0].prop("w"), Some("390"));
    }

    #[test]
    fn reports_bad_indent() {
        let src = "screen A w=10 h=10\n    col\n      text \"x\"\n";
        assert!(parse(src).is_ok());
        let half = "screen A w=10 h=10\n    col\n  text \"x\"\n";
        assert!(parse(half).is_err());
        let bad = "screen A w=10 h=10\n  col\n      text \"a\"\n    text \"b\"\n";
        assert!(parse(bad).is_err());
    }
}
