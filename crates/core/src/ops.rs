use crate::ast::{self, fmt_num, is_ident, Component, Doc, Node, Page, Style, TokenItem};
use crate::doc::Target;
use crate::model::Kind;
use serde_json::{json, Value};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Applied {
    pub changed: Vec<u32>,
    pub created: Vec<u32>,
    pub removed: Vec<u32>,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OpError {
    pub index: usize,
    pub op: String,
    pub msg: String,
}

impl Applied {
    pub fn to_json(&self) -> Value {
        let mut v = json!({"changed": self.changed, "created": self.created, "removed": self.removed});
        if !self.notes.is_empty() {
            v["notes"] = json!(self.notes);
        }
        v
    }
}

impl OpError {
    pub fn to_json(&self) -> Value {
        json!({"index": self.index, "op": self.op, "msg": self.msg})
    }
}

pub const OPS: &str = "set, text, rename, retype, insert, delete, move, token, theme, style, page.add, page.rename, page.delete, component.create, replace (and the version 1 names unset, remove, add)";

pub fn apply(doc: &mut Doc, ops: &[Value]) -> Result<Applied, Vec<OpError>> {
    let mut out = Applied::default();
    for (i, op) in ops.iter().enumerate() {
        let kind = op.get("op").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if let Err(msg) = apply_one(doc, op, &kind, &mut out) {
            return Err(vec![OpError { index: i, op: kind, msg }]);
        }
    }
    dedupe(&mut out.changed);
    out.changed.retain(|id| !out.removed.contains(id));
    out.created.retain(|id| !out.removed.contains(id));
    Ok(out)
}

fn dedupe(v: &mut Vec<u32>) {
    let mut seen = std::collections::HashSet::new();
    v.retain(|x| seen.insert(*x));
}

pub fn value_str(v: &Value) -> Result<Option<String>, String> {
    Ok(match v {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(match n.as_i64() {
            Some(i) => i.to_string(),
            None => fmt_num(n.as_f64().unwrap_or(0.0)),
        }),
        Value::Bool(b) => Some(b.to_string()),
        Value::Array(a) => {
            let mut parts = Vec::new();
            for x in a {
                if let Some(s) = value_str(x)? {
                    parts.push(s);
                }
            }
            Some(parts.join(","))
        }
        Value::Object(_) => return Err("a value is a string, number, boolean or null".into()),
    })
}

fn check_key(k: &str) -> Result<(), String> {
    if k.is_empty() || k.chars().any(|c| c.is_whitespace() || c == '=' || c == '"') {
        return Err(format!("`{}` is not a valid property name", k));
    }
    Ok(())
}

fn str_field<'a>(op: &'a Value, key: &str) -> Result<&'a str, String> {
    op.get(key).and_then(|v| v.as_str()).ok_or_else(|| format!("needs \"{}\"", key))
}

fn target(doc: &Doc, op: &Value) -> Result<(u32, Option<String>), String> {
    if let Some(id) = op.get("id").and_then(|v| v.as_u64()) {
        let sub = op.get("sub").and_then(|s| s.as_str()).filter(|s| !s.is_empty()).map(|s| s.to_string());
        if doc.locate(id as u32).is_none() {
            return Err(format!("no node with id {}", id));
        }
        return Ok((id as u32, sub));
    }
    if let Some(p) = op.get("path").and_then(|v| v.as_str()) {
        return doc.resolve_path(p);
    }
    Err("address the node with \"id\" (and optional \"sub\") or \"path\"".into())
}

fn parent_target(doc: &Doc, v: Option<&Value>) -> Result<(u32, Target), String> {
    let id = match v {
        Some(Value::Number(n)) => n.as_u64().unwrap_or(0) as u32,
        Some(Value::String(s)) => match doc.pages.iter().find(|p| &p.name == s) {
            Some(p) => p.id,
            None => {
                let (id, sub) = doc.resolve_path(s)?;
                if sub.is_some() {
                    return Err("cannot insert inside a component instance's own layers".into());
                }
                id
            }
        },
        _ => return Err("needs \"parent\": a node id, a page id, a path or a page name".into()),
    };
    let t = doc.locate(id).ok_or_else(|| format!("no node or page with id {}", id))?;
    Ok((id, t))
}

fn override_prefix(sub: &str) -> Result<String, String> {
    if sub.contains('[') {
        return Err(format!("layer `{}` has a duplicate name inside its component; name it to override it", sub));
    }
    Ok(sub.replace('/', "."))
}

fn subtree_ids(n: &Node) -> Vec<u32> {
    let mut v = Vec::new();
    n.walk(&mut |x| v.push(x.id));
    v
}

fn new_nodes(doc: &mut Doc, op: &Value) -> Result<Vec<Node>, String> {
    let mut nodes = if let Some(n) = op.get("node").filter(|v| v.is_object()) {
        vec![ast::node_from_json(n).map_err(|e| e.msg)?]
    } else if let Some(src) = op.get("source").or_else(|| op.get("node")).and_then(|v| v.as_str()) {
        let nodes = ast::parse_nodes(src).map_err(|e| e.to_string())?;
        if nodes.is_empty() {
            return Err("\"source\" holds no node".into());
        }
        nodes
    } else {
        return Err("insert needs \"node\" (a JSON node) or \"source\" (.up lines)".into());
    };
    for n in nodes.iter_mut() {
        n.walk_mut(&mut |x| x.line = 0);
        doc.assign_ids(n);
    }
    Ok(nodes)
}

fn index_of(op: &Value, len: usize) -> usize {
    match op.get("index").and_then(|v| v.as_i64()) {
        Some(i) if i >= 0 => (i as usize).min(len),
        _ => len,
    }
}

fn remove_node(doc: &mut Doc, id: u32) -> Result<(Node, u32), String> {
    let parent = doc.parent_id(id).ok_or("a component's root cannot be removed or moved")?;
    let t = doc.locate(id).ok_or_else(|| format!("no node with id {}", id))?;
    let loc = match t {
        Target::Node(l) => l,
        Target::Page(_) => return Err("use page.delete for pages".into()),
    };
    let last = *loc.path.last().ok_or("a component's root cannot be removed or moved")?;
    let pt = doc.locate(parent).ok_or("lost the parent")?;
    let kids = doc.children_mut(&pt).ok_or("lost the parent")?;
    Ok((kids.remove(last), parent))
}

fn apply_one(doc: &mut Doc, op: &Value, kind: &str, out: &mut Applied) -> Result<(), String> {
    match kind {
        "set" | "unset" => {
            let (id, sub) = target(doc, op)?;
            let mut changes: Vec<(String, Option<String>)> = Vec::new();
            match op.get("props") {
                Some(Value::Object(o)) => {
                    for (k, v) in o {
                        check_key(k)?;
                        changes.push((k.clone(), if kind == "unset" { None } else { value_str(v)? }));
                    }
                }
                Some(Value::Array(a)) if kind == "unset" => {
                    for k in a {
                        let k = k.as_str().ok_or("unset takes \"props\": [\"key\", ...]")?;
                        changes.push((k.to_string(), None));
                    }
                }
                _ => return Err("set needs \"props\": {\"key\": value}; null removes a prop".into()),
            }
            let prefix = match &sub {
                Some(s) => Some(override_prefix(s)?),
                None => None,
            };
            if let Some(pi) = doc.page_index(id) {
                let p = &mut doc.pages[pi];
                for (k, v) in changes {
                    match v {
                        Some(v) => set_pair(&mut p.props, &k, &v),
                        None => p.props.retain(|(pk, _)| pk != &k),
                    }
                }
                out.changed.push(id);
                return Ok(());
            }
            let n = doc.node_mut(id).ok_or_else(|| format!("no node with id {}", id))?;
            for (k, v) in changes {
                let key = match &prefix {
                    Some(p) => format!("{}.{}", p, k),
                    None => k.clone(),
                };
                match v {
                    Some(v) if prefix.is_none() && k == "content" => n.content = Some(v),
                    None if prefix.is_none() && k == "content" => n.content = None,
                    Some(v) => n.set_prop(&key, &v),
                    None => {
                        n.remove_prop(&key);
                    }
                }
            }
            out.changed.push(id);
            Ok(())
        }
        "text" => {
            let (id, sub) = target(doc, op)?;
            let v = op.get("value").or_else(|| op.get("text")).ok_or("text needs \"value\"")?;
            let v = value_str(v)?.unwrap_or_default();
            let n = doc.node_mut(id).ok_or_else(|| format!("no node with id {}", id))?;
            match sub {
                Some(s) => {
                    let key = format!("{}.text", override_prefix(&s)?);
                    n.set_prop(&key, &v);
                }
                None => n.content = Some(v),
            }
            out.changed.push(id);
            Ok(())
        }
        "rename" => {
            let (id, sub) = target(doc, op)?;
            if sub.is_some() {
                return Err("layers inside an instance are renamed in their component".into());
            }
            let name = match op.get("name") {
                Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
                Some(Value::Null) | None => None,
                Some(Value::String(_)) => None,
                _ => return Err("rename needs \"name\": a string or null".into()),
            };
            if let Some(pi) = doc.page_index(id) {
                doc.pages[pi].name = name.ok_or("a page needs a name")?;
                out.changed.push(id);
                return Ok(());
            }
            if let Some(n) = &name {
                if !is_ident(n) {
                    return Err(format!("`{}` is not a valid name; names use letters, digits, - and _", n));
                }
            }
            doc.node_mut(id).ok_or_else(|| format!("no node with id {}", id))?.name = name;
            out.changed.push(id);
            Ok(())
        }
        "retype" => {
            let (id, sub) = target(doc, op)?;
            if sub.is_some() {
                return Err("a layer inside an instance keeps its kind; change it in the component".into());
            }
            if doc.page_index(id).is_some() {
                return Err("a page has no kind".into());
            }
            let want = str_field(op, "kind")?.to_string();
            let n = doc.node_mut(id).ok_or_else(|| format!("no node with id {}", id))?;
            retype(n, &want)?;
            out.changed.push(id);
            Ok(())
        }
        "insert" | "add" => {
            let (pid, pt) = parent_target(doc, op.get("parent"))?;
            let nodes = new_nodes(doc, op)?;
            let kids = doc.children_mut(&pt).ok_or("lost the parent")?;
            let at = index_of(op, kids.len());
            for (k, n) in nodes.into_iter().enumerate() {
                out.created.push(n.id);
                kids.insert(at + k, n);
            }
            out.changed.push(pid);
            Ok(())
        }
        "delete" | "remove" => {
            let (id, sub) = target(doc, op)?;
            if sub.is_some() {
                return Err("a layer inside an instance cannot be deleted; hide it with set {\"visible\": false}".into());
            }
            if doc.page_index(id).is_some() {
                return apply_one(doc, &json!({"op": "page.delete", "id": id}), "page.delete", out);
            }
            let (n, parent) = remove_node(doc, id)?;
            out.removed.extend(subtree_ids(&n));
            out.changed.push(parent);
            Ok(())
        }
        "move" => {
            let (id, sub) = target(doc, op)?;
            if sub.is_some() {
                return Err("a layer inside an instance cannot be moved".into());
            }
            let (pid, _) = parent_target(doc, op.get("parent"))?;
            let me = doc.node(id).ok_or_else(|| format!("no node with id {}", id))?;
            if subtree_ids(me).contains(&pid) {
                return Err("cannot move a node into itself".into());
            }
            let (n, old_parent) = remove_node(doc, id)?;
            let pt = doc.locate(pid).ok_or("lost the new parent")?;
            let kids = doc.children_mut(&pt).ok_or("lost the new parent")?;
            let at = index_of(op, kids.len());
            kids.insert(at, n);
            out.changed.extend([id, old_parent, pid]);
            Ok(())
        }
        "token" => {
            let name = str_field(op, "name")?.trim_start_matches('$').to_string();
            check_key(&name)?;
            let mut value = value_str(op.get("value").unwrap_or(&Value::Null))?;
            let mode = op.get("mode").and_then(|m| m.as_str());
            if value.is_none() && op.get("value").is_none() {
                let Some(given) = op.get("values").and_then(|v| v.as_object()) else {
                    return Err(format!("token needs \"value\"; {{\"op\":\"token\",\"name\":\"{}\",\"value\":null}} removes it", name).into());
                };
                let full = crate::expand_kit(doc).0;
                let modes_now = if doc.tokens.modes.is_empty() { full.tokens.modes.clone() } else { doc.tokens.modes.clone() };
                value = match modes_now.first().and_then(|m| given.get(m)) {
                    Some(x) => value_str(x)?,
                    None => doc.tokens.get(&name).or_else(|| full.tokens.get(&name)).and_then(|t| t.values.first().cloned()),
                };
                if value.is_none() {
                    return Err(format!("token {} has no value yet; give \"value\" for the {} mode as well", name, modes_now.first().map(String::as_str).unwrap_or("first")).into());
                }
            }
            let mut modes = doc.tokens.modes.clone();
            let mut start = vec![];
            if mode.is_some() && (modes.is_empty() || !doc.tokens.items.iter().any(|t| t.name == name)) {
                let full = crate::expand_kit(doc).0;
                if modes.is_empty() {
                    modes = full.tokens.modes.clone();
                }
                if full.tokens.modes == modes {
                    start = full.tokens.get(&name).map(|t| t.values.clone()).unwrap_or_default();
                }
            }
            let Some(v) = value else {
                doc.tokens.items.retain(|t| t.name != name);
                return Ok(());
            };
            if mode.is_none() {
                out.notes.extend(crate::brand::op_token(doc, op, &name, v)?);
                return Ok(());
            }
            let idx = match mode {
                Some(m) => Some(modes.iter().position(|x| x == m).ok_or_else(|| {
                    if modes.is_empty() {
                        format!("the document has no modes; add them with tokens modes=light,{}", m)
                    } else {
                        format!("unknown mode `{}`; modes: {}", m, modes.join(", "))
                    }
                })?),
                None => None,
            };
            if doc.tokens.modes.is_empty() {
                doc.tokens.modes = modes.clone();
            }
            let item = match doc.tokens.items.iter().rposition(|t| t.name == name) {
                Some(i) => &mut doc.tokens.items[i],
                None => {
                    let values = if start.is_empty() { vec![v.clone()] } else { start };
                    doc.tokens.items.push(TokenItem { name: name.clone(), values, ..Default::default() });
                    doc.tokens.items.last_mut().ok_or("token list")?
                }
            };
            match idx {
                None => item.values = vec![v],
                Some(i) => {
                    let first = item.values.first().cloned().unwrap_or_else(|| v.clone());
                    while item.values.len() < modes.len() {
                        item.values.push(first.clone());
                    }
                    item.values[i] = v;
                }
            }
            Ok(())
        }
        "theme" => {
            out.notes.extend(crate::brand::op_theme(doc, op)?);
            Ok(())
        }
        "style" => {
            let name = str_field(op, "name")?.to_string();
            if !is_ident(&name) {
                return Err(format!("`{}` is not a valid style name", name));
            }
            match op.get("props") {
                Some(Value::Null) => {
                    doc.styles.items.retain(|s| s.name != name);
                    Ok(())
                }
                Some(Value::Object(o)) => {
                    let pos = match doc.styles.items.iter().position(|s| s.name == name) {
                        Some(p) => p,
                        None => {
                            doc.styles.items.push(Style { name: name.clone(), ..Default::default() });
                            doc.styles.items.len() - 1
                        }
                    };
                    for (k, v) in o {
                        check_key(k)?;
                        let st = &mut doc.styles.items[pos];
                        match value_str(v)? {
                            Some(v) => set_pair(&mut st.props, k, &v),
                            None => st.props.retain(|(pk, _)| pk != k),
                        }
                    }
                    Ok(())
                }
                _ => Err("style needs \"props\": {\"key\": value} (null deletes the style)".into()),
            }
        }
        "page.add" => {
            let name = op.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()).unwrap_or_else(|| format!("Page {}", doc.pages.len() + 1));
            let id = doc.fresh_id();
            let page = Page { id, name, ..Default::default() };
            let at = index_of(op, doc.pages.len());
            doc.pages.insert(at, page);
            out.created.push(id);
            Ok(())
        }
        "page.rename" => {
            let id = op.get("id").and_then(|v| v.as_u64()).ok_or("page.rename needs \"id\"")? as u32;
            let name = str_field(op, "name")?;
            if name.is_empty() {
                return Err("a page needs a name".into());
            }
            let pi = doc.page_index(id).ok_or_else(|| format!("no page with id {}", id))?;
            doc.pages[pi].name = name.to_string();
            out.changed.push(id);
            Ok(())
        }
        "page.delete" => {
            let id = op.get("id").and_then(|v| v.as_u64()).ok_or("page.delete needs \"id\"")? as u32;
            let pi = doc.page_index(id).ok_or_else(|| format!("no page with id {}", id))?;
            if doc.pages.len() == 1 {
                return Err("a document keeps at least one page".into());
            }
            let p = doc.pages.remove(pi);
            out.removed.push(p.id);
            for f in &p.children {
                out.removed.extend(subtree_ids(f));
            }
            Ok(())
        }
        "replace" => {
            let find = str_field(op, "find")?;
            let with = op.get("with").or_else(|| op.get("replace")).and_then(|v| v.as_str()).ok_or("replace needs \"with\"")?;
            if find.is_empty() {
                return Err("\"find\" is empty".into());
            }
            let text = ast::print_doc(doc);
            let count = text.matches(find).count();
            if count != 1 {
                return Err(format!("\"find\" must match exactly once, it matched {} times", count));
            }
            let res = doc.replace_from(&text.replacen(find, with, 1)).map_err(|e| format!("the replaced text does not parse: {}", e))?;
            out.created.extend(res.new.iter().copied());
            out.removed.extend(res.removed.iter().copied());
            Ok(())
        }
        "component.create" => {
            let (id, sub) = target(doc, op)?;
            if sub.is_some() {
                return Err("a layer inside an instance cannot become a component; create it from the layer in its own component".into());
            }
            if doc.page_index(id).is_some() {
                return Err("a page cannot become a component; pick a frame or a layer".into());
            }
            let name = str_field(op, "name")?.to_string();
            if !is_ident(&name) || name.contains('.') || !name.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
                return Err(format!("`{}` is not a component name: start with a capital letter, then letters, digits, - or _", name));
            }
            if doc.components.iter().any(|c| c.name == name) {
                return Err(format!("a component named {} already exists", name));
            }
            let loc = match doc.locate(id) {
                Some(Target::Node(l)) => l,
                _ => return Err(format!("no node with id {}", id)),
            };
            let node = doc.node_at(&loc).cloned().ok_or("lost the node")?;
            let mut params = Vec::new();
            match op.get("params") {
                None | Some(Value::Null) => {}
                Some(Value::Object(o)) => {
                    for (k, v) in o {
                        if !is_ident(k) || k.contains('.') {
                            return Err(format!("`{}` is not a parameter name", k));
                        }
                        params.push((k.clone(), value_str(v)?.unwrap_or_default()));
                    }
                }
                _ => return Err("\"params\" is an object of parameter names and default values".into()),
            }
            let mut root = node.clone();
            root.comments = Vec::new();
            root.trailing = None;
            if root.kind == "screen" {
                root.kind = "frame".into();
            }
            let place = ["x", "y", "left", "top", "right", "bottom", "pos"];
            let inst_props: Vec<(String, String)> = root.props.iter().filter(|(k, _)| place.contains(&k.as_str())).cloned().collect();
            root.props.retain(|(k, _)| !place.contains(&k.as_str()));
            doc.assign_ids(&mut root);
            let created = subtree_ids(&root);
            let line = node.line;
            doc.components.push(Component { name: name.clone(), params, root, line, ..Default::default() });
            let inst = Node {
                id,
                kind: name,
                name: node.name.clone(),
                content: None,
                props: inst_props,
                children: Vec::new(),
                line,
                comments: node.comments.clone(),
                trailing: node.trailing.clone(),
            };
            *doc.node_at_mut(&loc).ok_or("lost the node")? = inst;
            out.changed.push(id);
            out.created.extend(created);
            out.removed.extend(subtree_ids(&node).into_iter().filter(|x| *x != id));
            Ok(())
        }
        "" => Err(format!("each op needs \"op\": {}", OPS)),
        other => Err(format!("unknown op `{}`; ops: {}", other, OPS)),
    }
}

fn retype(n: &mut Node, want: &str) -> Result<(), String> {
    let known = |k: &str| crate::model::kind_of(k).ok_or_else(|| format!("`{}` is not a node kind; use row, col, stack, grid, frame, rect, text, image or icon", k));
    let (to, dir) = known(want)?;
    if n.is_instance() {
        return Err(format!("{} is a component instance; its kind is the component", n.kind));
    }
    let (from, _) = known(&n.kind)?;
    if matches!(to, Kind::Text | Kind::Image | Kind::Icon) && !n.children.is_empty() {
        return Err(format!("{} cannot have children; move them out first", want));
    }
    if from != to {
        n.content = None;
    }
    let container = matches!(to, Kind::Frame | Kind::Screen) || !n.children.is_empty();
    let drop: Vec<String> = n
        .props
        .iter()
        .map(|(k, _)| k.as_str())
        .filter(|k| match *k {
            "dir" | "layout" => dir.is_some() || !container,
            "cols" | "rows" => want != "grid",
            "wrap" => !matches!(want, "row" | "hstack" | "col" | "column" | "vstack"),
            "gap" | "rowgap" | "justify" | "align" | "pad" | "px" | "py" | "pt" | "pr" | "pb" | "pl" => !container,
            "size" | "weight" | "lh" | "tracking" | "font" | "upper" | "italic" | "underline" | "strike" | "lines" => from == Kind::Text && to != Kind::Text,
            "fit" => from == Kind::Image && to != Kind::Image,
            _ => false,
        })
        .map(str::to_string)
        .collect();
    for k in drop {
        n.remove_prop(&k);
    }
    n.kind = want.to_string();
    Ok(())
}

fn set_pair(props: &mut Vec<(String, String)>, k: &str, v: &str) {
    match props.iter_mut().find(|(pk, _)| pk == k) {
        Some(p) => p.1 = v.to_string(),
        None => props.push((k.to_string(), v.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Session;
    use serde_json::json;

    const SRC: &str = "tokens modes=light,dark\n  bg #FFFFFF #000000\n\ncomponent Btn label=\"OK\"\n  row box h=40\n    text lbl \"{label}\"\n\nscreen A w=100 h=100\n  col body pad=8 // main\n    Btn go \"Go\" w=80\n    text \"one\"\n    text \"two\"\n";

    fn ops(v: Value) -> Vec<Value> {
        v.as_array().cloned().unwrap()
    }

    #[test]
    fn set_text_rename_by_id_and_path() {
        let mut s = Session::new(ast::parse(SRC).unwrap());
        let (body, _) = s.doc.resolve_path("A/body").unwrap();
        let r = s.apply(&ops(json!([{"op":"set","id":body,"props":{"pad":16,"fill":"#FF5A5F","gap":null}}])), None).unwrap();
        assert_eq!(r.changed, vec![body]);
        let t = ast::print_doc(&s.doc);
        assert!(t.contains("  col body pad=16 fill=#FF5A5F // main\n"), "{}", t);
        s.apply(&ops(json!([{"op":"text","path":"A/body/text[2]","value":"three"},{"op":"rename","path":"A/body/text[1]","name":"first"}])), None).unwrap();
        let t = ast::print_doc(&s.doc);
        assert!(t.contains("    text first \"one\"\n    text \"three\"\n"), "{}", t);
        let (go, sub) = s.doc.resolve_path("A/body/go/lbl").unwrap();
        assert_eq!(sub.as_deref(), Some("lbl"));
        s.apply(&ops(json!([{"op":"set","id":go,"sub":"lbl","props":{"color":"#000"}}])), None).unwrap();
        assert!(ast::print_doc(&s.doc).contains("Btn go \"Go\" w=80 lbl.color=#000"));
        assert!(s.can_undo());
        for _ in 0..3 {
            assert!(s.undo());
        }
        assert!(!s.undo());
        assert_eq!(ast::print_doc(&s.doc), ast::print_doc(&ast::parse(SRC).unwrap()));
        assert!(s.redo() && s.redo() && s.redo());
        assert!(ast::print_doc(&s.doc).contains("lbl.color=#000"));
    }

    #[test]
    fn component_create_leaves_an_instance_that_draws_the_same() {
        let src = "screen A w=200 h=200\n  col body pad=8\n    row card x=4 y=6 pos=abs pad=12 fill=#EEEEEE // promo\n      text title \"Pro\" size=20\n      text \"$9\"\n\nscreen B w=300 h=100 x=500 y=0\n";
        let eng = crate::Engine::new();
        let layout = |d: &Doc| -> Vec<String> {
            let frames: Vec<&Node> = d.screens().collect();
            let ctx = crate::layout::LayoutCtx { text: &eng.text, loader: &|_: &str| Err("none".to_string()) };
            crate::model::resolve_frames(d, &frames, None)
                .iter()
                .map(|sc| {
                    let scene = crate::layout::build_scene(sc, &ctx);
                    scene.nodes.iter().map(|n| format!("{:.1},{:.1},{:.1},{:.1}", n.rect.x, n.rect.y, n.rect.w, n.rect.h)).collect::<Vec<_>>().join(" ")
                })
                .collect()
        };
        let mut s = Session::new(ast::parse(src).unwrap());
        let before = layout(&s.doc);
        let (card, _) = s.doc.resolve_path("A/body/card").unwrap();
        let (title, _) = s.doc.resolve_path("A/body/card/title").unwrap();
        let r = s.apply(&ops(json!([{"op":"component.create","id":card,"name":"PlanCard","params":{"tier":"Pro"}}])), None).unwrap();
        assert_eq!(r.changed, vec![card]);
        assert!(r.removed.contains(&title) && !r.removed.contains(&card));
        assert_eq!(r.created.len(), 3);
        let t = ast::print_doc(&s.doc);
        assert!(t.contains("component PlanCard tier=Pro\n  row card pad=12 fill=#EEEEEE\n    text title \"Pro\" size=20\n"), "{}", t);
        assert!(t.contains("    PlanCard card x=4 y=6 pos=abs // promo\n"), "{}", t);
        assert_eq!(layout(&s.doc), before);
        let (inst, sub) = s.doc.resolve_path("A/body/card/title").unwrap();
        assert_eq!((inst, sub.as_deref()), (card, Some("title")));
        let (b, _) = s.doc.resolve_path("B").unwrap();
        let (a, _) = s.doc.resolve_path("A").unwrap();
        let e = s.apply(&ops(json!([{"op":"component.create","id":a,"name":"Screen1"},{"op":"component.create","id":b,"name":"PlanCard"}])), None).unwrap_err();
        assert_eq!(e[0].index, 1);
        assert!(e[0].msg.contains("already exists"));
        let r = s.apply(&ops(json!([{"op":"component.create","id":a,"name":"Screen1"}])), None).unwrap();
        assert_eq!(r.changed, vec![a]);
        assert!(ast::print_doc(&s.doc).contains("component Screen1\n  frame A w=200 h=200\n"));
        assert_eq!(layout(&s.doc), before);
        let bad = s.apply(&ops(json!([{"op":"component.create","id":b,"name":"lower"}])), None).unwrap_err();
        assert!(bad[0].msg.contains("capital letter"));
        assert!(s.undo() && s.undo());
        assert_eq!(ast::print_doc(&s.doc), ast::print_doc(&ast::parse(src).unwrap()));
    }

    #[test]
    fn insert_move_delete() {
        let mut s = Session::new(ast::parse(SRC).unwrap());
        let (body, _) = s.doc.resolve_path("A/body").unwrap();
        let r = s
            .apply(&ops(json!([
                {"op":"insert","parent":body,"index":0,"node":{"kind":"text","content":"Hi","props":[["size","15"]]}},
                {"op":"insert","parent":"A/body","index":-1,"source":"row actions gap=12\n  Btn \"Pay\""}
            ])), None)
            .unwrap();
        assert_eq!(r.created.len(), 2);
        let t = ast::print_doc(&s.doc);
        assert!(t.contains("  col body pad=8 // main\n    text \"Hi\" size=15\n    Btn go"), "{}", t);
        assert!(t.contains("    row actions gap=12\n      Btn \"Pay\"\n"), "{}", t);
        let hi = r.created[0];
        let actions = r.created[1];
        s.apply(&ops(json!([{"op":"move","id":hi,"parent":actions,"index":0}])), None).unwrap();
        assert_eq!(s.doc.parent_id(hi), Some(actions));
        let e = s.apply(&ops(json!([{"op":"move","id":actions,"parent":actions,"index":0}])), None).unwrap_err();
        assert!(e[0].msg.contains("into itself"));
        let r = s.apply(&ops(json!([{"op":"delete","id":actions}])), None).unwrap();
        assert_eq!(r.removed.len(), 3);
        assert!(s.doc.node(hi).is_none());
    }

    #[test]
    fn retype_keeps_id_children_and_props_that_apply() {
        let mut s = Session::new(ast::parse(SRC).unwrap());
        let (body, _) = s.doc.resolve_path("A/body").unwrap();
        s.apply(&ops(json!([{"op":"set","id":body,"props":{"gap":4,"dir":"col","wrap":true}}])), None).unwrap();
        let kids: Vec<u32> = s.doc.node(body).unwrap().children.iter().map(|c| c.id).collect();
        let r = s.apply(&ops(json!([{"op":"retype","id":body,"kind":"row"}])), None).unwrap();
        assert_eq!(r.changed, vec![body]);
        assert!(r.created.is_empty() && r.removed.is_empty());
        assert!(ast::print_doc(&s.doc).contains("  row body pad=8 gap=4 wrap=true // main\n"), "{}", ast::print_doc(&s.doc));
        assert_eq!(s.doc.node(body).unwrap().children.iter().map(|c| c.id).collect::<Vec<_>>(), kids);
        s.apply(&ops(json!([{"op":"retype","id":body,"kind":"grid"}])), None).unwrap();
        assert!(!ast::print_doc(&s.doc).contains("wrap"));
        let (one, _) = s.doc.resolve_path("A/body/text[1]").unwrap();
        s.apply(&ops(json!([{"op":"set","id":one,"props":{"size":20,"color":"#111111"}},{"op":"retype","id":one,"kind":"rect"}])), None).unwrap();
        let t = ast::print_doc(&s.doc);
        assert!(t.contains("    rect color=#111111\n"), "{}", t);
        for (id, kind) in [(body, "text"), (body, "Btn"), (body, "nope")] {
            assert!(s.apply(&ops(json!([{"op":"retype","id":id,"kind":kind}])), None).is_err(), "{}", kind);
        }
        let (go, _) = s.doc.resolve_path("A/body/go").unwrap();
        assert!(s.apply(&ops(json!([{"op":"retype","id":go,"kind":"row"}])), None).is_err());
    }

    #[test]
    fn errors_are_values_and_atomic() {
        let mut s = Session::new(ast::parse(SRC).unwrap());
        let before = ast::print_doc(&s.doc);
        let bad = [
            json!([{"op":"set","id":9999,"props":{"w":1}}]),
            json!([{"op":"set","path":"A/nope","props":{"w":1}}]),
            json!([{"op":"set","path":"A/body","props":{"bad key":1}}]),
            json!([{"op":"frobnicate"}]),
            json!([{"nothing":true}]),
            json!([{"op":"insert","parent":1,"source":"  \"broken"}]),
            json!([{"op":"rename","path":"A/body","name":"9 bad"}]),
            json!([{"op":"token","name":"bg","value":"#111","mode":"sepia"}]),
            json!([{"op":"page.delete","id":s.doc.pages[0].id}]),
            json!([{"op":"replace","find":"text","with":"x"}]),
            json!([{"op":"text","path":"A/body","value":{"a":1}}]),
            json!([{"op":"set","path":"A/body","props":{"pad":4}},{"op":"delete","id":0}]),
        ];
        for b in bad.iter() {
            let r = s.apply(&ops(b.clone()), None);
            assert!(r.is_err(), "{}", b);
        }
        assert_eq!(ast::print_doc(&s.doc), before);
        assert!(!s.can_undo());
    }

    #[test]
    fn tokens_styles_pages_replace() {
        let mut s = Session::new(ast::parse(SRC).unwrap());
        s.apply(&ops(json!([
            {"op":"token","name":"bg","value":"#111111","mode":"dark"},
            {"op":"token","name":"accent","value":"#5B5BD6"},
            {"op":"style","name":"card","props":{"radius":24,"fill":"$bg"}},
            {"op":"page.add","name":"Desktop"},
            {"op":"replace","find":"\"one\"","with":"\"uno\""}
        ])), None)
        .unwrap();
        let t = ast::print_doc(&s.doc);
        assert!(t.contains("  bg     #FFFFFF  #111111\n"), "{}", t);
        assert!(t.contains("  accent #5B5BD6\n"), "{}", t);
        assert!(t.contains("styles\n  card fill=$bg radius=24\n"), "{}", t);
        assert!(t.contains("page \"Page 1\"\n  screen A"), "{}", t);
        assert!(t.contains("page \"Desktop\"\n"), "{}", t);
        assert!(t.contains("text \"uno\""), "{}", t);
        let again = ast::parse(&t).unwrap();
        assert_eq!(ast::print_doc(&again), t);
    }

    #[test]
    fn merge_key_makes_one_undo_step() {
        let mut s = Session::new(ast::parse(SRC).unwrap());
        let (body, _) = s.doc.resolve_path("A/body").unwrap();
        for x in 0..10 {
            s.apply(&ops(json!([{"op":"set","id":body,"props":{"pad":x}}])), Some("drag-1")).unwrap();
        }
        s.apply(&ops(json!([{"op":"set","id":body,"props":{"gap":4}}])), None).unwrap();
        assert!(s.undo());
        assert!(ast::print_doc(&s.doc).contains("pad=9"));
        assert!(s.undo());
        assert!(ast::print_doc(&s.doc).contains("pad=8 //"));
        assert!(!s.can_undo());
    }

    #[test]
    fn undo_keeps_at_most_200_steps_and_ids_never_repeat() {
        let mut s = Session::new(ast::parse(SRC).unwrap());
        let (body, _) = s.doc.resolve_path("A/body").unwrap();
        for x in 0..250 {
            s.apply(&ops(json!([{"op":"set","id":body,"props":{"pad":x}}])), None).unwrap();
        }
        let mut n = 0;
        while s.undo() {
            n += 1;
        }
        assert_eq!(n, 200);
        let r1 = s.apply(&ops(json!([{"op":"insert","parent":body,"source":"text \"a\""}])), None).unwrap();
        s.undo();
        let r2 = s.apply(&ops(json!([{"op":"insert","parent":body,"source":"text \"b\""}])), None).unwrap();
        assert_ne!(r1.created, r2.created);
    }

    #[test]
    fn external_replace_is_an_undo_step() {
        let mut s = Session::new(ast::parse(SRC).unwrap());
        let (two, _) = s.doc.resolve_path("A/body/text[2]").unwrap();
        let text = ast::print_doc(&s.doc).replace("\"two\"", "\"zwei\"");
        let r = s.replace(&text).unwrap();
        assert!(r.new.is_empty() && r.removed.is_empty());
        assert_eq!(s.doc.node(two).unwrap().content.as_deref(), Some("zwei"));
        assert!(s.undo());
        assert_eq!(s.doc.node(two).unwrap().content.as_deref(), Some("two"));
        assert!(s.replace("screen A w=1 h=1\n  \"bad").is_err());
    }
}
