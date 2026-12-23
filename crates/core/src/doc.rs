use crate::ast::{self, Doc, Node, Page, ParseError};
use std::collections::{HashMap, HashSet};

pub const FRAME_GAP: f32 = 80.0;
pub const DEFAULT_FRAME_W: f32 = 390.0;

pub fn device_size(name: &str) -> Option<(f32, Option<f32>)> {
    Some(match name {
        "iphone" => (393.0, Some(852.0)),
        "iphone-se" => (375.0, Some(667.0)),
        "iphone-max" => (430.0, Some(932.0)),
        "android" => (412.0, Some(915.0)),
        "ipad" => (820.0, Some(1180.0)),
        "laptop" => (1280.0, Some(832.0)),
        "desktop" => (1440.0, Some(1024.0)),
        "web" => (1440.0, None),
        _ => return None,
    })
}

fn num_or_token(doc: &Doc, v: &str) -> Option<f32> {
    let v = v.trim();
    if let Some(t) = v.strip_prefix('$') {
        let val = doc.tokens.value(t, 0)?;
        return val.trim().parse().ok();
    }
    v.parse().ok()
}

pub fn frame_width(doc: &Doc, f: &Node) -> f32 {
    frame_width_at(doc, f, 0)
}

fn frame_width_at(doc: &Doc, f: &Node, depth: usize) -> f32 {
    if let Some(w) = f.prop("w").or_else(|| f.prop("width")).and_then(|v| num_or_token(doc, v)) {
        return w;
    }
    if let Some(s) = f.prop("size") {
        let lower = s.to_ascii_lowercase();
        if let Some(w) = lower.split('x').next().and_then(|p| num_or_token(doc, p)) {
            return w;
        }
    }
    if let Some((w, _)) = f.prop("device").and_then(device_size) {
        return w;
    }
    if f.is_instance() && depth < 8 {
        if let Some(c) = doc.components.iter().find(|c| c.name == f.kind) {
            return frame_width_at(doc, &c.root, depth + 1);
        }
    }
    DEFAULT_FRAME_W
}

pub fn frame_positions(doc: &Doc, page: &Page) -> Vec<(f32, f32)> {
    let mut out = Vec::with_capacity(page.children.len());
    let mut prev: Option<(f32, f32, f32)> = None;
    for f in &page.children {
        let x = f.prop("x").and_then(|v| num_or_token(doc, v));
        let y = f.prop("y").and_then(|v| num_or_token(doc, v));
        let (ax, ay) = match prev {
            Some((px, py, pw)) => (px + pw + FRAME_GAP, py),
            None => (0.0, 0.0),
        };
        let p = (x.unwrap_or(ax), y.unwrap_or(ay));
        prev = Some((p.0, p.1, frame_width(doc, f)));
        out.push(p);
    }
    out
}

pub fn seg_base(n: &Node) -> String {
    match &n.name {
        Some(s) => s.clone(),
        None => n.kind.clone(),
    }
}

pub fn child_segs(children: &[Node]) -> Vec<String> {
    let bases: Vec<String> = children.iter().map(seg_base).collect();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for b in &bases {
        *counts.entry(b.as_str()).or_insert(0) += 1;
    }
    let mut seen: HashMap<&str, usize> = HashMap::new();
    bases
        .iter()
        .map(|b| {
            if counts[b.as_str()] > 1 {
                let k = seen.entry(b.as_str()).or_insert(0);
                *k += 1;
                format!("{}[{}]", b, k)
            } else {
                b.clone()
            }
        })
        .collect()
}

fn closest_first(mut names: Vec<String>, want: &str) -> Vec<String> {
    let base = |s: &str| s.split('[').next().unwrap_or(s).to_ascii_lowercase();
    let w = base(want);
    names.sort_by_key(|n| {
        let b = base(n);
        let partial = b.starts_with(&w) || w.starts_with(&b) || b.contains(&w);
        (usize::from(!partial), crate::hints::distance(&w, &b))
    });
    names
}

fn norm_seg(s: &str) -> String {
    match s.rfind('#') {
        Some(i) if i > 0 && s[i + 1..].bytes().all(|c| c.is_ascii_digit()) && i + 1 < s.len() => format!("{}[{}]", &s[..i], &s[i + 1..]),
        _ => s.to_string(),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Scope {
    Page(usize),
    Comp(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Loc {
    pub scope: Scope,
    pub path: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Page(usize),
    Node(Loc),
}

impl Doc {
    pub fn locate(&self, id: u32) -> Option<Target> {
        if id == 0 {
            return None;
        }
        for (pi, p) in self.pages.iter().enumerate() {
            if p.id == id {
                return Some(Target::Page(pi));
            }
            let mut path = Vec::new();
            if find_in(&p.children, id, &mut path) {
                return Some(Target::Node(Loc { scope: Scope::Page(pi), path }));
            }
        }
        for (ci, c) in self.components.iter().enumerate() {
            if c.root.id == id {
                return Some(Target::Node(Loc { scope: Scope::Comp(ci), path: Vec::new() }));
            }
            let mut path = Vec::new();
            if find_in(&c.root.children, id, &mut path) {
                let mut full = Vec::new();
                full.extend(path);
                return Some(Target::Node(Loc { scope: Scope::Comp(ci), path: full }));
            }
        }
        None
    }

    pub fn node_at(&self, loc: &Loc) -> Option<&Node> {
        let mut cur: &Node = match loc.scope {
            Scope::Page(pi) => self.pages.get(pi)?.children.get(*loc.path.first()?)?,
            Scope::Comp(ci) => {
                let root = &self.components.get(ci)?.root;
                let mut cur = root;
                for &i in &loc.path {
                    cur = cur.children.get(i)?;
                }
                return Some(cur);
            }
        };
        for &i in &loc.path[1..] {
            cur = cur.children.get(i)?;
        }
        Some(cur)
    }

    pub fn node_at_mut(&mut self, loc: &Loc) -> Option<&mut Node> {
        let mut cur: &mut Node = match loc.scope {
            Scope::Page(pi) => self.pages.get_mut(pi)?.children.get_mut(*loc.path.first()?)?,
            Scope::Comp(ci) => {
                let mut cur = &mut self.components.get_mut(ci)?.root;
                for &i in &loc.path {
                    cur = cur.children.get_mut(i)?;
                }
                return Some(cur);
            }
        };
        for &i in &loc.path[1..] {
            cur = cur.children.get_mut(i)?;
        }
        Some(cur)
    }

    pub fn node(&self, id: u32) -> Option<&Node> {
        match self.locate(id)? {
            Target::Node(l) => self.node_at(&l),
            Target::Page(_) => None,
        }
    }

    pub fn node_mut(&mut self, id: u32) -> Option<&mut Node> {
        match self.locate(id)? {
            Target::Node(l) => self.node_at_mut(&l),
            Target::Page(_) => None,
        }
    }

    pub fn children_mut(&mut self, t: &Target) -> Option<&mut Vec<Node>> {
        match t {
            Target::Page(pi) => self.pages.get_mut(*pi).map(|p| &mut p.children),
            Target::Node(l) => self.node_at_mut(l).map(|n| &mut n.children),
        }
    }

    pub fn page_of(&self, id: u32) -> Option<usize> {
        match self.locate(id)? {
            Target::Page(pi) => Some(pi),
            Target::Node(Loc { scope: Scope::Page(pi), .. }) => Some(pi),
            _ => None,
        }
    }

    pub fn frame_of(&self, id: u32) -> Option<(usize, usize)> {
        match self.locate(id)? {
            Target::Node(Loc { scope: Scope::Page(pi), path }) => Some((pi, path[0])),
            _ => None,
        }
    }

    pub fn parent_id(&self, id: u32) -> Option<u32> {
        match self.locate(id)? {
            Target::Node(Loc { scope: Scope::Page(pi), path }) => {
                if path.len() == 1 {
                    Some(self.pages[pi].id)
                } else {
                    self.node_at(&Loc { scope: Scope::Page(pi), path: path[..path.len() - 1].to_vec() }).map(|n| n.id)
                }
            }
            Target::Node(Loc { scope: Scope::Comp(ci), path }) => {
                if path.is_empty() {
                    None
                } else {
                    self.node_at(&Loc { scope: Scope::Comp(ci), path: path[..path.len() - 1].to_vec() }).map(|n| n.id)
                }
            }
            Target::Page(_) => None,
        }
    }

    pub fn path_of(&self, id: u32) -> Option<String> {
        let (pi, path) = match self.locate(id)? {
            Target::Node(Loc { scope: Scope::Page(pi), path }) => (pi, path),
            _ => return None,
        };
        let mut segs = Vec::new();
        let mut list = &self.pages[pi].children;
        for &i in &path {
            segs.push(child_segs(list)[i].clone());
            list = &list[i].children;
        }
        Some(segs.join("/"))
    }

    pub fn resolve_path(&self, path: &str) -> Result<(u32, Option<String>), String> {
        let segs: Vec<String> = path.trim_matches('/').split('/').filter(|s| !s.is_empty()).map(norm_seg).collect();
        if segs.is_empty() {
            return Err("empty path".into());
        }
        let mut frames: Vec<&Node> = Vec::new();
        for p in &self.pages {
            let names = child_segs(&p.children);
            for (i, f) in p.children.iter().enumerate() {
                if names[i] == segs[0] || f.name.as_deref() == Some(segs[0].as_str()) {
                    frames.push(f);
                }
            }
        }
        let (start, frame) = match frames.first() {
            Some(f) => (1, *f),
            None => {
                let all: Vec<&Node> = self.screens().collect();
                if all.len() == 1 {
                    (0, all[0])
                } else {
                    let names = closest_first(all.iter().map(|n| seg_base(n)).collect(), &segs[0]);
                    return Err(format!("no screen `{}`; screens: {}", segs[0], names.join(", ")));
                }
            }
        };
        let mut cur = frame;
        let mut i = start;
        while i < segs.len() {
            if cur.is_instance() && !child_segs(&cur.children).contains(&segs[i]) {
                return Ok((cur.id, Some(segs[i..].iter().map(|s| s.split('[').next().unwrap_or(s).to_string()).collect::<Vec<_>>().join("/"))));
            }
            let names = child_segs(&cur.children);
            match names.iter().position(|n| *n == segs[i]) {
                Some(k) => {
                    cur = &cur.children[k];
                    i += 1;
                }
                None => {
                    return Err(format!(
                        "no node `{}` under `{}`; children are: {}",
                        segs[i],
                        segs[..i].join("/"),
                        if names.is_empty() { "(none)".to_string() } else { closest_first(names.clone(), &segs[i]).join(", ") }
                    ))
                }
            }
        }
        Ok((cur.id, None))
    }

    pub fn all_ids(&self) -> Vec<u32> {
        let mut out = Vec::new();
        for c in &self.components {
            c.root.walk(&mut |n| out.push(n.id));
        }
        for p in &self.pages {
            out.push(p.id);
            for f in &p.children {
                f.walk(&mut |n| out.push(n.id));
            }
        }
        out
    }

    pub fn page_index(&self, id: u32) -> Option<usize> {
        self.pages.iter().position(|p| p.id == id)
    }

    pub fn replace_from(&mut self, text: &str) -> Result<ReplaceResult, ParseError> {
        let new = ast::parse(text)?;
        Ok(self.replace_doc(new))
    }

    pub fn replace_doc(&mut self, mut new: Doc) -> ReplaceResult {
        let res = adopt_ids(self, &mut new);
        *self = new;
        res
    }
}

fn find_in(list: &[Node], id: u32, path: &mut Vec<usize>) -> bool {
    for (i, n) in list.iter().enumerate() {
        path.push(i);
        if n.id == id || find_in(&n.children, id, path) {
            return true;
        }
        path.pop();
    }
    false
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReplaceResult {
    pub new: Vec<u32>,
    pub removed: Vec<u32>,
}

fn collect_keys<'a>(prefix: &str, list: &'a [Node], out: &mut Vec<(String, &'a Node)>) {
    let segs = child_segs(list);
    for (n, s) in list.iter().zip(segs) {
        let key = format!("{}/{}", prefix, s);
        out.push((key.clone(), n));
        collect_keys(&key, &n.children, out);
    }
}

fn doc_keys(doc: &Doc) -> Vec<(String, &Node)> {
    let mut out = Vec::new();
    for c in &doc.components {
        let key = format!("\u{1}{}", c.name);
        out.push((key.clone(), &c.root));
        collect_keys(&key, &c.root.children, &mut out);
    }
    for p in &doc.pages {
        collect_keys(&format!("\u{2}{}", p.name), &p.children, &mut out);
    }
    out
}

fn adopt_ids(old: &Doc, new: &mut Doc) -> ReplaceResult {
    let old_keys = doc_keys(old);
    let mut by_key: HashMap<(&str, &str), u32> = HashMap::new();
    for (k, n) in &old_keys {
        by_key.insert((k.as_str(), n.kind.as_str()), n.id);
    }
    let mut assign: HashMap<u32, u32> = HashMap::new();
    let mut used: HashSet<u32> = HashSet::new();
    {
        let new_keys = doc_keys(new);
        for (k, n) in &new_keys {
            if let Some(&oid) = by_key.get(&(k.as_str(), n.kind.as_str())) {
                if used.insert(oid) {
                    assign.insert(n.id, oid);
                }
            }
        }
        let mut old_parent: HashMap<u32, Vec<&Node>> = HashMap::new();
        for (_, n) in &old_keys {
            old_parent.insert(n.id, n.children.iter().collect());
        }
        for p in &old.pages {
            old_parent.insert(p.id, p.children.iter().collect());
        }
        let mut new_parents: Vec<(u32, Vec<&Node>)> = Vec::new();
        let page_map: HashMap<&str, u32> = old.pages.iter().map(|p| (p.name.as_str(), p.id)).collect();
        for (i, p) in new.pages.iter().enumerate() {
            let oid = page_map.get(p.name.as_str()).copied().or_else(|| old.pages.get(i).map(|o| o.id));
            if let Some(o) = oid {
                if !used.contains(&o) {
                    used.insert(o);
                    assign.insert(p.id, o);
                }
            }
            new_parents.push((p.id, p.children.iter().collect()));
        }
        for (_, n) in &new_keys {
            new_parents.push((n.id, n.children.iter().collect()));
        }
        for (nid, kids) in &new_parents {
            let Some(oid) = assign.get(nid) else { continue };
            let Some(okids) = old_parent.get(oid) else { continue };
            let mut free: Vec<&Node> = okids.iter().copied().filter(|o| !used.contains(&o.id)).collect();
            for k in kids {
                if assign.contains_key(&k.id) {
                    continue;
                }
                if let Some(pos) = free.iter().position(|o| o.kind == k.kind && o.name == k.name) {
                    let o = free.remove(pos);
                    used.insert(o.id);
                    assign.insert(k.id, o.id);
                }
            }
        }
    }
    let mut next = old.next_id.max(1);
    let mut created = Vec::new();
    let mut remap = |id: u32| -> u32 {
        match assign.get(&id) {
            Some(&o) => o,
            None => {
                let n = next;
                next += 1;
                created.push(n);
                n
            }
        }
    };
    for c in new.components.iter_mut() {
        c.root.walk_mut(&mut |n| n.id = remap(n.id));
    }
    for p in new.pages.iter_mut() {
        p.id = remap(p.id);
        for f in p.children.iter_mut() {
            f.walk_mut(&mut |n| n.id = remap(n.id));
        }
    }
    new.next_id = next;
    let removed: Vec<u32> = old.all_ids().into_iter().filter(|id| !used.contains(id)).collect();
    ReplaceResult { new: created, removed }
}

pub const MAX_UNDO: usize = 200;

pub struct Session {
    pub doc: Doc,
    undo: Vec<Doc>,
    redo: Vec<Doc>,
    merge: Option<String>,
    high: u32,
}

impl Session {
    pub fn new(doc: Doc) -> Session {
        let high = doc.next_id;
        Session { doc, undo: Vec::new(), redo: Vec::new(), merge: None, high }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn bump(&mut self) {
        self.high = self.high.max(self.doc.next_id);
        self.doc.next_id = self.high;
    }

    pub fn commit(&mut self, new: Doc, merge: Option<&str>) {
        let same = merge.is_some() && self.merge.as_deref() == merge && !self.undo.is_empty();
        let old = std::mem::replace(&mut self.doc, new);
        if !same {
            self.undo.push(old);
            if self.undo.len() > MAX_UNDO {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.merge = merge.map(|s| s.to_string());
        self.bump();
    }

    pub fn apply(&mut self, ops: &[serde_json::Value], merge: Option<&str>) -> Result<crate::ops::Applied, Vec<crate::ops::OpError>> {
        let mut work = self.doc.clone();
        work.next_id = work.next_id.max(self.high);
        let res = crate::ops::apply(&mut work, ops)?;
        ast::relines(&mut work);
        self.commit(work, merge);
        Ok(res)
    }

    pub fn replace(&mut self, text: &str) -> Result<ReplaceResult, ParseError> {
        let new = ast::parse(text)?;
        Ok(self.replace_doc(new))
    }

    pub fn replace_doc(&mut self, new: Doc) -> ReplaceResult {
        let mut work = self.doc.clone();
        work.next_id = work.next_id.max(self.high);
        let res = work.replace_doc(new);
        self.commit(work, None);
        self.merge = None;
        res
    }

    pub fn undo(&mut self) -> bool {
        match self.undo.pop() {
            Some(prev) => {
                let cur = std::mem::replace(&mut self.doc, prev);
                self.redo.push(cur);
                self.merge = None;
                self.bump();
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some(next) => {
                let cur = std::mem::replace(&mut self.doc, next);
                self.undo.push(cur);
                self.merge = None;
                self.bump();
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = "screen A w=100 h=100\n  col body pad=8\n    text \"one\"\n    text \"two\"\n    row r\n      text label \"x\"\n\nscreen B w=200 h=100\n  text t \"b\"\n";

    #[test]
    fn paths_and_positions() {
        let d = ast::parse(SRC).unwrap();
        let (id, sub) = d.resolve_path("A/body/text[2]").unwrap();
        assert_eq!(d.node(id).unwrap().content.as_deref(), Some("two"));
        assert!(sub.is_none());
        let (id2, _) = d.resolve_path("A/body/text#2").unwrap();
        assert_eq!(id, id2);
        assert_eq!(d.path_of(id).as_deref(), Some("A/body/text[2]"));
        assert!(d.resolve_path("A/body/nope").unwrap_err().contains("children are"));
        let pos = frame_positions(&d, &d.pages[0]);
        assert_eq!(pos, vec![(0.0, 0.0), (180.0, 0.0)]);
    }

    #[test]
    fn replace_keeps_ids() {
        let mut d = ast::parse(SRC).unwrap();
        let (label, _) = d.resolve_path("A/body/r/label").unwrap();
        let (two, _) = d.resolve_path("A/body/text[2]").unwrap();
        let (tb, _) = d.resolve_path("B/t").unwrap();
        let page = d.pages[0].id;
        let text = SRC.replace("    text \"two\"\n", "    text \"two\"\n    text \"three\"\n").replace("  text t \"b\"\n", "");
        let res = d.replace_from(&text).unwrap();
        assert_eq!(d.resolve_path("A/body/r/label").unwrap().0, label);
        assert_eq!(d.resolve_path("A/body/text[2]").unwrap().0, two);
        assert_eq!(d.pages[0].id, page);
        assert_eq!(res.new.len(), 1);
        assert_eq!(d.node(res.new[0]).unwrap().content.as_deref(), Some("three"));
        assert_eq!(res.removed, vec![tb]);
        let ids = d.all_ids();
        let set: HashSet<u32> = ids.iter().copied().collect();
        assert_eq!(set.len(), ids.len());
        assert!(ids.iter().all(|&i| i < d.next_id));
    }

    #[test]
    fn unnamed_sibling_added_before_keeps_id() {
        let mut d = ast::parse("screen A w=10 h=10\n  col c\n    text \"a\"\n").unwrap();
        let (a, _) = d.resolve_path("A/c/text").unwrap();
        let res = d.replace_from("screen A w=10 h=10\n  col c\n    text \"a\"\n    text \"b\"\n").unwrap();
        assert_eq!(d.resolve_path("A/c/text[1]").unwrap().0, a);
        assert_eq!(res.new.len(), 1);
        assert!(res.removed.is_empty());
    }
}
