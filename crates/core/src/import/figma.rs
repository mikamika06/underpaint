use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub struct Imported {
    pub text: String,
    pub pages: usize,
    pub frames: usize,
    pub components: usize,
    pub nodes: usize,
    pub images: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn to_up(json: &str) -> Result<Imported, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("not JSON: {}", e))?;
    convert(&v)
}

#[derive(Clone, Debug, PartialEq)]
struct UNode {
    kind: String,
    name: String,
    content: Option<String>,
    props: Vec<(String, String)>,
    children: Vec<UNode>,
}

impl UNode {
    fn new(kind: &str, name: String) -> Self {
        UNode { kind: kind.into(), name, content: None, props: Vec::new(), children: Vec::new() }
    }

    fn set(&mut self, k: &str, v: impl Into<String>) {
        let v = v.into();
        if let Some(p) = self.props.iter_mut().find(|(key, _)| key == k) {
            p.1 = v;
        } else {
            self.props.push((k.into(), v));
        }
    }

    fn get(&self, k: &str) -> Option<&str> {
        self.props.iter().find(|(key, _)| key == k).map(|(_, v)| v.as_str())
    }

    fn walk_mut(&mut self, path: &mut Vec<String>, f: &mut dyn FnMut(&[String], &mut UNode)) {
        path.push(self.name.clone());
        f(path, self);
        for c in &mut self.children {
            c.walk_mut(path, f);
        }
        path.pop();
    }
}

#[derive(Clone)]
struct Comp {
    up: String,
    variant: Vec<(String, String)>,
    tree: Option<UNode>,
    params: Vec<(Vec<String>, String, String)>,
    bools: Vec<(String, String)>,
    defaults: Vec<(String, String)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Doc,
    Comp,
}

#[derive(Clone, Copy)]
struct Par {
    layout: Option<Dir>,
    x: f64,
    y: f64,
    group: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Dir {
    Row,
    Col,
}

#[derive(Clone, Copy, PartialEq)]
enum Sz {
    Fixed(f64),
    Hug,
    Fill,
}

const RESERVED: &[&str] = &[
    "w", "h", "x", "y", "fill", "stroke", "radius", "pad", "px", "py", "pt", "pr", "pb", "pl", "gap", "rowgap", "colgap",
    "align", "justify", "wrap", "grow", "self", "pos", "right", "bottom", "clip", "opacity", "blend", "shadow", "inner",
    "blur", "bgblur", "color", "font", "size", "weight", "italic", "lh", "tracking", "case", "underline", "strike",
    "maxlines", "tabular", "features", "visible", "rotate", "ch", "cv", "style", "role", "label", "alt", "href", "name",
    "text", "kind", "layout", "id", "mode", "d", "vw", "vh", "sides", "dash", "fit", "src", "min", "max", "data", "minw",
    "maxw", "minh", "maxh", "valign", "aspect", "span", "rowspan", "col", "row", "cols", "rows", "device", "variant",
];

struct Cx<'a> {
    meta: Map<String, Value>,
    comps: HashMap<String, Comp>,
    tokens: Vec<(String, String)>,
    token_of: HashMap<String, String>,
    styles: Vec<(String, Vec<(String, String)>)>,
    style_of: HashMap<String, String>,
    taken: HashSet<String>,
    warn: BTreeMap<String, usize>,
    images: BTreeSet<String>,
    nodes: usize,
    _doc: &'a Value,
}

pub fn convert(v: &Value) -> Result<Imported, String> {
    let mut pages: Vec<(String, Option<String>, Vec<Value>)> = Vec::new();
    let mut meta = Map::new();
    let mut all_roots: Vec<Value> = Vec::new();
    if let Some(doc) = v.get("document") {
        if let Some(s) = v.get("styles").and_then(|s| s.as_object()) {
            meta.extend(s.clone());
        }
        all_roots.push(doc.clone());
        collect_pages(doc, &mut pages);
    } else if let Some(nodes) = v.get("nodes").and_then(|n| n.as_object()) {
        let mut loose = Vec::new();
        for (_, entry) in nodes {
            if let Some(s) = entry.get("styles").and_then(|s| s.as_object()) {
                meta.extend(s.clone());
            }
            if let Some(doc) = entry.get("document") {
                all_roots.push(doc.clone());
                match ty(doc) {
                    "DOCUMENT" | "CANVAS" => collect_pages(doc, &mut pages),
                    _ => loose.push(doc.clone()),
                }
            }
        }
        if !loose.is_empty() {
            pages.push(("Page 1".into(), None, loose));
        }
    } else if v.get("type").and_then(|t| t.as_str()).is_some() {
        all_roots.push(v.clone());
        match ty(v) {
            "DOCUMENT" | "CANVAS" => collect_pages(v, &mut pages),
            _ => pages.push(("Page 1".into(), None, vec![v.clone()])),
        }
    } else {
        return Err("this is not a Figma file: expected the JSON of GET /v1/files/KEY (with \"document\") or of /v1/files/KEY/nodes".into());
    }

    let mut cx = Cx {
        meta,
        comps: HashMap::new(),
        tokens: Vec::new(),
        token_of: HashMap::new(),
        styles: Vec::new(),
        style_of: HashMap::new(),
        taken: HashSet::new(),
        warn: BTreeMap::new(),
        images: BTreeSet::new(),
        nodes: 0,
        _doc: v,
    };

    let mut sets: Vec<Value> = Vec::new();
    let mut singles: Vec<Value> = Vec::new();
    for r in &all_roots {
        find_components(r, false, &mut sets, &mut singles);
    }
    let mut comp_names: HashSet<String> = HashSet::new();
    let roots: Vec<(Value, String)> = sets
        .iter()
        .chain(singles.iter())
        .map(|r| (r.clone(), unique(&pascal(str_of(r, "name")), &mut comp_names)))
        .collect();
    let mut owner: HashMap<String, usize> = HashMap::new();
    for (i, (r, _)) in roots.iter().enumerate() {
        owner.insert(str_of(r, "id").to_string(), i);
        for c in kids(r) {
            owner.insert(str_of(c, "id").to_string(), i);
        }
    }
    let deps: Vec<HashSet<usize>> = roots
        .iter()
        .enumerate()
        .map(|(i, (r, _))| {
            let mut ids = Vec::new();
            instance_refs(r, &mut ids);
            ids.iter().filter_map(|id| owner.get(id).copied()).filter(|o| *o != i).collect()
        })
        .collect();
    let mut done = vec![false; roots.len()];
    let mut order = Vec::new();
    while order.len() < roots.len() {
        let next = (0..roots.len())
            .find(|i| !done[*i] && deps[*i].iter().all(|d| done[*d]))
            .or_else(|| (0..roots.len()).find(|i| !done[*i]))
            .unwrap_or(0);
        done[next] = true;
        order.push(next);
    }
    let mut comp_text = String::new();
    let mut ncomp = 0;
    for i in order {
        let (r, name) = &roots[i];
        comp_text.push_str(&cx.component_set(r, name));
        ncomp += 1;
    }

    let mut page_text = String::new();
    let mut npages = 0;
    let mut nframes = 0;
    let mut page_names = HashSet::new();
    for (pname, bg, tops) in &pages {
        let mut flat = Vec::new();
        for t in tops {
            flatten_sections(t, &mut flat);
        }
        let shown: Vec<&Value> = flat
            .iter()
            .filter(|n| !matches!(ty(n), "COMPONENT" | "COMPONENT_SET" | "SLICE"))
            .filter(|n| n.get("visible").and_then(|b| b.as_bool()) != Some(false))
            .collect();
        if shown.is_empty() {
            continue;
        }
        let pn = unique_plain(pname, &mut page_names);
        page_text.push_str(&format!("page {}", quote(&pn)));
        if let Some(bg) = bg {
            page_text.push_str(&format!(" bg={}", bg));
        }
        page_text.push('\n');
        let minx = shown.iter().map(|n| abs_box(n).0).fold(f64::INFINITY, f64::min);
        let miny = shown.iter().map(|n| abs_box(n).1).fold(f64::INFINITY, f64::min);
        let mut screen_names = HashSet::new();
        for n in shown {
            if let Some(u) = cx.screen(n, minx, miny, &mut screen_names) {
                print(&u, 1, &mut page_text);
                nframes += 1;
            }
        }
        npages += 1;
    }

    let mut text = String::new();
    if !cx.tokens.is_empty() {
        text.push_str("tokens\n");
        let wid = cx.tokens.iter().map(|(k, _)| k.len()).max().unwrap_or(0);
        for (k, v) in &cx.tokens {
            text.push_str(&format!("  {:w$} {}\n", k, value(v), w = wid));
        }
        text.push('\n');
    }
    if !cx.styles.is_empty() {
        text.push_str("styles\n");
        let wid = cx.styles.iter().map(|(k, _)| k.len()).max().unwrap_or(0);
        for (k, props) in &cx.styles {
            text.push_str(&format!("  {:w$}", k, w = wid));
            for (pk, pv) in props {
                text.push_str(&format!(" {}={}", pk, value(pv)));
            }
            text.push('\n');
        }
        text.push('\n');
    }
    text.push_str(&comp_text);
    text.push_str(&page_text);
    if npages == 0 && ncomp == 0 {
        return Err("the file has no frames or components to import".into());
    }

    let warnings = cx
        .warn
        .iter()
        .map(|(m, n)| if *n > 1 { format!("{} ({}x)", m, n) } else { m.clone() })
        .collect();
    Ok(Imported {
        text,
        pages: npages,
        frames: nframes,
        components: ncomp,
        nodes: cx.nodes,
        images: cx.images.into_iter().collect(),
        warnings,
    })
}

fn collect_pages(doc: &Value, pages: &mut Vec<(String, Option<String>, Vec<Value>)>) {
    match ty(doc) {
        "CANVAS" => {
            let bg = doc.get("backgroundColor").map(|c| color(c, 1.0));
            pages.push((str_of(doc, "name").to_string(), bg, kids(doc).to_vec()));
        }
        _ => {
            for c in kids(doc) {
                if ty(c) == "CANVAS" {
                    collect_pages(c, pages);
                }
            }
        }
    }
}

fn flatten_sections(n: &Value, out: &mut Vec<Value>) {
    if ty(n) == "SECTION" {
        for c in kids(n) {
            flatten_sections(c, out);
        }
    } else {
        out.push(n.clone());
    }
}

fn instance_refs(n: &Value, out: &mut Vec<String>) {
    if ty(n) == "INSTANCE" {
        out.push(str_of(n, "componentId").to_string());
    }
    for c in kids(n) {
        instance_refs(c, out);
    }
}

fn find_components(n: &Value, in_set: bool, sets: &mut Vec<Value>, singles: &mut Vec<Value>) {
    match ty(n) {
        "COMPONENT_SET" => {
            sets.push(n.clone());
            for c in kids(n) {
                find_components(c, true, sets, singles);
            }
            return;
        }
        "COMPONENT" if !in_set => singles.push(n.clone()),
        "INSTANCE" => return,
        _ => {}
    }
    for c in kids(n) {
        find_components(c, false, sets, singles);
    }
}

impl<'a> Cx<'a> {
    fn warn(&mut self, m: &str) {
        *self.warn.entry(m.to_string()).or_insert(0) += 1;
    }

    fn screen(&mut self, n: &Value, minx: f64, miny: f64, names: &mut HashSet<String>) -> Option<UNode> {
        let (ax, ay, _, _) = abs_box(n);
        let (w, h) = size(n);
        let t = ty(n);
        let framey = matches!(t, "FRAME" | "INSTANCE" | "GROUP" | "COMPONENT");
        let name = unique(&ident(str_of(n, "name"), "Screen"), names);
        let mut u = UNode::new("screen", name);
        u.set("w", num(w));
        u.set("h", num(h));
        u.set("x", num(ax - minx));
        u.set("y", num(ay - miny));
        if framey && t != "GROUP" {
            let dir = dir_of(n);
            match dir {
                Some(Dir::Row) => u.set("layout", "row"),
                Some(Dir::Col) => {}
                None => u.set("layout", "none"),
            }
            self.paint_props(n, &mut u, false);
            self.frame_props(n, &mut u, dir);
            let par = Par { layout: dir, x: ax, y: ay, group: false };
            let mut scope = HashSet::new();
            for c in kids(n) {
                if let Some(k) = self.node(c, par, Mode::Doc, &mut scope) {
                    u.children.push(k);
                }
            }
        } else if t == "GROUP" {
            u.set("layout", "none");
            let par = Par { layout: None, x: ax, y: ay, group: true };
            let mut scope = HashSet::new();
            for c in kids(n) {
                if let Some(k) = self.node(c, par, Mode::Doc, &mut scope) {
                    u.children.push(k);
                }
            }
        } else {
            u.set("layout", "none");
            u.set("fill", "transparent");
            let par = Par { layout: None, x: ax, y: ay, group: true };
            let mut scope = HashSet::new();
            let k = self.node(n, par, Mode::Doc, &mut scope)?;
            u.children.push(k);
        }
        self.nodes += 1;
        Some(u)
    }

    fn component_set(&mut self, s: &Value, name: &str) -> String {
        let members: Vec<Value> = if ty(s) == "COMPONENT_SET" {
            kids(s).iter().filter(|c| ty(c) == "COMPONENT").cloned().collect()
        } else {
            vec![s.clone()]
        };
        if members.is_empty() {
            return String::new();
        }
        let defs = s.get("componentPropertyDefinitions").and_then(|d| d.as_object()).cloned().unwrap_or_default();
        let mut vprops: Vec<(String, Vec<String>, String)> = Vec::new();
        let mut variants: Vec<Vec<(String, String)>> = Vec::new();
        for m in &members {
            let pairs = if ty(s) == "COMPONENT_SET" { variant_pairs(str_of(m, "name")) } else { Vec::new() };
            for (k, v) in &pairs {
                if let Some(e) = vprops.iter_mut().find(|e| &e.0 == k) {
                    if !e.1.contains(v) {
                        e.1.push(v.clone());
                    }
                } else {
                    vprops.push((k.clone(), vec![v.clone()], v.clone()));
                }
            }
            variants.push(pairs);
        }
        for (dk, dv) in &defs {
            if dv.get("type").and_then(|t| t.as_str()) == Some("VARIANT") {
                let key = param_ident(dk);
                if let (Some(e), Some(def)) = (vprops.iter_mut().find(|e| e.0 == key), dv.get("defaultValue").and_then(|d| d.as_str())) {
                    e.2 = ident_value(def);
                }
            }
        }
        let default_idx = variants
            .iter()
            .position(|pairs| pairs.iter().all(|(k, v)| vprops.iter().any(|e| &e.0 == k && &e.2 == v)))
            .unwrap_or(0);

        let mut bool_params: Vec<(String, String)> = Vec::new();
        for (dk, dv) in &defs {
            if dv.get("type").and_then(|t| t.as_str()) == Some("BOOLEAN") {
                let d = dv.get("defaultValue").and_then(|d| d.as_bool()).unwrap_or(true);
                bool_params.push((param_ident(dk), d.to_string()));
            }
        }

        let mut trees: Vec<UNode> = Vec::new();
        let mut params_per: Vec<Vec<(Vec<String>, String, String)>> = Vec::new();
        for m in &members {
            let (t, p) = self.comp_tree(m);
            trees.push(t);
            params_per.push(p);
        }
        let base = trees[default_idx].clone();
        let base_params = params_per[default_idx].clone();

        let mut whens: Vec<(Vec<(String, String)>, Vec<(String, String)>)> = Vec::new();
        let mut split = false;
        for (i, t) in trees.iter().enumerate() {
            if i == default_idx {
                continue;
            }
            let texts_same = params_per[i].iter().map(|(p, n, _)| (p, n)).eq(base_params.iter().map(|(p, n, _)| (p, n)));
            let mut ov = Vec::new();
            if texts_same && params_per[i].iter().zip(&base_params).all(|(a, b)| a.2 == b.2) && diff(&base, t, true, &mut ov) {
                let mut when: Vec<(String, String)> = variants[i].clone();
                when.retain(|_| true);
                whens.push((when, ov));
            } else {
                split = true;
                break;
            }
        }

        let mut out = String::new();
        if split || (ty(s) == "COMPONENT_SET" && vprops.is_empty() && members.len() > 1) {
            self.warn("component sets whose variants differ in structure or text were split into one component per variant");
            let mut used = HashSet::new();
            for (i, m) in members.iter().enumerate() {
                let suffix = variants[i].iter().map(|(_, v)| pascal(v)).collect::<Vec<_>>().join("");
                let vname = unique(&format!("{}{}", name, if suffix.is_empty() { format!("{}", i + 1) } else { suffix }), &mut used);
                let mut header = format!("component {}", vname);
                for (_, pn, dv) in &params_per[i] {
                    header.push_str(&format!(" {}={}", pn, quote(dv)));
                }
                for (bn, bv) in &bool_params {
                    header.push_str(&format!(" {}={}", bn, bv));
                }
                out.push_str(&header);
                out.push('\n');
                print(&trees[i], 1, &mut out);
                out.push('\n');
                self.comps.insert(
                    str_of(m, "id").to_string(),
                    Comp { up: vname, variant: Vec::new(), tree: Some(trees[i].clone()), params: params_per[i].clone(), bools: bool_params.clone(), defaults: Vec::new() },
                );
            }
            return out;
        }

        let mut header = format!("component {}", name);
        for (k, vals, def) in &vprops {
            let mut ordered = vec![def.clone()];
            ordered.extend(vals.iter().filter(|v| *v != def).cloned());
            header.push_str(&format!(" {}={}", k, ordered.join("|")));
        }
        for (_, pn, dv) in &base_params {
            header.push_str(&format!(" {}={}", pn, quote(dv)));
        }
        for (bn, bv) in &bool_params {
            header.push_str(&format!(" {}={}", bn, bv));
        }
        out.push_str(&header);
        out.push('\n');
        print(&base, 1, &mut out);
        for (when, ov) in &whens {
            if ov.is_empty() {
                continue;
            }
            let cond: Vec<String> = when.iter().map(|(k, v)| format!("{}={}", k, v)).collect();
            out.push_str(&format!("  when {}\n   ", cond.join(" ")));
            for (k, v) in ov {
                out.push_str(&format!(" {}={}", k, value(v)));
            }
            out.push('\n');
        }
        out.push('\n');
        let params = base_params.clone();
        for (i, m) in members.iter().enumerate() {
            self.comps.insert(
                str_of(m, "id").to_string(),
                Comp { up: name.to_string(), variant: variants[i].clone(), tree: Some(trees[i].clone()), params: params.clone(), bools: bool_params.clone(), defaults: vprops.iter().map(|(k, _, d)| (k.clone(), d.clone())).collect() },
            );
        }
        out
    }

    fn comp_tree(&mut self, m: &Value) -> (UNode, Vec<(Vec<String>, String, String)>) {
        let mut scope = HashSet::new();
        scope.insert("root".to_string());
        let par = Par { layout: None, x: abs_box(m).0, y: abs_box(m).1, group: false };
        let mut t = self.frame_like(m, par, Mode::Comp, &mut scope, "root".into(), true);
        for k in ["x", "y", "ch", "cv"] {
            t.props.retain(|(key, _)| key != k);
        }
        let mut params: Vec<(Vec<String>, String, String)> = Vec::new();
        let mut taken: HashSet<String> = HashSet::new();
        let mut refs = text_prop_refs(m);
        let mut count = 0;
        t.walk_mut(&mut Vec::new(), &mut |_, n| {
            if n.kind == "text" {
                count += 1;
            }
        });
        if refs.len() != count {
            refs = vec![None; count];
        }
        let mut idx = 0;
        t.walk_mut(&mut Vec::new(), &mut |path, n| {
            if n.kind == "text" {
                if let Some(c) = n.content.clone() {
                    if n.children.is_empty() && !c.contains('{') {
                        let pref = refs.get(idx).cloned().flatten();
                        idx += 1;
                        let base = pref.map(|p| param_ident(&p)).unwrap_or_else(|| param_ident(&n.name));
                        let base = if RESERVED.contains(&base.as_str()) { format!("{}Text", base) } else { base };
                        let pn = unique(&base, &mut taken);
                        n.content = Some(format!("{{{}}}", pn));
                        params.push((path.to_vec(), pn, c));
                        return;
                    }
                }
                idx += 1;
            }
        });
        (t, params)
    }

    fn node(&mut self, n: &Value, par: Par, mode: Mode, scope: &mut HashSet<String>) -> Option<UNode> {
        let hidden = n.get("visible").and_then(|b| b.as_bool()) == Some(false);
        if hidden && mode == Mode::Doc {
            return None;
        }
        if n.get("isMask").and_then(|b| b.as_bool()) == Some(true) {
            self.warn("mask layers were dropped, so the layers they masked are drawn unclipped");
            return None;
        }
        let t = ty(n);
        let fallback = match t {
            "TEXT" => "text",
            "RECTANGLE" => "rect",
            "ELLIPSE" => "ellipse",
            "LINE" => "line",
            "VECTOR" | "STAR" | "REGULAR_POLYGON" | "BOOLEAN_OPERATION" => "shape",
            _ => "frame",
        };
        let name = unique(&ident(str_of(n, "name"), fallback), scope);
        let mut u = match t {
            "FRAME" | "GROUP" | "COMPONENT" | "SECTION" | "COMPONENT_SET" => self.frame_like(n, par, mode, scope, name, false),
            "INSTANCE" => self.instance(n, par, mode, scope, name),
            "RECTANGLE" => self.rect(n, name),
            "ELLIPSE" => {
                let arc = n.get("arcData");
                let full = arc
                    .map(|a| {
                        f(a, "startingAngle").abs() < 1e-3
                            && (f(a, "endingAngle") - std::f64::consts::TAU).abs() < 1e-3
                            && f(a, "innerRadius").abs() < 1e-3
                    })
                    .unwrap_or(true);
                if full {
                    let mut u = UNode::new("ellipse", name);
                    self.paint_props(n, &mut u, true);
                    u
                } else {
                    self.vector(n, name)
                }
            }
            "LINE" => {
                let mut u = UNode::new("line", name);
                let (stroke, _) = self.stroke_of(n);
                if let Some(s) = stroke {
                    u.set("stroke", s);
                }
                self.effects(n, &mut u);
                u
            }
            "VECTOR" | "STAR" | "REGULAR_POLYGON" | "BOOLEAN_OPERATION" => self.vector(n, name),
            "TEXT" => self.text(n, name),
            "SLICE" => return None,
            other => {
                self.warn(&format!("{} layers are not supported and were skipped", other));
                return None;
            }
        };
        self.nodes += 1;
        self.place(n, par, &mut u);
        let vref = n.get("componentPropertyReferences").and_then(|r| r.get("visible")).and_then(|v| v.as_str());
        match vref {
            Some(r) if mode == Mode::Comp => u.set("visible", format!("{{{}}}", param_ident(r))),
            _ if hidden => u.set("visible", "false"),
            _ => {}
        }
        let op = n.get("opacity").and_then(|o| o.as_f64()).unwrap_or(1.0);
        if op < 0.999 {
            u.set("opacity", num(op));
        }
        if let Some(b) = n.get("blendMode").and_then(|b| b.as_str()) {
            if !matches!(b, "PASS_THROUGH" | "NORMAL") {
                u.set("blend", b.to_ascii_lowercase().replace('_', "-"));
            }
        }
        let rot = rotation(n);
        if rot.abs() > 0.01 {
            u.set("rotate", num(rot));
        }
        Some(u)
    }

    fn place(&mut self, n: &Value, par: Par, u: &mut UNode) {
        let (w, h) = size(n);
        let leaf = !matches!(u.kind.as_str(), "row" | "col" | "free" | "stack" | "frame" | "text") && !u.kind.chars().next().map(|c| c.is_uppercase()).unwrap_or(false);
        let own = if matches!(u.kind.as_str(), "row" | "col") { dir_of(n) } else { None };
        let (sw, sh) = sizing(n, par.layout, own, u.kind == "text");
        let absolute = n.get("layoutPositioning").and_then(|p| p.as_str()) == Some("ABSOLUTE");
        let free = par.layout.is_none() || absolute;
        let fix = |s: Sz, v: f64| -> Sz {
            if free && s == Sz::Fill {
                Sz::Fixed(v)
            } else if leaf && s == Sz::Hug {
                Sz::Fixed(v)
            } else {
                s
            }
        };
        let sw = fix(sw, w);
        let sh = fix(sh, h);
        let is_instance = u.kind.chars().next().map(|c| c.is_uppercase()).unwrap_or(false);
        let mut dims = Vec::new();
        match sw {
            Sz::Fixed(v) => dims.push(("w", num(v))),
            Sz::Fill => dims.push(("w", "fill".into())),
            Sz::Hug => {
                if is_instance {
                    dims.push(("w", "hug".into()))
                }
            }
        }
        match sh {
            Sz::Fixed(v) => dims.push(("h", if u.kind == "line" { "0".into() } else { num(v) })),
            Sz::Fill => dims.push(("h", "fill".into())),
            Sz::Hug => {
                if is_instance {
                    dims.push(("h", "hug".into()))
                }
            }
        }
        let mut pos = Vec::new();
        if free {
            let (ax, ay, aw, ah) = abs_box(n);
            let cx = ax + aw / 2.0 - par.x;
            let cy = ay + ah / 2.0 - par.y;
            if absolute {
                pos.push(("pos", "abs".to_string()));
            }
            pos.push(("x", num(cx - w / 2.0)));
            pos.push(("y", num(cy - h / 2.0)));
            if !par.group {
                if let Some(c) = n.get("constraints") {
                    let ch = match c.get("horizontal").and_then(|v| v.as_str()).unwrap_or("LEFT") {
                        "RIGHT" => Some("right"),
                        "LEFT_RIGHT" => Some("lr"),
                        "CENTER" => Some("center"),
                        "SCALE" => Some("scale"),
                        _ => None,
                    };
                    let cv = match c.get("vertical").and_then(|v| v.as_str()).unwrap_or("TOP") {
                        "BOTTOM" => Some("bottom"),
                        "TOP_BOTTOM" => Some("tb"),
                        "CENTER" => Some("center"),
                        "SCALE" => Some("scale"),
                        _ => None,
                    };
                    if let Some(ch) = ch {
                        pos.push(("ch", ch.into()));
                    }
                    if let Some(cv) = cv {
                        pos.push(("cv", cv.into()));
                    }
                }
            }
        }
        let mut front: Vec<(String, String)> = Vec::new();
        if is_instance {
            dims.clear();
        }
        for (k, v) in pos.into_iter().chain(dims) {
            if is_instance {
                if let Some(cur) = u.get(k) {
                    if cur == v {
                        continue;
                    }
                }
            }
            front.push((k.to_string(), v));
        }
        for k in ["minWidth", "maxWidth", "minHeight", "maxHeight"] {
            if let Some(v) = n.get(k).and_then(|v| v.as_f64()) {
                let key = match k {
                    "minWidth" => "minw",
                    "maxWidth" => "maxw",
                    "minHeight" => "minh",
                    _ => "maxh",
                };
                front.push((key.into(), num(v)));
            }
        }
        u.props.retain(|(k, _)| !front.iter().any(|(fk, _)| fk == k));
        front.extend(u.props.drain(..));
        u.props = front;
    }

    fn frame_like(&mut self, n: &Value, _par: Par, mode: Mode, scope: &mut HashSet<String>, name: String, comp_root: bool) -> UNode {
        let t = ty(n);
        let (ax, ay, aw, ah) = abs_box(n);
        if t == "GROUP" {
            let mut u = UNode::new("free", name);
            let par = Par { layout: None, x: ax, y: ay, group: true };
            let mut local = HashSet::new();
            for c in kids(n) {
                let sc = if mode == Mode::Comp { &mut *scope } else { &mut local };
                if let Some(k) = self.node(c, par, mode, sc) {
                    u.children.push(k);
                }
            }
            self.effects(n, &mut u);
            return u;
        }
        let dir = dir_of(n);
        let kind = match dir {
            Some(Dir::Row) => "row",
            Some(Dir::Col) => "col",
            None => "free",
        };
        let mut u = UNode::new(kind, name);
        if comp_root {
            let (w, h) = size(n);
            let (sw, sh) = sizing(n, None, dir, false);
            match sw {
                Sz::Hug => {}
                _ => u.set("w", num(w)),
            }
            match sh {
                Sz::Hug => {}
                _ => u.set("h", num(h)),
            }
        }
        self.paint_props(n, &mut u, false);
        self.frame_props(n, &mut u, dir);
        let clips = n.get("clipsContent").and_then(|b| b.as_bool()).unwrap_or(false);
        if clips {
            let spill = kids(n).iter().any(|c| {
                let (cx, cy, cw, ch) = abs_box(c);
                cx < ax - 0.5 || cy < ay - 0.5 || cx + cw > ax + aw + 0.5 || cy + ch > ay + ah + 0.5
            });
            if spill {
                u.set("clip", "true");
            }
        }
        let par = Par { layout: dir, x: ax, y: ay, group: false };
        let mut local = HashSet::new();
        for c in kids(n) {
            let sc = if mode == Mode::Comp { &mut *scope } else { &mut local };
            if let Some(k) = self.node(c, par, mode, sc) {
                u.children.push(k);
            }
        }
        u
    }

    fn frame_props(&mut self, n: &Value, u: &mut UNode, dir: Option<Dir>) {
        if dir.is_none() {
            if n.get("layoutMode").and_then(|m| m.as_str()) == Some("GRID") {
                self.warn("grid auto layout frames were imported as free frames");
            }
            return;
        }
        let (l, r, t, b) = (f(n, "paddingLeft"), f(n, "paddingRight"), f(n, "paddingTop"), f(n, "paddingBottom"));
        if l == r && t == b && l == t {
            if l != 0.0 {
                u.set("pad", num(l));
            }
        } else if l == r && t == b {
            if l != 0.0 {
                u.set("px", num(l));
            }
            if t != 0.0 {
                u.set("py", num(t));
            }
        } else {
            for (k, v) in [("pt", t), ("pr", r), ("pb", b), ("pl", l)] {
                if v != 0.0 {
                    u.set(k, num(v));
                }
            }
        }
        let primary = n.get("primaryAxisAlignItems").and_then(|v| v.as_str()).unwrap_or("MIN");
        let gap = f(n, "itemSpacing");
        if gap != 0.0 && primary != "SPACE_BETWEEN" {
            u.set("gap", num(gap));
        }
        match primary {
            "CENTER" => u.set("justify", "center"),
            "MAX" => u.set("justify", "end"),
            "SPACE_BETWEEN" => u.set("justify", "between"),
            _ => {}
        }
        match n.get("counterAxisAlignItems").and_then(|v| v.as_str()).unwrap_or("MIN") {
            "CENTER" => u.set("align", "center"),
            "MAX" => u.set("align", "end"),
            "BASELINE" => u.set("align", "baseline"),
            _ => {}
        }
        if n.get("layoutWrap").and_then(|v| v.as_str()) == Some("WRAP") {
            u.set("wrap", "true");
            let rg = f(n, "counterAxisSpacing");
            if rg != 0.0 {
                u.set("rowgap", num(rg));
            }
        }
    }

    fn rect(&mut self, n: &Value, name: String) -> UNode {
        let fills: Vec<&Value> = visible(n.get("fills"));
        if fills.len() == 1 && str_of(fills[0], "type") == "IMAGE" {
            let mut u = UNode::new("image", name.clone());
            let r = str_of(fills[0], "imageRef");
            let src = format!("images/{}.png", if r.is_empty() { "missing" } else { r });
            if !r.is_empty() {
                self.images.insert(r.to_string());
            }
            u.content = Some(src);
            let fit = match str_of(fills[0], "scaleMode") {
                "FIT" => "contain",
                "STRETCH" => "fill",
                _ => "cover",
            };
            if fit != "cover" {
                u.set("fit", fit);
            }
            self.radius(n, &mut u);
            let (stroke, extra) = self.stroke_of(n);
            if let Some(s) = stroke {
                u.set("stroke", s);
            }
            for (k, v) in extra {
                u.set(&k, v);
            }
            self.effects(n, &mut u);
            u.set("alt", "");
            return u;
        }
        let mut u = UNode::new("rect", name);
        self.paint_props(n, &mut u, true);
        u
    }

    fn radius(&mut self, n: &Value, u: &mut UNode) {
        if let Some(rs) = n.get("rectangleCornerRadii").and_then(|r| r.as_array()) {
            let v: Vec<f64> = rs.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect();
            if v.len() == 4 && !(v[0] == v[1] && v[1] == v[2] && v[2] == v[3]) {
                u.set("radius", v.iter().map(|x| num(*x)).collect::<Vec<_>>().join(","));
                return;
            }
        }
        let r = f(n, "cornerRadius");
        if r > 0.0 {
            let (w, h) = size(n);
            if r >= w.min(h) / 2.0 - 0.01 && w > 0.0 && h > 0.0 {
                u.set("radius", "full");
            } else {
                u.set("radius", num(r));
            }
        }
    }

    fn paint_props(&mut self, n: &Value, u: &mut UNode, shape: bool) {
        let style_fill = n.get("styles").and_then(|s| s.get("fill")).and_then(|s| s.as_str()).map(|s| s.to_string());
        if let Some(fill) = self.fill_of(n.get("fills"), size(n)) {
            let fill = match style_fill {
                Some(id) => self.token_for(&id, &fill).unwrap_or(fill),
                None => fill,
            };
            u.set("fill", fill);
        } else if !shape && u.kind == "screen" {
            u.set("fill", "transparent");
        }
        self.radius(n, u);
        let (stroke, extra) = self.stroke_of(n);
        if let Some(s) = stroke {
            u.set("stroke", s);
        }
        for (k, v) in extra {
            u.set(&k, v);
        }
        self.effects(n, u);
    }

    fn token_for(&mut self, id: &str, value: &str) -> Option<String> {
        if value.contains('(') || value.contains(';') {
            return None;
        }
        if let Some(t) = self.token_of.get(id) {
            return Some(format!("${}", t));
        }
        let meta = self.meta.get(id)?;
        let name = token_ident(meta.get("name").and_then(|v| v.as_str()).unwrap_or("color"));
        let name = unique(&name, &mut self.taken);
        self.tokens.push((name.clone(), value.to_string()));
        self.token_of.insert(id.to_string(), name.clone());
        Some(format!("${}", name))
    }

    fn fill_of(&mut self, fills: Option<&Value>, (w, h): (f64, f64)) -> Option<String> {
        let list = visible(fills);
        if list.is_empty() {
            return None;
        }
        let mut parts: Vec<String> = Vec::new();
        for p in list.iter().rev() {
            if let Some(s) = self.paint(p, w, h) {
                parts.push(s);
            }
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(";"))
        }
    }

    fn paint(&mut self, p: &Value, w: f64, h: f64) -> Option<String> {
        let op = p.get("opacity").and_then(|o| o.as_f64()).unwrap_or(1.0);
        match str_of(p, "type") {
            "SOLID" => Some(color(p.get("color")?, op)),
            "GRADIENT_LINEAR" => {
                let (h0, h1) = handles(p)?;
                let p0 = (h0.0 * w, h0.1 * h);
                let p1 = (h1.0 * w, h1.1 * h);
                let dx = p1.0 - p0.0;
                let dy = p1.1 - p0.1;
                let stops = stops(p, op);
                if dx.hypot(dy) < 1e-6 || stops.is_empty() {
                    return stops.first().map(|s| s.0.clone());
                }
                let mut ang = dx.atan2(-dy).to_degrees();
                if ang < 0.0 {
                    ang += 360.0;
                }
                if ang >= 359.995 {
                    ang = 0.0;
                }
                let a = ang.to_radians();
                let (ux, uy) = (a.sin(), -a.cos());
                let len = (w * a.sin()).abs() + (h * a.cos()).abs();
                let len = if len < 1e-6 { 1.0 } else { len };
                let t = |q: (f64, f64)| ((q.0 - w / 2.0) * ux + (q.1 - h / 2.0) * uy) / len + 0.5;
                let (t0, t1) = (t(p0), t(p1));
                let s: Vec<String> = stops.iter().map(|(c, pos)| format!("{} {}%", c, num((t0 + pos * (t1 - t0)) * 100.0))).collect();
                Some(format!("linear({},{})", num(ang), s.join(",")))
            }
            kind @ ("GRADIENT_RADIAL" | "GRADIENT_ANGULAR" | "GRADIENT_DIAMOND") => {
                if kind != "GRADIENT_RADIAL" {
                    self.warn("angular and diamond gradients were approximated as radial gradients");
                }
                let (h0, h1) = handles(p)?;
                let c = (h0.0 * w, h0.1 * h);
                let r = ((h1.0 - h0.0) * w).hypot((h1.1 - h0.1) * h);
                let far = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].iter().map(|q| (q.0 - c.0).hypot(q.1 - c.1)).fold(0.0, f64::max);
                let k = if far > 1e-6 { r / far } else { 1.0 };
                let stops = stops(p, op);
                if stops.is_empty() {
                    return None;
                }
                let s: Vec<String> = stops.iter().map(|(col, pos)| format!("{} {}%", col, num(pos * k * 100.0))).collect();
                Some(format!("radial(at {}% {}%,{})", num(h0.0 * 100.0), num(h0.1 * 100.0), s.join(",")))
            }
            "IMAGE" => {
                let r = str_of(p, "imageRef");
                if !r.is_empty() {
                    self.images.insert(r.to_string());
                }
                let fit = match str_of(p, "scaleMode") {
                    "FIT" => "contain",
                    "STRETCH" => "fill",
                    "TILE" => {
                        self.warn("tiled image fills were imported as cover");
                        "cover"
                    }
                    _ => "cover",
                };
                Some(format!("image(images/{}.png,{})", if r.is_empty() { "missing" } else { r }, fit))
            }
            other => {
                self.warn(&format!("{} paints were skipped", other));
                None
            }
        }
    }

    fn stroke_of(&mut self, n: &Value) -> (Option<String>, Vec<(String, String)>) {
        let list = visible(n.get("strokes"));
        let Some(p) = list.last() else {
            return (None, Vec::new());
        };
        let op = p.get("opacity").and_then(|o| o.as_f64()).unwrap_or(1.0);
        let col = match str_of(p, "type") {
            "SOLID" => p.get("color").map(|c| color(c, op)),
            _ => {
                self.warn("gradient and image strokes were drawn in their first colour");
                stops(p, op).first().map(|s| s.0.clone())
            }
        };
        let Some(col) = col else {
            return (None, Vec::new());
        };
        let col = match n.get("styles").and_then(|s| s.get("stroke")).and_then(|s| s.as_str()) {
            Some(id) => {
                let id = id.to_string();
                self.token_for(&id, &col).unwrap_or(col)
            }
            None => col,
        };
        let mut wgt = n.get("strokeWeight").and_then(|v| v.as_f64()).unwrap_or(1.0);
        let mut extra = Vec::new();
        if let Some(ind) = n.get("individualStrokeWeights") {
            let sides = [("top", f(ind, "top")), ("right", f(ind, "right")), ("bottom", f(ind, "bottom")), ("left", f(ind, "left"))];
            let on: Vec<&str> = sides.iter().filter(|s| s.1 > 0.0).map(|s| s.0).collect();
            let mx = sides.iter().map(|s| s.1).fold(0.0, f64::max);
            if on.is_empty() {
                return (None, Vec::new());
            }
            if on.len() < 4 {
                extra.push(("sides".into(), on.join(",")));
            }
            if sides.iter().any(|s| s.1 > 0.0 && (s.1 - mx).abs() > 0.01) {
                self.warn("strokes with different widths per side were drawn at the widest width");
            }
            wgt = mx;
        }
        if wgt <= 0.0 {
            return (None, Vec::new());
        }
        if let Some(d) = n.get("strokeDashes").or_else(|| n.get("dashPattern")).and_then(|d| d.as_array()) {
            if !d.is_empty() {
                extra.push(("dash".into(), d.iter().map(|x| num(x.as_f64().unwrap_or(0.0))).collect::<Vec<_>>().join(",")));
            }
        }
        let align = match str_of(n, "strokeAlign") {
            "OUTSIDE" => ",outside",
            "CENTER" => ",center",
            _ => "",
        };
        (Some(format!("{},{}{}", num(wgt), col, align)), extra)
    }

    fn effects(&mut self, n: &Value, u: &mut UNode) {
        let Some(list) = n.get("effects").and_then(|e| e.as_array()) else {
            return;
        };
        let mut shadows = Vec::new();
        let mut inner = Vec::new();
        for e in list.iter().rev() {
            if e.get("visible").and_then(|v| v.as_bool()) == Some(false) {
                continue;
            }
            let r = f(e, "radius");
            match str_of(e, "type") {
                t @ ("DROP_SHADOW" | "INNER_SHADOW") => {
                    let off = e.get("offset");
                    let (x, y) = (off.map(|o| f(o, "x")).unwrap_or(0.0), off.map(|o| f(o, "y")).unwrap_or(0.0));
                    let c = e.get("color").map(|c| color(c, 1.0)).unwrap_or_else(|| "#00000040".into());
                    let spread = f(e, "spread");
                    let s = if spread != 0.0 {
                        format!("{},{},{},{},{}", num(x), num(y), num(r), num(spread), c)
                    } else {
                        format!("{},{},{},{}", num(x), num(y), num(r), c)
                    };
                    if t == "DROP_SHADOW" {
                        shadows.push(s)
                    } else {
                        inner.push(s)
                    }
                }
                "LAYER_BLUR" => u.set("blur", num(r / 2.0)),
                "BACKGROUND_BLUR" => u.set("bgblur", num(r / 2.0)),
                other => self.warn(&format!("{} effects were skipped", other)),
            }
        }
        if !shadows.is_empty() {
            let v = shadows.join(";");
            let v = match n.get("styles").and_then(|s| s.get("effect")).and_then(|s| s.as_str()) {
                Some(id) => {
                    let id = id.to_string();
                    self.token_for(&id, &v).unwrap_or(v)
                }
                None => v,
            };
            u.set("shadow", v);
        }
        if !inner.is_empty() {
            u.set("inner", inner.join(";"));
        }
    }

    fn vector(&mut self, n: &Value, name: String) -> UNode {
        let (w, h) = size(n);
        let fill_geo = geometry(n.get("fillGeometry"));
        let stroke_geo = geometry(n.get("strokeGeometry"));
        let fill = self.fill_of(n.get("fills"), (w, h));
        let (stroke, _) = self.stroke_of(n);
        let stroke_col = stroke.as_ref().map(|s| s.split(',').nth(1).unwrap_or("#000000").to_string());
        if n.get("fillGeometry").is_none() && n.get("strokeGeometry").is_none() {
            self.warn("vectors without geometry were drawn as boxes; export the file with ?geometry=paths to keep their shapes");
            let mut u = UNode::new("rect", name);
            if let Some(fl) = fill.or(stroke_col) {
                u.set("fill", fl);
            }
            return u;
        }
        if fill_geo.1 || stroke_geo.1 {
            self.warn("even-odd paths were imported with the non-zero rule, so their holes may fill in");
        }
        let mk = |nm: &str, d: &str, fill: &str| {
            let mut p = UNode::new("path", nm.to_string());
            p.set("d", d.to_string());
            p.set("vw", num(w.max(0.01)));
            p.set("vh", num(h.max(0.01)));
            p.set("fill", fill.to_string());
            p
        };
        let has_fill = fill.is_some() && !fill_geo.0.is_empty();
        let has_stroke = stroke_col.is_some() && !stroke_geo.0.is_empty();
        let mut u = if has_fill && has_stroke {
            let mut s = UNode::new("stack", name);
            let mut a = mk("fill", &fill_geo.0, fill.as_deref().unwrap_or("#000000"));
            a.set("w", "fill");
            a.set("h", "fill");
            let mut b = mk("stroke", &stroke_geo.0, stroke_col.as_deref().unwrap_or("#000000"));
            b.set("w", "fill");
            b.set("h", "fill");
            s.children.push(a);
            s.children.push(b);
            s
        } else if has_stroke {
            mk(&name, &stroke_geo.0, stroke_col.as_deref().unwrap_or("#000000"))
        } else if has_fill {
            mk(&name, &fill_geo.0, fill.as_deref().unwrap_or("#000000"))
        } else {
            let mut p = mk(&name, if fill_geo.0.is_empty() { "M0 0" } else { &fill_geo.0 }, "transparent");
            p.set("fill", "transparent");
            p
        };
        self.effects(n, &mut u);
        u
    }

    fn text(&mut self, n: &Value, name: String) -> UNode {
        let mut u = UNode::new("text", name);
        let chars = str_of(n, "characters").to_string();
        let st = n.get("style").cloned().unwrap_or(Value::Null);
        let base = text_props(&st);
        let style_id = n.get("styles").and_then(|s| s.get("text")).and_then(|s| s.as_str()).map(|s| s.to_string());
        let mut own: Vec<(String, String)> = base.clone();
        if let Some(id) = style_id {
            if let Some(sname) = self.text_style(&id, &base) {
                let sprops = self.styles.iter().find(|(k, _)| *k == sname).map(|(_, p)| p.clone()).unwrap_or_default();
                own.retain(|(k, v)| sprops.iter().find(|(sk, _)| sk == k).map(|(_, sv)| sv != v).unwrap_or(true));
                u.set("style", sname);
            }
        }
        for (k, v) in own {
            u.set(&k, v);
        }
        let (w, h) = size(n);
        if let Some(c) = self.text_color(n.get("fills"), (w, h)) {
            let c = match n.get("styles").and_then(|s| s.get("fill")).and_then(|s| s.as_str()) {
                Some(id) => {
                    let id = id.to_string();
                    self.token_for(&id, &c).unwrap_or(c)
                }
                None => c,
            };
            u.set("color", c);
        }
        match str_of(&st, "textAlignHorizontal") {
            "CENTER" => u.set("align", "center"),
            "RIGHT" => u.set("align", "right"),
            "JUSTIFIED" => u.set("align", "justify"),
            _ => {}
        }
        match str_of(&st, "textAlignVertical") {
            "CENTER" => u.set("valign", "center"),
            "BOTTOM" => u.set("valign", "bottom"),
            _ => {}
        }
        if let Some(m) = n.get("style").and_then(|s| s.get("maxLines")).and_then(|m| m.as_u64()).or_else(|| n.get("maxLines").and_then(|m| m.as_u64())) {
            u.set("maxlines", m.to_string());
        }
        let overrides: Vec<u64> = n
            .get("characterStyleOverrides")
            .and_then(|o| o.as_array())
            .map(|a| a.iter().map(|x| x.as_u64().unwrap_or(0)).collect())
            .unwrap_or_default();
        let table = n.get("styleOverrideTable").and_then(|t| t.as_object()).cloned().unwrap_or_default();
        if overrides.iter().any(|x| *x != 0) {
            let units: Vec<u16> = chars.encode_utf16().collect();
            let mut runs: Vec<(u64, Vec<u16>)> = Vec::new();
            for (i, cu) in units.iter().enumerate() {
                let id = overrides.get(i).copied().unwrap_or(0);
                match runs.last_mut() {
                    Some(r) if r.0 == id => r.1.push(*cu),
                    _ => runs.push((id, vec![*cu])),
                }
            }
            let mut first = true;
            for (id, cu) in runs {
                let s = String::from_utf16_lossy(&cu);
                if first && id == 0 {
                    u.content = Some(s);
                    first = false;
                    continue;
                }
                if first {
                    u.content = Some(String::new());
                    first = false;
                }
                let mut sp = UNode::new("span", String::new());
                sp.content = Some(s);
                if let Some(o) = table.get(&id.to_string()) {
                    let base_map: HashMap<String, String> = u.props.iter().cloned().collect();
                    for (k, v) in text_props(o) {
                        if base_map.get(&k) != Some(&v) && matches!(k.as_str(), "font" | "size" | "weight" | "italic" | "tracking" | "underline" | "strike" | "case" | "features" | "tabular") {
                            sp.set(&k, v);
                        }
                    }
                    if let Some(c) = self.text_color(o.get("fills"), (w, h)) {
                        if base_map.get("color") != Some(&c) {
                            sp.set("color", c);
                        }
                    }
                }
                u.children.push(sp);
            }
        } else {
            u.content = Some(chars);
        }
        u
    }

    fn text_color(&mut self, fills: Option<&Value>, (w, h): (f64, f64)) -> Option<String> {
        let list = visible(fills);
        let p = list.last()?;
        let op = p.get("opacity").and_then(|o| o.as_f64()).unwrap_or(1.0);
        match str_of(p, "type") {
            "SOLID" => p.get("color").map(|c| color(c, op)),
            _ => {
                self.warn("text with gradient or image fills was drawn in its first colour");
                let _ = (w, h);
                stops(p, op).first().map(|s| s.0.clone())
            }
        }
    }

    fn text_style(&mut self, id: &str, props: &[(String, String)]) -> Option<String> {
        if let Some(s) = self.style_of.get(id) {
            return Some(s.clone());
        }
        let meta = self.meta.get(id)?;
        let name = token_ident(meta.get("name").and_then(|v| v.as_str()).unwrap_or("text"));
        let name = unique(&name, &mut self.taken);
        let keep: Vec<(String, String)> = props
            .iter()
            .filter(|(k, _)| matches!(k.as_str(), "font" | "size" | "weight" | "italic" | "lh" | "tracking" | "case" | "underline" | "strike" | "features" | "tabular"))
            .cloned()
            .collect();
        if keep.is_empty() {
            return None;
        }
        self.styles.push((name.clone(), keep));
        self.style_of.insert(id.to_string(), name.clone());
        Some(name)
    }

    fn instance(&mut self, n: &Value, par: Par, mode: Mode, scope: &mut HashSet<String>, name: String) -> UNode {
        let cid = str_of(n, "componentId").to_string();
        let comp = self.comps.get(&cid).cloned();
        if let Some(c) = comp {
            if let Some(ctree) = &c.tree {
                let (itree, iparams) = self.comp_tree(n);
                let mut ov = Vec::new();
                let same_params = iparams.iter().map(|(p, _, _)| p).eq(c.params.iter().map(|(p, _, _)| p));
                if same_params && diff(ctree, &itree, false, &mut ov) {
                    let mut u = UNode::new(&c.up, name);
                    for (k, v) in &c.variant {
                        if !c.defaults.iter().any(|(dk, dv)| dk == k && dv == v) {
                            u.set(k, v.clone());
                        }
                    }
                    if let Some(props) = n.get("componentProperties").and_then(|p| p.as_object()) {
                        for (pk, pv) in props {
                            if pv.get("type").and_then(|t| t.as_str()) != Some("BOOLEAN") {
                                continue;
                            }
                            let key = param_ident(pk);
                            let val = pv.get("value").and_then(|v| v.as_bool()).unwrap_or(true).to_string();
                            if c.bools.iter().any(|(bk, bv)| *bk == key && *bv != val) {
                                u.set(&key, val);
                            }
                        }
                    }
                    for ((_, pn, def), (_, _, val)) in c.params.iter().zip(&iparams) {
                        if def != val {
                            u.set(pn, val.clone());
                        }
                    }
                    for (k, v) in ov {
                        if let Some(rest) = k.strip_prefix("root.") {
                            if !matches!(rest, "w" | "h") {
                                u.set(rest, v);
                            }
                        } else {
                            u.set(&k, v);
                        }
                    }
                    let (sw, sh) = sizing(n, par.layout, if matches!(ctree.kind.as_str(), "row" | "col") { dir_of(n) } else { None }, false);
                    let (w, h) = size(n);
                    let cw = ctree.get("w").map(|s| s.to_string());
                    let chh = ctree.get("h").map(|s| s.to_string());
                    let want_w = match sw {
                        Sz::Fixed(_) => Some(num(w)),
                        Sz::Fill if par.layout.is_some() => Some("fill".to_string()),
                        Sz::Fill => Some(num(w)),
                        Sz::Hug => None,
                    };
                    let want_h = match sh {
                        Sz::Fixed(_) => Some(num(h)),
                        Sz::Fill if par.layout.is_some() => Some("fill".to_string()),
                        Sz::Fill => Some(num(h)),
                        Sz::Hug => None,
                    };
                    if want_w != cw {
                        if let Some(v) = want_w {
                            u.set("w", v);
                        }
                    }
                    if want_h != chh {
                        if let Some(v) = want_h {
                            u.set("h", v);
                        }
                    }
                    return u;
                }
                self.warn("instances changed beyond overrides were expanded into plain frames");
            }
        } else if !cid.is_empty() {
            self.warn("instances of library components (not in this file) were expanded into plain frames");
        }
        self.frame_like(n, par, mode, scope, name, false)
    }
}

fn diff(a: &UNode, b: &UNode, comp_root_named: bool, out: &mut Vec<(String, String)>) -> bool {
    fn go(a: &UNode, b: &UNode, root: bool, out: &mut Vec<(String, String)>) -> bool {
        if a.kind != b.kind || a.children.len() != b.children.len() {
            return false;
        }
        if a.content != b.content && !(a.content.as_deref().map(|c| c.starts_with('{')).unwrap_or(false)) {
            return false;
        }
        let layer = if root { "root".to_string() } else { a.name.clone() };
        for (k, v) in &b.props {
            if a.get(k) != Some(v.as_str()) {
                if root && matches!(k.as_str(), "x" | "y" | "ch" | "cv" | "pos") {
                    continue;
                }
                out.push((format!("{}.{}", layer, k), v.clone()));
            }
        }
        for (k, _) in &a.props {
            if b.get(k).is_none() {
                if root && matches!(k.as_str(), "x" | "y" | "ch" | "cv" | "pos" | "w" | "h") {
                    continue;
                }
                let reset = match k.as_str() {
                    "fill" => "transparent",
                    "visible" => "true",
                    "opacity" => "1",
                    "radius" | "rotate" | "blur" | "bgblur" | "gap" | "pad" | "px" | "py" | "pt" | "pr" | "pb" | "pl" => "0",
                    "stroke" => "0,transparent",
                    "shadow" | "inner" => "none",
                    "clip" | "wrap" | "italic" | "underline" | "strike" | "tabular" => "false",
                    _ => return false,
                };
                out.push((format!("{}.{}", layer, k), reset.to_string()));
            }
        }
        for (ca, cb) in a.children.iter().zip(&b.children) {
            if !go(ca, cb, false, out) {
                return false;
            }
        }
        true
    }
    let _ = comp_root_named;
    go(a, b, true, out)
}

fn text_prop_refs(m: &Value) -> Vec<Option<String>> {
    let mut out = Vec::new();
    fn walk(n: &Value, out: &mut Vec<Option<String>>) {
        if ty(n) == "TEXT" {
            out.push(n.get("componentPropertyReferences").and_then(|r| r.get("characters")).and_then(|c| c.as_str()).map(|s| s.to_string()));
        }
        if ty(n) == "INSTANCE" {
            return;
        }
        for c in kids(n) {
            walk(c, out);
        }
    }
    for c in kids(m) {
        walk(c, &mut out);
    }
    out
}

fn text_props(st: &Value) -> Vec<(String, String)> {
    let mut p: Vec<(String, String)> = Vec::new();
    if st.is_null() {
        return p;
    }
    if let Some(fam) = st.get("fontFamily").and_then(|v| v.as_str()) {
        if fam != "Inter" {
            p.push(("font".into(), fam.to_string()));
        }
    }
    if let Some(s) = st.get("fontSize").and_then(|v| v.as_f64()) {
        p.push(("size".into(), num(s)));
    }
    if let Some(wt) = st.get("fontWeight").and_then(|v| v.as_f64()) {
        if (wt - 400.0).abs() > 0.5 {
            p.push(("weight".into(), num(wt)));
        }
    }
    if st.get("italic").and_then(|v| v.as_bool()) == Some(true) {
        p.push(("italic".into(), "true".into()));
    }
    let unit = st.get("lineHeightUnit").and_then(|v| v.as_str()).unwrap_or("PIXELS");
    if unit != "INTRINSIC_%" {
        if let Some(lh) = st.get("lineHeightPx").and_then(|v| v.as_f64()) {
            p.push(("lh".into(), num(lh)));
        }
    }
    if let Some(t) = st.get("letterSpacing").and_then(|v| v.as_f64()) {
        if t.abs() > 0.001 {
            p.push(("tracking".into(), num(t)));
        }
    }
    match st.get("textCase").and_then(|v| v.as_str()) {
        Some("UPPER") => p.push(("case".into(), "upper".into())),
        Some("LOWER") => p.push(("case".into(), "lower".into())),
        Some("TITLE") => p.push(("case".into(), "title".into())),
        _ => {}
    }
    match st.get("textDecoration").and_then(|v| v.as_str()) {
        Some("UNDERLINE") => p.push(("underline".into(), "true".into())),
        Some("STRIKETHROUGH") => p.push(("strike".into(), "true".into())),
        _ => {}
    }
    if let Some(flags) = st.get("opentypeFlags").and_then(|v| v.as_object()) {
        let mut feats = Vec::new();
        for (k, v) in flags {
            if v.as_u64().unwrap_or(0) == 0 {
                continue;
            }
            if k == "TNUM" {
                p.push(("tabular".into(), "true".into()));
            } else {
                feats.push(k.to_ascii_lowercase());
            }
        }
        if !feats.is_empty() {
            p.push(("features".into(), feats.join(",")));
        }
    }
    p
}

fn sizing(n: &Value, par: Option<Dir>, own: Option<Dir>, text: bool) -> (Sz, Sz) {
    let (w, h) = size(n);
    let map = |s: &str, v: f64| match s {
        "FILL" => Sz::Fill,
        "HUG" => Sz::Hug,
        _ => Sz::Fixed(v),
    };
    let grow = f(n, "layoutGrow") > 0.0;
    let stretch = str_of(n, "layoutAlign") == "STRETCH";
    let auto = |k: &str| str_of(n, k) == "AUTO";
    let resize = str_of(n, "textAutoResize");
    let sw = if let Some(s) = n.get("layoutSizingHorizontal").and_then(|v| v.as_str()) {
        map(s, w)
    } else if (par == Some(Dir::Row) && grow) || (par == Some(Dir::Col) && stretch) {
        Sz::Fill
    } else if own == Some(Dir::Row) && auto("primaryAxisSizingMode") {
        Sz::Hug
    } else if own == Some(Dir::Col) && auto("counterAxisSizingMode") {
        Sz::Hug
    } else if text && resize == "WIDTH_AND_HEIGHT" {
        Sz::Hug
    } else {
        Sz::Fixed(w)
    };
    let sh = if let Some(s) = n.get("layoutSizingVertical").and_then(|v| v.as_str()) {
        map(s, h)
    } else if (par == Some(Dir::Col) && grow) || (par == Some(Dir::Row) && stretch) {
        Sz::Fill
    } else if own == Some(Dir::Col) && auto("primaryAxisSizingMode") {
        Sz::Hug
    } else if own == Some(Dir::Row) && auto("counterAxisSizingMode") {
        Sz::Hug
    } else if text && (resize == "WIDTH_AND_HEIGHT" || resize == "HEIGHT") {
        Sz::Hug
    } else {
        Sz::Fixed(h)
    };
    let sw = if text && sw == Sz::Hug && resize == "HEIGHT" { Sz::Fixed(w) } else { sw };
    (sw, sh)
}

fn dir_of(n: &Value) -> Option<Dir> {
    match n.get("layoutMode").and_then(|m| m.as_str()) {
        Some("HORIZONTAL") => Some(Dir::Row),
        Some("VERTICAL") => Some(Dir::Col),
        _ => None,
    }
}

fn rotation(n: &Value) -> f64 {
    let Some(m) = n.get("relativeTransform").and_then(|m| m.as_array()) else {
        return 0.0;
    };
    let a = m.first().and_then(|r| r.get(0)).and_then(|v| v.as_f64()).unwrap_or(1.0);
    let b = m.get(1).and_then(|r| r.get(0)).and_then(|v| v.as_f64()).unwrap_or(0.0);
    let r = b.atan2(a).to_degrees();
    if r.abs() < 0.01 {
        0.0
    } else {
        r
    }
}

fn geometry(g: Option<&Value>) -> (String, bool) {
    let Some(list) = g.and_then(|g| g.as_array()) else {
        return (String::new(), false);
    };
    let mut d = Vec::new();
    let mut evenodd = false;
    for p in list {
        if let Some(s) = p.get("path").and_then(|s| s.as_str()) {
            d.push(s.trim().to_string());
        }
        if p.get("windingRule").and_then(|w| w.as_str()) == Some("EVENODD") {
            evenodd = true;
        }
    }
    (d.join(" "), evenodd)
}

fn handles(p: &Value) -> Option<((f64, f64), (f64, f64))> {
    let h = p.get("gradientHandlePositions")?.as_array()?;
    let pt = |v: &Value| (f(v, "x"), f(v, "y"));
    Some((pt(h.first()?), pt(h.get(1)?)))
}

fn stops(p: &Value, op: f64) -> Vec<(String, f64)> {
    p.get("gradientStops")
        .and_then(|s| s.as_array())
        .map(|a| a.iter().filter_map(|s| Some((color(s.get("color")?, op), f(s, "position")))).collect())
        .unwrap_or_default()
}

fn visible(list: Option<&Value>) -> Vec<&Value> {
    list.and_then(|l| l.as_array())
        .map(|a| a.iter().filter(|p| p.get("visible").and_then(|v| v.as_bool()) != Some(false)).collect())
        .unwrap_or_default()
}

fn color(c: &Value, op: f64) -> String {
    let ch = |k: &str| (f(c, k).clamp(0.0, 1.0) * 255.0).round() as u8;
    let a = (c.get("a").and_then(|v| v.as_f64()).unwrap_or(1.0) * op).clamp(0.0, 1.0);
    let a8 = (a * 255.0).round() as u8;
    if a8 == 255 {
        format!("#{:02X}{:02X}{:02X}", ch("r"), ch("g"), ch("b"))
    } else {
        format!("#{:02X}{:02X}{:02X}{:02X}", ch("r"), ch("g"), ch("b"), a8)
    }
}

fn abs_box(n: &Value) -> (f64, f64, f64, f64) {
    match n.get("absoluteBoundingBox") {
        Some(b) if !b.is_null() => (f(b, "x"), f(b, "y"), f(b, "width"), f(b, "height")),
        _ => (0.0, 0.0, size(n).0, size(n).1),
    }
}

fn size(n: &Value) -> (f64, f64) {
    if let Some(s) = n.get("size") {
        return (f(s, "x"), f(s, "y"));
    }
    match n.get("absoluteBoundingBox") {
        Some(b) if !b.is_null() => (f(b, "width"), f(b, "height")),
        _ => (0.0, 0.0),
    }
}

fn kids(n: &Value) -> &[Value] {
    n.get("children").and_then(|c| c.as_array()).map(|v| v.as_slice()).unwrap_or(&[])
}

fn ty(n: &Value) -> &str {
    str_of(n, "type")
}

fn str_of<'v>(n: &'v Value, k: &str) -> &'v str {
    n.get(k).and_then(|v| v.as_str()).unwrap_or("")
}

fn f(n: &Value, k: &str) -> f64 {
    n.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0)
}

fn num(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    let r = if r == 0.0 { 0.0 } else { r };
    let s = format!("{:.2}", r);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

fn variant_pairs(name: &str) -> Vec<(String, String)> {
    if !name.contains('=') {
        return Vec::new();
    }
    name.split(',')
        .filter_map(|part| {
            let (k, v) = part.split_once('=')?;
            Some((param_ident(k.trim()), ident_value(v.trim())))
        })
        .collect()
}

fn ident(s: &str, fallback: &str) -> String {
    let mut o = String::new();
    let mut dash = false;
    for c in s.trim().chars() {
        if c.is_alphanumeric() || c == '_' {
            o.push(c);
            dash = false;
        } else if !dash && !o.is_empty() {
            o.push('-');
            dash = true;
        }
    }
    let o = o.trim_end_matches('-').to_string();
    let o: String = o.chars().take(40).collect();
    let o = o.trim_end_matches('-').to_string();
    if o.is_empty() {
        return fallback.to_string();
    }
    if !o.chars().next().map(|c| c.is_alphabetic() || c == '_').unwrap_or(false) {
        return format!("{}-{}", fallback, o);
    }
    o
}

fn ident_value(s: &str) -> String {
    let i = ident(s, "v");
    if s.trim().chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
        let digits: String = s.trim().chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == '.').collect();
        if !digits.is_empty() {
            return digits;
        }
    }
    i
}

fn param_ident(s: &str) -> String {
    let s = s.split('#').next().unwrap_or(s);
    let mut o = String::new();
    let mut up = false;
    for c in s.trim().chars() {
        if c.is_alphanumeric() {
            if o.is_empty() {
                o.extend(c.to_lowercase());
            } else if up {
                o.extend(c.to_uppercase());
            } else {
                o.push(c);
            }
            up = false;
        } else {
            up = !o.is_empty();
        }
    }
    if o.is_empty() || !o.chars().next().map(|c| c.is_alphabetic()).unwrap_or(false) {
        format!("p{}", o)
    } else {
        o
    }
}

fn pascal(s: &str) -> String {
    let mut o = String::new();
    let mut up = true;
    for c in s.chars() {
        if c.is_alphanumeric() {
            if up {
                o.extend(c.to_uppercase());
            } else {
                o.push(c);
            }
            up = false;
        } else {
            up = true;
        }
    }
    if o.is_empty() || !o.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
        format!("C{}", o)
    } else {
        o
    }
}

fn token_ident(s: &str) -> String {
    let mut o = String::new();
    for c in s.trim().chars() {
        if c.is_alphanumeric() {
            o.extend(c.to_lowercase());
        } else if c == '/' {
            if !o.ends_with('.') && !o.is_empty() {
                o.push('.');
            }
        } else if !o.ends_with('-') && !o.ends_with('.') && !o.is_empty() {
            o.push('-');
        }
    }
    let o = o.trim_end_matches(['-', '.']).to_string();
    if o.is_empty() || !o.chars().next().map(|c| c.is_alphabetic()).unwrap_or(false) {
        format!("t{}", o)
    } else {
        o
    }
}

fn unique(base: &str, taken: &mut HashSet<String>) -> String {
    if taken.insert(base.to_string()) {
        return base.to_string();
    }
    let mut i = 2;
    loop {
        let c = format!("{}-{}", base, i);
        if taken.insert(c.clone()) {
            return c;
        }
        i += 1;
    }
}

fn unique_plain(base: &str, taken: &mut HashSet<String>) -> String {
    let base = if base.trim().is_empty() { "Page" } else { base.trim() };
    if taken.insert(base.to_string()) {
        return base.to_string();
    }
    let mut i = 2;
    loop {
        let c = format!("{} {}", base, i);
        if taken.insert(c.clone()) {
            return c;
        }
        i += 1;
    }
}

fn quote(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' | '\u{2028}' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            '\r' => {}
            _ => o.push(c),
        }
    }
    o.push('"');
    o
}

fn value(v: &str) -> String {
    if v.is_empty() || v.starts_with('"') || v.contains("//") || v.chars().any(|c| c.is_whitespace() || c == '"') {
        quote(v)
    } else {
        v.to_string()
    }
}

fn print(u: &UNode, depth: usize, out: &mut String) {
    for _ in 0..depth {
        out.push_str("  ");
    }
    out.push_str(&u.kind);
    if !u.name.is_empty() {
        out.push(' ');
        out.push_str(&u.name);
    }
    if let Some(c) = &u.content {
        out.push(' ');
        out.push_str(&quote(c));
    }
    for (k, v) in &u.props {
        out.push(' ');
        out.push_str(k);
        out.push('=');
        out.push_str(&value(v));
    }
    out.push('\n');
    for c in &u.children {
        print(c, depth + 1, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_gradient_angles_follow_css() {
        let cx_paint = |hx: (f64, f64), hy: (f64, f64)| {
            let p = serde_json::json!({
                "type": "GRADIENT_LINEAR",
                "gradientHandlePositions": [{"x": hx.0, "y": hx.1}, {"x": hy.0, "y": hy.1}, {"x": 0.0, "y": 0.0}],
                "gradientStops": [{"color": {"r": 1.0, "g": 0.0, "b": 0.0, "a": 1.0}, "position": 0.0}, {"color": {"r": 0.0, "g": 0.0, "b": 1.0, "a": 1.0}, "position": 1.0}]
            });
            let doc = Value::Null;
            let mut cx = Cx {
                meta: Map::new(),
                comps: HashMap::new(),
                tokens: Vec::new(),
                token_of: HashMap::new(),
                styles: Vec::new(),
                style_of: HashMap::new(),
                taken: HashSet::new(),
                warn: BTreeMap::new(),
                images: BTreeSet::new(),
                nodes: 0,
                _doc: &doc,
            };
            cx.paint(&p, 200.0, 100.0).unwrap()
        };
        assert_eq!(cx_paint((0.5, 0.0), (0.5, 1.0)), "linear(180,#FF0000 0%,#0000FF 100%)");
        assert_eq!(cx_paint((0.0, 0.5), (1.0, 0.5)), "linear(90,#FF0000 0%,#0000FF 100%)");
        assert_eq!(cx_paint((0.5, 1.0), (0.5, 0.0)), "linear(0,#FF0000 0%,#0000FF 100%)");
        assert_eq!(cx_paint((0.25, 0.5), (0.75, 0.5)), "linear(90,#FF0000 25%,#0000FF 75%)");
    }

    #[test]
    fn names_become_identifiers() {
        assert_eq!(ident("Rectangle 8", "rect"), "Rectangle-8");
        assert_eq!(ident("  ", "rect"), "rect");
        assert_eq!(ident("2 col", "frame"), "frame-2-col");
        assert_eq!(pascal("button / primary"), "ButtonPrimary");
        assert_eq!(param_ident("Property 1"), "property1");
        assert_eq!(param_ident("Label#12:3"), "label");
        assert_eq!(token_ident("Brand/Primary 500"), "brand.primary-500");
        assert_eq!(variant_pairs("Size=Small, State=Hover"), vec![("size".into(), "Small".into()), ("state".into(), "Hover".into())]);
    }
}
