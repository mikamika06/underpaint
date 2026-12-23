use crate::ast::{self, Component, Doc, Node};
use crate::hints::{distance, nearest, PROPS};
use crate::model::{self, comp_params, is_prop_name, Param};
use serde_json::Value;

const LAYERS_SHOWN: usize = 12;

struct Layer<'a> {
    name: String,
    node: &'a Node,
}

pub fn check_op(doc: &Doc, comps: &[Component], op: &Value) -> Result<(), String> {
    let kind = op.get("op").and_then(|v| v.as_str()).unwrap_or("");
    let keys: Vec<(String, bool)> = match kind {
        "set" | "unset" => match op.get("props") {
            Some(Value::Object(o)) => o.iter().map(|(k, v)| (k.clone(), kind == "unset" || v.is_null())).collect(),
            Some(Value::Array(a)) => a.iter().filter_map(|k| k.as_str()).map(|k| (k.to_string(), true)).collect(),
            _ => return Ok(()),
        },
        "text" => vec![("text".to_string(), false)],
        _ => return Ok(()),
    };
    let target = match (op.get("id").and_then(|v| v.as_u64()), op.get("path").and_then(|v| v.as_str())) {
        (Some(id), _) => Some((id as u32, op.get("sub").and_then(|s| s.as_str()).filter(|s| !s.is_empty()).map(|s| s.to_string()))),
        (None, Some(p)) => doc.resolve_path(p).ok(),
        _ => None,
    };
    let Some((id, sub)) = target else { return Ok(()) };
    let Some(node) = doc.node(id) else { return Ok(()) };
    let prefix = match &sub {
        Some(s) if s.contains('[') => return Ok(()),
        Some(s) => format!("{}.", s.replace('/', ".")),
        None => String::new(),
    };
    if kind == "text" && prefix.is_empty() {
        return Ok(());
    }
    for (k, removing) in keys {
        if prefix.is_empty() && k == "content" {
            continue;
        }
        let key = format!("{}{}", prefix, k);
        if removing && node.prop(&key).is_some() {
            continue;
        }
        if !has_prop(comps, node, &key, 0) {
            return Err(explain(comps, node, &key));
        }
    }
    Ok(())
}

fn component<'a>(comps: &'a [Component], name: &str) -> Option<&'a Component> {
    comps.iter().find(|c| c.name == name)
}

fn plain_has_prop(kind: &str, key: &str) -> bool {
    if key.contains('.') {
        return false;
    }
    if key.starts_with("__") || kind == "span" || model::kind_of(kind).is_none() {
        return true;
    }
    let Ok(mut doc) = ast::parse("screen __p w=100 h=100\n") else { return true };
    let mut probe = Node::new(kind);
    probe.props.push((key.to_string(), "1".to_string()));
    let Some(screen) = doc.pages.first_mut().and_then(|p| p.children.first_mut()) else { return true };
    screen.children.push(probe);
    let needle = format!("unknown property `{}`", key);
    !model::resolve(&doc).iter().any(|s| s.diags.iter().any(|d| d.msg.contains(&needle)))
}

fn has_prop(comps: &[Component], node: &Node, key: &str, depth: usize) -> bool {
    if depth > 8 {
        return true;
    }
    if !node.is_instance() {
        return plain_has_prop(&node.kind, key);
    }
    let Some(comp) = component(comps, &node.kind) else { return true };
    if comp.params.iter().any(|(p, _)| p == key) {
        return true;
    }
    if key.contains('.') && !key.starts_with('.') {
        return layer_has_prop(comps, &comp.root, key, depth);
    }
    if key.starts_with("__") {
        return true;
    }
    is_prop_name(key) && has_prop(comps, &comp.root, key, depth + 1)
}

fn layer_has_prop(comps: &[Component], root: &Node, key: &str, depth: usize) -> bool {
    let Some((path, prop)) = key.rsplit_once('.').filter(|(a, b)| !a.is_empty() && !b.is_empty()) else { return false };
    let mut segs: Vec<&str> = path.split('.').collect();
    if segs[0] == "root" || Some(segs[0]) == root.name.as_deref() {
        segs.remove(0);
    }
    let mut cur = root;
    let mut deep = false;
    let mut i = 0;
    while i < segs.len() {
        if cur.is_instance() && deep {
            return has_prop(comps, cur, &format!("{}.{}", segs[i..].join("."), prop), depth + 1);
        }
        let Some(p) = model::find_seg_path(cur, segs[i]) else { return false };
        for k in p {
            cur = &cur.children[k];
        }
        deep = true;
        i += 1;
    }
    prop == "text" || prop == "content" || has_prop(comps, cur, prop, depth + 1)
}

fn layers<'a>(root: &'a Node) -> Vec<Layer<'a>> {
    fn walk<'a>(n: &'a Node, out: &mut Vec<Layer<'a>>) {
        for c in &n.children {
            let name = c.name.clone().unwrap_or_else(|| c.kind.clone());
            if c.kind != "slot" && !out.iter().any(|l| l.name == name) {
                out.push(Layer { name, node: c });
            }
            if !c.is_instance() {
                walk(c, out);
            }
        }
    }
    let mut out = vec![Layer { name: "root".to_string(), node: root }];
    walk(root, &mut out);
    out
}

fn meaningful(comps: &[Component], n: &Node) -> Vec<String> {
    let list: &[&str] = match model::kind_of(&n.kind) {
        _ if n.is_instance() => return component(comps, &n.kind).map(|c| c.params.iter().map(|(p, _)| p.clone()).collect()).unwrap_or_default(),
        Some((model::Kind::Text, _)) => &["text", "color", "size", "weight"],
        Some((model::Kind::Icon, _)) => &["color", "size"],
        Some((model::Kind::Image, _)) => &["radius", "fit"],
        Some((model::Kind::Rect, _)) => &["fill", "radius", "stroke"],
        _ => &["fill", "radius", "pad", "gap", "stroke"],
    };
    list.iter().map(|s| s.to_string()).collect()
}

fn param_text(p: &Param) -> String {
    match &p.choices {
        Some(c) => format!("{}={}", p.name, c.join("|")),
        None => p.name.clone(),
    }
}

fn layer_rank(comps: &[Component], l: &Layer, seg: &str, prop: &str) -> (usize, usize) {
    let takes = usize::from(!meaningful(comps, l.node).iter().any(|p| p == prop));
    let name = if l.name == seg {
        0
    } else if l.node.kind == seg {
        1
    } else {
        2 + distance(&seg.to_ascii_lowercase(), &l.name.to_ascii_lowercase())
    };
    (name, takes)
}

fn closest<'a>(key: &str, preferred: impl Iterator<Item = &'a str>) -> Option<String> {
    nearest(key, preferred).first().or(nearest(key, PROPS.iter().copied()).first()).map(|s| s.to_string())
}

fn suggestion(comps: &[Component], list: &[Layer], params: &[Param], key: &str) -> Option<String> {
    let Some((path, prop)) = key.rsplit_once('.') else {
        return closest(key, params.iter().map(|p| p.name.as_str()));
    };
    let seg = path.rsplit('.').next().unwrap_or(path);
    let best = list.iter().min_by_key(|l| layer_rank(comps, l, seg, prop))?;
    let (name_rank, takes) = layer_rank(comps, best, seg, prop);
    let close = name_rank <= 2 + (seg.len() / 3).clamp(1, 3);
    let layer = if close { Some(best) } else { list.iter().find(|l| l.name != "root" && takes <= 1 && meaningful(comps, l.node).iter().any(|p| p == prop)) }?;
    let own = meaningful(comps, layer.node);
    let prop = if own.iter().any(|p| p == prop) || has_prop(comps, layer.node, prop, 0) {
        prop.to_string()
    } else {
        closest(prop, own.iter().map(String::as_str))?
    };
    let s = format!("{}.{}", layer.name, prop);
    Some(s).filter(|s| s != key)
}

fn explain(comps: &[Component], node: &Node, key: &str) -> String {
    let children = ast_children(node);
    if !node.is_instance() {
        let what = match &node.name {
            Some(n) => format!("{} {}", node.kind, n),
            None => node.kind.clone(),
        };
        let mut s = format!("{} has no \"{}\".", what, key);
        match key.rsplit_once('.') {
            Some((_, prop)) => {
                s.push_str(&format!(" A {} has no inner layers; set \"{}\" on the node itself or on a child by its path.", node.kind, prop));
            }
            None => {
                if let Some(h) = crate::hints::css_hint(key, "1") {
                    s.push_str(&format!(" {}.", h));
                } else if let Some(n) = closest(key, meaningful(comps, node).iter().map(String::as_str)) {
                    s.push_str(&format!(" Did you mean \"{}\"?", n));
                }
                s.push_str(&format!(" It takes {}, w, h, opacity, visible...", meaningful(comps, node).join(", ")));
            }
        }
        if !children.is_empty() {
            s.push_str(&format!(" Children: {}.", children));
        }
        return s;
    }
    let Some(comp) = component(comps, &node.kind) else { return format!("{} has no \"{}\".", node.kind, key) };
    let params = comp_params(comp);
    let mut list = layers(&comp.root);
    let hint = suggestion(comps, &list, &params, key);
    let (seg, prop) = match key.rsplit_once('.') {
        Some((p, q)) => (p.rsplit('.').next().unwrap_or(p).to_string(), q.to_string()),
        None => (key.to_string(), key.to_string()),
    };
    let wanted = hint.as_deref().and_then(|h| h.rsplit_once('.')).map(|(l, _)| l.to_string());
    list.sort_by_key(|l| (usize::from(Some(&l.name) != wanted.as_ref()), layer_rank(comps, l, &seg, &prop)));
    let mut s = format!("{} has no \"{}\".", node.kind, key);
    if let Some(h) = &hint {
        s.push_str(&format!(" Did you mean \"{}\"?", h));
    }
    if params.is_empty() {
        s.push_str(" Parameters: none.");
    } else {
        s.push_str(&format!(" Parameters: {}.", params.iter().map(param_text).collect::<Vec<_>>().join(", ")));
    }
    let shown: Vec<String> = list
        .iter()
        .take(LAYERS_SHOWN)
        .map(|l| {
            let props = meaningful(comps, l.node).iter().map(|p| format!("{}.{}", l.name, p)).collect::<Vec<_>>().join(" ");
            format!("{} ({}: {})", l.name, l.node.kind, props)
        })
        .collect();
    s.push_str(&format!(" Layers: {}{}.", shown.join(", "), if list.len() > LAYERS_SHOWN { ", ..." } else { "" }));
    if !children.is_empty() {
        s.push_str(&format!(" Its children, set by path: {}.", children));
    }
    s
}

fn ast_children(node: &Node) -> String {
    let segs = crate::doc::child_segs(&node.children);
    let more = if segs.len() > LAYERS_SHOWN { ", ..." } else { "" };
    format!("{}{}", segs.into_iter().take(LAYERS_SHOWN).collect::<Vec<_>>().join(", "), more)
}
