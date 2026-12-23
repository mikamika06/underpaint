use serde_json::{json, Map, Value};
use std::borrow::Cow;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    pub id: u32,
    pub kind: String,
    pub name: Option<String>,
    pub content: Option<String>,
    pub props: Vec<(String, String)>,
    pub children: Vec<Node>,
    pub line: usize,
    pub comments: Vec<String>,
    pub trailing: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Use {
    pub path: String,
    pub font: bool,
    pub line: usize,
    pub comments: Vec<String>,
    pub trailing: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TokenItem {
    pub name: String,
    pub values: Vec<String>,
    pub line: usize,
    pub comments: Vec<String>,
    pub trailing: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tokens {
    pub modes: Vec<String>,
    pub items: Vec<TokenItem>,
    pub line: usize,
    pub comments: Vec<String>,
    pub trailing: Option<String>,
    pub imported: Vec<String>,
    pub derived: Vec<(String, usize)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    pub name: String,
    pub props: Vec<(String, String)>,
    pub line: usize,
    pub comments: Vec<String>,
    pub trailing: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Styles {
    pub items: Vec<Style>,
    pub line: usize,
    pub comments: Vec<String>,
    pub trailing: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WhenLine {
    pub sets: Vec<(String, String)>,
    pub line: usize,
    pub comments: Vec<String>,
    pub trailing: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct When {
    pub conds: Vec<(String, String)>,
    pub lines: Vec<WhenLine>,
    pub line: usize,
    pub comments: Vec<String>,
    pub trailing: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Component {
    pub name: String,
    pub params: Vec<(String, String)>,
    pub root: Node,
    pub whens: Vec<When>,
    pub line: usize,
    pub comments: Vec<String>,
    pub trailing: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub id: u32,
    pub name: String,
    pub props: Vec<(String, String)>,
    pub children: Vec<Node>,
    pub implicit: bool,
    pub line: usize,
    pub comments: Vec<String>,
    pub trailing: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Doc {
    pub uses: Vec<Use>,
    pub tokens: Tokens,
    pub styles: Styles,
    pub components: Vec<Component>,
    pub pages: Vec<Page>,
    pub next_id: u32,
    pub tail: Vec<String>,
}

impl Default for Doc {
    fn default() -> Self {
        Doc {
            uses: Vec::new(),
            tokens: Tokens::default(),
            styles: Styles::default(),
            components: Vec::new(),
            pages: Vec::new(),
            next_id: 1,
            tail: Vec::new(),
        }
    }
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
        Node { kind: kind.to_string(), ..Default::default() }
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
    pub fn is_instance(&self) -> bool {
        self.kind.chars().next().map(|c| c.is_uppercase()).unwrap_or(false)
    }
    pub fn walk<'a>(&'a self, f: &mut dyn FnMut(&'a Node)) {
        f(self);
        for c in &self.children {
            c.walk(f);
        }
    }
    pub fn walk_mut(&mut self, f: &mut dyn FnMut(&mut Node)) {
        f(self);
        for c in self.children.iter_mut() {
            c.walk_mut(f);
        }
    }
}

impl Tokens {
    pub fn get(&self, name: &str) -> Option<&TokenItem> {
        self.items.iter().rev().find(|t| t.name == name)
    }
    pub fn mode_index(&self, mode: Option<&str>) -> usize {
        match mode {
            Some(m) => self.modes.iter().position(|x| x == m).unwrap_or(0),
            None => 0,
        }
    }
    pub fn value(&self, name: &str, mode: usize) -> Option<&str> {
        self.get(name).and_then(|t| t.values.get(mode).or(t.values.first())).map(|s| s.as_str())
    }
}

impl Doc {
    pub fn screens(&self) -> impl Iterator<Item = &Node> {
        self.pages.iter().flat_map(|p| p.children.iter())
    }
    pub fn fresh_id(&mut self) -> u32 {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        id
    }
    pub fn assign_ids(&mut self, node: &mut Node) {
        let mut next = self.next_id.max(1);
        node.walk_mut(&mut |n| {
            n.id = next;
            next += 1;
        });
        self.next_id = next;
    }
    pub fn number(&mut self) {
        let mut next = 1u32;
        for c in self.components.iter_mut() {
            c.root.walk_mut(&mut |n| {
                n.id = next;
                next += 1;
            });
        }
        for p in self.pages.iter_mut() {
            p.id = next;
            next += 1;
            for f in p.children.iter_mut() {
                f.walk_mut(&mut |n| {
                    n.id = next;
                    next += 1;
                });
            }
        }
        self.next_id = next;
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

fn split_comment(line: &str) -> (&str, Option<String>) {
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
                return (&line[..i], Some(line[i + 2..].trim_end().to_string()));
            }
        }
        i += 1;
    }
    (line, None)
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
            if ch == '(' || ch == '{' {
                depth += 1;
            } else if ch == ')' || ch == '}' {
                depth -= 1;
            } else if (ch == '=' && depth == 0) || (ch.is_whitespace() && depth <= 0) {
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
                    if ch == '(' || ch == '{' {
                        depth += 1;
                    } else if ch == ')' || ch == '}' {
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

fn split_values(text: &str, line: usize) -> Result<Vec<String>, ParseError> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_whitespace() {
            i += 1;
            continue;
        }
        if chars[i] == '"' {
            let (s, ni) = read_string(&chars, i, line)?;
            out.push(s);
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
            } else if ch.is_whitespace() && depth <= 0 {
                break;
            }
            i += 1;
        }
        out.push(chars[start..i].iter().collect());
    }
    Ok(out)
}

pub fn is_ident(s: &str) -> bool {
    !s.is_empty()
        && s.chars().next().map(|c| c.is_alphabetic() || c == '_').unwrap_or(false)
        && s.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '.')
}

fn node_from_tokens(toks: Vec<Tok>, line: usize, errs: &mut Vec<ParseError>) -> Result<Node, ParseError> {
    let mut it = toks.into_iter();
    let kind = match it.next() {
        Some(Tok::Word(w)) => w,
        Some(Tok::Str(_)) => return err(line, "a line must start with a node kind such as `text`, `row` or `col`"),
        Some(Tok::Pair(k, _)) if k.contains('.') => {
            return err(line, format!("a line must start with a node kind, found `{}=`; layer overrides go on the lines under a component's `when`, or on an instance line", k))
        }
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
                        let first = w.chars().next().map(|c| c.is_ascii_digit() || c == '$' || c == '-' || c == '+').unwrap_or(false);
                        let hint = if first {
                            format!("; a name starts with a letter. To pass it as text or as the first parameter, quote it: `{} \"{}\"`", kind, w)
                        } else {
                            String::new()
                        };
                        errs.push(ParseError { line, msg: format!("`{}` is not a valid name; names use letters, digits, - and _{}", w, hint) });
                        continue;
                    }
                    node.name = Some(w);
                } else {
                    errs.push(ParseError { line, msg: format!("unexpected `{}`: write properties as key=value, and quote text like \"{}\"", w, w) });
                }
            }
            Tok::Str(s) => {
                if node.content.is_some() {
                    errs.push(ParseError { line, msg: "only one quoted string per line; join the text or put it in a second text node".into() });
                    continue;
                }
                node.content = Some(s);
            }
            Tok::Pair(k, v) => node.props.push((k, v)),
        }
    }
    Ok(node)
}

struct Raw {
    indent: usize,
    text: String,
    line: usize,
    lead: Vec<String>,
    trail: Option<String>,
}

struct LTree {
    li: usize,
    kids: Vec<LTree>,
}

fn scan(src: &str, first_line: usize) -> (Vec<Raw>, Vec<String>) {
    let mut lines = Vec::new();
    let mut pending: Vec<String> = Vec::new();
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    for (idx, raw) in src.lines().enumerate() {
        let expanded = raw.replace('\t', "  ");
        let (body, com) = split_comment(&expanded);
        if body.trim().is_empty() {
            if let Some(c) = com {
                pending.push(c);
            }
            continue;
        }
        let indent = body.len() - body.trim_start().len();
        lines.push(Raw { indent, text: body.trim().to_string(), line: idx + first_line, lead: std::mem::take(&mut pending), trail: com });
    }
    (lines, pending)
}

fn build(lines: &[Raw], start: usize, parent_indent: Option<usize>, errs: &mut Vec<ParseError>) -> (Vec<LTree>, usize) {
    let mut out = Vec::new();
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
                        errs.push(ParseError { line: l.line, msg: format!("indentation does not match any outer level ({} spaces here, {} on the line above's level); indent by two spaces per level", l.indent, lv) });
                    } else {
                        break;
                    }
                } else if l.indent > lv {
                    errs.push(ParseError { line: l.line, msg: "unexpected indentation".into() });
                }
            }
        }
        let (kids, next) = build(lines, i + 1, Some(l.indent), errs);
        out.push(LTree { li: i, kids });
        i = next;
    }
    (out, i)
}

fn to_node(lines: &[Raw], t: &LTree, errs: &mut Vec<ParseError>) -> Option<Node> {
    let r = &lines[t.li];
    let parsed = tokenize(&r.text, r.line).and_then(|toks| node_from_tokens(toks, r.line, errs));
    match parsed {
        Ok(mut n) => {
            n.comments = r.lead.clone();
            n.trailing = r.trail.clone();
            for k in &t.kids {
                if let Some(c) = to_node(lines, k, errs) {
                    n.children.push(c);
                }
            }
            Some(n)
        }
        Err(e) => {
            errs.push(e);
            for k in &t.kids {
                to_node(lines, k, errs);
            }
            None
        }
    }
}

fn flat_lines(t: &LTree, out: &mut Vec<usize>) {
    for k in &t.kids {
        out.push(k.li);
        flat_lines(k, out);
    }
}

fn head_word(text: &str) -> &str {
    text.split(|c: char| c.is_whitespace()).next().unwrap_or("")
}

fn token_line(r: &Raw, multi: bool) -> Result<TokenItem, ParseError> {
    let t = r.text.trim();
    let split = t.find(|c: char| c.is_whitespace() || c == '=' || c == ':').unwrap_or(t.len());
    let key = t[..split].trim().trim_start_matches('$').to_string();
    let mut rest = t[split..].trim();
    if rest.starts_with('=') || rest.starts_with(':') {
        rest = rest[1..].trim();
    }
    if key.is_empty() || rest.is_empty() {
        return err(r.line, format!("token line `{}` needs a name and a value, for example: primary #2563EB", t));
    }
    let values = if multi {
        split_values(rest, r.line)?
    } else if rest.starts_with('"') {
        let parts = split_values(rest, r.line)?;
        if parts.len() == 1 {
            parts
        } else {
            vec![rest.to_string()]
        }
    } else {
        vec![rest.to_string()]
    };
    Ok(TokenItem { name: key, values, line: r.line, comments: r.lead.clone(), trailing: r.trail.clone() })
}

fn pairs_only(r: &Raw, what: &str) -> Result<Vec<(String, String)>, ParseError> {
    let mut out = Vec::new();
    for t in tokenize(&r.text, r.line)? {
        match t {
            Tok::Pair(k, v) => out.push((k, v)),
            Tok::Word(w) => return err(r.line, format!("{} lines hold key=value pairs only; found `{}`", what, w)),
            Tok::Str(s) => return err(r.line, format!("{} lines hold key=value pairs only; found \"{}\"", what, s)),
        }
    }
    Ok(out)
}

fn parse_when(lines: &[Raw], t: &LTree, errs: &mut Vec<ParseError>) -> Result<When, ParseError> {
    let r = &lines[t.li];
    let mut w = When { line: r.line, comments: r.lead.clone(), trailing: r.trail.clone(), ..Default::default() };
    let toks = tokenize(&r.text, r.line)?;
    let mut head_sets = Vec::new();
    for tk in toks.into_iter().skip(1) {
        match tk {
            Tok::Pair(k, v) => {
                if k.contains('.') {
                    head_sets.push((k, v));
                } else {
                    w.conds.push((k, v));
                }
            }
            Tok::Word(word) if is_ident(word.trim_start_matches('!')) => {
                let neg = word.starts_with('!');
                w.conds.push((word.trim_start_matches('!').to_string(), if neg { "false" } else { "true" }.to_string()));
            }
            _ => return err(r.line, "when takes conditions such as `when variant=ghost size=sm`"),
        }
    }
    if w.conds.is_empty() {
        return err(r.line, "when needs at least one condition, for example: when variant=ghost");
    }
    if !head_sets.is_empty() {
        w.lines.push(WhenLine { sets: head_sets, line: r.line, ..Default::default() });
    }
    let mut idx = Vec::new();
    flat_lines(t, &mut idx);
    for li in idx {
        let l = &lines[li];
        match pairs_only(l, "when") {
            Ok(sets) => w.lines.push(WhenLine { sets, line: l.line, comments: l.lead.clone(), trailing: l.trail.clone() }),
            Err(e) => errs.push(e),
        }
    }
    Ok(w)
}

fn parse_component(lines: &[Raw], t: &LTree, errs: &mut Vec<ParseError>) -> Result<Component, ParseError> {
    let r = &lines[t.li];
    let n = node_from_tokens(tokenize(&r.text, r.line)?, r.line, errs)?;
    let name = match &n.name {
        Some(s) => s.clone(),
        None => return err(r.line, "component needs a name, for example: component Button label=\"OK\""),
    };
    if !name.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
        return err(r.line, format!("component names start with a capital letter: {}", name));
    }
    let mut params = n.props.clone();
    if let Some(c) = &n.content {
        params.insert(0, ("text".to_string(), c.clone()));
    }
    let mut nodes = Vec::new();
    let mut whens = Vec::new();
    for k in &t.kids {
        if head_word(&lines[k.li].text) == "when" {
            match parse_when(lines, k, errs) {
                Ok(w) => whens.push(w),
                Err(e) => errs.push(e),
            }
        } else if let Some(n) = to_node(lines, k, errs) {
            nodes.push(n);
        }
    }
    let root = match nodes.len() {
        0 => return err(r.line, format!("component {} has no body; indent one node under it", name)),
        1 => nodes.pop().unwrap_or_default(),
        _ => {
            let mut c = Node::new("col");
            c.line = r.line;
            c.children = nodes;
            c
        }
    };
    Ok(Component { name, params, root, whens, line: r.line, comments: r.lead.clone(), trailing: r.trail.clone() })
}

pub fn parse(src: &str) -> Result<Doc, ParseError> {
    let (doc, errs) = parse_all(src);
    match errs.into_iter().next() {
        Some(e) => Err(e),
        None => Ok(doc),
    }
}

pub fn parse_all(src: &str) -> (Doc, Vec<ParseError>) {
    let trimmed = src.trim_start_matches('\u{feff}').trim_start();
    if trimmed.starts_with('{') {
        return match parse_json(trimmed) {
            Ok(d) => (d, Vec::new()),
            Err(e) => (Doc::default(), vec![e]),
        };
    }
    let mut errs: Vec<ParseError> = Vec::new();
    let (lines, tail) = scan(src, 1);
    let (top, _) = build(&lines, 0, None, &mut errs);
    let mut doc = Doc { tail, ..Default::default() };
    let mut implicit: Option<usize> = None;
    let mut tokens_seen = false;
    let mut styles_seen = false;
    for t in &top {
        let r = &lines[t.li];
        match head_word(&r.text) {
            "use" | "import" => {
                let toks = match tokenize(&r.text, r.line) {
                    Ok(t) => t,
                    Err(e) => {
                        errs.push(e);
                        continue;
                    }
                };
                let mut u = Use { line: r.line, comments: r.lead.clone(), trailing: r.trail.clone(), ..Default::default() };
                let mut bad = false;
                for tk in toks.into_iter().skip(1) {
                    match tk {
                        Tok::Word(w) if w == "font" => u.font = true,
                        Tok::Str(s) if u.path.is_empty() => u.path = s,
                        _ => bad = true,
                    }
                }
                if bad || u.path.is_empty() {
                    errs.push(ParseError { line: r.line, msg: "use needs a quoted path, for example: use \"design.up\"".into() });
                    continue;
                }
                doc.uses.push(u);
            }
            "tokens" | "tokens:" => {
                if !tokens_seen {
                    doc.tokens.line = r.line;
                    doc.tokens.comments = r.lead.clone();
                    doc.tokens.trailing = r.trail.clone();
                    tokens_seen = true;
                }
                match tokenize(r.text.trim_end_matches(':'), r.line) {
                    Ok(toks) => {
                        for tk in toks.into_iter().skip(1) {
                            match tk {
                                Tok::Pair(k, v) if k == "modes" => {
                                    doc.tokens.modes = v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                                }
                                _ => errs.push(ParseError { line: r.line, msg: "tokens takes only modes=, for example: tokens modes=light,dark".into() }),
                            }
                        }
                    }
                    Err(e) => errs.push(e),
                }
                let multi = !doc.tokens.modes.is_empty();
                let mut idx = Vec::new();
                flat_lines(t, &mut idx);
                for li in idx {
                    match token_line(&lines[li], multi) {
                        Ok(item) => {
                            if multi && item.values.len() > doc.tokens.modes.len() {
                                errs.push(ParseError {
                                    line: item.line,
                                    msg: format!(
                                        "token {} has {} values but tokens declares {} modes ({}); quote a value that holds spaces",
                                        item.name,
                                        item.values.len(),
                                        doc.tokens.modes.len(),
                                        doc.tokens.modes.join(", ")
                                    ),
                                });
                            }
                            doc.tokens.items.push(item);
                        }
                        Err(e) => errs.push(e),
                    }
                }
            }
            "styles" | "styles:" => {
                if !styles_seen {
                    doc.styles.line = r.line;
                    doc.styles.comments = r.lead.clone();
                    doc.styles.trailing = r.trail.clone();
                    styles_seen = true;
                }
                let mut idx = Vec::new();
                flat_lines(t, &mut idx);
                for li in idx {
                    let l = &lines[li];
                    let toks = match tokenize(&l.text, l.line) {
                        Ok(t) => t,
                        Err(e) => {
                            errs.push(e);
                            continue;
                        }
                    };
                    let mut toks = toks.into_iter();
                    let name = match toks.next() {
                        Some(Tok::Word(w)) if is_ident(&w) => w,
                        _ => {
                            errs.push(ParseError { line: l.line, msg: "a style line starts with its name, for example: card fill=$surface radius=20".into() });
                            continue;
                        }
                    };
                    let mut props = Vec::new();
                    for tk in toks {
                        match tk {
                            Tok::Pair(k, v) => props.push((k, v)),
                            _ => errs.push(ParseError { line: l.line, msg: format!("style {} takes key=value pairs only", name) }),
                        }
                    }
                    doc.styles.items.push(Style { name, props, line: l.line, comments: l.lead.clone(), trailing: l.trail.clone() });
                }
            }
            "component" => match parse_component(&lines, t, &mut errs) {
                Ok(c) => {
                    if doc.components.iter().any(|x| x.name == c.name) {
                        errs.push(ParseError { line: c.line, msg: format!("component {} is defined twice; rename one", c.name) });
                    }
                    doc.components.push(c)
                }
                Err(e) => {
                    errs.push(e);
                    for k in &t.kids {
                        if head_word(&lines[k.li].text) != "when" {
                            to_node(&lines, k, &mut errs);
                        }
                    }
                }
            },
            "page" => {
                let n = match tokenize(&r.text, r.line).and_then(|toks| node_from_tokens(toks, r.line, &mut errs)) {
                    Ok(n) => n,
                    Err(e) => {
                        errs.push(e);
                        continue;
                    }
                };
                let name = n.content.clone().or(n.name.clone()).unwrap_or_else(|| format!("Page {}", doc.pages.len() + 1));
                let mut page = Page { name, props: n.props, line: r.line, comments: r.lead.clone(), trailing: r.trail.clone(), ..Default::default() };
                for k in &t.kids {
                    if let Some(c) = to_node(&lines, k, &mut errs) {
                        page.children.push(c);
                    }
                }
                doc.pages.push(page);
            }
            "screen" => {
                let Some(n) = to_node(&lines, t, &mut errs) else { continue };
                let pi = match implicit {
                    Some(i) => i,
                    None => {
                        doc.pages.push(Page { name: "Page 1".into(), implicit: true, line: r.line, ..Default::default() });
                        implicit = Some(doc.pages.len() - 1);
                        doc.pages.len() - 1
                    }
                };
                doc.pages[pi].children.push(n);
            }
            other => {
                let hint = match other {
                    "when" => " (a when block goes inside a component, under its root)".to_string(),
                    "frame" | "row" | "col" | "stack" | "grid" | "free" => format!(" (a top-level frame is a screen: screen Name w=390 h=844; or indent this {} under a screen)", other),
                    _ => " (indent it under a screen)".to_string(),
                };
                errs.push(ParseError { line: r.line, msg: format!("top level allows use, tokens, styles, component, page and screen; found `{}`{}", other, hint) });
                for k in &t.kids {
                    to_node(&lines, k, &mut errs);
                }
            }
        }
    }
    doc.number();
    errs.sort_by_key(|e| e.line);
    let mut seen = std::collections::HashSet::new();
    errs.retain(|e| seen.insert((e.line, e.msg.clone())));
    (doc, errs)
}

pub fn parse_nodes(src: &str) -> Result<Vec<Node>, ParseError> {
    let mut errs = Vec::new();
    let (lines, _) = scan(src, 1);
    let (top, _) = build(&lines, 0, None, &mut errs);
    let nodes: Vec<Node> = top.iter().filter_map(|t| to_node(&lines, t, &mut errs)).collect();
    match errs.into_iter().min_by_key(|e| e.line) {
        Some(e) => Err(e),
        None => Ok(nodes),
    }
}

fn json_scalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(match n.as_f64() {
            Some(f) if n.is_f64() => fmt_num(f),
            _ => n.to_string(),
        }),
        Value::Bool(b) => Some(b.to_string()),
        Value::Array(a) => Some(a.iter().filter_map(json_scalar).collect::<Vec<_>>().join(",")),
        Value::Null => None,
        Value::Object(_) => None,
    }
}

pub fn fmt_num(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let r = (v * 100.0).round() / 100.0;
    let s = format!("{:.2}", r);
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s == "-0" {
        "0".into()
    } else {
        s
    }
}

fn v1_node(v: &Value, default_kind: &str) -> Result<Node, ParseError> {
    let obj = match v.as_object() {
        Some(o) => o,
        None => return err(0, "every node must be a JSON object"),
    };
    let kind = obj.get("kind").or_else(|| obj.get("type")).and_then(|k| k.as_str()).unwrap_or(default_kind).to_string();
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
                        n.children.push(v1_node(c, "frame")?);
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

fn parse_json_v1(v: &Value) -> Result<Doc, ParseError> {
    let mut doc = Doc::default();
    if let Some(u) = v.get("use").and_then(|u| u.as_array()) {
        for x in u {
            if let Some(s) = x.as_str() {
                doc.uses.push(Use { path: s.to_string(), ..Default::default() });
            }
        }
    }
    if let Some(t) = v.get("tokens").and_then(|t| t.as_object()) {
        for (k, val) in t {
            if let Some(s) = json_scalar(val) {
                doc.tokens.items.push(TokenItem { name: k.clone(), values: vec![s], ..Default::default() });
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
                Some(r) => v1_node(r, "col")?,
                None => return err(0, format!("component {} needs a \"root\" node", name)),
            };
            doc.components.push(Component { name: name.clone(), params, root, ..Default::default() });
        }
    }
    let mut screens = Vec::new();
    for s in v.get("screens").and_then(|s| s.as_array()).cloned().unwrap_or_default() {
        let mut n = v1_node(&s, "screen")?;
        n.kind = "screen".to_string();
        screens.push(n);
    }
    if screens.is_empty() {
        if let Some(s) = v.get("screen") {
            let mut n = v1_node(s, "screen")?;
            n.kind = "screen".to_string();
            screens.push(n);
        }
    }
    if !screens.is_empty() {
        doc.pages.push(Page { name: "Page 1".into(), implicit: true, children: screens, ..Default::default() });
    }
    doc.number();
    Ok(doc)
}

pub fn parse_json(src: &str) -> Result<Doc, ParseError> {
    let v: Value = match serde_json::from_str(src) {
        Ok(v) => v,
        Err(e) => return err(e.line(), format!("JSON: {}", e)),
    };
    if v.get("pages").is_some() || v.get("version").is_some() {
        doc_from_json(&v)
    } else {
        parse_json_v1(&v)
    }
}

fn pairs_json(p: &[(String, String)]) -> Value {
    Value::Array(p.iter().map(|(k, v)| json!([k, v])).collect())
}

fn pairs_from(v: Option<&Value>) -> Result<Vec<(String, String)>, ParseError> {
    let mut out = Vec::new();
    match v {
        None | Some(Value::Null) => {}
        Some(Value::Array(a)) => {
            for item in a {
                let pair = item.as_array().filter(|p| p.len() == 2);
                match pair {
                    Some(p) => {
                        let k = p[0].as_str().ok_or_else(|| ParseError { line: 0, msg: "prop names are strings".into() })?;
                        if let Some(s) = json_scalar(&p[1]) {
                            out.push((k.to_string(), s));
                        }
                    }
                    None => return err(0, "props are [[key, value], ...] or {\"key\": value}"),
                }
            }
        }
        Some(Value::Object(o)) => {
            for (k, val) in o {
                if let Some(s) = json_scalar(val) {
                    out.push((k.clone(), s));
                }
            }
        }
        Some(_) => return err(0, "props are [[key, value], ...] or {\"key\": value}"),
    }
    Ok(out)
}

fn strings_from(v: Option<&Value>) -> Vec<String> {
    v.and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|s| s.as_str().map(|s| s.to_string())).collect()).unwrap_or_default()
}

fn meta_json(o: &mut Map<String, Value>, line: usize, comments: &[String], trailing: &Option<String>) {
    if line > 0 {
        o.insert("line".into(), json!(line));
    }
    if !comments.is_empty() {
        o.insert("comments".into(), json!(comments));
    }
    if let Some(t) = trailing {
        o.insert("trailing".into(), json!(t));
    }
}

fn meta_from(v: &Value) -> (usize, Vec<String>, Option<String>) {
    (
        v.get("line").and_then(|l| l.as_u64()).unwrap_or(0) as usize,
        strings_from(v.get("comments")),
        v.get("trailing").and_then(|t| t.as_str()).map(|s| s.to_string()),
    )
}

pub fn node_to_json(n: &Node) -> Value {
    let mut o = Map::new();
    o.insert("id".into(), json!(n.id));
    o.insert("kind".into(), json!(n.kind));
    if let Some(name) = &n.name {
        o.insert("name".into(), json!(name));
    }
    if let Some(c) = &n.content {
        o.insert("content".into(), json!(c));
    }
    o.insert("props".into(), pairs_json(&n.props));
    if !n.children.is_empty() {
        o.insert("children".into(), Value::Array(n.children.iter().map(node_to_json).collect()));
    }
    meta_json(&mut o, n.line, &n.comments, &n.trailing);
    Value::Object(o)
}

pub fn node_from_json(v: &Value) -> Result<Node, ParseError> {
    let o = v.as_object().ok_or_else(|| ParseError { line: 0, msg: "a node is a JSON object with \"kind\"".into() })?;
    let kind = o.get("kind").and_then(|k| k.as_str()).ok_or_else(|| ParseError { line: 0, msg: "a node needs \"kind\"".into() })?;
    if !is_ident(kind) {
        return err(0, format!("`{}` is not a valid node kind", kind));
    }
    let mut n = Node::new(kind);
    n.id = o.get("id").and_then(|i| i.as_u64()).unwrap_or(0) as u32;
    n.name = o.get("name").and_then(|x| x.as_str()).map(|s| s.to_string());
    if let Some(name) = &n.name {
        if !is_ident(name) {
            return err(0, format!("`{}` is not a valid name; names use letters, digits, - and _", name));
        }
    }
    n.content = o.get("content").and_then(json_scalar);
    n.props = pairs_from(o.get("props"))?;
    if let Some(Value::Array(kids)) = o.get("children") {
        for k in kids {
            n.children.push(node_from_json(k)?);
        }
    }
    let (line, comments, trailing) = meta_from(v);
    n.line = line;
    n.comments = comments;
    n.trailing = trailing;
    Ok(n)
}

pub fn doc_to_json(doc: &Doc) -> Value {
    let uses: Vec<Value> = doc
        .uses
        .iter()
        .map(|u| {
            let mut o = Map::new();
            o.insert("path".into(), json!(u.path));
            if u.font {
                o.insert("font".into(), json!(true));
            }
            meta_json(&mut o, u.line, &u.comments, &u.trailing);
            Value::Object(o)
        })
        .collect();
    let items: Vec<Value> = doc
        .tokens
        .items
        .iter()
        .map(|t| {
            let mut o = Map::new();
            o.insert("name".into(), json!(t.name));
            o.insert("values".into(), json!(t.values));
            meta_json(&mut o, t.line, &t.comments, &t.trailing);
            Value::Object(o)
        })
        .collect();
    let mut tokens = Map::new();
    tokens.insert("modes".into(), json!(doc.tokens.modes));
    tokens.insert("items".into(), Value::Array(items));
    meta_json(&mut tokens, doc.tokens.line, &doc.tokens.comments, &doc.tokens.trailing);
    let style_items: Vec<Value> = doc
        .styles
        .items
        .iter()
        .map(|s| {
            let mut o = Map::new();
            o.insert("name".into(), json!(s.name));
            o.insert("props".into(), pairs_json(&s.props));
            meta_json(&mut o, s.line, &s.comments, &s.trailing);
            Value::Object(o)
        })
        .collect();
    let mut styles = Map::new();
    styles.insert("items".into(), Value::Array(style_items));
    meta_json(&mut styles, doc.styles.line, &doc.styles.comments, &doc.styles.trailing);
    let comps: Vec<Value> = doc
        .components
        .iter()
        .map(|c| {
            let whens: Vec<Value> = c
                .whens
                .iter()
                .map(|w| {
                    let lines: Vec<Value> = w
                        .lines
                        .iter()
                        .map(|l| {
                            let mut o = Map::new();
                            o.insert("set".into(), pairs_json(&l.sets));
                            meta_json(&mut o, l.line, &l.comments, &l.trailing);
                            Value::Object(o)
                        })
                        .collect();
                    let mut o = Map::new();
                    o.insert("if".into(), pairs_json(&w.conds));
                    o.insert("lines".into(), Value::Array(lines));
                    meta_json(&mut o, w.line, &w.comments, &w.trailing);
                    Value::Object(o)
                })
                .collect();
            let mut o = Map::new();
            o.insert("name".into(), json!(c.name));
            o.insert("params".into(), pairs_json(&c.params));
            o.insert("root".into(), node_to_json(&c.root));
            o.insert("when".into(), Value::Array(whens));
            meta_json(&mut o, c.line, &c.comments, &c.trailing);
            Value::Object(o)
        })
        .collect();
    let pages: Vec<Value> = doc
        .pages
        .iter()
        .map(|p| {
            let mut o = Map::new();
            o.insert("id".into(), json!(p.id));
            o.insert("name".into(), json!(p.name));
            o.insert("props".into(), pairs_json(&p.props));
            if p.implicit {
                o.insert("implicit".into(), json!(true));
            }
            o.insert("children".into(), Value::Array(p.children.iter().map(node_to_json).collect()));
            meta_json(&mut o, p.line, &p.comments, &p.trailing);
            Value::Object(o)
        })
        .collect();
    let mut o = Map::new();
    o.insert("version".into(), json!(2));
    o.insert("uses".into(), Value::Array(uses));
    o.insert("tokens".into(), Value::Object(tokens));
    o.insert("styles".into(), Value::Object(styles));
    o.insert("components".into(), Value::Array(comps));
    o.insert("pages".into(), Value::Array(pages));
    o.insert("next_id".into(), json!(doc.next_id));
    if !doc.tail.is_empty() {
        o.insert("tail".into(), json!(doc.tail));
    }
    Value::Object(o)
}

pub fn doc_from_json(v: &Value) -> Result<Doc, ParseError> {
    let mut doc = Doc::default();
    if let Some(Value::Array(us)) = v.get("uses") {
        for u in us {
            let (line, comments, trailing) = meta_from(u);
            let path = match u {
                Value::String(s) => s.clone(),
                _ => u.get("path").and_then(|p| p.as_str()).unwrap_or("").to_string(),
            };
            doc.uses.push(Use { path, font: u.get("font").and_then(|f| f.as_bool()).unwrap_or(false), line, comments, trailing });
        }
    }
    if let Some(t) = v.get("tokens") {
        doc.tokens.modes = strings_from(t.get("modes"));
        let (line, comments, trailing) = meta_from(t);
        doc.tokens.line = line;
        doc.tokens.comments = comments;
        doc.tokens.trailing = trailing;
        if let Some(Value::Array(items)) = t.get("items") {
            for it in items {
                let name = it.get("name").and_then(|n| n.as_str()).ok_or_else(|| ParseError { line: 0, msg: "a token needs \"name\"".into() })?;
                let values: Vec<String> = match it.get("values") {
                    Some(Value::Array(a)) => a.iter().filter_map(json_scalar).collect(),
                    _ => it.get("value").and_then(json_scalar).into_iter().collect(),
                };
                let (line, comments, trailing) = meta_from(it);
                doc.tokens.items.push(TokenItem { name: name.to_string(), values, line, comments, trailing });
            }
        }
    }
    if let Some(s) = v.get("styles") {
        let (line, comments, trailing) = meta_from(s);
        doc.styles.line = line;
        doc.styles.comments = comments;
        doc.styles.trailing = trailing;
        if let Some(Value::Array(items)) = s.get("items") {
            for it in items {
                let name = it.get("name").and_then(|n| n.as_str()).ok_or_else(|| ParseError { line: 0, msg: "a style needs \"name\"".into() })?;
                let (line, comments, trailing) = meta_from(it);
                doc.styles.items.push(Style { name: name.to_string(), props: pairs_from(it.get("props"))?, line, comments, trailing });
            }
        }
    }
    if let Some(Value::Array(cs)) = v.get("components") {
        for c in cs {
            let name = c.get("name").and_then(|n| n.as_str()).ok_or_else(|| ParseError { line: 0, msg: "a component needs \"name\"".into() })?;
            let root = node_from_json(c.get("root").ok_or_else(|| ParseError { line: 0, msg: format!("component {} needs \"root\"", name) })?)?;
            let mut whens = Vec::new();
            if let Some(Value::Array(ws)) = c.get("when") {
                for w in ws {
                    let mut lines = Vec::new();
                    if let Some(Value::Array(ls)) = w.get("lines") {
                        for l in ls {
                            let (line, comments, trailing) = meta_from(l);
                            lines.push(WhenLine { sets: pairs_from(l.get("set"))?, line, comments, trailing });
                        }
                    }
                    let (line, comments, trailing) = meta_from(w);
                    whens.push(When { conds: pairs_from(w.get("if"))?, lines, line, comments, trailing });
                }
            }
            let (line, comments, trailing) = meta_from(c);
            doc.components.push(Component { name: name.to_string(), params: pairs_from(c.get("params"))?, root, whens, line, comments, trailing });
        }
    }
    if let Some(Value::Array(ps)) = v.get("pages") {
        for p in ps {
            let mut children = Vec::new();
            if let Some(Value::Array(kids)) = p.get("children") {
                for k in kids {
                    children.push(node_from_json(k)?);
                }
            }
            let (line, comments, trailing) = meta_from(p);
            doc.pages.push(Page {
                id: p.get("id").and_then(|i| i.as_u64()).unwrap_or(0) as u32,
                name: p.get("name").and_then(|n| n.as_str()).unwrap_or("Page").to_string(),
                props: pairs_from(p.get("props"))?,
                children,
                implicit: p.get("implicit").and_then(|b| b.as_bool()).unwrap_or(false),
                line,
                comments,
                trailing,
            });
        }
    }
    doc.tail = strings_from(v.get("tail"));
    let mut ids = std::collections::HashSet::new();
    let mut ok = true;
    let mut max = 0u32;
    let mut see = |id: u32| {
        if id == 0 || !ids.insert(id) {
            ok = false;
        }
        max = max.max(id);
    };
    for c in &doc.components {
        c.root.walk(&mut |n| see(n.id));
    }
    for p in &doc.pages {
        see(p.id);
        for f in &p.children {
            f.walk(&mut |n| see(n.id));
        }
    }
    if ok {
        let given = v.get("next_id").and_then(|n| n.as_u64()).unwrap_or(0) as u32;
        doc.next_id = given.max(max + 1);
    } else {
        doc.number();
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
    if v.is_empty() || v.starts_with('"') || v.contains(" //") || v.contains('"') {
        return true;
    }
    let mut depth = 0i32;
    for c in v.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            c if c.is_whitespace() && depth <= 0 => return true,
            _ => {}
        }
    }
    depth != 0
}

fn is_plain_number(v: &str) -> bool {
    let b = v.strip_prefix('-').unwrap_or(v);
    let mut parts = b.split('.');
    let int = parts.next().unwrap_or("");
    let frac = parts.next();
    parts.next().is_none()
        && !int.is_empty()
        && int.bytes().all(|c| c.is_ascii_digit())
        && frac.map(|f| !f.is_empty() && f.bytes().all(|c| c.is_ascii_digit())).unwrap_or(true)
}

pub fn canon_value(v: &str) -> Cow<'_, str> {
    if is_plain_number(v) && (v.contains('.') || v.starts_with("-0") || (v.len() > 1 && v.starts_with('0'))) {
        if let Ok(f) = v.parse::<f64>() {
            return Cow::Owned(fmt_num(f));
        }
    }
    Cow::Borrowed(v)
}

fn push_value(out: &mut String, v: &str) {
    let c = canon_value(v);
    if needs_quote(&c) {
        out.push_str(&quote(&c));
    } else {
        out.push_str(&c);
    }
}

fn push_pairs(out: &mut String, props: &[(String, String)]) {
    for (k, v) in props {
        out.push(' ');
        out.push_str(k);
        out.push('=');
        push_value(out, v);
    }
}

struct Printer {
    out: String,
    nl: usize,
    scanned: usize,
    rec: Option<std::collections::HashMap<u32, usize>>,
}

impl Printer {
    fn new(record: bool) -> Printer {
        Printer { out: String::new(), nl: 0, scanned: 0, rec: if record { Some(Default::default()) } else { None } }
    }
    fn line_no(&mut self) -> usize {
        self.nl += self.out.as_bytes()[self.scanned..].iter().filter(|&&b| b == b'\n').count();
        self.scanned = self.out.len();
        self.nl + 1
    }
    fn mark(&mut self, id: u32) {
        if self.rec.is_some() {
            let l = self.line_no();
            if let Some(r) = self.rec.as_mut() {
                r.insert(id, l);
            }
        }
    }
    fn indent(&mut self, n: usize) {
        for _ in 0..n {
            self.out.push_str("  ");
        }
    }
    fn comments(&mut self, indent: usize, comments: &[String]) {
        for c in comments {
            self.indent(indent);
            self.out.push_str("//");
            self.out.push_str(c);
            self.out.push('\n');
        }
    }
    fn end(&mut self, trailing: &Option<String>) {
        if let Some(t) = trailing {
            self.out.push_str(" //");
            self.out.push_str(t);
        }
        self.out.push('\n');
    }
    fn node(&mut self, n: &Node, indent: usize, extra: &[(String, String)]) {
        self.comments(indent, &n.comments);
        self.mark(n.id);
        self.indent(indent);
        self.out.push_str(&n.kind);
        if let Some(name) = &n.name {
            self.out.push(' ');
            self.out.push_str(name);
        }
        if let Some(c) = &n.content {
            self.out.push(' ');
            self.out.push_str(&quote(c));
        }
        push_pairs(&mut self.out, &n.props);
        push_pairs(&mut self.out, extra);
        self.end(&n.trailing);
        for c in &n.children {
            self.node(c, indent + 1, &[]);
        }
    }
    fn frames(&mut self, doc: &Doc, page: &Page, indent: usize) {
        let pos = crate::doc::frame_positions(doc, page);
        let write_back = page.children.len() > 1;
        for (i, f) in page.children.iter().enumerate() {
            if i > 0 {
                self.out.push('\n');
            }
            let mut extra = Vec::new();
            if write_back {
                if f.prop("x").is_none() {
                    extra.push(("x".to_string(), fmt_num(pos[i].0 as f64)));
                }
                if f.prop("y").is_none() {
                    extra.push(("y".to_string(), fmt_num(pos[i].1 as f64)));
                }
            }
            self.node(f, indent, &extra);
        }
    }
    fn gap(&mut self) {
        if !self.out.is_empty() {
            self.out.push('\n');
        }
    }
}

pub fn print_node(n: &Node, indent: usize, out: &mut String) {
    let mut p = Printer::new(false);
    p.node(n, indent, &[]);
    out.push_str(&p.out);
}

fn token_cell(v: &str, multi: bool) -> String {
    let c = canon_value(v);
    if multi {
        if needs_quote(&c) {
            quote(&c)
        } else {
            c.into_owned()
        }
    } else if c.is_empty() || c.starts_with('"') || c.contains(" //") || c.contains('\n') {
        quote(&c)
    } else {
        c.into_owned()
    }
}

fn print_into(doc: &Doc, p: &mut Printer) {
    if !doc.uses.is_empty() {
        for u in &doc.uses {
            p.comments(0, &u.comments);
            p.out.push_str("use ");
            if u.font {
                p.out.push_str("font ");
            }
            p.out.push_str(&quote(&u.path));
            p.end(&u.trailing);
        }
    }
    let t = &doc.tokens;
    if !t.items.is_empty() || !t.modes.is_empty() {
        p.gap();
        p.comments(0, &t.comments);
        p.out.push_str("tokens");
        let multi = !t.modes.is_empty();
        if multi {
            p.out.push_str(" modes=");
            p.out.push_str(&t.modes.join(","));
        }
        p.end(&t.trailing);
        let cells: Vec<Vec<String>> = t.items.iter().map(|it| it.values.iter().map(|v| token_cell(v, multi)).collect()).collect();
        let name_w = if multi { t.items.iter().map(|i| i.name.chars().count()).max().unwrap_or(0) } else { 0 };
        let ncols = cells.iter().map(|c| c.len()).max().unwrap_or(0);
        let col_w: Vec<usize> = (0..ncols).map(|k| cells.iter().filter_map(|c| c.get(k)).map(|s| s.chars().count()).max().unwrap_or(0)).collect();
        for (it, cs) in t.items.iter().zip(cells.iter()) {
            p.comments(1, &it.comments);
            let mut line = String::from("  ");
            line.push_str(&it.name);
            if multi {
                for _ in it.name.chars().count()..name_w {
                    line.push(' ');
                }
            }
            for (k, c) in cs.iter().enumerate() {
                line.push_str(if k == 0 { " " } else { "  " });
                line.push_str(c);
                if multi && k + 1 < cs.len() {
                    for _ in c.chars().count()..col_w[k] {
                        line.push(' ');
                    }
                }
            }
            p.out.push_str(line.trim_end());
            p.end(&it.trailing);
        }
    }
    let s = &doc.styles;
    if !s.items.is_empty() {
        p.gap();
        p.comments(0, &s.comments);
        p.out.push_str("styles");
        p.end(&s.trailing);
        for st in &s.items {
            p.comments(1, &st.comments);
            p.out.push_str("  ");
            p.out.push_str(&st.name);
            push_pairs(&mut p.out, &st.props);
            p.end(&st.trailing);
        }
    }
    for c in &doc.components {
        p.gap();
        p.comments(0, &c.comments);
        p.out.push_str("component ");
        p.out.push_str(&c.name);
        push_pairs(&mut p.out, &c.params);
        p.end(&c.trailing);
        p.node(&c.root, 1, &[]);
        for w in &c.whens {
            p.comments(1, &w.comments);
            p.out.push_str("  when");
            push_pairs(&mut p.out, &w.conds);
            p.end(&w.trailing);
            for l in &w.lines {
                p.comments(2, &l.comments);
                p.out.push_str("   ");
                push_pairs(&mut p.out, &l.sets);
                p.end(&l.trailing);
            }
        }
    }
    let loose = doc.pages.len() == 1 && doc.pages[0].implicit && doc.pages[0].props.is_empty();
    for pg in &doc.pages {
        if loose {
            if !pg.children.is_empty() {
                p.gap();
                p.mark(pg.id);
                p.frames(doc, pg, 0);
            }
        } else {
            p.gap();
            p.comments(0, &pg.comments);
            p.mark(pg.id);
            p.out.push_str("page ");
            p.out.push_str(&quote(&pg.name));
            push_pairs(&mut p.out, &pg.props);
            p.end(&pg.trailing);
            p.frames(doc, pg, 1);
        }
    }
    if !doc.tail.is_empty() {
        p.gap();
        p.comments(0, &doc.tail);
    }
}

pub fn print_doc(doc: &Doc) -> String {
    let mut p = Printer::new(false);
    print_into(doc, &mut p);
    p.out
}

pub fn relines(doc: &mut Doc) {
    let mut p = Printer::new(true);
    print_into(doc, &mut p);
    let map = p.rec.unwrap_or_default();
    let line = |id: u32| map.get(&id).copied().unwrap_or(0);
    for c in doc.components.iter_mut() {
        c.root.walk_mut(&mut |n| n.line = line(n.id));
    }
    for pg in doc.pages.iter_mut() {
        pg.line = line(pg.id);
        for f in pg.children.iter_mut() {
            f.walk_mut(&mut |n| n.line = line(n.id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_tree() {
        let src = "tokens\n  primary #2563EB\n  h1 28/36/700\n\ncomponent Button label=\"OK\"\n  row h=48 fill=$primary\n    text label \"{label}\"\n\nscreen Login w=390 h=844\n  col form pad=24 gap=16 // comment\n    text title \"Welcome // back\" style=$h1\n    Button \"Sign in\" w=fill\n";
        let d = parse(src).unwrap();
        assert_eq!(d.tokens.items.len(), 2);
        assert_eq!(d.tokens.items[1].name, "h1");
        assert_eq!(d.tokens.items[1].values, vec!["28/36/700".to_string()]);
        assert_eq!(d.components[0].name, "Button");
        assert_eq!(d.pages.len(), 1);
        assert!(d.pages[0].implicit);
        let s = &d.pages[0].children[0];
        assert_eq!(s.name.as_deref(), Some("Login"));
        let form = &s.children[0];
        assert_eq!(form.name.as_deref(), Some("form"));
        assert_eq!(form.prop("pad"), Some("24"));
        assert_eq!(form.trailing.as_deref(), Some(" comment"));
        assert_eq!(form.children[0].content.as_deref(), Some("Welcome // back"));
        assert_eq!(form.children[1].kind, "Button");
        let printed = print_doc(&d);
        assert!(printed.contains("  col form pad=24 gap=16 // comment\n"), "{}", printed);
        let d2 = parse(&printed).unwrap();
        assert_eq!(print_doc(&d2), printed);
        let mut ids = std::collections::HashSet::new();
        d2.components[0].root.walk(&mut |n| assert!(ids.insert(n.id)));
        assert!(ids.insert(d2.pages[0].id));
        d2.pages[0].children[0].walk(&mut |n| assert!(ids.insert(n.id)));
        assert_eq!(d2.next_id as usize, ids.len() + 1);
    }

    #[test]
    fn json_v1_still_loads() {
        let src = r##"{"tokens":{"bg":"#fff"},"screens":[{"name":"A","w":390,"h":844,"children":[{"kind":"text","text":"Hi","size":16}]}]}"##;
        let d = parse(src).unwrap();
        let s = &d.pages[0].children[0];
        assert_eq!(s.children[0].content.as_deref(), Some("Hi"));
        assert_eq!(s.prop("w"), Some("390"));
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

    const V2: &str = "// file header\nuse \"kit.up\"\nuse font \"My Font.ttf\"\n\ntokens modes=light,dark // themes\n  bg #FFFFFF #0B0B0C\n  // accent colour\n  accent #5B5BD6\n  shadow.2 \"0,4,12,#0000001A\" \"0,4,12,#00000066\"\n\nstyles\n  title font=\"Instrument Serif\" size=40 lh=44 tracking=-0.8\n  card fill=$surface radius=20.50 pad=20\n\ncomponent Button label=\"Button\" variant=primary|secondary|ghost\n  row root h=44 px=18 fill=$accent\n    text label \"{label}\" size=15\n  when variant=secondary\n    root.fill=$surface2 label.color=$ink\n  // ghost has no fill\n  when variant=ghost root.fill=transparent\n\npage \"Mobile\" bg=#E9E9EC\n  // the first screen\n  screen Home w=393 h=852 x=0 y=0 fill=$bg\n    text t \"Hi\"\n\n  screen Settings w=393 h=852\n    Button \"Save\" variant=ghost\n\npage Desktop\n  screen Web w=1440 h=1024\n// end of file\n";

    #[test]
    fn v2_blocks_roundtrip() {
        let d = parse(V2).unwrap();
        assert_eq!(d.uses.len(), 2);
        assert!(d.uses[1].font);
        assert_eq!(d.tokens.modes, vec!["light", "dark"]);
        assert_eq!(d.tokens.items[0].values, vec!["#FFFFFF", "#0B0B0C"]);
        assert_eq!(d.tokens.items[1].comments, vec![" accent colour"]);
        assert_eq!(d.tokens.items[2].values[1], "0,4,12,#00000066");
        assert_eq!(d.styles.items[0].prop_value("font"), Some("Instrument Serif"));
        let c = &d.components[0];
        assert_eq!(c.whens.len(), 2);
        assert_eq!(c.whens[0].lines[0].sets.len(), 2);
        assert_eq!(c.whens[1].comments, vec![" ghost has no fill"]);
        assert_eq!(c.whens[1].lines[0].sets[0].0, "root.fill");
        assert_eq!(d.pages.len(), 2);
        assert_eq!(d.pages[0].name, "Mobile");
        assert_eq!(d.pages[1].name, "Desktop");
        assert_eq!(d.pages[0].children[0].comments, vec![" the first screen"]);
        assert_eq!(d.tail, vec![" end of file"]);
        let p1 = print_doc(&d);
        assert!(p1.contains("screen Settings w=393 h=852 x=473 y=0\n"), "{}", p1);
        assert!(p1.contains("radius=20.5"), "{}", p1);
        assert!(p1.contains("  bg       #FFFFFF           #0B0B0C\n"), "{}", p1);
        assert!(p1.contains("  shadow.2 0,4,12,#0000001A  0,4,12,#00000066\n"), "{}", p1);
        let d2 = parse(&p1).unwrap();
        let p2 = print_doc(&d2);
        assert_eq!(p1, p2);
        assert!(p2.ends_with("// end of file\n"));
        assert!(p2.starts_with("// file header\nuse \"kit.up\"\n"));
    }

    #[test]
    fn json_form_roundtrip() {
        let d = parse(V2).unwrap();
        let j = doc_to_json(&d);
        let back = doc_from_json(&j).unwrap();
        assert_eq!(back, d);
        let text = serde_json::to_string(&j).unwrap();
        let again = parse(&text).unwrap();
        assert_eq!(again, d);
    }

    #[test]
    fn numbers_are_canonical() {
        assert_eq!(canon_value("390.0"), "390");
        assert_eq!(canon_value("0.600"), "0.6");
        assert_eq!(canon_value("1.005"), "1");
        assert_eq!(canon_value("-0.375"), "-0.38");
        assert_eq!(canon_value("12"), "12");
        assert_eq!(canon_value("#123"), "#123");
        assert_eq!(canon_value("1.2.3"), "1.2.3");
        assert_eq!(fmt_num(-0.001), "0");
    }
}

impl Style {
    pub fn prop_value(&self, key: &str) -> Option<&str> {
        self.props.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}
